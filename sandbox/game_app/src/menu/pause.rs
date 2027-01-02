//! Esc during play asks before it ends anything. The game goes on behind the question, as it must
//! for the other players, but no key or click reaches it.
use super::*;

/// The choice that is marked while the question is open.
#[derive(Resource, Default)]
pub(crate) struct Pause(Option<Marked>);

#[derive(Default)]
struct Marked {
    index: usize,
    hover: Option<usize>,
}

impl Pause {
    pub(crate) fn open(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn marked(&self) -> Option<usize> {
        self.0.as_ref().map(|marked| marked.index)
    }
}

pub(super) fn open(pause: Res<Pause>) -> bool {
    pause.open()
}

pub(super) fn close(mut pause: ResMut<Pause>) {
    pause.0 = None;
}

/// What leaving means for this player: an explanation and the choices.
pub(super) fn question(net: Option<&NetworkPlay>) -> (&'static str, [&'static str; 3]) {
    match net {
        None => (
            "Your gear and money are saved. Next time you start at the camp.",
            ["Resume", "Main Menu", "Quit Game"],
        ),
        Some(net) if net.authoritative => (
            "You are the host. Leaving ends the game for everyone.",
            ["Resume", "End Game", "Quit Game"],
        ),
        Some(_) => (
            "The others keep playing without you.",
            ["Resume", "Disconnect", "Quit Game"],
        ),
    }
}

pub(super) fn control(
    (mut keys, mut mouse): (
        ResMut<ButtonInput<KeyCode>>,
        ResMut<ButtonInput<MouseButton>>,
    ),
    (mut actions, mut ride): (ResMut<Actions>, ResMut<RideActions>),
    (mut pause, inventory): (ResMut<Pause>, Option<Res<crate::gear::Panel>>),
    (mut next, mut exit): (ResMut<NextState<Phase>>, MessageWriter<AppExit>),
    buttons: Query<(&Choice, &RelativeCursorPosition)>,
    #[cfg(feature = "debug-tools")] debug: Option<ResMut<game_app::debug_input::DebugControls>>,
) {
    let escape = keys.just_pressed(KeyCode::Escape);
    if let Some(marked) = &mut pause.0 {
        let count = question(None).1.len();
        let chosen = point(
            &keys,
            &mouse,
            &buttons,
            count,
            &mut marked.index,
            &mut marked.hover,
        );
        match marked.index {
            _ if escape => pause.0 = None,
            _ if !chosen => {}
            0 => pause.0 = None,
            1 => next.set(Phase::Menu),
            _ => {
                exit.write(AppExit::Success);
            }
        }
    } else {
        // Esc closes the console, backpack or wardrobe first.
        #[cfg(feature = "debug-tools")]
        if debug.as_ref().is_some_and(|d| d.console) {
            return;
        }
        if !escape || inventory.is_some_and(|p| p.open || p.wardrobe || p.showroom.is_some()) {
            return;
        }
        pause.0 = Some(default());
        #[cfg(feature = "debug-tools")]
        if let Some(mut debug) = debug {
            debug.flight = default();
            debug.lift = 0.;
        }
    }
    // Held keys stay held, so that holding Esc does not open and close the question.
    keys.clear();
    mouse.clear();
    *actions = default();
    *ride = default();
}
