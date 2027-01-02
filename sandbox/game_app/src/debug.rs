//! Optional diagnostics composed from the desktop and physics adapters.
pub(crate) mod console;
use bevy::{diagnostic::SystemInformationDiagnosticsPlugin, prelude::*, text::FontSize};
use game_app::debug_input::{DebugControls, DebugInputPlugin};
use game_core::{BoxSize, MainCamera, Player, Walkable};
use game_physics::debug::{ColliderDebugPlugin, ShowColliders};
use game_rendering::gpu_time::{GpuFrameTime, GpuTimerPlugin};

pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            DebugInputPlugin,
            bevy::pbr::wireframe::WireframePlugin::default(),
            console::ConsolePlugin,
            ColliderDebugPlugin,
            GpuTimerPlugin,
            SystemInformationDiagnosticsPlugin,
        ))
        .add_systems(Startup, panel)
        .add_systems(Update, (fly, grid, wireframe))
        .add_systems(PostUpdate, stats);
    }
}

fn wireframe(
    controls: Res<DebugControls>,
    mut config: ResMut<bevy::pbr::wireframe::WireframeConfig>,
) {
    if config.global != controls.wireframe {
        config.global = controls.wireframe;
    }
}

#[derive(Component)]
struct Detached;
type ControlledCamera = Or<(With<MainCamera>, With<Detached>)>;

fn fly(
    mut commands: Commands,
    controls: Res<DebugControls>,
    time: Res<Time<Real>>,
    mut cameras: Query<(Entity, &mut Transform, Has<Detached>), ControlledCamera>,
) {
    for (entity, mut pose, detached) in &mut cameras {
        // Hand the existing camera back before the chase plugin runs in PostUpdate.
        if !controls.flying {
            if detached {
                commands
                    .entity(entity)
                    .remove::<Detached>()
                    .insert(MainCamera);
            }
            continue;
        }
        if !detached {
            commands
                .entity(entity)
                .remove::<MainCamera>()
                .insert(Detached);
        }
        let input = &controls.flight;
        let (yaw, pitch, _) = pose.rotation.to_euler(EulerRot::YXZ);
        pose.rotation = Quat::from_euler(
            EulerRot::YXZ,
            yaw - input.orbit.x * 0.004,
            (pitch - input.orbit.y * 0.004).clamp(-1.54, 1.54),
            0.,
        );
        let direction = pose.rotation * Vec3::new(input.movement.x, 0., input.movement.y)
            + Vec3::Y * controls.lift;
        let speed = if input.sprint { 30. } else { 9. };
        pose.translation += direction.clamp_length_max(1.) * speed * time.delta_secs().min(0.1);
    }
}

fn grid(
    controls: Res<DebugControls>,
    mut show: ResMut<ShowColliders>,
    floors: Query<(&Transform, &BoxSize), With<Walkable>>,
    mut lines: Gizmos,
) {
    if show.0 != controls.colliders {
        show.0 = controls.colliders;
    }
    if !controls.colliders {
        return;
    }
    // The meadow's actual wireframe is mostly beyond the viewport. Mark 2 m intervals on top.
    for (pose, size) in &floors {
        if !size.0.is_finite() {
            continue;
        }
        let half = size.0 * 0.5;
        let top = pose.translation + Vec3::Y * (half.y + 0.025);
        for (axis, across, span) in [
            (Vec3::X, half.x, Vec3::Z * half.z),
            (Vec3::Z, half.z, Vec3::X * half.x),
        ] {
            let count = (across / 2.).floor().min(256.) as i32;
            for i in -count..=count {
                let center = top + axis * (i as f32 * 2.);
                let color = if i == 0 {
                    Color::WHITE
                } else {
                    Color::srgb(0.1, 0.8, 1.)
                };
                lines.line(center - span, center + span, color);
            }
        }
    }
}

#[derive(Component)]
struct Panel;

fn panel(mut commands: Commands) {
    commands.spawn((
        Panel,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.),
            ..default()
        },
        TextColor(Color::srgb(0.83, 0.94, 1.)),
        BackgroundColor(Color::srgba(0.015, 0.035, 0.07, 0.91)),
        Node {
            position_type: PositionType::Absolute,
            top: px(16.),
            left: px(16.),
            padding: UiRect::all(px(14.)),
            ..default()
        },
        Visibility::Hidden,
    ));
}

#[derive(Default)]
struct Sample {
    elapsed: f32,
    frames: u32,
    previous: Option<(Entity, Vec3)>,
}

type LocalPlayerStats<'a> = (Entity, &'a Transform, Option<&'a game_core::GroundContact>);

fn stats(
    time: Res<Time<Real>>,
    controls: Res<DebugControls>,
    mut sample: Local<Sample>,
    mut metrics: game_rendering::memory::Metrics,
    players: Query<LocalPlayerStats, (With<Player>, Without<game_player::RemotePlayer>)>,
    entities: Query<Entity>,
    mut panel: Single<(&mut Text, &mut Visibility), With<Panel>>,
) {
    let (text, visible) = &mut *panel;
    metrics.gpu.set_enabled(controls.overlay);
    if !controls.overlay {
        if **visible != Visibility::Hidden {
            **visible = Visibility::Hidden;
            *sample = Sample::default();
            metrics.hide();
        }
        return;
    }
    sample.elapsed += time.delta_secs();
    sample.frames += 1;
    if **visible == Visibility::Visible && sample.elapsed < 0.2 {
        return;
    }
    **visible = Visibility::Visible;
    let dt = sample.elapsed.max(0.000001);
    let fps = sample.frames as f32 / dt;
    let player = if let Ok((id, pose, ground)) = players.single() {
        let state = ground.map_or(String::new(), |c| format!("{:?}", c.state));
        let support = match ground {
            None => "unavailable",
            Some(contact) if contact.normal.is_some() => "yes",
            Some(_) => "no",
        };
        let p = pose.translation;
        let velocity = match sample.previous {
            Some((last, position)) if last == id => (p - position) / dt,
            _ => Vec3::ZERO,
        };
        sample.previous = Some((id, p));
        format!(
            "XYZ    {:+.2}   {:+.2}   {:+.2} m\nVEL    {:+.2}   {:+.2}   {:+.2} m/s\nGrounded    {support}     {state}",
            p.x, p.y, p.z, velocity.x, velocity.y, velocity.z
        )
    } else {
        sample.previous = None;
        "No player".into()
    };
    let mode = if controls.flying { "FREE" } else { "CHASE" };
    let collision = if controls.colliders { "ON" } else { "OFF" };
    let memory = metrics.memory();
    let draws = metrics.gpu.request_draws().map_or_else(
        || "Opaque draws    unavailable".to_owned(),
        |d| {
            format!(
                "Opaque    {} calls    {} draws    {} tris",
                d.calls, d.draws, d.triangles
            )
        },
    );
    let gpu_line = match metrics.gpu.take_window() {
        GpuFrameTime::Unsupported => "GPU    unsupported".to_owned(),
        GpuFrameTime::Waiting => "GPU    waiting for sample".to_owned(),
        GpuFrameTime::Unavailable => "GPU    unavailable".to_owned(),
        GpuFrameTime::Measured(ms) => format!("GPU    {ms:.2} ms"),
    };
    text.0 = format!(
        "SANDBOX    /    {mode}\n{fps:.0} FPS     Frame {:.2} ms     {} entities\n{gpu_line}\n{draws}\n{memory}\n{player}\nF1  HUD     F2  Colliders {collision}     F4  Camera",
        1000. / fps,
        entities.count()
    );
    sample.elapsed = 0.;
    sample.frames = 0;
}

/// Measurements read the graphics timer themselves. The overlay switches it off while hidden.
#[cfg(test)]
pub(crate) fn without_overlay(app: &mut App) {
    let policy = bevy::ecs::schedule::ScheduleCleanupPolicy::RemoveSystemsOnly;
    let removed = app.remove_systems_in_set(PostUpdate, stats, policy);
    assert_eq!(removed.unwrap(), 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn hud_reports_missing_gpu_timestamps_without_substituting_frame_time() {
        let mut app = App::new();
        let mut clock = Time::<Real>::default();
        clock.advance_by(Duration::from_millis(16));
        app.insert_resource(clock)
            .init_resource::<DebugControls>()
            .add_plugins(GpuTimerPlugin)
            .add_systems(PostUpdate, stats);
        let panel = app
            .world_mut()
            .spawn((Panel, Text::new(""), Visibility::Hidden))
            .id();
        app.world_mut().resource_mut::<DebugControls>().overlay = true;
        app.update();
        let text = &app.world().get::<Text>(panel).unwrap().0;
        assert!(text.contains("Frame 16.00 ms"));
        assert!(text.contains("GPU    unsupported"));
        assert!(text.contains("Opaque draws    unavailable"));
        assert!(text.contains("Game RAM    unavailable"));
        assert!(text.contains("VRAM free / total    unavailable"));
        app.world_mut().resource_mut::<DebugControls>().overlay = false;
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(panel),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn flight_only_moves_the_camera_and_returns_control_to_chase() {
        let mut app = App::new();
        let mut clock = Time::<Real>::default();
        clock.advance_by(Duration::from_millis(50));
        app.insert_resource(clock)
            .init_resource::<DebugControls>()
            .add_systems(Update, fly);
        let camera = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        let player = app
            .world_mut()
            .spawn((Player, game_camera::CameraTarget, Transform::default()))
            .id();
        let mut controls = app.world_mut().resource_mut::<DebugControls>();
        controls.flying = true;
        controls.lift = 1.;
        app.update();
        assert!(app.world().get::<Detached>(camera).is_some());
        assert!(app.world().get::<MainCamera>(camera).is_none());
        assert!(app.world().get::<Transform>(camera).unwrap().translation.y > 0.);
        assert_eq!(
            app.world().get::<Transform>(player).unwrap().translation,
            Vec3::ZERO
        );
        app.world_mut().resource_mut::<DebugControls>().flying = false;
        app.update();
        assert!(app.world().get::<MainCamera>(camera).is_some());
        assert!(app.world().get::<Detached>(camera).is_none());
    }
}
