//! Mouse hit testing and rendering share logical window coordinates.
use super::{
    Panel,
    action::Action,
    items::*,
    places::Target,
    world::{Member, WorldState},
};
use bevy::{prelude::*, window::PrimaryWindow};

#[derive(Default)]
pub(super) struct Controls {
    pub selected: u8,
    pub hover: Option<u8>,
    pub drag: Option<(u8, Serial)>,
    pub pointer: Option<Vec2>,
    wheel: f32,
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    pub size: Vec2,
    pub cell: f32,
    pub left: f32,
    pub top: f32,
    pub bar: f32,
    pub chest: bool,
    pub open: bool,
}
impl Layout {
    pub fn new(size: Vec2, open: bool, chest: bool) -> Self {
        let chest = chest && open;
        let cell = (size.x / 10.)
            .min(size.y / if chest { 12. } else { 8. })
            .clamp(1., 68.)
            .floor();
        Self {
            size,
            cell,
            left: ((size.x - cell * 9.) * 0.5).floor(),
            top: (size.y * 0.5 - cell * if chest { 4.75 } else { 2.35 }).floor(),
            bar: size.y - cell - 14.,
            chest,
            open,
        }
    }
    pub fn pos(self, n: u8) -> Vec2 {
        let y = match n {
            0..=8 => self.bar,
            9..=35 => self.top + ((n - 9) / 9) as f32 * self.cell,
            _ => self.top + (3.85 + ((n - SLOTS) / 9) as f32) * self.cell,
        };
        Vec2::new(self.left + (n % 9) as f32 * self.cell, y)
    }
    pub fn count(self) -> u8 {
        if self.chest {
            72
        } else if self.open {
            36
        } else {
            9
        }
    }
    fn hit(self, p: Vec2) -> Option<u8> {
        (0..self.count()).find(|&n| {
            let d = p - self.pos(n);
            d.min_element() >= 0. && d.max_element() < self.cell - 3.
        })
    }
}
/// The bag that the backpack is shown together with.
pub(super) fn beside<'a>(
    at: Option<Target>,
    world: &'a WorldState,
    defs: &'a Catalog,
) -> Option<&'a Bag> {
    match at {
        Some(Target::Chest) => Some(&world.chest),
        Some(Target::Shop(_)) => Some(defs.stock()),
        _ => None,
    }
}

/// `other` is the supply cache or the shop's shelf.
pub(super) fn item(me: &Member, other: &Bag, n: u8) -> Option<(Serial, Instance)> {
    if n < SLOTS {
        me.pack.first(n)
    } else {
        other.first(n - SLOTS)
    }
}

impl Controls {
    fn mouse(
        &mut self,
        me: &Member,
        other: &Bag,
        buttons: &ButtonInput<MouseButton>,
        shift: bool,
    ) -> Option<Action> {
        if buttons.just_pressed(MouseButton::Left) {
            self.drag = None;
            let n = self.hover?;
            if n < 9 {
                self.selected = n
            }
            let (id, _) = item(me, other, n)?;
            if shift {
                return Some(if n < SLOTS {
                    Action::Store(id)
                } else {
                    Action::Take(id)
                });
            }
            self.drag = Some((n, id));
        }
        if buttons.just_released(MouseButton::Left) {
            let (from, id) = self.drag.take()?;
            if self.hover.is_none()
                && from < SLOTS
                && me
                    .pack
                    .first(from)
                    .is_some_and(|(current, _)| current == id)
            {
                return Some(Action::DropFish(id));
            }
            let to = self.hover?;
            if from != to && item(me, other, from).is_some_and(|(current, _)| current == id) {
                return Some(Action::Move(id, to, from >= SLOTS));
            }
        }
        None
    }
}

pub(super) type Devices<'w, 's> = (
    Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    Res<'w, ButtonInput<MouseButton>>,
    ResMut<'w, game_core::Actions>,
    Res<'w, UiScale>,
);

pub(super) fn read(
    devices: Devices,
    keys: &ButtonInput<KeyCode>,
    panel: &mut Panel,
    me: &Member,
    other: Option<&Bag>,
) -> Option<Action> {
    let chest = other.is_some();
    let none = Bag::default();
    let other = other.unwrap_or(&none);
    let (windows, mouse, mut actions, scale) = devices;
    let ui = &mut panel.ui;
    let numbers = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    if let Some(i) = numbers.iter().position(|&k| keys.just_pressed(k)) {
        ui.selected = i as u8;
        panel.notice.clear();
    }
    if !panel.open && !keys.pressed(KeyCode::AltLeft) {
        ui.wheel += std::mem::take(&mut actions.zoom);
        let steps = ui.wheel.trunc();
        ui.wheel -= steps;
        if steps != 0. {
            panel.notice.clear()
        }
        ui.selected = (i32::from(ui.selected) - steps as i32).rem_euclid(9) as u8;
    }
    if panel.open {
        *actions = default()
    }
    ui.pointer = None;
    ui.hover = None;
    if panel.open
        && let Ok(w) = windows.single()
        && w.focused
        && let Some(p) = w.cursor_position()
    {
        // The layout counts in interface pixels.
        let p = p / scale.0;
        let layout = Layout::new(w.size() / scale.0, true, chest);
        ui.pointer = Some(p);
        ui.hover = layout.hit(p);
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        if mouse.just_pressed(MouseButton::Right) && ui.drag.is_none() {
            let (id, _) = me.pack.first(ui.hover.filter(|&slot| slot < SLOTS)?)?;
            return Some(if shift {
                Action::Release(id)
            } else {
                Action::Hold(id)
            });
        }
        // A gap inside a slot grid isn't a drop zone.
        if mouse.just_released(MouseButton::Left)
            && ui.hover.is_none()
            && (0..layout.count()).any(|n| {
                let d = p - layout.pos(n);
                d.min_element() >= 0. && d.max_element() < layout.cell
            })
        {
            ui.drag = None;
            return None;
        }
        return ui.mouse(me, other, &mouse, chest && shift);
    }
    ui.drag = None;
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::places::LOCKER;
    #[test]
    fn drag_swap_and_shift_transfer_at_multiple_sizes() {
        let defs = Catalog::load("../../content/items.ron").unwrap();
        for size in [
            Vec2::new(1280., 720.),
            Vec2::new(3440., 1440.),
            Vec2::new(800., 600.),
        ] {
            let l = Layout::new(size, true, true);
            for n in 0..72 {
                assert_eq!(l.hit(l.pos(n) + Vec2::splat(l.cell / 2.)), Some(n));
            }
            let mut c = WorldState::fresh(&defs);
            c.members.insert(1, Member::default());
            let mut ui = Controls::default();
            let mut button = ButtonInput::default();
            let key = MouseButton::Left;
            for (i, (from, to)) in [(36, Some(8)), (37, Some(8)), (8, Some(35)), (35, None)]
                .into_iter()
                .enumerate()
            {
                button.reset_all();
                button.press(key);
                ui.hover = Some(from);
                let mut action = ui.mouse(&c.members[&1], &c.chest, &button, to.is_none());
                if let Some(dest) = to {
                    assert!(action.is_none());
                    button.clear();
                    button.release(key);
                    ui.hover = Some(dest);
                    action = ui.mouse(&c.members[&1], &c.chest, &button, false);
                }
                assert!(c.carry(&defs, 1, LOCKER, action.unwrap().request(i as u32 + 1)));
                assert!(c.valid(&defs));
            }
            assert!(c.members[&1].pack.0.is_empty());
            assert_eq!(c.chest.0.len(), 13);
        }
    }
}
