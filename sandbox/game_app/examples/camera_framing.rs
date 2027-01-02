//! GPU smoke test. Run from the repository root with cargo run -p game_app --example camera_framing.
use bevy::{
    camera::RenderTarget,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, save_to_disk},
    },
    time::TimeUpdateStrategy,
    window::ExitCondition,
    winit::WinitPlugin,
};
use game_app::{actors::SandboxPlayerPlugin, avatar::AvatarPlugin, controls::DesktopInputPlugin};
use game_core::{MainCamera, Player, ReadActions};
use game_rendering::{GrassPlugin, PresentationPlugin};
use game_world::{Area, WorldPlugin};
use std::time::Duration;

const WIDTHS: [u32; 2] = [2560, 3440];
const HEIGHT: u32 = 1440;

fn main() -> Result<(), String> {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(AssetPlugin {
                file_path: std::path::absolute("assets")
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .into_owned(),
                ..default()
            })
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .disable::<WinitPlugin>(),
    )
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        100,
    )))
    .insert_resource(Area::load("meadow")?)
    .add_plugins((
        WorldPlugin,
        SandboxPlayerPlugin,
        DesktopInputPlugin,
        game_player::PlayerPlugin::load("config/movement.ron")?,
        game_camera::OrbitPlugin::load("config/camera.ron")?,
        PresentationPlugin::default(),
        GrassPlugin,
        AvatarPlugin,
    ))
    .init_resource::<Step>()
    .add_systems(
        PreUpdate,
        drive.after(bevy::input::InputSystems).before(ReadActions),
    )
    .add_systems(Last, measure);
    app.finish();
    app.cleanup();
    let mut apps = std::mem::take(app.sub_apps_mut());
    apps.update();
    for width in WIDTHS {
        let world = apps.main.world_mut();
        let target: RenderTarget = world
            .resource_mut::<Assets<Image>>()
            .add(Image::new_target_texture(
                width,
                HEIGHT,
                TextureFormat::Rgba8UnormSrgb,
                None,
            ))
            .into();
        let camera = world
            .query_filtered::<Entity, With<MainCamera>>()
            .single(world)
            .unwrap();
        world.entity_mut(camera).insert(target);
        for preset in ["default", "overview", "close", "first-person"] {
            for case in ["start", "near", "far", "drag", "release"] {
                for frame in 0..20 {
                    apps.main.world_mut().insert_resource(Step {
                        width,
                        preset,
                        case,
                        frame,
                    });
                    apps.update();
                }
            }
        }
    }
    for _ in 0..8 {
        apps.main.world_mut().insert_resource(Step::default());
        apps.update();
    }
    Ok(())
}

#[derive(Resource, Default)]
struct Step {
    width: u32,
    preset: &'static str,
    case: &'static str,
    frame: u32,
}

fn drive(
    step: Res<Step>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    mut scroll: ResMut<AccumulatedMouseScroll>,
) {
    if step.case == "drag" && step.frame == 19 {
        motion.delta = Vec2::new(200., 80.);
    }
    if step.frame != 0 {
        keys.release(KeyCode::KeyC);
        return;
    }
    match step.case {
        "start" if step.width != WIDTHS[0] || step.preset != "default" => {
            // Reset the retained heading before measuring the next preset.
            motion.delta.x = -200.;
            keys.press(KeyCode::KeyC);
        }
        "near" => scroll.delta.y = 1000.,
        "far" => scroll.delta.y = -1000.,
        _ => (),
    }
}

fn measure(
    step: Res<Step>,
    camera: Query<(&Camera, &GlobalTransform, &RenderTarget), With<MainCamera>>,
    player: Query<(&GlobalTransform, &Visibility), With<Player>>,
    mut commands: Commands,
    mut reference: Local<Vec<Vec3>>,
) {
    if step.frame != 19 {
        return;
    }
    let (camera, pose, target) = camera.single().unwrap();
    assert_eq!(
        camera.physical_viewport_size(),
        Some(UVec2::new(step.width, HEIGHT))
    );
    let (player, visibility) = player.single().unwrap();
    let feet = player.translation();
    let dragged = matches!(step.case, "drag" | "release");
    if step.preset == "first-person" {
        assert_eq!(*visibility, Visibility::Hidden);
        assert!(pose.translation().distance(feet + Vec3::Y * 1.65) < 0.001);
        let expected_pitch: f32 = if dragged { -0.32 } else { 0. };
        assert!((pose.forward().y - expected_pitch.sin()).abs() < 0.001);
        if step.case == "start" {
            commands
                .spawn(Screenshot::image(target.as_image().unwrap().clone()))
                .observe(save_to_disk(format!(
                    "target/framing-{}-{}.png",
                    step.width, step.preset
                )));
        }
        return;
    }
    assert_eq!(*visibility, Visibility::Inherited);
    let project = |p| camera.world_to_viewport(pose, p).unwrap();
    let bottom = project(feet);
    let top = project(feet + Vec3::Y * 1.85);
    let center = step.width as f32 / 2.;
    assert!(
        (bottom.x - center).abs() < 0.1
            && top.y > 0.
            && bottom.y < HEIGHT as f32
            && top.y < bottom.y
    );
    let offset = pose.translation() - feet - Vec3::Y * 1.8;
    let (distance, pitch) = match step.preset {
        "default" => (8., 20_f32),
        "overview" => (12., 35.),
        "close" => (5.5, 12.),
        _ => unreachable!(),
    };
    let expected = match step.case {
        "start" => distance,
        "near" => 5.,
        _ => 14.,
    };
    assert!((offset.length() - expected).abs() < 0.001);
    let yaw = offset.x.atan2(offset.z);
    let elevation = offset.normalize().y.asin();
    assert!((elevation - pitch.to_radians() - if dragged { 0.32 } else { 0. }).abs() < 0.001);
    assert!((yaw - if dragged { -0.8 } else { 0. }).abs() < 0.001);
    let side = project(feet + pose.right() * 2.).x - center;
    let sample = Vec3::new(top.y, bottom.y, side);
    if step.width == WIDTHS[0] {
        reference.push(sample);
    } else {
        assert!(sample.distance(reference.remove(0)) < 0.1);
    }
    println!(
        "{} {} {} top {:.1} feet {:.1} side {:.1} yaw {:.3}",
        step.width, step.preset, step.case, top.y, bottom.y, side, yaw
    );
    if step.case == "start" {
        commands
            .spawn(Screenshot::image(target.as_image().unwrap().clone()))
            .observe(save_to_disk(format!(
                "target/framing-{}-{}.png",
                step.width, step.preset
            )));
    }
}
