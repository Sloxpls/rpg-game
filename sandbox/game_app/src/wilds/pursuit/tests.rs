//! No physics runs here, so each test places the machines and sets their speed itself.
use super::*;
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
use std::time::Duration;

const STEP: f32 = 0.05;

struct Scene {
    app: App,
    player: Entity,
    sled: Entity,
}

impl Scene {
    /// A player on a standing snowmobile in the first village of the world.
    fn new() -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                STEP,
            )))
            .insert_resource(Stream {
                seed: Some(land::DEFAULT_SEED),
                ..default()
            })
            .insert_state(Phase::Sandbox);
        install(&mut app);
        let at = super::super::village::home(land::DEFAULT_SEED).workshop();
        let pose = Transform::from_translation(ground(at));
        let world = app.world_mut();
        let player = world
            .spawn((Player, CameraTarget, game_core::Carried, pose))
            .id();
        let sled = world.spawn((Snowmobile::ridden_by(player), pose)).id();
        app.update();
        Self { app, player, sled }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP).round() as u32 {
            self.app.update();
        }
    }

    fn pursuit(&self) -> &Pursuit {
        self.app.world().resource::<Pursuit>()
    }

    fn at(&self, entity: Entity) -> Vec3 {
        self.app
            .world()
            .get::<Transform>(entity)
            .unwrap()
            .translation
    }

    fn place(&mut self, entity: Entity, at: Vec3) {
        let mut pose = self.app.world_mut().get_mut::<Transform>(entity).unwrap();
        pose.translation = at;
    }

    /// Put the player and their machine somewhere else.
    fn ride_to(&mut self, at: Vec3) {
        self.place(self.player, at);
        self.place(self.sled, at);
    }

    fn rider(&self, sled: Entity) -> Option<Entity> {
        self.app.world().get::<Snowmobile>(sled).unwrap().rider
    }

    /// Drive one step of `length` metres at this speed past a reindeer `aside` of the track.
    /// Returns the animal.
    fn pass_reindeer(&mut self, speed: f32, length: f32, aside: f32) -> Entity {
        let from = self.at(self.sled);
        let front = from + Vec3::new(aside, 0., -0.85 - length / 2.);
        let animal = self
            .app
            .world_mut()
            .spawn((Reindeer::standing(), Transform::from_translation(front)))
            .id();
        let mut sled = self.app.world_mut().get_mut::<Snowmobile>(self.sled);
        sled.as_mut().unwrap().speed = speed;
        self.ride_to(from + Vec3::NEG_Z * length);
        self.app.update();
        animal
    }

    fn alive(&self, entity: Entity) -> bool {
        self.app.world().get_entity(entity).is_ok()
    }

    /// Hit a reindeer and wait for its owner. Returns their machine and the owner.
    fn hunted() -> (Self, Entity, Entity) {
        let mut scene = Self::new();
        scene.pass_reindeer(10., 0.5, 0.);
        scene.run(SPAWN_DELAY + 0.1);
        let (machine, driver) = (scene.pursuit().machine, scene.pursuit().driver);
        (scene, machine.unwrap(), driver.unwrap())
    }

    /// The owner has caught up and steps off beside the player.
    fn caught() -> (Self, Entity, Entity) {
        let (mut scene, machine, driver) = Self::hunted();
        let beside = scene.at(scene.player).xz() + Vec2::X * 4.5;
        scene.place(machine, ground(beside));
        scene.app.update();
        assert!(scene.pursuit().on_foot);
        (scene, machine, driver)
    }

    fn run_until(&mut self, limit: f32, done: impl Fn(&Self) -> bool) {
        for _ in 0..(limit / STEP) as u32 {
            if done(self) {
                return;
            }
            self.app.update();
        }
        panic!("nothing happened within {limit} s");
    }
}

fn ground(at: Vec2) -> Vec3 {
    Vec3::new(at.x, land::height(land::DEFAULT_SEED, at), at.y)
}

#[test]
fn only_a_real_hit_angers_the_owner() {
    for (speed, length, aside, hit) in [
        (10., 0.5, 0., true),
        // A fast machine cannot jump past an animal between two frames.
        (40., 6., 0., true),
        (10., 0.5, 1.5, false),
        (2., 0.1, 0., false),
        // Being moved somewhere else is not driving.
        (10., 30., 0., false),
    ] {
        let mut scene = Scene::new();
        let animal = scene.pass_reindeer(speed, length, aside);
        let case = format!("{speed} m/s, {length} m, {aside} m aside");
        assert_eq!(scene.alive(animal), !hit, "{case}");
        assert_eq!(scene.pursuit().pending.is_some(), hit, "{case}");
    }
}

#[test]
fn someone_on_foot_hits_nothing() {
    let mut scene = Scene::new();
    let mut sled = scene.app.world_mut().get_mut::<Snowmobile>(scene.sled);
    sled.as_mut().unwrap().hand_over(None);
    let animal = scene.pass_reindeer(10., 0.5, 0.);
    assert!(scene.alive(animal) && scene.pursuit().pending.is_none());
}

#[test]
fn the_owner_comes_once_after_a_delay() {
    let mut scene = Scene::new();
    scene.pass_reindeer(10., 0.5, 0.);
    scene.run(SPAWN_DELAY - 0.3);
    assert!(scene.pursuit().machine.is_none());
    // Another hit does not bring a second owner or start the wait again.
    let second = scene.pass_reindeer(10., 0.5, 0.);
    assert!(!scene.alive(second));
    scene.run(0.4);
    let (machine, driver) = (scene.pursuit().machine, scene.pursuit().driver);
    let machine = machine.unwrap();
    assert_eq!(scene.rider(machine), driver);
    assert!(scene.app.world().get::<NpcSnowmobile>(machine).is_some());
    let away = scene.at(machine).xz().distance(scene.at(scene.player).xz());
    assert!((away - SPAWN_DISTANCE).abs() < 1., "{away}");

    scene.pass_reindeer(10., 0.5, 0.);
    scene.run(SPAWN_DELAY + 0.5);
    assert_eq!(scene.pursuit().machine, Some(machine));
    let world = scene.app.world_mut();
    assert_eq!(world.query::<&Pursuer>().iter(world).count(), 1);
    assert_eq!(world.query::<&PursuitDriver>().iter(world).count(), 1);
}

#[test]
fn the_owner_drives_after_the_player_and_gives_up_far_behind() {
    let (mut scene, machine, driver) = Scene::hunted();
    scene.run(0.5);
    let sled = scene.app.world().get::<Snowmobile>(machine).unwrap();
    assert!(sled.throttle > 0. && !sled.brake);
    assert_eq!(scene.at(driver), scene.at(machine));

    let from = scene.at(machine).xz();
    scene.ride_to(ground(from + Vec2::X * (ESCAPE_DISTANCE - 5.)));
    scene.run(0.2);
    assert!(scene.alive(machine));
    scene.ride_to(ground(from + Vec2::X * (ESCAPE_DISTANCE + 5.)));
    scene.run(0.2);
    assert!(!scene.alive(machine) && !scene.alive(driver));
    assert!(scene.pursuit().machine.is_none() && scene.pursuit().pending.is_none());

    // The next reindeer brings the owner back.
    scene.pass_reindeer(10., 0.5, 0.);
    scene.run(SPAWN_DELAY + 1.2);
    assert!(scene.pursuit().machine.is_some());
}

#[test]
fn the_owner_steps_off_and_mounts_again_when_the_player_leaves() {
    let (mut scene, machine, driver) = Scene::caught();
    assert_eq!(scene.rider(machine), None);
    // The empty machine brakes from the next frame on.
    scene.app.update();
    let sled = scene.app.world().get::<Snowmobile>(machine).unwrap();
    assert!(sled.brake && sled.throttle == 0.);

    let far = scene.at(machine).xz() + Vec2::X * 60.;
    scene.ride_to(ground(far));
    scene.run_until(5., |s| !s.pursuit().on_foot);
    assert_eq!(scene.rider(machine), Some(driver));
    scene.run(0.5);
    let sled = scene.app.world().get::<Snowmobile>(machine).unwrap();
    assert!(sled.throttle > 0.);
}

#[test]
fn three_hits_knock_the_player_out_for_a_while() {
    let (mut scene, machine, driver) = Scene::caught();
    scene.run_until(3., |s| s.pursuit().hits == 1);
    // The first one throws the player off the snowmobile, which stays.
    assert_eq!(scene.rider(scene.sled), None);
    let world = scene.app.world();
    assert!(world.get::<game_core::Carried>(scene.player).is_none());

    // There is a pause between the hits.
    scene.run(1.);
    assert_eq!(scene.pursuit().hits, 1);
    scene.run_until(5., |s| s.pursuit().hits == 3);
    let tilt = |s: &Scene| {
        let pose = s.app.world().get::<Transform>(s.player).unwrap();
        pose.rotation.angle_between(Quat::IDENTITY)
    };
    scene.run(7.5);
    assert!(tilt(&scene) > 1.4 && scene.alive(machine));
    scene.run(0.7);
    assert!(tilt(&scene) < 1e-3);
    assert!(!scene.alive(machine) && !scene.alive(driver) && scene.alive(scene.sled));
    assert_eq!(scene.pursuit().hits, 0);
}

#[test]
fn leaving_the_world_ends_the_chase() {
    let leave = |scene: &mut Scene| {
        let mut next = scene.app.world_mut().resource_mut::<NextState<Phase>>();
        next.set(Phase::Menu);
        scene.app.update();
        let pursuit = scene.pursuit();
        assert!(pursuit.pending.is_none() && pursuit.previous.is_none());
        assert!(pursuit.machine.is_none() && pursuit.driver.is_none());
        assert!(!pursuit.on_foot && pursuit.hits == 0);
    };
    let mut waiting = Scene::new();
    waiting.pass_reindeer(10., 0.5, 0.);
    leave(&mut waiting);

    for (mut scene, machine, driver) in [Scene::hunted(), Scene::caught()] {
        leave(&mut scene);
        assert!(!scene.alive(machine) && !scene.alive(driver));
        assert!(scene.alive(scene.player));
    }
}
