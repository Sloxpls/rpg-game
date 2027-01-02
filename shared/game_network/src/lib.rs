//! Network invitation and authorization primitives. No Bevy or graphics dependencies.

mod gameplay;
mod reliable;
mod transport;
pub use gameplay::{
    CAPACITY, DrivenVehicle, HOST_ID, Lobby, PlayerId, PlayerInput, PlayerPose, VehiclePose,
    VehicleState, WorldSnapshot, player_name,
};
pub use reliable::{MAX_COMMAND, MAX_MESSAGE, MAX_SHARED_STATE};
pub use transport::{
    Connectivity, NetworkError, NetworkSession, NetworkState, PathKind, SessionProtocol,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;

const PREFIX: &str = "rpg1:";
const VERSION: u8 = 1;
/// Takes the place of the version in a proof from a guest that lost its connection. The host knows
/// it by the key of its encrypted connection, so the rest is empty.
const RESUME: u8 = 2;
const TOKEN_LEN: usize = 32;
const HEADER_LEN: usize = 8 + TOKEN_LEN;
const MAX_ADDRESS_LEN: usize = 2048;
const MAX_CODE_LEN: usize = PREFIX.len() + (HEADER_LEN + MAX_ADDRESS_LEN).div_ceil(3) * 4;
pub const INVITE_LIFETIME: Duration = Duration::from_secs(15 * 60);
pub const PROOF_LEN: usize = 1 + TOKEN_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteError {
    Malformed,
    UnsupportedVersion,
    Expired,
    Unauthorized,
    RandomnessUnavailable,
    ClockUnavailable,
}

impl std::fmt::Display for InviteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Malformed => "Invalid invitation. Copy the full rpg1: code.",
            Self::UnsupportedVersion => "Incompatible invitation or game version",
            Self::Expired => "Invitation has expired. Ask the host to copy a new code.",
            Self::Unauthorized => "Invitation was rejected",
            Self::RandomnessUnavailable => "Could not generate a secure invitation",
            Self::ClockUnavailable => "System clock is unavailable",
        })
    }
}

impl std::error::Error for InviteError {}

/// A bearer invitation. Intentionally has no Debug implementation.
/// The transport must supply a serialized public endpoint address, never a secret key.
pub struct Invitation {
    address: String,
    token: [u8; TOKEN_LEN],
    expires_at: u64,
}

impl Invitation {
    pub fn parse(code: &str) -> Result<Self, InviteError> {
        Self::parse_at(code, unix_seconds()?)
    }

    fn parse_at(code: &str, now: u64) -> Result<Self, InviteError> {
        // A chat client may wrap a long clipboard value or quote the whole code.
        if code.len() > MAX_CODE_LEN * 2 {
            return Err(InviteError::Malformed);
        }
        let code = code.trim();
        let code = [('"', '"'), ('“', '”'), ('”', '”'), ('\x60', '\x60')]
            .into_iter()
            .find_map(|(left, right)| code.strip_prefix(left)?.strip_suffix(right))
            .unwrap_or(code);
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        if code.len() > MAX_CODE_LEN {
            return Err(InviteError::Malformed);
        }
        let payload = code.strip_prefix(PREFIX).ok_or_else(|| {
            if code.starts_with("rpg") && code.contains(':') {
                InviteError::UnsupportedVersion
            } else {
                InviteError::Malformed
            }
        })?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload)
            .map_err(|_| InviteError::Malformed)?;
        if !(HEADER_LEN + 1..=HEADER_LEN + MAX_ADDRESS_LEN).contains(&bytes.len()) {
            return Err(InviteError::Malformed);
        }
        let expires_at =
            u64::from_be_bytes(bytes[..8].try_into().map_err(|_| InviteError::Malformed)?);
        if now >= expires_at {
            return Err(InviteError::Expired);
        }
        let token = bytes[8..HEADER_LEN]
            .try_into()
            .map_err(|_| InviteError::Malformed)?;
        let address = std::str::from_utf8(&bytes[HEADER_LEN..])
            .map_err(|_| InviteError::Malformed)?
            .to_owned();
        validate_address(&address)?;
        Ok(Self {
            address,
            token,
            expires_at,
        })
    }

    /// Only call this for the explicit copy-invite action.
    pub fn code(&self) -> String {
        let mut bytes = Vec::with_capacity(HEADER_LEN + self.address.len());
        bytes.extend(self.expires_at.to_be_bytes());
        bytes.extend(self.token);
        bytes.extend(self.address.as_bytes());
        format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes))
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    /// Send only over an authenticated, encrypted connection to the invited endpoint.
    pub fn proof(&self) -> [u8; PROOF_LEN] {
        let mut proof = [VERSION; PROOF_LEN];
        proof[1..].copy_from_slice(&self.token);
        proof
    }
}

/// Owned by one host session. Issuing another invite invalidates the old token.
/// Dropping the issuer closes authorization for the entire session.
#[derive(Default)]
pub struct InviteIssuer {
    active: Option<ActiveInvite>,
}

struct ActiveInvite {
    token: [u8; TOKEN_LEN],
    deadline: Instant,
}

impl InviteIssuer {
    pub fn issue(&mut self, public_address: String) -> Result<Invitation, InviteError> {
        self.issue_at(public_address, unix_seconds()?, Instant::now())
    }

    fn issue_at(
        &mut self,
        public_address: String,
        now: u64,
        monotonic: Instant,
    ) -> Result<Invitation, InviteError> {
        validate_address(&public_address)?;
        let expires_at = now
            .checked_add(INVITE_LIFETIME.as_secs())
            .ok_or(InviteError::ClockUnavailable)?;
        let mut token = [0; TOKEN_LEN];
        getrandom::fill(&mut token).map_err(|_| InviteError::RandomnessUnavailable)?;
        self.active = Some(ActiveInvite {
            token,
            deadline: monotonic + INVITE_LIFETIME,
        });
        Ok(Invitation {
            address: public_address,
            expires_at,
            token,
        })
    }

    pub fn revoke(&mut self) {
        self.active = None;
    }

    pub fn authorize(&self, proof: &[u8]) -> Result<(), InviteError> {
        self.authorize_at(proof, Instant::now())
    }

    fn authorize_at(&self, proof: &[u8], now: Instant) -> Result<(), InviteError> {
        if proof.len() != PROOF_LEN {
            return Err(InviteError::Malformed);
        }
        if proof[0] != VERSION {
            return Err(InviteError::UnsupportedVersion);
        }
        let active = self.active.as_ref().ok_or(InviteError::Unauthorized)?;
        if now >= active.deadline {
            return Err(InviteError::Expired);
        }
        if !bool::from(active.token.as_slice().ct_eq(&proof[1..])) {
            return Err(InviteError::Unauthorized);
        }
        Ok(())
    }
}

fn unix_seconds() -> Result<u64, InviteError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| InviteError::ClockUnavailable)
}

fn validate_address(address: &str) -> Result<(), InviteError> {
    if address.is_empty()
        || address.len() > MAX_ADDRESS_LEN
        || address.chars().any(char::is_control)
    {
        return Err(InviteError::Malformed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitation_round_trip_and_host_authorization() {
        let now = Instant::now();
        let mut issuer = InviteIssuer::default();
        let invite = issuer.issue_at("public-endpoint".into(), 100, now).unwrap();
        let restored = Invitation::parse_at(&invite.code(), 101).unwrap();
        assert_eq!(restored.address(), "public-endpoint");
        assert!(restored.proof() == invite.proof());
        assert_eq!(issuer.authorize_at(&restored.proof(), now), Ok(()));
    }

    #[test]
    fn copied_invitation_accepts_wrapping_but_not_multiple_codes() {
        let invite = InviteIssuer::default().issue("endpoint".into()).unwrap();
        let code = invite.code();
        let wrapped = format!("\"{}\r\n {}\"", &code[..20], &code[20..]);
        let decoded = Invitation::parse(&wrapped).unwrap();
        assert!(decoded.proof() == invite.proof());
        assert!(Invitation::parse(&format!("{code}\n{code}")).is_err());
    }

    #[test]
    fn malformed_and_version_mismatched_codes_are_rejected() {
        for code in ["", "rpg1:!", "rpg1:AA", "abc", "rpg1:--=="] {
            assert_eq!(
                Invitation::parse_at(code, 1).err(),
                Some(InviteError::Malformed)
            );
        }
        assert_eq!(
            Invitation::parse_at("rpg2:AAAA", 1).err(),
            Some(InviteError::UnsupportedVersion)
        );
        assert_eq!(
            Invitation::parse_at(&"x".repeat(MAX_CODE_LEN + 1), 1).err(),
            Some(InviteError::Malformed)
        );
    }

    #[test]
    fn expiry_revocation_and_rotation_are_enforced_by_host() {
        let now = Instant::now();
        let mut issuer = InviteIssuer::default();
        let first = issuer.issue_at("public-endpoint".into(), 100, now).unwrap();
        assert_eq!(
            issuer.authorize_at(&first.proof(), now + INVITE_LIFETIME),
            Err(InviteError::Expired)
        );
        assert_eq!(
            Invitation::parse_at(&first.code(), 100 + INVITE_LIFETIME.as_secs()).err(),
            Some(InviteError::Expired)
        );
        let second = issuer.issue_at("public-endpoint".into(), 101, now).unwrap();
        assert!(first.proof() != second.proof());
        assert_eq!(
            issuer.authorize_at(&first.proof(), now),
            Err(InviteError::Unauthorized)
        );
        let mut proof = second.proof();
        proof[0] += 1;
        assert_eq!(
            issuer.authorize_at(&proof, now),
            Err(InviteError::UnsupportedVersion)
        );
        assert_eq!(
            issuer.authorize_at(&proof[..1], now),
            Err(InviteError::Malformed)
        );
        assert_eq!(issuer.authorize_at(&second.proof(), now), Ok(()));
        issuer.revoke();
        assert_eq!(
            issuer.authorize_at(&second.proof(), now),
            Err(InviteError::Unauthorized)
        );
    }
}
