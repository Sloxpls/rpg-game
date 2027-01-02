//! Player camera placement. The rendering plugin supplies a tagged camera transform.
use bevy::prelude::*;
use game_core::{
    Actions, Carried, ClaimActions, GroundContact, MainCamera, ReadActions, VerticalFov, ViewYaw,
    read_ron,
};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preset {
    distance: f32,
    pitch: f32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct FirstPerson {
    standing_height: f32,
    crouching_height: f32,
    seated_height: f32,
}

#[derive(Resource, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Orbit {
    distance: f32,
    min_distance: f32,
    max_distance: f32,
    zoom_step: f32,
    zoom_time: f32,
    vertical_fov_degrees: f32,
    follow_time: f32,
    position_time: f32,
    target_height: f32,
    sensitivity: f32,
    initial_pitch: f32,
    min_pitch: f32,
    max_pitch: f32,
    #[serde(default)]
    presets: Vec<Preset>,
    #[serde(default)]
    first_person: Option<FirstPerson>,
}

impl Orbit {
    fn valid(&self) -> bool {
        self.distance.is_finite()
            && self.min_distance > 0.
            && self.min_distance <= self.distance
            && self.distance <= self.max_distance
            && self.max_distance.is_finite()
            && self.zoom_step.is_finite()
            && self.zoom_step > 0.
            && self.zoom_time.is_finite()
            && self.zoom_time > 0.
            && (30.0..=110.0).contains(&self.vertical_fov_degrees)
            && self.follow_time.is_finite()
            && self.follow_time > 0.
            && self.position_time.is_finite()
            && self.position_time > 0.
            && self.target_height.is_finite()
            && self.sensitivity.is_finite()
            && self.sensitivity >= 0.
            && self.min_pitch >= 0.
            && self.min_pitch <= self.initial_pitch
            && self.initial_pitch <= self.max_pitch
            && self.max_pitch < std::f32::consts::FRAC_PI_2
    }
}

#[derive(Resource, Default)]
struct Chase {
    preset: usize,
    requested_pitch: f32,
    distance: f32,
    requested_distance: f32,
    yaw: f32,
    pitch: f32,
    previous_input: Vec2,
    idle_time: f32,
    reverse_delay: f32,
    focus: Option<Vec3>,
    /// Where a carried player looks relative to straight ahead, and seconds until it returns.
    look: f32,
    look_time: f32,
}

/// How fast the view follows the mouse, where 1 is what the game ships with.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct LookSpeed(pub f32);

impl Default for LookSpeed {
    fn default() -> Self {
        Self(1.)
    }
}

/// A passenger's view stays turned this many seconds after the last mouse movement.
const LOOK: f32 = 1.;

/// The actor selected by the consumer for the chase camera.
#[derive(Component)]
pub struct CameraTarget;

/// Actor currently viewed at eye level, for consumers that hide their local avatar.
#[derive(Resource, Default)]
pub struct FirstPersonView(pub Option<Entity>);

const FIRST_PERSON_PITCH_LIMIT: f32 = 1.4;

pub struct OrbitPlugin(Orbit);

/// Computes the camera pose from the current target transform.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FollowCamera;

/// Optional adapter hook between the desired orbit and final camera placement.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CheckSightLine;

#[derive(Resource, Default)]
pub struct SightLine {
    pub pivot: Vec3,
    pub offset: Vec3,
    pub obstruction: Option<f32>,
}

fn resolve(
    line: Res<SightLine>,
    time: Res<Time>,
    settings: Res<Orbit>,
    mut previous: Local<Option<f32>>,
    mut cameras: Query<&mut Transform, With<MainCamera>>,
) {
    let length = line.offset.length();
    if length <= f32::EPSILON {
        *previous = None;
        return;
    }
    let allowed = line
        .obstruction
        .map_or(length, |hit| (hit - 0.02).clamp(0., length));
    // Retract immediately. Ease only the recovery, leaving ordinary zoom untouched.
    let distance = previous.map_or(allowed, |last| {
        let blend = -(-time.delta_secs() / settings.zoom_time).exp_m1();
        (last + (length - last) * blend).min(allowed)
    });
    *previous = (length - distance > 0.001).then_some(distance);
    if distance < length {
        for mut camera in &mut cameras {
            camera.translation = line.pivot + line.offset * (distance / length);
        }
    }
}

impl OrbitPlugin {
    pub fn load(path: &str) -> Result<Self, String> {
        let config: Orbit = read_ron(path)?;
        Self::validate(path, config)
    }

    fn validate(path: &str, config: Orbit) -> Result<Self, String> {
        if !config.valid() {
            return Err(format!(
                "{path}: invalid camera distance, zoom, FOV (30–110 degrees), timing, sensitivity, height or pitch limits"
            ));
        }
        for (index, preset) in config.presets.iter().enumerate() {
            if !(config.min_distance..=config.max_distance).contains(&preset.distance)
                || !(config.min_pitch..=config.max_pitch).contains(&preset.pitch)
            {
                return Err(format!(
                    "{path}: presets[{index}] distance or pitch outside camera limits"
                ));
            }
        }
        if let Some(eyes) = config.first_person
            && !(eyes.crouching_height > 0.
                && eyes.crouching_height <= eyes.standing_height
                && eyes.standing_height.is_finite()
                && eyes.seated_height > 0.
                && eyes.seated_height.is_finite())
        {
            return Err(format!("{path}: invalid first_person eye heights"));
        }
        Ok(Self(config))
    }
}

impl Plugin for OrbitPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone())
            .insert_resource(VerticalFov(self.0.vertical_fov_degrees.to_radians()))
            .insert_resource(Chase {
                distance: self.0.distance,
                requested_distance: self.0.distance,
                pitch: self.0.initial_pitch,
                requested_pitch: self.0.initial_pitch,
                ..default()
            })
            .init_resource::<Actions>()
            .init_resource::<LookSpeed>()
            .init_resource::<ViewYaw>()
            .init_resource::<game_core::ManualYawDelta>()
            .add_systems(PreUpdate, turn.after(ReadActions).after(ClaimActions))
            .init_resource::<SightLine>()
            .init_resource::<FirstPersonView>()
            .configure_sets(
                PostUpdate,
                CheckSightLine.before(TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                (
                    follow.in_set(FollowCamera).before(CheckSightLine),
                    resolve
                        .after(CheckSightLine)
                        .before(TransformSystems::Propagate),
                ),
            );
    }
}

fn turn(
    time: Res<Time>,
    actions: Res<Actions>,
    (settings, speed): (Res<Orbit>, Res<LookSpeed>),
    mut yaw: ResMut<ViewYaw>,
    mut manual: ResMut<game_core::ManualYawDelta>,
    mut chase: ResMut<Chase>,
) {
    let first_person_slot = settings.presets.len() + 1;
    if actions.next_camera_preset {
        // Slot zero restores the startup framing, even after manual adjustments.
        let was_first_person = chase.preset == first_person_slot;
        let slots = first_person_slot + usize::from(settings.first_person.is_some());
        chase.preset = (chase.preset + 1) % slots;
        let preset = match chase.preset {
            0 => Preset {
                distance: settings.distance,
                pitch: settings.initial_pitch,
            },
            n if n == first_person_slot => Preset {
                distance: settings.distance,
                pitch: 0.,
            },
            n => settings.presets[n - 1],
        };
        if was_first_person || chase.preset == first_person_slot {
            chase.pitch = preset.pitch;
        }
        chase.requested_distance = preset.distance;
        chase.requested_pitch = preset.pitch;
    }
    let first_person = chase.preset == first_person_slot;
    if !first_person {
        chase.requested_distance = (chase.requested_distance - actions.zoom * settings.zoom_step)
            .clamp(settings.min_distance, settings.max_distance);
    }
    let sensitivity = settings.sensitivity * speed.0;
    manual.0 = -actions.orbit.x * sensitivity;
    if actions.orbit != Vec2::ZERO {
        chase.yaw += manual.0;
        chase.look += manual.0;
        chase.look_time = LOOK;
        if actions.orbit.y != 0. {
            let (min, max) = if first_person {
                (-FIRST_PERSON_PITCH_LIMIT, FIRST_PERSON_PITCH_LIMIT)
            } else {
                (settings.min_pitch, settings.max_pitch)
            };
            chase.pitch = (chase.pitch + actions.orbit.y * sensitivity).clamp(min, max);
            chase.requested_pitch = chase.pitch;
        }
    }
    // Keep an opposite key on the same world axis, even across a short key-up gap.
    // Longer stops and unrelated directions start a new camera-relative gesture.
    const KEY_GAP: f32 = 0.15;
    if actions.movement == Vec2::ZERO {
        chase.idle_time += time.delta_secs();
    } else {
        let fresh = chase.idle_time >= KEY_GAP || chase.previous_input == Vec2::ZERO;
        if fresh || actions.movement != chase.previous_input {
            let reversing = !fresh && actions.movement == -chase.previous_input;
            if !reversing {
                yaw.0 = chase.yaw;
            }
            // Let brief taps turn the character without dragging the entire view along.
            chase.reverse_delay = if reversing || (fresh && actions.movement == Vec2::Y) {
                KEY_GAP
            } else {
                0.
            };
        }
        chase.previous_input = actions.movement;
        chase.idle_time = 0.;
    }
    if actions.orbit != Vec2::ZERO {
        yaw.0 = chase.yaw;
        chase.reverse_delay = 0.;
    }
}

type Followed<'a> = (
    Entity,
    &'a Transform,
    Has<Carried>,
    Option<&'a GroundContact>,
);

fn follow(
    (mut line, mut view): (ResMut<SightLine>, ResMut<FirstPersonView>),
    (settings, field): (Res<Orbit>, Res<VerticalFov>),
    time: Res<Time>,
    actions: Res<Actions>,
    mut chase: ResMut<Chase>,
    players: Query<Followed, (With<CameraTarget>, Without<MainCamera>)>,
    mut cameras: Query<&mut Transform, (With<MainCamera>, Without<CameraTarget>)>,
) {
    *line = SightLine::default();
    view.0 = None;
    let Ok((entity, player, carried, contact)) = players.single() else {
        chase.focus = None;
        chase.previous_input = Vec2::ZERO;
        chase.reverse_delay = 0.;
        return;
    };
    let dt = time.delta_secs();
    let blend = -(-dt / settings.zoom_time).exp_m1();
    chase.distance += (chase.requested_distance - chase.distance) * blend;
    chase.pitch += (chase.requested_pitch - chase.pitch) * blend;
    let follow_dt = (dt - chase.reverse_delay).max(0.);
    chase.reverse_delay = (chase.reverse_delay - dt).max(0.);
    // The mouse does not steer what carries the player, so the view only glances aside.
    chase.look_time = (chase.look_time - dt).max(0.);
    if !carried {
        chase.look = 0.;
    } else if chase.look_time == 0. {
        chase.look *= (-dt / settings.follow_time).exp();
    }
    let back = player.rotation * Vec3::Z;
    let heading = back.x.atan2(back.z) + chase.look;
    if let Some(eyes) = settings.first_person
        && chase.preset == settings.presets.len() + 1
    {
        chase.focus = None;
        chase.yaw = heading;
        let height = if carried {
            eyes.seated_height
        } else if contact.is_some_and(|contact| contact.crouched) {
            eyes.crouching_height
        } else {
            eyes.standing_height
        };
        let rotation = Quat::from_rotation_y(heading) * Quat::from_rotation_x(-chase.pitch);
        for mut camera in &mut cameras {
            *camera = Transform::from_translation(player.translation + Vec3::Y * height)
                .with_rotation(rotation);
            view.0 = Some(entity);
        }
        return;
    }
    if (carried || (!actions.orbit_held && actions.orbit == Vec2::ZERO)) && follow_dt > 0. {
        let error = heading - chase.yaw;
        let shortest = error.sin().atan2(error.cos());
        let limit = 240_f32.to_radians() * follow_dt;
        let step = shortest * -(-follow_dt / settings.follow_time).exp_m1();
        chase.yaw += step.clamp(-limit, limit);
    }
    let target = player.translation + Vec3::Y * settings.target_height;
    let focus = chase
        .focus
        .unwrap_or(target)
        .lerp(target, -(-dt / settings.position_time).exp_m1());
    chase.focus = Some(focus);
    let rotation = Quat::from_rotation_y(chase.yaw) * Quat::from_rotation_x(-chase.pitch);
    for mut camera in &mut cameras {
        // Lift the sight line slightly above the pivot so the avatar sits below center.
        let mut pose = Transform::from_translation(focus + rotation * Vec3::Z * chase.distance)
            .looking_at(target, Vec3::Y);
        pose.rotation *= Quat::from_rotation_x(field.0 * 0.09);
        line.pivot = target;
        line.offset = pose.translation - target;
        *camera = pose;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycles_to_eye_level_and_back_to_chase() {
        let mut plugin = OrbitPlugin::load("fixtures/camera.ron").unwrap();
        plugin.0.first_person = Some(FirstPerson {
            standing_height: 1.65,
            crouching_height: 1.1,
            seated_height: 1.42,
        });
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, plugin));
        let origin = Vec3::new(4., 2., 8.);
        let target = app
            .world_mut()
            .spawn((CameraTarget, Transform::from_translation(origin)))
            .id();
        let camera = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        let pose = |app: &App| *app.world().get::<Transform>(camera).unwrap();
        let active = |app: &App| app.world().resource::<FirstPersonView>().0;
        app.update();
        for expected in [None, None, Some(target)] {
            app.world_mut().resource_mut::<Actions>().next_camera_preset = true;
            app.update();
            assert_eq!(active(&app), expected);
            app.world_mut().resource_mut::<Actions>().next_camera_preset = false;
            app.update();
        }
        assert_eq!(pose(&app).translation, origin + Vec3::Y * 1.65);
        assert_eq!(*pose(&app).forward(), Vec3::NEG_Z);
        assert_eq!(app.world().resource::<SightLine>().offset, Vec3::ZERO);

        app.world_mut().entity_mut(target).insert(GroundContact {
            crouched: true,
            ..default()
        });
        let mut actions = app.world_mut().resource_mut::<Actions>();
        actions.zoom = 10.;
        actions.orbit.y = -100.;
        app.update();
        assert_eq!(pose(&app).translation, origin + Vec3::Y * 1.1);
        assert!(pose(&app).forward().y > 0.3);

        app.world_mut().entity_mut(target).insert((
            Carried,
            Transform::from_translation(origin + Vec3::X)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        ));
        app.world_mut().resource_mut::<Actions>().orbit = Vec2::ZERO;
        app.update();
        assert_eq!(pose(&app).translation, origin + Vec3::X + Vec3::Y * 1.42);
        assert!(pose(&app).forward().x < -0.9);

        app.world_mut().entity_mut(camera).remove::<MainCamera>();
        app.update();
        assert_eq!(active(&app), None);
        app.world_mut().entity_mut(camera).insert(MainCamera);
        app.update();
        assert_eq!(active(&app), Some(target));

        let mut actions = app.world_mut().resource_mut::<Actions>();
        actions.zoom = 0.;
        actions.next_camera_preset = true;
        app.update();
        assert_eq!(active(&app), None);
        let state = app.world().resource::<Chase>();
        assert_eq!(state.requested_distance, 8.);
        assert_eq!(
            state.requested_pitch,
            app.world().resource::<Orbit>().initial_pitch
        );
        assert!(app.world().resource::<SightLine>().offset.length() > 5.);
    }

    #[test]
    fn invalid_presets_identify_the_offending_entry() {
        let mut config = OrbitPlugin::load("fixtures/camera.ron").unwrap().0;
        for (distance, pitch) in [(15., 0.3), (8., -0.1), (f32::NAN, 0.3), (8., f32::INFINITY)] {
            config.presets[1] = Preset { distance, pitch };
            let error = OrbitPlugin::validate("camera.ron", config.clone())
                .err()
                .unwrap();
            assert!(error.contains("camera.ron: presets[1]"));
        }
    }

    #[test]
    fn claimed_scrolling_never_reaches_the_camera() {
        // Without a fixed order this depends on how the systems happen to be scheduled.
        for first in [true, false] {
            let mut app = App::new();
            let claim = |mut actions: ResMut<Actions>| actions.zoom = 0.;
            let orbit = || OrbitPlugin::load("fixtures/camera.ron").unwrap();
            app.add_plugins(MinimalPlugins);
            if first {
                app.add_plugins(orbit());
            }
            app.add_systems(PreUpdate, claim.in_set(ClaimActions).after(ReadActions));
            if !first {
                app.add_plugins(orbit());
            }
            let before = app.world().resource::<Chase>().requested_distance;
            for _ in 0..20 {
                app.world_mut().resource_mut::<Actions>().zoom = 1.;
                app.update();
            }
            assert_eq!(app.world().resource::<Chase>().requested_distance, before);
        }
    }

    #[test]
    fn lens_and_zoom_follow_settings_and_reject_invalid_limits() {
        let mut app = App::new();
        let plugin = OrbitPlugin::load("fixtures/camera.ron").unwrap();
        let config = plugin.0.clone();
        assert!(
            !Orbit {
                min_distance: config.distance + 1.,
                ..config.clone()
            }
            .valid()
        );
        assert!(
            !Orbit {
                vertical_fov_degrees: 180.,
                ..config.clone()
            }
            .valid()
        );
        app.add_plugins((MinimalPlugins, plugin)).insert_resource(
            bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(
                0.05,
            )),
        );
        app.world_mut().spawn((CameraTarget, Transform::default()));
        app.update();
        assert_eq!(
            app.world().resource::<VerticalFov>().0,
            config.vertical_fov_degrees.to_radians()
        );
        app.world_mut().resource_mut::<Actions>().zoom = 1000.;
        app.update();
        let state = app.world().resource::<Chase>();
        assert_eq!(state.requested_distance, config.min_distance);
        assert!(state.distance > config.min_distance && state.distance < config.distance);
        app.world_mut().resource_mut::<Actions>().zoom = -1000.;
        app.update();
        assert_eq!(
            app.world().resource::<Chase>().requested_distance,
            config.max_distance
        );
    }

    #[test]
    fn the_player_chooses_the_speed_of_the_mouse() {
        let turned = |speed: f32| {
            let mut app = App::new();
            let orbit = OrbitPlugin::load("fixtures/camera.ron").unwrap();
            app.add_plugins((MinimalPlugins, orbit))
                .insert_resource(LookSpeed(speed));
            let before = app.world().resource::<Chase>().pitch;
            app.world_mut().resource_mut::<Actions>().orbit = Vec2::new(20., 10.);
            app.update();
            let chase = app.world().resource::<Chase>();
            let steering = app.world().resource::<game_core::ManualYawDelta>().0;
            (chase.yaw, chase.pitch - before, steering)
        };
        let (shipped, double) = (turned(1.), turned(2.));
        assert!(shipped.0 != 0. && shipped.1 != 0.);
        for (one, two) in [
            (shipped.0, double.0),
            (shipped.1, double.1),
            (shipped.2, double.2),
        ] {
            assert!((one * 2. - two).abs() < 0.0001, "{one} {two}");
        }
    }

    #[test]
    fn a_carried_player_glances_aside_and_the_view_returns() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            OrbitPlugin::load("fixtures/camera.ron").unwrap(),
        ))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(20),
        ));
        let rider = app
            .world_mut()
            .spawn((CameraTarget, Carried, Transform::default()))
            .id();
        app.update();
        let yaw = |app: &App| app.world().resource::<Chase>().yaw;
        app.world_mut().resource_mut::<Actions>().orbit = Vec2::X * 200.;
        app.update();
        app.world_mut().resource_mut::<Actions>().orbit = Vec2::ZERO;
        let aside = yaw(&app);
        assert!(aside < -0.7);
        // The view keeps its angle to a machine that turns.
        app.world_mut()
            .get_mut::<Transform>(rider)
            .unwrap()
            .rotation = Quat::from_rotation_y(0.3);
        for _ in 0..45 {
            app.update();
        }
        assert!((yaw(&app) - aside - 0.3).abs() < 0.02);
        for _ in 0..100 {
            app.update();
        }
        assert!((yaw(&app) - 0.3).abs() < 0.02);
    }

    #[test]
    fn orbit_clamps_and_leaves_other_cameras_alone() {
        let mut app = App::new();
        let plugin = OrbitPlugin::load("fixtures/camera.ron").unwrap();
        let config = plugin.0.clone();
        app.add_plugins((MinimalPlugins, plugin));
        let origin = Vec3::new(5., 0., 2.);
        app.world_mut()
            .spawn((CameraTarget, Transform::from_translation(origin)));
        let main = app
            .world_mut()
            .spawn((MainCamera, Transform::default()))
            .id();
        let other = app.world_mut().spawn(Transform::default()).id();
        app.world_mut().resource_mut::<Actions>().orbit = Vec2::new(30., 10000.);
        app.update();
        assert_eq!(app.world().resource::<Chase>().pitch, config.max_pitch);
        let camera = app.world().get::<Transform>(main).unwrap();
        let target = origin + Vec3::Y * config.target_height;
        assert!((camera.translation.distance(target) - config.distance).abs() < 0.001);
        assert_eq!(
            *app.world().get::<Transform>(other).unwrap(),
            Transform::default()
        );
        assert!(
            !Orbit {
                min_pitch: config.max_pitch + 1.,
                ..config
            }
            .valid()
        );
    }
}
