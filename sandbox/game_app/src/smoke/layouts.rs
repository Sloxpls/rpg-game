//! Opens every screen in windows of different shapes and sizes, and looks for text that is cut off
//! or covered.
use super::*;
use crate::{
    menu::{MenuSettings, show_screen},
    wilds::{DEFAULT_SEED, village},
};
use bevy::ui::{CalculatedClip, CalculatedClipRect, ComputedNode, UiGlobalTransform};
use std::sync::{Arc, Mutex};

const WINDOWS: [(u32, u32); 6] = [
    (960, 640),
    (1280, 720),
    (1024, 768),
    (1920, 1080),
    (3440, 1440),
    (5120, 1440),
];
const SIZES: [u32; 3] = [80, 100, 150];
/// Frames until a new size has reached every screen.
const SETTLE: usize = 3;

/// What to look at, in this order. The first ones belong to the menu.
#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    Main,
    Host,
    Join,
    Settings,
    Keys,
    Riding,
    Camp,
    Backpack,
    Chest,
    Map,
    Leave,
    Shop,
    Workshop,
    Showroom,
}

const VIEWS: [View; 14] = [
    View::Main,
    View::Host,
    View::Join,
    View::Settings,
    View::Keys,
    View::Riding,
    View::Camp,
    View::Backpack,
    View::Chest,
    View::Map,
    View::Leave,
    View::Shop,
    View::Workshop,
    View::Showroom,
];

fn press(world: &mut World, key: KeyCode) {
    world.resource_mut::<ButtonInput<KeyCode>>().press(key);
}

fn put(world: &mut World, at: Vec3) {
    let mut players = world.query_filtered::<&mut Transform, With<game_core::Player>>();
    players.single_mut(world).unwrap().translation = at + Vec3::Y * 0.1;
}

fn in_village(world: &mut World, at: fn(village::Village) -> Vec2) {
    let at = at(village::closest(DEFAULT_SEED, Vec2::ZERO)[0]);
    let height = crate::wilds::height(DEFAULT_SEED, at);
    put(world, Vec3::new(at.x, height, at.y));
}

/// Goes from the previous view to this one. Takes up to `OPEN` frames.
const OPEN: usize = 40;
fn open(world: &mut World, view: View, frame: usize) {
    match (view, frame) {
        (View::Main, 0) => show_screen(world, 0),
        (View::Host, 0) => show_screen(world, 1),
        (View::Join, 0) => show_screen(world, 2),
        (View::Settings, 0) => show_screen(world, 3),
        (View::Keys, 0) => show_screen(world, 4),
        (View::Riding, 0) => world.resource_mut::<NextState<Phase>>().set(Phase::Sandbox),
        (View::Camp, 0) => press(world, KeyCode::KeyE),
        (View::Camp, 10) => put(world, crate::gear::places::LOCKER + Vec3::Z),
        (View::Backpack, 0) => {
            put(world, Vec3::new(12., 0., 12.));
        }
        (View::Backpack, 5) | (View::Chest, 0) => press(world, KeyCode::KeyI),
        (View::Chest, 5) => put(world, crate::gear::places::LOCKER + Vec3::Z),
        (View::Chest, 15) => press(world, KeyCode::KeyF),
        (View::Map, 0) => {
            press(world, KeyCode::KeyI);
            // A rumour adds a line.
            crate::gear::rumour::start(world);
        }
        (View::Map, 5) | (View::Leave, 0) => press(world, KeyCode::KeyM),
        (View::Leave, 5) | (View::Shop, 0) => press(world, KeyCode::Escape),
        (View::Shop, 5) => in_village(world, |v| v.shop()),
        (View::Shop, 25) => press(world, KeyCode::KeyF),
        (View::Workshop, 0) => press(world, KeyCode::KeyI),
        (View::Workshop, 5) => in_village(world, |v| v.workshop()),
        (View::Showroom, 0) => press(world, KeyCode::KeyY),
        _ => {}
    }
}

/// Whether the screen really came up, so that an empty one cannot pass.
fn expected(view: View) -> &'static str {
    match view {
        View::Main => "Singleplayer",
        View::Host => "Copy Invite",
        View::Join => "Paste & Connect",
        View::Settings => "Interface:",
        View::Keys => "Reset keys",
        View::Riding => "km/h",
        View::Camp => "Open supply cache",
        View::Backpack => "FIELD PACK",
        View::Chest => "SUPPLY CACHE",
        View::Map => "NORTH",
        View::Leave => "Leave the game?",
        View::Shop => "kr",
        View::Workshop => "Snowmobile shop",
        View::Showroom => "Snowmobile shop",
    }
}

struct Label {
    text: String,
    area: Rect,
    layer: i32,
}

fn layer(world: &World, mut id: Entity) -> i32 {
    loop {
        if let Some(index) = world.get::<GlobalZIndex>(id) {
            return index.0;
        }
        match world.get::<ChildOf>(id) {
            Some(parent) => id = parent.parent(),
            None => return 0,
        }
    }
}

/// Everything with a background, which hides what lies in a lower layer.
fn covers(world: &mut World) -> Vec<(Rect, i32)> {
    let mut nodes = world.query::<(
        Entity,
        &BackgroundColor,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>();
    let found: Vec<_> = nodes
        .iter(world)
        .filter(|(_, color, _, _, seen)| seen.get() && color.0.alpha() > 0.3)
        .map(|(id, _, node, place, _)| (id, Rect::from_center_size(place.translation, node.size())))
        .collect();
    found
        .into_iter()
        .map(|(id, area)| (area, layer(world, id)))
        .collect()
}

/// Every text on the screen, with its place in pixels.
fn labels(world: &mut World, problems: &mut Vec<String>) -> Vec<Label> {
    let mut texts = world.query::<(
        Entity,
        &Text,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&CalculatedClip>,
    )>();
    let found: Vec<_> = texts
        .iter(world)
        .filter(|(_, text, node, _, seen, _)| {
            seen.get() && !text.0.trim().is_empty() && node.size().min_element() > 0.
        })
        .map(|(id, text, node, place, _, clip)| {
            let area = Rect::from_center_size(place.translation, node.size());
            let whole = clip.is_none_or(|clip| {
                let inside = |clip: &CalculatedClipRect| {
                    let [min, max] = [area.min, area.max]
                        .map(|corner| clip.world_to_clip_local.transform_point2(corner));
                    clip.rect.inflate(1.).contains(min) && clip.rect.inflate(1.).contains(max)
                };
                clip.rects().is_some_and(|rects| rects.iter().all(inside))
            });
            (id, text.0.replace('\n', " | "), area, whole)
        })
        .collect();
    found
        .into_iter()
        .map(|(id, text, area, whole)| {
            if !whole {
                problems.push(format!("cut off: {text}"));
            }
            let layer = layer(world, id);
            Label { text, area, layer }
        })
        .collect()
}

fn check(world: &mut World, view: View, window: Vec2) -> Vec<String> {
    let mut problems = Vec::new();
    let labels = labels(world, &mut problems);
    let opened = labels
        .iter()
        .find(|label| label.text.contains(expected(view)));
    if let Some(opened) = opened {
        // An open screen may hide what is behind it, but nothing may hide the screen.
        let covers = covers(world);
        for &(area, layer) in &covers {
            // Buttons and rows. A whole panel may reach below the quick slots with its edge.
            let hidden = covers.iter().find(|(part, below)| {
                let small = part.size().element_product() < window.element_product() / 20.;
                let shared = part.intersect(area).size().min_element();
                small && (opened.layer..layer).contains(below) && shared > 1.
            });
            if let Some((part, _)) = hidden {
                problems.push(format!("covered: a button at {}", part.center()));
            }
            for label in labels
                .iter()
                .filter(|label| (opened.layer..layer).contains(&label.layer))
            {
                if label.area.intersect(area).size().min_element() > 1. {
                    problems.push(format!("covered: {}", label.text));
                }
            }
        }
    } else {
        let all: Vec<_> = labels.iter().map(|label| &label.text).collect();
        problems.push(format!("did not open: {all:?}"));
    }
    for (index, one) in labels.iter().enumerate() {
        let Rect { min, max } = one.area;
        if min.min_element() < -0.5 || max.x > window.x + 0.5 || max.y > window.y + 0.5 {
            problems.push(format!("outside: {} {min} {max}", one.text));
        }
        for other in &labels[index + 1..] {
            let shared = one.area.intersect(other.area).size();
            if one.layer == other.layer && shared.min_element() > 1. {
                problems.push(format!("overlap: {} / {}", one.text, other.text));
            }
        }
    }
    problems
}

#[test]
#[ignore = "requires a desktop GPU"]
fn screens_fit_every_window() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let mut app = build_app(false).unwrap();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1. / 60.),
    ));
    let found = Arc::new(Mutex::new(Vec::new()));
    let results = found.clone();
    let per_view = OPEN + WINDOWS.len() * SIZES.len() * SETTLE;
    app.add_systems(
        PreUpdate,
        (move |world: &mut World, mut frame: Local<usize>| {
            let now = *frame;
            *frame += 1;
            world.resource_mut::<ButtonInput<KeyCode>>().release_all();
            let Some(&view) = VIEWS.get(now / per_view) else {
                world.write_message(AppExit::Success);
                return;
            };
            let step = now % per_view;
            if step < OPEN {
                open(world, view, step);
            }
            let Some(step) = step.checked_sub(OPEN) else {
                return;
            };
            let at = step / SETTLE;
            let (width, height) = WINDOWS[at / SIZES.len()];
            let size = SIZES[at % SIZES.len()];
            if step % SETTLE == 0 {
                let (w, h) = (width.to_string(), height.to_string());
                display::Settings::change(world, &["resolution", &w, &h]).unwrap();
                world.resource_mut::<MenuSettings>().set_size(size);
            } else if step % SETTLE == SETTLE - 1 {
                let window = Vec2::new(width as f32, height as f32);
                if matches!((height, size), (720, 150) | (1440, 100)) {
                    world
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(format!("target/layout-{view:?}-{width}.png")));
                }
                for problem in check(world, view, window) {
                    found
                        .lock()
                        .unwrap()
                        .push(format!("{view:?} {width}x{height} at {size} %: {problem}"));
                }
            }
        })
        // The menu and the question read the keys right after Bevy.
        .in_set(bevy::input::InputSystems)
        .after(bevy::input::keyboard::keyboard_input_system),
    );
    assert_eq!(app.run(), AppExit::Success);
    let found = results.lock().unwrap();
    assert!(
        found.is_empty(),
        "{} problems\n{}",
        found.len(),
        found.join("\n")
    );
}
