use super::*;
use serde::Deserialize;

#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bindings {
    pub(super) forward: KeyCode,
    pub(super) back: KeyCode,
    pub(super) left: KeyCode,
    pub(super) right: KeyCode,
    pub(super) sprint: Vec<KeyCode>,
    pub(super) slow: KeyCode,
    pub(super) jump: KeyCode,
    pub(super) crouch: Vec<KeyCode>,
    pub(super) preset: KeyCode,
    #[serde(default = "ride_key")]
    pub(super) ride: KeyCode,
    #[serde(default = "reverse_key")]
    pub(super) reverse: KeyCode,
    pub(super) dead_zone: f32,
}

fn reverse_key() -> KeyCode {
    KeyCode::KeyR
}

fn ride_key() -> KeyCode {
    KeyCode::KeyE
}

impl Default for Bindings {
    fn default() -> Self {
        use KeyCode::*;
        Self {
            forward: KeyW,
            back: KeyS,
            left: KeyA,
            right: KeyD,
            sprint: vec![ShiftLeft, ShiftRight],
            slow: AltLeft,
            jump: Space,
            crouch: vec![ControlLeft, ControlRight],
            preset: KeyC,
            ride: ride_key(),
            reverse: reverse_key(),
            dead_zone: 0.18,
        }
    }
}
impl Bindings {
    pub fn load(path: &str) -> Result<Self, String> {
        let bindings: Self = game_core::read_ron(path)?;
        bindings.validate().map_err(|e| format!("{path}: {e}"))?;
        Ok(bindings)
    }
    fn validate(&self) -> Result<(), String> {
        if self.sprint.is_empty() || self.crouch.is_empty() || !(0.0..1.).contains(&self.dead_zone)
        {
            return Err("sprint and crouch need keys, dead_zone must be in [0,1)".into());
        }
        let mut used = std::collections::HashSet::new();
        for key in [
            self.forward,
            self.back,
            self.left,
            self.right,
            self.slow,
            self.jump,
            self.preset,
            self.ride,
            self.reverse,
        ]
        .iter()
        .chain(&self.sprint)
        .chain(&self.crouch)
        {
            if matches!(
                key,
                KeyCode::F1
                    | KeyCode::F2
                    | KeyCode::F3
                    | KeyCode::F4
                    | KeyCode::F5
                    | KeyCode::Unidentified(_)
            ) || !used.insert(key)
            {
                return Err(format!("duplicate or reserved key {key:?}"));
            }
        }
        Ok(())
    }
    pub(super) fn stick(&self, stick: Vec2) -> Vec2 {
        if !stick.is_finite() {
            return Vec2::ZERO;
        }
        let amount = ((stick.length() - self.dead_zone) / (1. - self.dead_zone)).clamp(0., 1.);
        Vec2::new(stick.x, -stick.y).normalize_or_zero() * amount
    }
}

#[test]
fn rejects_broken_bindings_and_preserves_partial_stick_magnitude() {
    let mut keys = Bindings::load("../../config/controls.ron").unwrap();
    assert_eq!(keys.stick(Vec2::splat(0.1)), Vec2::ZERO);
    assert!((keys.stick(Vec2::Y * 0.59).y + 0.5).abs() < 0.001);
    assert!(keys.stick(Vec2::ONE).length() <= 1.);
    keys.forward = keys.back;
    assert!(keys.validate().is_err());
    keys.forward = KeyCode::ArrowUp;
    keys.dead_zone = 1.;
    assert!(keys.validate().is_err());
    assert!(Bindings::load("../../config/window.ron").is_err());
}
