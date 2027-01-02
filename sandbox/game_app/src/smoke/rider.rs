use super::*;
use bevy::{ecs::system::SystemParam, gltf::Gltf, mesh::skinning::SkinnedMesh};
use std::collections::BTreeSet;

#[derive(Resource, Default)]
struct Probe {
    startup_frames: u32,
    frame: u32,
    clips: BTreeSet<String>,
}

#[derive(Resource)]
struct ProbeModel(Handle<Gltf>);

#[test]
#[ignore = "requires a desktop GPU"]
fn rider_model_probe() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let meadow = std::env::var_os("RPG_RIDER_MEADOW").is_some();
    let mut app = if meadow {
        build_configured(false, display::Settings::load("config/window.ron").unwrap()).unwrap()
    } else {
        let mut app = build_app(false).unwrap();
        menu::add_pointer_test(&mut app);
        app
    };
    if std::env::var_os("RPG_RIDER_WARDROBE").is_some() {
        use game_app::avatar::{Boots, Gloves, Headwear, Jacket, Outfit, Pants};
        app.insert_resource(Outfit {
            jacket: Jacket::Fjord,
            headwear: Headwear::Trapper,
            pants: Pants::Moss,
            gloves: Gloves::Ochre,
            boots: Boots::Ivory,
        });
    }
    app.init_resource::<Probe>()
        .add_systems(Startup, keep_model_for_inspection)
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1. / 60.),
        ))
        .add_systems(
            PreUpdate,
            input
                .after(bevy::input::InputSystems)
                .before(game_core::ReadActions),
        )
        .add_systems(
            Last,
            move |view: View,
                  probe: ResMut<Probe>,
                  commands: Commands,
                  exit: MessageWriter<AppExit>| {
                check(view, probe, commands, exit, meadow);
            },
        );
    assert_eq!(app.run(), AppExit::Success);
}

fn keep_model_for_inspection(mut commands: Commands, server: Res<AssetServer>) {
    // The production renderer only keeps the resolved scene and clip handles.
    commands.insert_resource(ProbeModel(
        server.load(game_rendering::model_path(game_app::avatar::RIDER_MODEL)),
    ));
}

fn input(probe: Res<Probe>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    use KeyCode::*;
    let (release, press): (&[_], &[_]) = match probe.frame {
        12 => (&[], &[KeyW, KeyD]),
        36 => (&[KeyW, KeyD], &[Space]),
        82 => (&[Space], &[KeyE]),
        83 => (&[KeyE], &[]),
        46 | 48 | 50 | 74 | 112 | 175 | 248 | 260 => (&[], &[KeyC]),
        47 | 49 | 51 | 75 | 113 | 176 | 249 | 261 => (&[KeyC], &[]),
        145 | 276 => (&[], &[KeyW]),
        193 => (&[], &[ShiftLeft]),
        229 => (&[ShiftLeft, KeyW], &[]),
        237 => (&[], &[ControlLeft]),
        307 => (&[ControlLeft, KeyW], &[]),
        _ => return,
    };
    for &key in release {
        keys.release(key);
    }
    for &key in press {
        keys.press(key);
    }
}

#[derive(SystemParam)]
struct View<'w, 's> {
    server: Res<'w, AssetServer>,
    model: Res<'w, ProbeModel>,
    models: Res<'w, Assets<Gltf>>,
    graphs: Res<'w, Assets<AnimationGraph>>,
    animators: Query<'w, 's, (&'static AnimationGraphHandle, &'static AnimationTransitions)>,
    players: Query<'w, 's, &'static Transform, With<game_camera::CameraTarget>>,
    camera: Query<'w, 's, &'static Transform, With<game_core::MainCamera>>,
    animation_players: Query<'w, 's, Entity, With<AnimationPlayer>>,
    meshes: Query<'w, 's, &'static InheritedVisibility, With<SkinnedMesh>>,
    first_person: Res<'w, game_camera::FirstPersonView>,
}

fn check(
    view: View,
    mut probe: ResMut<Probe>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    meadow: bool,
) {
    let rider = view.models.get(&view.model.0);
    let active = rider.and_then(|model| {
        view.animators.iter().find_map(|(handle, transitions)| {
            let node = view
                .graphs
                .get(&handle.0)?
                .get(transitions.get_main_animation()?)?;
            let AnimationNodeType::Clip(clip) = &node.node_type else {
                return None;
            };
            model
                .named_animations
                .iter()
                .find(|(_, handle)| *handle == clip)
                .map(|(name, _)| name)
        })
    });
    if let Some(clip) = active {
        probe.frame += 1;
        probe.clips.insert(clip.to_string());
    } else {
        assert_eq!(probe.frame, 0, "Rider animation player disappeared");
        probe.startup_frames += 1;
        if probe.startup_frames == 150 || probe.startup_frames == 450 {
            let state = view.server.load_state(view.model.0.id());
            eprintln!(
                "Rider load after {} frames: {state:?}, {} players, {} animation entities, {} bound graphs, {} skins, named clips {:?}",
                probe.startup_frames,
                view.players.count(),
                view.animation_players.count(),
                view.animators.count(),
                view.meshes.count(),
                rider.map(|model| model.named_animations.keys().collect::<Vec<_>>()),
            );
        }
        if probe.startup_frames == 450 {
            exit.write(AppExit::error());
        }
        return;
    }
    if let Some(label) = match probe.frame {
        28 => Some("chase"),
        65 => Some("first-person"),
        135 => Some("overview"),
        188 => Some("close"),
        218 => Some("sprint"),
        255 => Some("first-person-crouch"),
        276 => Some("crouch"),
        301 => Some("crouch-walk"),
        _ => None,
    } {
        let first_person = matches!(probe.frame, 65 | 255);
        assert_eq!(view.first_person.0.is_some(), first_person);
        if first_person {
            let eye_height = match probe.frame {
                255 => 1.10,
                _ if meadow => 1.65,
                _ => 1.42,
            };
            let expected = view.players.single().unwrap().translation + Vec3::Y * eye_height;
            assert!(view.camera.single().unwrap().translation.distance(expected) < 0.001);
        }
        assert_eq!(
            view.meshes.iter().any(|visibility| visibility.get()),
            !first_person,
            "The skinned rider's visibility must match the camera view"
        );
        let area = if meadow { "meadow" } else { "winter" };
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("target/rider-{area}-{label}.png")));
    }
    if probe.frame == 345 {
        for clip in [
            "Stand Idle",
            "Walk",
            "Sprint",
            "Crouch Down",
            "Crouch Idle",
            "Crouch Walk",
            "Crouch Up",
        ] {
            assert!(
                probe.clips.contains(clip),
                "Missing {clip}. Played {:?}",
                probe.clips
            );
        }
        assert_eq!(probe.clips.contains("Ride Seated"), !meadow);
        exit.write(AppExit::Success);
    }
}
