use super::*;
use game_core::{BodyKind, SurfaceMaterial};
use game_world::Phase;

pub(super) struct ConsolePlugin;
const HELP: &str = "inspect player|floor|camera|last   teleport X Z   spawn cube|pillar   speed 0.1..4   pause   resume\nspawn sled spitfire|saga|fjell|korp|owned   sled on|off   repair   refuel\ntime set 0..23   weather set clear|light snow|blizzard|foggy\nresolution W H   mode windowed|borderless|fullscreen   vsync on|off   fps N";

#[derive(Component)]
struct Prompt;

#[derive(Resource, Default)]
struct Console {
    reply: String,
    last: Option<Entity>,
}

impl Plugin for ConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Console>()
            .add_systems(Startup, setup)
            .add_systems(
                PreUpdate,
                submit
                    .after(game_core::ReadActions)
                    .run_if(|controls: Res<DebugControls>| controls.submitted.is_some()),
            )
            .add_systems(Update, display);
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Prompt,
        GlobalZIndex(170),
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.),
            ..default()
        },
        BackgroundColor(Color::srgb(0.01, 0.02, 0.05)),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(104.),
            left: px(16.),
            right: px(16.),
            padding: UiRect::all(px(12.)),
            ..default()
        },
        Visibility::Hidden,
    ));
}

fn display(
    controls: Res<DebugControls>,
    console: Res<Console>,
    time: Res<Time<Virtual>>,
    mut prompt: Single<(&mut Text, &mut Visibility), With<Prompt>>,
) {
    let (text, visibility) = &mut *prompt;
    if !controls.console {
        if **visibility != Visibility::Hidden {
            **visibility = Visibility::Hidden;
        }
        return;
    }
    **visibility = Visibility::Visible;
    let status = if time.is_paused() {
        "PAUSED"
    } else {
        "RUNNING"
    };
    let reply = if console.reply.is_empty() {
        HELP
    } else {
        &console.reply
    };
    let next = format!(
        "{status}  {}x    F5 close    help\n{reply}\n> {}_",
        time.relative_speed(),
        controls.line
    );
    if text.0 != next {
        text.0 = next;
    }
}

fn submit(world: &mut World) {
    let Some(line) = world.resource_mut::<DebugControls>().submitted.take() else {
        return;
    };
    let reply = execute(world, &line).unwrap_or_else(String::from);
    world.resource_mut::<Console>().reply = reply;
}

fn select<T: Component>(world: &mut World) -> Result<Entity, &'static str> {
    world
        .query_filtered::<Entity, With<T>>()
        .single(world)
        .map_err(|_| "Expected one matching entity")
}

pub(crate) fn execute(world: &mut World, line: &str) -> Result<String, &'static str> {
    let words: Vec<_> = line.split_whitespace().collect();
    match words.as_slice() {
        ["help"] | [] => Ok(HELP.into()),
        ["repair"] => {
            crate::gear::upkeep::request_mounted_service(
                world,
                crate::gear::action::Action::RepairMounted,
            )?;
            Ok("Repair requested".into())
        }
        ["refuel"] => {
            crate::gear::upkeep::request_mounted_service(
                world,
                crate::gear::action::Action::RefuelMounted,
            )?;
            Ok("Refuel requested".into())
        }
        ["sled", mode @ ("on" | "off")] => {
            let mut meters = world
                .get_resource_mut::<crate::gear::upkeep::Meters>()
                .ok_or("No sled simulation")?;
            meters.protected = *mode == "on";
            Ok(format!("Sled protection and unlimited fuel: {mode}"))
        }
        ["inspect", target] => {
            let id = match *target {
                "player" => select::<Player>(world)?,
                "floor" => select::<Walkable>(world)?,
                "camera" => world
                    .query_filtered::<Entity, ControlledCamera>()
                    .single(world)
                    .map_err(|_| "Expected one camera")?,
                "last" => world
                    .resource::<Console>()
                    .last
                    .ok_or("Spawn an object first")?,
                _ => return Err("Choose player, floor, camera or last"),
            };
            let mut names: Vec<_> = world
                .inspect_entity(id)
                .map_err(|_| "Entity no longer exists")?
                .map(|(_, info)| info.name().shortname().to_string())
                .collect();
            names.sort();
            let position = world.get::<Transform>(id).map(|p| p.translation);
            Ok(format!(
                "{target} {id:?}   {position:.2?}\n{}",
                names.join(", ")
            ))
        }
        ["teleport", x, z] => {
            let parse = |s: &str| s.parse::<f32>().map_err(|_| "Expected numeric X Z");
            game_player::teleport(world, Vec2::new(parse(x)?, parse(z)?))?;
            Ok(format!("Player at X {x} Z {z}"))
        }
        ["spawn", "sled", name] => crate::gear::dealer::trial(world, name),
        ["spawn", name] => {
            let (size, body) = match *name {
                "cube" => (Vec3::ONE, BodyKind::Dynamic),
                "pillar" => (Vec3::new(1., 2., 1.), BodyKind::Static),
                _ => return Err("Unknown object ID. Choose cube or pillar"),
            };
            let player = select::<Player>(world)?;
            let floor = select::<Walkable>(world)?;
            let pose = world
                .get::<Transform>(player)
                .ok_or("Missing player pose")?;
            let center = world
                .get::<Transform>(floor)
                .ok_or("Missing floor pose")?
                .translation;
            let half = world.get::<BoxSize>(floor).ok_or("Missing floor size")?.0 * 0.5;
            let mut at = pose.translation + pose.forward() * 3.;
            if ((at - center).abs() + size * 0.5)
                .xz()
                .cmpgt(half.xz())
                .any()
            {
                return Err("Face toward the floor interior");
            }
            at.y = center.y
                + half.y
                + if body == BodyKind::Dynamic {
                    4.
                } else {
                    size.y * 0.5
                };
            let id = world
                .spawn((
                    DespawnOnExit(Phase::Sandbox),
                    Transform::from_translation(at),
                    BoxSize(size),
                    body,
                    SurfaceMaterial("sample".into()),
                ))
                .id();
            world.resource_mut::<Console>().last = Some(id);
            Ok(format!("Spawned {name} {id:?}"))
        }
        ["resolution" | "mode" | "vsync" | "fps", ..] => {
            crate::display::Settings::change(world, &words)
        }
        ["speed", value] => {
            let speed = value
                .parse::<f32>()
                .ok()
                .filter(|v| (0.1..=4.).contains(v))
                .ok_or("Speed must be 0.1 to 4")?;
            world
                .resource_mut::<Time<Virtual>>()
                .set_relative_speed(speed);
            Ok(format!("Speed {speed}x"))
        }
        ["pause"] => {
            world.resource_mut::<Time<Virtual>>().pause();
            Ok("Paused".into())
        }
        ["resume"] => {
            world.resource_mut::<Time<Virtual>>().unpause();
            Ok("Resumed".into())
        }
        ["time", "set", hour] => {
            let hour = hour
                .parse()
                .map_err(|_| "Hour must be a whole number from 0 to 23")?;
            let applied = crate::wilds::sky::request_hour(world, hour)?;
            let reply = if applied {
                "Time set to"
            } else {
                "Requested time"
            };
            Ok(format!("{reply} {hour:02}:00"))
        }
        ["weather", "set", name @ ..] => {
            use crate::wilds::weather::{Kind, request};
            let (kind, label) = match name {
                ["clear"] => (Kind::Clear, "clear"),
                ["light", "snow"] | ["light-snow"] => (Kind::LightSnow, "light snow"),
                ["blizzard"] => (Kind::Blizzard, "blizzard"),
                ["foggy"] => (Kind::Foggy, "foggy"),
                _ => return Err("Choose clear, light snow, blizzard or foggy"),
            };
            let reply = if request(world, kind)? {
                "Weather changing to"
            } else {
                "Requested weather"
            };
            Ok(format!("{reply} {label}"))
        }
        _ => Err("Unknown command or arguments. Type help"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    #[test]
    fn sled_protection_requires_an_explicit_switch() {
        use crate::gear::upkeep::Meters;
        let mut world = World::new();
        world.init_resource::<Meters>();
        execute(&mut world, "sled on").unwrap();
        assert!(execute(&mut world, "sled maybe").is_err());
        assert!(world.resource::<Meters>().protected);
        execute(&mut world, "sled off").unwrap();
        assert!(!world.resource::<Meters>().protected);
    }

    #[test]
    fn sled_service_commands_require_a_mount() {
        use crate::gear::{
            action::{Action, Request},
            items::Catalog,
            world::WorldState,
        };
        use game_camera::CameraTarget;
        use game_network::HOST_ID;
        use game_player::Snowmobile;

        let defs = Catalog::load("../../content/items.ron").unwrap();
        let mut state = WorldState::fresh(&defs);
        state.members.insert(HOST_ID, default());
        let mut world = World::new();
        world.insert_resource(state);
        world.init_resource::<Request>();
        let rider = world.spawn((Player, CameraTarget)).id();
        world.spawn(Snowmobile::default());
        for line in ["repair", "refuel"] {
            assert_eq!(execute(&mut world, line), Err("Mount a sled first"));
        }
        assert_eq!(world.resource::<Request>().command, 0);

        let mut mounted = Snowmobile::default();
        mounted.hand_over(Some(rider));
        world.spawn(mounted);
        for (line, action) in [
            ("repair", Action::RepairMounted(1)),
            ("refuel", Action::RefuelMounted(1)),
        ] {
            assert!(execute(&mut world, &format!("{line} all")).is_err());
            assert_eq!(world.resource::<Request>().command, 0);
            assert!(execute(&mut world, line).is_ok());
            assert_eq!(world.resource::<Request>().command, action.request(1));
            *world.resource_mut::<Request>() = default();
        }
    }

    #[test]
    fn commands_validate_before_mutation_and_obey_virtual_time() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            game_player::PlayerPlugin::load("../../config/movement.ron").unwrap(),
            game_physics::SimulationPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(50),
        ))
        .init_resource::<Console>();
        app.world_mut().spawn((
            Walkable,
            Transform::from_xyz(0., -0.5, 0.),
            BoxSize(Vec3::new(10., 1., 10.)),
            BodyKind::Static,
        ));
        app.finish();
        app.cleanup();
        app.update();
        let world = app.world_mut();
        let player = select::<Player>(world).unwrap();
        assert!(
            execute(world, "inspect player")
                .unwrap()
                .contains("Steering")
        );
        execute(world, "teleport 1 -1").unwrap();
        for bad in [
            "teleport NaN 0",
            "teleport 4.9 1",
            "teleport 0",
            "teleport a b",
            "speed inf",
            "speed 0",
            "speed 5",
            "spawn ../cube",
            "pause now",
            "time set -1",
            "time set 24",
            "time set 15.5",
            "time set 15",
            "weather set",
            "weather set heavy snow",
            "weather set blizzard extra",
            "weather set clear",
        ] {
            assert!(execute(world, bad).is_err(), "{bad}");
        }
        assert_eq!(
            world.get::<Transform>(player).unwrap().translation,
            Vec3::new(1., 0., -1.)
        );
        assert!(world.resource::<Console>().last.is_none());
        execute(world, "spawn pillar").unwrap();
        assert_eq!(
            world.get::<BodyKind>(world.resource::<Console>().last.unwrap()),
            Some(&BodyKind::Static)
        );
        execute(world, "teleport 0 1").unwrap();
        execute(world, "spawn cube").unwrap();
        let cube = world.resource::<Console>().last.unwrap();
        execute(world, "speed 0.5").unwrap();
        execute(world, "pause").unwrap();
        app.update();
        app.update();
        assert_eq!(
            app.world().get::<Transform>(cube).unwrap().translation.y,
            4.
        );
        assert!(
            execute(app.world_mut(), "inspect last")
                .unwrap()
                .contains("RigidBody")
        );
        execute(app.world_mut(), "resume").unwrap();
        app.update();
        assert_eq!(app.world().resource::<Time<Virtual>>().delta_secs(), 0.025);
        assert!(app.world().get::<Transform>(cube).unwrap().translation.y < 4.);
        app.world_mut().despawn(cube);
        assert!(execute(app.world_mut(), "inspect last").is_err());
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires a desktop GPU"]
fn showroom_probe() {
    use crate::gear::world::WorldState;
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    use game_app::SledKind;
    use game_player::Snowmobile;
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    std::fs::create_dir_all("target").unwrap();
    let mut app = crate::build_app(false).unwrap();
    crate::menu::add_pointer_test(&mut app);
    app.add_systems(
        PreUpdate,
        (|mut frame: Local<u32>,
          mut keys: ResMut<ButtonInput<KeyCode>>,
          mut players: Query<&mut Transform, (With<game_core::Player>, Without<Snowmobile>)>,
          mut sleds: Query<&mut Transform, With<Snowmobile>>,
          world: Option<ResMut<WorldState>>| {
            *frame += 1;
            match *frame {
                215 | 221 => keys.press(KeyCode::F5),
                216 | 222 => keys.release(KeyCode::F5),
                225 => keys.press(KeyCode::KeyE),
                226 => keys.release(KeyCode::KeyE),
                235 => {
                    let mut world = world.unwrap();
                    world.members.get_mut(&game_network::HOST_ID).unwrap().money = 5000;
                    let yard = crate::wilds::village::home(world.seed).workshop();
                    let p = yard
                        .extend(crate::wilds::height(world.seed, yard) + 0.1)
                        .xzy();
                    players.single_mut().unwrap().translation = p;
                    sleds.single_mut().unwrap().translation = p + Vec3::X * 3.;
                }
                240 => keys.press(KeyCode::KeyY),
                241 => keys.release(KeyCode::KeyY),
                245 => keys.press(KeyCode::ArrowDown),
                246 => keys.release(KeyCode::ArrowDown),
                255 => keys.press(KeyCode::Enter),
                256 => keys.release(KeyCode::Enter),
                _ => {}
            }
        })
        .after(bevy::input::InputSystems)
        .before(game_core::ReadActions),
    );
    app.add_systems(
        Last,
        |mut frame: Local<u32>,
         machines: Query<(&Transform, Option<&SledKind>), With<Snowmobile>>,
         mut camera: Single<&mut GlobalTransform, With<game_core::MainCamera>>,
         parts: Query<(&Name, &InheritedVisibility)>,
         world: Option<Res<WorldState>>,
         mut commands: Commands,
         mut exit: MessageWriter<AppExit>| {
            *frame += 1;
            if *frame < 50 {
                return;
            }
            let (pose, selected) = machines.single().unwrap();
            let center = pose.translation + Vec3::Y * 0.76;
            **camera = Transform::from_translation(center + Vec3::new(-2.95, 0.84, -2.62))
                .looking_at(center, Vec3::Y)
                .into();
            if let Some(name) = match *frame {
                50 => Some("saga"),
                90 => Some("fjell"),
                130 => Some("korp"),
                170 => Some("owned"),
                _ => None,
            } {
                commands.queue(move |world: &mut World| {
                    execute(world, &format!("spawn sled {name}")).unwrap();
                });
            }
            let shot = match *frame {
                85 | 125 | 165 | 205 => {
                    let kind = [
                        SledKind::Saga,
                        SledKind::Fjell,
                        SledKind::Korp,
                        SledKind::Spitfire,
                    ][((*frame - 85) / 40) as usize];
                    assert_eq!(selected, Some(&kind));
                    assert_eq!(
                        parts
                            .iter()
                            .filter(|(name, v)| v.get() && name.as_str().ends_with("Ski.L"))
                            .count(),
                        1
                    );
                    kind.asset()
                }
                219 => "console",
                250 => "shop",
                275 => {
                    let world = world.unwrap();
                    assert_eq!(world.members[&game_network::HOST_ID].money, 0);
                    assert_eq!(world.garages[&1].fleet.active, SledKind::Saga);
                    exit.write(AppExit::Success);
                    return;
                }
                _ => return,
            };
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("target/sled-{shot}.png")));
        },
    );
    assert_eq!(app.run(), AppExit::Success);
}
