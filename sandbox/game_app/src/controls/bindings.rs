use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a player can choose a key for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Control {
    Forward,
    Back,
    Left,
    Right,
    Sprint,
    Slow,
    Jump,
    Crouch,
    Ride,
    Reverse,
    Camera,
}

impl Control {
    pub const ALL: [Self; 11] = [
        Self::Forward,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Sprint,
        Self::Slow,
        Self::Jump,
        Self::Crouch,
        Self::Ride,
        Self::Reverse,
        Self::Camera,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Forward => "Forward / throttle",
            Self::Back => "Back / brake",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Sprint => "Sprint",
            Self::Slow => "Walk slowly",
            Self::Jump => "Jump / brake",
            Self::Crouch => "Crouch",
            Self::Ride => "Ride / use",
            Self::Reverse => "Reverse gear",
            Self::Camera => "Camera distance",
        }
    }
}

/// How a key is called on a keyboard. Letters are those of a US keyboard.
pub fn key_name(key: KeyCode) -> String {
    let raw = format!("{key:?}");
    let raw = raw.strip_prefix("Key").unwrap_or(&raw);
    for side in ["Left", "Right"] {
        if let Some(name) = raw.strip_suffix(side)
            && name != "Arrow"
            && !name.is_empty()
        {
            return format!("{side} {name}");
        }
    }
    raw.strip_prefix("Arrow")
        .map_or_else(|| raw.to_owned(), |way| format!("{way} arrow"))
}

/// Keys with one fixed meaning in the menu, the backpack, the map or the debug tools.
fn fixed(key: KeyCode) -> bool {
    use KeyCode::*;
    matches!(
        key,
        Escape
            | Enter
            | NumpadEnter
            | KeyB
            | KeyF
            | KeyG
            | KeyH
            | KeyI
            | KeyJ
            | KeyK
            | KeyM
            | KeyO
            | KeyY
    ) || matches!(
        key,
        Digit1 | Digit2 | Digit3 | Digit4 | Digit5 | Digit6 | Digit7 | Digit8 | Digit9
    )
}

#[derive(Resource, Deserialize, Clone)]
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
    pub fn keys(&self, control: Control) -> &[KeyCode] {
        use std::slice::from_ref;
        match control {
            Control::Forward => from_ref(&self.forward),
            Control::Back => from_ref(&self.back),
            Control::Left => from_ref(&self.left),
            Control::Right => from_ref(&self.right),
            Control::Sprint => &self.sprint,
            Control::Slow => from_ref(&self.slow),
            Control::Jump => from_ref(&self.jump),
            Control::Crouch => &self.crouch,
            Control::Ride => from_ref(&self.ride),
            Control::Reverse => from_ref(&self.reverse),
            Control::Camera => from_ref(&self.preset),
        }
    }

    fn set(&mut self, control: Control, keys: &[KeyCode]) {
        let Some(&first) = keys.first() else { return };
        match control {
            Control::Forward => self.forward = first,
            Control::Back => self.back = first,
            Control::Left => self.left = first,
            Control::Right => self.right = first,
            Control::Sprint => self.sprint = keys.to_vec(),
            Control::Slow => self.slow = first,
            Control::Jump => self.jump = first,
            Control::Crouch => self.crouch = keys.to_vec(),
            Control::Ride => self.ride = first,
            Control::Reverse => self.reverse = first,
            Control::Camera => self.preset = first,
        }
    }

    /// Give a control one key. A control that had this key before gets the old one in return,
    /// unless it has another key left.
    pub fn assign(&mut self, control: Control, key: KeyCode) -> Result<(), String> {
        if fixed(key) {
            return Err(format!("{} already has a fixed use.", key_name(key)));
        }
        let old = self.keys(control)[0];
        let mut next = self.clone();
        let holder = Control::ALL
            .into_iter()
            .find(|&other| other != control && self.keys(other).contains(&key));
        if let Some(holder) = holder {
            let mut left = self.keys(holder).to_vec();
            left.retain(|&held| held != key);
            if left.is_empty() {
                left.push(old);
            }
            next.set(holder, &left);
        }
        next.set(control, &[key]);
        next.validate()
            .map_err(|_| format!("{} cannot be used.", key_name(key)))?;
        *self = next;
        Ok(())
    }

    /// The controls whose keys differ from `shipped`.
    pub fn changes(&self, shipped: &Self) -> BTreeMap<Control, Vec<KeyCode>> {
        Control::ALL
            .into_iter()
            .filter(|&control| self.keys(control) != shipped.keys(control))
            .map(|control| (control, self.keys(control).to_vec()))
            .collect()
    }

    /// These bindings with some keys replaced, if that leaves no conflict.
    pub fn with(&self, changes: &BTreeMap<Control, Vec<KeyCode>>) -> Result<Self, String> {
        let mut next = self.clone();
        for (&control, keys) in changes {
            if keys.is_empty() || keys.iter().any(|&key| fixed(key)) {
                return Err(format!("{control:?} has no usable key"));
            }
            next.set(control, keys);
        }
        next.validate()?;
        Ok(next)
    }

    pub(super) fn stick(&self, stick: Vec2) -> Vec2 {
        game_input::stick_movement(stick, self.dead_zone)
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

#[test]
fn a_taken_key_swaps_and_fixed_keys_are_refused() {
    let mut keys = Bindings::default();
    let shipped = keys.clone();
    keys.assign(Control::Ride, KeyCode::KeyC).unwrap();
    assert_eq!(keys.keys(Control::Ride), [KeyCode::KeyC]);
    assert_eq!(keys.keys(Control::Camera), [KeyCode::KeyE]);
    // Sprint still has its other key.
    keys.assign(Control::Jump, KeyCode::ShiftRight).unwrap();
    assert_eq!(keys.keys(Control::Sprint), [KeyCode::ShiftLeft]);
    let before = keys.changes(&shipped);
    assert_eq!(before.len(), 4);
    for key in [KeyCode::KeyI, KeyCode::Enter, KeyCode::Digit3, KeyCode::F2] {
        assert!(keys.assign(Control::Ride, key).is_err());
    }
    assert_eq!(keys.changes(&shipped), before);
    assert_eq!(shipped.with(&before).unwrap().changes(&shipped), before);
    // The same key again changes nothing.
    keys.assign(Control::Ride, KeyCode::KeyC).unwrap();
    assert_eq!(keys.changes(&shipped), before);
    let names = [
        KeyCode::KeyW,
        KeyCode::ShiftLeft,
        KeyCode::ArrowLeft,
        KeyCode::Space,
        KeyCode::Digit0,
    ];
    assert_eq!(
        names.map(key_name),
        ["W", "Left Shift", "Left arrow", "Space", "Digit0"]
    );
}
