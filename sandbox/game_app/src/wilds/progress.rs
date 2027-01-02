//! Tells the player that the land around them is still being built after a world opens.
use super::Stream;
use bevy::{prelude::*, text::FontSize};
use game_world::Phase;

#[derive(Component)]
pub(super) struct Progress;

pub(super) fn spawn(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(Phase::Sandbox),
            Progress,
            Node {
                position_type: PositionType::Absolute,
                top: px(22),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_child((
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(16.),
                ..default()
            },
            TextColor(Color::srgb(0.87, 0.96, 1.)),
            BackgroundColor(Color::srgba(0.02, 0.07, 0.10, 0.91)),
            Node {
                padding: UiRect::all(px(14)),
                ..default()
            },
        ));
}

/// Percent of the view that is there, or nothing when all of it is.
fn share(ready: usize, missing: usize) -> Option<usize> {
    (ready == 0 || missing > 0).then(|| ready * 100 / (ready + missing).max(1))
}

/// Only while a world opens. Land that appears during a ride is behind the fog.
pub(super) fn draw(
    mut commands: Commands,
    world: Res<Stream>,
    shown: Query<(Entity, &Children), With<Progress>>,
    mut texts: Query<&mut Text>,
) {
    for (line, children) in &shown {
        let Some(percent) = share(world.visible.len(), world.queue.len()) else {
            commands.entity(line).despawn();
            continue;
        };
        for &child in children {
            if let Ok(mut text) = texts.get_mut(child) {
                text.set_if_neq(Text(format!("Loading the land   {percent} %")));
            }
        }
    }
}

#[test]
fn the_line_counts_up_and_goes_away_for_good() {
    let mut app = App::new();
    app.init_resource::<Stream>()
        .add_systems(Startup, spawn)
        .add_systems(Update, draw);
    let read = |app: &mut App| {
        let mut lines = app.world_mut().query::<&Text>();
        lines.iter(app.world()).next().map(|text| text.0.clone())
    };
    let set = |app: &mut App, ready: i32, missing: i32| {
        let mut world = app.world_mut().resource_mut::<Stream>();
        world.visible = (0..ready)
            .map(|x| (IVec2::new(x, 0), Entity::PLACEHOLDER))
            .collect();
        world.queue = (0..missing).map(|x| IVec2::new(x, 1)).collect();
        app.update();
    };
    set(&mut app, 0, 0);
    assert_eq!(read(&mut app).unwrap(), "Loading the land   0 %");
    set(&mut app, 9, 72);
    assert_eq!(read(&mut app).unwrap(), "Loading the land   11 %");
    set(&mut app, 81, 0);
    assert_eq!(read(&mut app), None);
    // Driving on brings new land without a message.
    set(&mut app, 72, 9);
    assert_eq!(read(&mut app), None);
}
