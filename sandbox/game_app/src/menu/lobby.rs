//! What the menu shows and the private session behind it: hosting, inviting, joining and status.
use super::*;
use game_network::{PathKind, SessionProtocol};

/// Winter Valley's session format. Change the version when older builds can no longer join.
pub(super) const PROTOCOL: SessionProtocol = SessionProtocol::new("rpg-game/session/25");
pub(super) const OPTIONS: [&str; 5] =
    ["Singleplayer", "Host Game", "Join Game", "Settings", "Quit"];
pub(super) const HELP: &str = "Select with arrows or mouse. Enter to confirm.";

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Screen {
    #[default]
    Main,
    Host,
    Join,
    Settings,
    Keys,
}

impl Screen {
    /// The choices, except for the settings, which change with their values.
    pub(super) fn options(self) -> &'static [&'static str] {
        match self {
            Self::Main => &OPTIONS,
            Self::Host => &["Copy Invite", "Start Game", "Stop Hosting"],
            Self::Join => &["Paste & Connect", "Back / Disconnect"],
            Self::Settings | Self::Keys => &[],
        }
    }

    pub(super) fn count(self) -> usize {
        match self {
            Self::Settings | Self::Keys => Line::count(self),
            _ => self.options().len(),
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Main => "Winter Valley",
            Self::Host => "Host Game",
            Self::Join => "Join Game",
            Self::Settings => "Settings",
            Self::Keys => "Keys",
        }
    }
}

#[derive(Resource)]
pub(crate) struct Selection {
    pub(super) screen: Screen,
    pub(super) index: usize,
    pub(super) hover: Option<usize>,
    pub(super) notice: String,
    pub(super) connectivity: Connectivity,
    pub(crate) session: Option<NetworkSession>,
    pub(super) profile: Option<std::path::PathBuf>,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            screen: Screen::Main,
            index: 0,
            hover: None,
            notice: String::new(),
            connectivity: Connectivity::Internet,
            session: None,
            profile: if cfg!(test) {
                None
            } else {
                std::env::var_os("LOCALAPPDATA")
                    .or_else(|| std::env::var_os("HOME"))
                    .map(|dir| std::path::PathBuf::from(dir).join("WinterValley/player.key"))
            },
        }
    }
}

impl Selection {
    pub(super) fn show(&mut self, screen: Screen) {
        self.screen = screen;
        self.index = 0;
        self.hover = None;
        self.notice.clear();
    }

    pub(super) fn back(&mut self) {
        self.session = None;
        self.show(Screen::Main);
    }

    /// One screen back.
    pub(super) fn leave(&mut self) {
        if self.screen == Screen::Keys {
            self.show(Screen::Settings);
        } else {
            self.back();
        }
    }

    pub(super) fn host(&mut self) {
        self.show(Screen::Host);
        match NetworkSession::host(PROTOCOL, self.connectivity) {
            Ok(session) => self.session = Some(session),
            Err(error) => self.notice = error.to_string(),
        }
    }

    pub(super) fn copy_invite(&mut self, clipboard: &mut Clipboard) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let code = match session.invite_code() {
            Ok(code) => code,
            Err(error) => {
                self.notice = if session.state() == NetworkState::Starting {
                    "Please wait for the invite.".into()
                } else {
                    error.to_string()
                };
                return;
            }
        };
        self.notice = match clipboard.set_text(code) {
            Ok(()) => "Invite copied. Share it privately.".into(),
            Err(_) => "Clipboard unavailable. Try again.".into(),
        };
    }

    pub(super) fn paste_join(&mut self, clipboard: &mut Clipboard) {
        if self.session.as_ref().is_some_and(|session| {
            matches!(
                session.state(),
                NetworkState::Starting
                    | NetworkState::GuestConnected(_)
                    | NetworkState::Reconnecting
            )
        }) {
            self.notice = "Use Back / Disconnect to end this connection.".into();
            return;
        }
        let code = match clipboard.fetch_text().poll_result() {
            Some(Ok(code)) => code,
            _ => {
                self.notice = "Clipboard has no readable text.".into();
                return;
            }
        };
        self.join_code(&code);
    }

    pub(super) fn join_code(&mut self, code: &str) {
        // A failed previous attempt must not mask a new clipboard error.
        self.session = None;
        let result = match &self.profile {
            Some(path) => {
                NetworkSession::join_with_profile(PROTOCOL, code, self.connectivity, path.clone())
            }
            None if cfg!(test) => NetworkSession::join(PROTOCOL, code, self.connectivity),
            None => Err(game_network::NetworkError::Profile),
        };
        match result {
            Ok(session) => {
                self.session = Some(session);
                self.notice.clear();
            }
            Err(error) => self.notice = error.to_string(),
        }
    }

    pub(super) fn status(&self) -> String {
        let state = self.session.as_ref().map(NetworkSession::state);
        let message = match (self.screen, state) {
            (Screen::Main, _) => HELP.into(),
            (Screen::Settings | Screen::Keys, _) => "Enter or click to change. Esc: back".into(),
            (Screen::Host, Some(NetworkState::Starting)) => "Starting private session. Checking relay connectivity...".into(),
            (Screen::Host, Some(NetworkState::Hosting { relay_ready: true })) => "Share privately. Copy again after the code rotates every 15 minutes.\nSelect Start Game when ready.".into(),
            (Screen::Host, Some(NetworkState::Hosting { relay_ready: false })) => "Hosting (direct addresses only). Relay is unavailable.\nCopy the invitation to test LAN/direct connectivity.".into(),
            (Screen::Host, Some(NetworkState::HostConnected(path))) => if self.session.as_ref().unwrap().lobby().players.len() == 2 { format!("Guest connected ({}). Copy Invite or Start Game.", describe_path(path)) } else { "Guests connected. Copy Invite or Start Game.".into() },
            (Screen::Join, Some(NetworkState::Starting)) => "Connecting to host...".into(),
            (Screen::Join, Some(NetworkState::GuestConnected(path))) => format!("Connected ({}). Waiting for the host to start.", describe_path(path)),
            (_, Some(NetworkState::Reconnecting)) => "Connection lost. Trying to reconnect...".into(),
            (_, Some(NetworkState::Disconnected | NetworkState::Stopped)) => "Session closed.".into(),
            (_, Some(NetworkState::Failed(error))) => error.to_string(),
            (Screen::Join, _) => "Copy the host's invitation, then choose Paste & Connect or press Ctrl+V.".into(),
            (Screen::Host, _) => "No active host.".into(),
        };
        let message = if matches!(
            state,
            Some(
                NetworkState::Hosting { .. }
                    | NetworkState::HostConnected(_)
                    | NetworkState::GuestConnected(_)
            )
        ) {
            let lobby = self.session.as_ref().unwrap().lobby();
            let names = lobby
                .players
                .iter()
                .map(|&id| {
                    let name = game_network::player_name(id);
                    if id == lobby.local_id {
                        format!("{name} (you)")
                    } else {
                        name
                    }
                })
                .collect::<Vec<_>>()
                .join("  |  ");
            format!(
                "{message}\nPrivate lobby: {}/{}\n{names}",
                lobby.players.len(),
                game_network::CAPACITY
            )
        } else {
            message
        };
        if self.notice.is_empty() {
            message
        } else {
            format!("{message}\n{}", self.notice)
        }
    }
}

fn describe_path(path: PathKind) -> &'static str {
    match path {
        PathKind::Direct => "direct",
        PathKind::Relay => "relay",
        PathKind::Unknown => "path pending",
    }
}
