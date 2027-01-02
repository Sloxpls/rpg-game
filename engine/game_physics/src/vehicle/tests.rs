use super::*;
use bevy::time::TimeUpdateStrategy;
use game_core::ExternalMotion;
use std::time::Duration;

const CONFIG: &str = "fixtures/tracked.ron";

struct Rig {
    app: App,
    id: Entity,
}

impl Rig {
    /// The shipped machine on ground with the given tilt, pointing uphill for positive pitch.
    fn new(pitch: f32, roll: f32) -> Self {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            SimulationPlugin,
            VehiclePlugin,
        ))
        .insert_resource(Time::<Fixed>::from_hz(60.))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 60.,
        )));
        app.finish();
        app.cleanup();
        let tilt =
            Quat::from_rotation_x(pitch.to_radians()) * Quat::from_rotation_z(roll.to_radians());
        app.world_mut().spawn((
            BodyKind::Static,
            BoxSize(Vec3::new(1000., 2., 1000.)),
            Transform::from_translation(tilt * Vec3::NEG_Y).with_rotation(tilt),
        ));
        app.update();
        let id = app
            .world_mut()
            .spawn((
                Vehicle::load(CONFIG).unwrap(),
                Transform::from_translation(tilt * Vec3::Y * 0.1).with_rotation(tilt),
            ))
            .id();
        let mut rig = Self { app, id };
        rig.run(2., VehicleControl::default());
        rig
    }
    fn run(&mut self, seconds: f32, control: VehicleControl) {
        *self.app.world_mut().get_mut(self.id).unwrap() = control;
        for _ in 0..(seconds * 60.) as usize {
            self.app.update();
            assert!(self.pose().is_finite());
        }
    }
    fn pose(&self) -> Transform {
        *self.app.world().get(self.id).unwrap()
    }
    fn state(&self) -> &VehicleState {
        self.app.world().get(self.id).unwrap()
    }
}

fn throttle(throttle: f32) -> VehicleControl {
    VehicleControl {
        throttle,
        ..default()
    }
}

const BRAKE: VehicleControl = VehicleControl {
    throttle: 0.,
    brake: true,
    steer: 0.,
    lean: 0.,
    parked: false,
};

#[test]
fn settles_level_with_its_origin_at_the_ground_and_holds_on_slopes() {
    for (pitch, roll) in [(0., 0.), (15., 0.), (-15., 0.), (0., 15.)] {
        let mut rig = Rig::new(pitch, roll);
        let before = rig.pose();
        let normal = Quat::from_rotation_x(pitch.to_radians())
            * Quat::from_rotation_z(roll.to_radians())
            * Vec3::Y;
        let height = before.translation.dot(normal);
        assert!(height.abs() < 0.04, "{pitch} {roll}: {height}");
        assert!(
            before.up().dot(normal) > 0.995,
            "{pitch} {roll}: {before:?}"
        );
        assert_eq!(rig.state().contacts, 6);
        rig.run(5., default());
        let crept = rig.pose().translation.distance(before.translation);
        assert!(crept < 0.35, "{pitch} {roll}: {crept}");
    }
}

#[test]
fn accelerates_coasts_and_brakes_at_plausible_rates() {
    let mut rig = Rig::new(0., 0.);
    rig.run(1., throttle(1.));
    let first = rig.state().speed;
    rig.run(9., throttle(1.));
    let top = rig.state().speed;
    assert!(
        (3.5..8.).contains(&first) && (20. ..25.).contains(&top),
        "{first} {top}"
    );
    rig.run(1., default());
    let coasting = rig.state().speed;
    assert!((1. ..5.).contains(&(top - coasting)), "{top} {coasting}");
    let from = rig.pose().translation;
    let speed = rig.state().speed;
    let mut time = 0.;
    while rig.state().speed > 0.1 {
        rig.run(0.05, BRAKE);
        time += 0.05;
        assert!(time < 10.);
    }
    let distance = rig.pose().translation.distance(from);
    println!(
        "0-1 s {first:.1} m/s, top {top:.1}, stops from {speed:.1} in {distance:.1} m, {time:.1} s"
    );
    assert!((20. ..60.).contains(&distance), "{distance}");
    rig.run(3., throttle(-1.));
    assert!(
        (-6.1..-4.).contains(&rig.state().speed),
        "{}",
        rig.state().speed
    );
}

#[test]
fn turns_towards_the_skis_wider_at_speed_without_rolling_over() {
    let mut rates = Vec::new();
    for (power, steer) in [(0.2, 0.5), (1., 0.2), (1., 0.5)] {
        for side in [-1., 1.] {
            let mut rig = Rig::new(0., 0.);
            rig.run(6., throttle(power));
            let turn = VehicleControl {
                steer: steer * side,
                lean: side,
                ..throttle(power)
            };
            let mut lowest = 1_f32;
            let before = rig.pose().forward();
            for _ in 0..20 {
                rig.run(0.05, turn);
                lowest = lowest.min(rig.pose().up().y);
            }
            let after = rig.pose().forward();
            let yaw = -before.cross(*after).y.atan2(before.dot(*after)) * side;
            for _ in 0..40 {
                rig.run(0.05, turn);
                lowest = lowest.min(rig.pose().up().y);
            }
            println!(
                "power {power} steer {steer}: {:.1} m/s, {yaw:.2} rad/s, up {lowest:.2}",
                rig.state().speed
            );
            assert!(yaw > 0.2, "{power} {steer} {side}: {yaw}");
            assert!(lowest > 0.85, "{power} {steer} {side}: {lowest}");
            rates.push(yaw);
        }
    }
    assert!((rates[0] - rates[1]).abs() < 0.05);
}

#[test]
fn the_belt_spins_when_the_slope_is_too_steep() {
    let mut gentle = Rig::new(20., 0.);
    gentle.run(3., throttle(1.));
    assert!(gentle.state().speed > 5., "{}", gentle.state().speed);
    let mut steep = Rig::new(42., 0.);
    steep.run(3., throttle(1.));
    let state = steep.state();
    assert!(state.belt_speed - state.speed > 5., "{state:?}");
}

#[test]
fn lands_a_jump_upright_and_settles() {
    let mut rig = Rig::new(0., 0.);
    rig.run(4., throttle(1.));
    let id = rig.id;
    rig.app.world_mut().get_mut::<LinearVelocity>(id).unwrap().y = 6.;
    let mut peak = 0_f32;
    let mut airborne = 0;
    for _ in 0..120 {
        rig.run(1. / 60. + 1e-4, throttle(0.5));
        peak = peak.max(rig.pose().translation.y);
        airborne += usize::from(rig.state().contacts == 0);
        assert!(rig.pose().translation.y > -0.25, "{:?}", rig.pose());
    }
    assert!(peak > 1. && airborne > 40, "{peak} {airborne}");
    rig.run(1., throttle(0.5));
    assert!(rig.pose().up().y > 0.99 && rig.pose().translation.y.abs() < 0.05);
}

#[test]
fn parked_machines_stand_still_even_without_terrain_and_external_ones_follow() {
    let mut rig = Rig::new(20., 0.);
    let parked = VehicleControl {
        parked: true,
        ..default()
    };
    rig.run(2., parked);
    let kind = |rig: &Rig| *rig.app.world().get::<RigidBody>(rig.id).unwrap();
    assert_eq!(kind(&rig), RigidBody::Static);
    let at = rig.pose();
    let world = rig.app.world_mut();
    let ground = world
        .query_filtered::<Entity, With<BoxSize>>()
        .single(world)
        .unwrap();
    world.despawn(ground);
    rig.run(2., parked);
    assert_eq!(rig.pose(), at);
    let id = rig.id;
    rig.app.world_mut().entity_mut(id).insert(ExternalMotion);
    rig.run(0.1, default());
    assert_eq!(kind(&rig), RigidBody::Kinematic);
    let to = Transform::from_xyz(5., 6., 7.);
    *rig.app.world_mut().get_mut::<Transform>(id).unwrap() = to;
    rig.run(0.5, default());
    assert!(rig.pose().translation.distance(to.translation) < 1e-4);
    rig.app
        .world_mut()
        .entity_mut(id)
        .remove::<ExternalMotion>();
    rig.run(0.5, default());
    assert_eq!(kind(&rig), RigidBody::Dynamic);
    assert!(rig.pose().translation.y < 5.5);
}

#[test]
fn a_pose_set_from_outside_is_kept_while_driving() {
    let mut rig = Rig::new(0., 0.);
    rig.run(1., throttle(1.));
    let id = rig.id;
    let mut pose = rig.app.world_mut().get_mut::<Transform>(id).unwrap();
    pose.translation.x += 200.;
    rig.run(0.5, throttle(1.));
    assert!((rig.pose().translation.x - 200.).abs() < 1.);
}

#[test]
fn a_wall_stops_the_hull() {
    let mut rig = Rig::new(0., 0.);
    rig.app.world_mut().spawn((
        BodyKind::Static,
        BoxSize(Vec3::new(20., 4., 1.)),
        Transform::from_xyz(0., 2., -30.),
    ));
    let mut hardest = 0_f32;
    for frame in 0..360 {
        rig.run(1. / 59., throttle(1.));
        let knock = rig.state().knock;
        // Nothing stands out before the wall.
        assert!(frame > 120 || knock < 1.5, "{frame}: {knock}");
        hardest = hardest.max(knock);
    }
    assert!(hardest > 8., "{hardest}");
    let pose = rig.pose();
    assert!((-29.5..-25.).contains(&pose.translation.z), "{pose:?}");
    assert!(pose.up().y > 0.8, "{pose:?}");
}

#[test]
fn bad_settings_name_the_field() {
    let good = std::fs::read_to_string(CONFIG).unwrap();
    let path = std::env::temp_dir().join(format!("vehicle-{}.ron", std::process::id()));
    let file = path.to_str().unwrap();
    for (from, to, field) in [
        ("mass: 355.", "mass: NaN", "mass"),
        ("spring: 7200.", "spring: 9e9", "spring"),
        ("top_speed: 25.", "top_speed: 0.", "top_speed"),
        ("kind: Steered", "kind: Driven", "runners"),
        ("air_drag: 0.6", "air_drag: 0.6, extra: 1", file),
    ] {
        assert!(good.contains(from));
        std::fs::write(&path, good.replace(from, to)).unwrap();
        let error = Vehicle::load(file).unwrap_err();
        assert!(error.contains(field), "{error}");
    }
    std::fs::remove_file(path).unwrap();
}
#[test]
fn a_long_turn_never_ends_in_a_spin() {
    for (seconds, steer) in [(1.3, 0.5), (3., 0.25), (6., 0.12), (6., 0.25)] {
        let mut rig = Rig::new(0., 0.);
        rig.run(seconds, throttle(1.));
        let turn = VehicleControl {
            steer,
            lean: 1.,
            ..throttle(0.7)
        };
        for _ in 0..60 {
            rig.run(0.1, turn);
            let velocity = rig.app.world().get::<LinearVelocity>(rig.id).unwrap().0;
            let (ahead, across) = (
                velocity.dot(*rig.pose().forward()),
                velocity.dot(*rig.pose().right()).abs(),
            );
            assert!(across < ahead * 0.4, "{seconds} {steer}: {ahead} {across}");
            assert!(rig.pose().up().y > 0.9, "{seconds} {steer}");
        }
        let state = rig.state();
        println!("steer {steer}: {:.1} m/s", state.speed);
    }
}

#[test]
fn motion_is_smooth_between_physics_steps() {
    let mut rig = Rig::new(0., 0.);
    rig.run(2., throttle(1.));
    rig.app
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1. / 240.,
        )));
    // Let the clock settle into the faster display rate.
    for _ in 0..8 {
        rig.app.update();
    }
    let mut last = rig.pose().translation.z;
    for _ in 0..40 {
        rig.app.update();
        let now = rig.pose().translation.z;
        let expected = rig.state().speed / 240.;
        assert!(((last - now) / expected - 1.).abs() < 0.1);
        last = now;
    }
}

impl Rig {
    fn on(ground: Ground, pitch: f32) -> Self {
        let mut rig = Self::new(pitch, 0.);
        rig.app.insert_resource(GroundCover::new(move |_| ground));
        rig.run(3., default());
        rig
    }
}
const FIRM: Ground = Ground {
    loose: 0.,
    slick: 0.,
    rut: 0.,
};
const ICE: Ground = Ground { slick: 1., ..FIRM };
const DEEP: Ground = Ground { loose: 0.9, ..FIRM };

#[test]
fn ice_and_deep_snow_change_pulling_away_stopping_and_top_speed() {
    let run = |ground| {
        let mut rig = Rig::on(ground, 0.);
        let rest = rig.pose().translation.y;
        rig.run(2., throttle(1.));
        let two = rig.state().speed;
        rig.run(12., throttle(1.));
        let (top, riding) = (rig.state().speed, rig.pose().translation.y);
        let from = rig.pose().translation;
        let mut steps = 0;
        while rig.state().speed > 0.2 && steps < 400 {
            rig.run(0.05, BRAKE);
            steps += 1;
        }
        let stop = rig.pose().translation.distance(from);
        println!(
            "{ground:?}: rest {rest:.2} m, 2 s {two:.1} m/s, top {top:.1} at {riding:.2} m, stops in {stop:.0} m"
        );
        (rest, two, top, riding, stop)
    };
    let (firm, ice, deep) = (run(FIRM), run(ICE), run(DEEP));
    assert!(firm.0.abs() < 0.04 && ice.0.abs() < 0.04);
    assert!((-0.34..-0.2).contains(&deep.0));
    // Speed lifts the machine on top of deep snow.
    assert!(deep.3 > deep.0 + 0.1);
    assert!(ice.1 < firm.1 * 0.6 && deep.1 < firm.1 * 0.7);
    assert!(deep.2 > 8. && deep.2 < firm.2 - 1.);
    assert!(ice.4 > firm.4 * 1.8 && deep.4 < firm.4 * 1.2);
}

#[test]
fn turning_on_ice_is_wider_but_recoverable() {
    let path = |ground| {
        let mut rig = Rig::on(ground, 0.);
        rig.run(4., throttle(0.6));
        let heading = rig.pose().forward();
        let velocity = |rig: &Rig| rig.app.world().get::<LinearVelocity>(rig.id).unwrap().0;
        let turn = VehicleControl {
            steer: 0.25,
            lean: 1.,
            ..throttle(0.3)
        };
        rig.run(1.5, turn);
        let moved = heading.angle_between(velocity(&rig));
        // Releasing everything straightens the machine out.
        rig.run(2.5, default());
        let slide = rig.pose().forward().angle_between(velocity(&rig));
        println!("{ground:?}: turned {moved:.2} rad, slides {slide:.2} rad after");
        (moved, slide)
    };
    let (firm, ice) = (path(FIRM), path(ICE));
    assert!(ice.0 < firm.0 * 0.8 && ice.0 > 0.05);
    assert!(ice.1 < 0.3, "{ice:?}");
}

#[test]
fn a_steep_slope_needs_speed_in_deep_snow() {
    let climb = |ground| {
        let mut rig = Rig::on(ground, 18.);
        rig.run(4., throttle(1.));
        rig.state().speed
    };
    let (firm, deep) = (climb(FIRM), climb(DEEP));
    println!("18 degrees: firm {firm:.1} m/s, deep {deep:.1} m/s");
    assert!(deep < firm * 0.4, "{firm} {deep}");
}

#[test]
fn an_old_track_in_deep_snow_is_easier_than_fresh_snow() {
    let drive = |ground| {
        let mut rig = Rig::on(ground, 0.);
        let rest = rig.pose().translation.y;
        rig.run(2., throttle(1.));
        let two = rig.state().speed;
        rig.run(8., throttle(1.));
        (rest, two, rig.state().speed)
    };
    let fresh = drive(DEEP);
    let track = drive(Ground { rut: 0.2, ..DEEP });
    println!("fresh {fresh:?}, track {track:?}");
    assert!(track.1 > fresh.1 * 1.5 && track.2 > fresh.2 + 3.);
    // The machine stands in the track, not on top of it.
    assert!((-0.3..-0.18).contains(&track.0));
}

#[test]
fn spinning_on_a_slope_digs_in_until_the_snow_is_tramped_down() {
    let mut rig = Rig::on(DEEP, 14.);
    rig.run(6., throttle(1.));
    let state = rig.state();
    println!("dug {:.2} m, {:.2} m/s", state.trench, state.speed);
    assert!(state.trench > 0.12 && state.speed < 0.5);
    let before = rig.pose().translation;
    rig.run(3., throttle(1.));
    assert!(rig.pose().translation.distance(before) < 1.);
    rig.run(
        2.,
        VehicleControl {
            parked: true,
            ..default()
        },
    );
    assert_eq!(rig.state().trench, 0.);
    // Freed, it can at least roll back down.
    let before = rig.pose().translation;
    rig.run(4., throttle(-1.));
    let moved = rig.pose().translation.distance(before);
    println!("backs out {moved:.1} m");
    assert!(moved > 4.);
}

#[test]
fn a_turn_in_level_deep_snow_keeps_going_and_a_dug_machine_can_back_out() {
    let mut rig = Rig::on(DEEP, 0.);
    rig.run(2., throttle(1.));
    for second in 0..6 {
        rig.run(
            1.,
            VehicleControl {
                steer: 0.5,
                ..throttle(1.)
            },
        );
        println!(
            "turn {second}: {:.1} m/s, dug {:.2}",
            rig.state().speed,
            rig.state().trench
        );
        assert!(rig.state().speed > 1.);
    }
    let mut rig = Rig::on(DEEP, 14.);
    rig.run(6., throttle(1.));
    assert!(rig.state().trench > 0.12);
    let before = rig.pose().translation;
    rig.run(5., throttle(-1.));
    let moved = rig.pose().translation.distance(before);
    println!("straight out {moved:.1} m");
    assert!(moved > 3.);
}

/// Largest track slip, sideways angle and inward roll while driving as the game does with keys:
/// the skis turn less at speed and the rider leans fully.
fn corner(ground: Ground, run: f32, gas: f32, side: f32) -> [f32; 4] {
    let mut rig = Rig::on(ground, 0.);
    rig.run(run, throttle(1.));
    let start = rig.pose().forward();
    let [mut slip, mut skid, mut roll] = [0_f32; 3];
    for step in 0..30 {
        let speed = rig.state().speed;
        let control = VehicleControl {
            steer: side * 0.5 / (1. + (speed / 14.).powi(2)),
            lean: side,
            ..throttle(gas)
        };
        rig.run(0.1, control);
        let velocity = rig.app.world().get::<LinearVelocity>(rig.id).unwrap().0;
        let (pose, state) = (rig.pose(), rig.state());
        slip = slip.max((state.belt_speed - state.speed).abs());
        if state.speed > 2. {
            skid = skid.max(pose.forward().angle_between(velocity));
        }
        if step == 15 {
            roll = -pose.right().y * side;
        }
    }
    [slip, skid, roll, start.angle_between(*rig.pose().forward())]
}

#[test]
fn turning_in_loose_snow_leans_inwards_without_spinning_the_belt_or_the_machine() {
    for loose in [0.3, 0.9] {
        for (run, gas, side) in [(1.5, 1., 1.), (4., 1., -1.), (4., 0.4, 1.)] {
            let [slip, skid, roll, turned] = corner(Ground { loose, ..FIRM }, run, gas, side);
            println!(
                "{loose} m, gas {gas}: slip {slip:.1}, skid {skid:.2}, roll {roll:.2}, turned {turned:.1}"
            );
            assert!(slip < 7. && skid < 0.35, "{slip} {skid}");
            assert!(
                (0.12..0.5).contains(&roll) && turned > 0.8,
                "{roll} {turned}"
            );
        }
    }
    // Firm snow holds the machine up, so the same lean hardly tilts it.
    let [_, skid, roll, _] = corner(FIRM, 3., 1., 1.);
    assert!(skid < 0.2 && roll.abs() < 0.1, "{skid} {roll}");
}

/// The same route on every ground: full throttle to 8 m/s, then the brake until it stands.
/// Gives the metres to get there, the metres to stop, and the most the belt outran the ground
/// and lagged behind it, in m/s.
fn route(ground: Ground) -> [f32; 4] {
    let mut rig = Rig::on(ground, 0.);
    let (mut spin, mut lock) = (0_f32, 0_f32);
    let mut go = |rig: &mut Rig, control, done: fn(f32) -> bool| {
        let from = rig.pose().translation;
        for _ in 0..1200 {
            // One step, because the time is rounded down.
            rig.run(1. / 59., control);
            let state = rig.state();
            let slip = state.belt_speed - state.speed;
            (spin, lock) = (spin.max(slip), lock.max(-slip));
            if done(state.speed) {
                return rig.pose().translation.distance(from);
            }
        }
        panic!("{ground:?} never finished");
    };
    let pull = go(&mut rig, throttle(1.), |speed| speed >= 8.);
    let stop = go(&mut rig, BRAKE, |speed| speed < 0.1);
    println!(
        "{ground:?}: 8 m/s after {pull:.1} m, stops in {stop:.1} m, spins {spin:.1}, locks {lock:.1}"
    );
    [pull, stop, spin, lock]
}

#[test]
fn snow_ice_and_firm_ground_differ_on_the_same_route() {
    let packed = Ground {
        loose: 0.15,
        ..FIRM
    };
    let [firm, packed, deep, ice] = [FIRM, packed, DEEP, ICE].map(route);
    // Every kind of ground costs distance to get going, ice and deep snow the most.
    assert!(firm[0] < packed[0] && packed[0] < deep[0] && packed[0] < ice[0]);
    // Deep snow helps to stop. Ice does not.
    assert!(deep[1] < firm[1] && ice[1] > firm[1] * 1.8);
    assert!(ice[3] > firm[3]);
}

#[test]
fn sinking_has_a_limit_on_any_ground() {
    for (loose, rut) in [(0., 0.), (0.1, 0.1), (0.5, 0.), (0.5, 0.4), (50., 0.)] {
        let ground = Ground {
            loose,
            rut,
            slick: 0.,
        };
        let mut rig = Rig::on(ground, 14.);
        // Spinning against the hill digs as deep as it gets.
        for control in [throttle(1.), BRAKE, throttle(-1.), throttle(1.)] {
            for _ in 0..40 {
                rig.run(0.05, control);
                let state = rig.state();
                let most = (loose * 0.9).min(0.47).max(ground.rut) + 1e-3;
                for depth in state.pressed.iter().flatten() {
                    assert!((0. ..=most).contains(depth), "{ground:?}: {depth}");
                }
            }
        }
    }
}
