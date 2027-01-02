//! Talking to people in a village. What they say is made up here, on the player's own computer.
//! Only a new rumour comes from the host.
use super::{
    LocalWalker, Panel,
    action::{Action, Request},
    fishing::Line,
    items::Catalog,
    places::nearby,
    shop::Market,
    world::WorldState,
};
use crate::wilds::{
    bearing, lakes,
    village::{People, Person},
};
use bevy::prelude::*;
use game_network::HOST_ID;
use game_player::{RideActions, Snowmobiles};

/// What someone just said. It stays until the player walks away.
pub(super) struct Speech {
    pub name: &'static str,
    /// Empty while the host still thinks about a rumour.
    pub text: String,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn talk(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut ride: ResMut<RideActions>,
    (players, machines, people): (LocalWalker, Snowmobiles, People),
    (world, defs): (Res<WorldState>, Res<Catalog>),
    (mut panel, mut request): (ResMut<Panel>, ResMut<Request>),
    mut count: Local<usize>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    let Ok((player, pose, id)) = players.single() else {
        return;
    };
    let person = people.near(pose.translation);
    if panel.speech.is_some()
        && person.as_ref().map(|p| p.name) != panel.speech.as_ref().map(|s| s.name)
    {
        panel.speech = None;
    }
    let (Some(person), Some(me)) = (person, world.members.get(&id.map_or(HOST_ID, |p| p.0))) else {
        return;
    };
    if request.command == 0
        && let Some(speech) = panel
            .speech
            .as_mut()
            .filter(|speech| speech.text.is_empty())
    {
        speech.text = match world.tales.get(&person.village.key()).and_then(|t| t.giant) {
            // The host still finds out which lake it is, and then the name follows.
            Some(_) => rumour(&world, &defs, &person).unwrap_or_default(),
            None => "It has been quiet on the lakes lately.".into(),
        };
    }
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console || d.flying) {
        return;
    }
    let riding = machines.carries(player);
    if riding
        || panel.open
        || panel.wardrobe
        || panel.showroom.is_some()
        || nearby(world.seed, pose, riding).is_some()
        || !matches!(me.line, Line::Idle | Line::Missed | Line::Holding(_))
    {
        return;
    }
    // Like everywhere else, E belongs to a sled within reach.
    let ask = ride.toggle_ride && !machines.can_mount(player, pose.translation);
    if !ask && !keys.just_pressed(KeyCode::KeyF) {
        return;
    }
    if ask {
        ride.toggle_ride = false;
    }
    keys.clear_just_pressed(KeyCode::KeyF);
    panel.notice.clear();
    let text = if person.asleep {
        "Zzz...".into()
    } else if person.knows {
        rumour(&world, &defs, &person).unwrap_or_default()
    } else {
        *count += 1;
        let all = small_talk(&person, &people, &defs);
        all[(*count + person.index) % all.len()].clone()
    };
    let told = world.tales.get(&person.village.key());
    if text.is_empty() && told.is_none_or(|tale| tale.giant.is_none()) {
        if request.command != 0 {
            return;
        }
        request.command = Action::Ask.request(me.ack.saturating_add(1));
    }
    panel.speech = Some(Speech {
        name: person.name,
        text,
    });
}

/// The rumour of this person's village, if there is one.
fn rumour(world: &WorldState, defs: &Catalog, person: &Person) -> Option<String> {
    let giant = world.tales.get(&person.village.key())?.giant?;
    let kind = defs.0.get(&giant.kind)?.name.to_lowercase();
    let way = bearing(person.village.at, giant.at.into());
    let lake = lakes::name(world.seed, giant.lake?);
    Some(format!(
        "Fish grow big in {lake}, {way} of here.\nA huge {kind} lives there too. I put it on your map."
    ))
}

fn small_talk(person: &Person, people: &People, defs: &Catalog) -> Vec<String> {
    let (hour, weather) = people.outdoors();
    let market = Market::new(defs, person.village);
    let mut all = vec![format!(
        "Ask {} about the big fish. Nobody hears more from the lakes.",
        person.teller
    )];
    all.push(
        if weather.z > 0.5 {
            "What a storm! Stay inside until it is over."
        } else if weather.w > 0.5 {
            "You can hardly see the next house. Follow the red signs in this fog."
        } else if weather.y > 0.5 {
            "More snow. Your old tracks will be gone soon."
        } else if !(6.0..17.).contains(&hour) {
            "Dark already. Watch out for stumps on the way home."
        } else {
            "Clear sky. A good day to be out on the ice."
        }
        .into(),
    );
    let fish = || defs.0.values().filter_map(|d| Some((d, d.fish.as_ref()?)));
    let best = fish()
        .filter_map(|(d, fish)| Some((d, market.kilo(d.id)?, fish.sell)))
        .max_by_key(|&(_, here, usual)| here * 1000 / usual);
    if let Some((d, here, usual)) = best
        && here > usual
    {
        let name = d.name.to_lowercase();
        all.push(format!("Our shop pays well for {name}, {here} kr a kilo."));
    }
    let all_fish: Vec<_> = fish().collect();
    let (d, rules) = all_fish[person.index % all_fish.len()];
    let [from, to] = rules.range();
    all.push(format!(
        "Looking for {}? Try water between {from} and {to} metres.",
        d.name.to_lowercase()
    ));
    all.push("Trouble with your sled? Go to the workshop with the yellow sign.".into());
    all
}
