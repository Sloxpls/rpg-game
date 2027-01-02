//! Reindeer joint animation. Herd movement and spawning stay in the parent module.
use super::Reindeer;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// A moving part of a reindeer and how the model places it at rest.
#[derive(Component)]
pub(super) struct Joint {
    animal: Entity,
    rest: Transform,
    part: Part,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Upper(usize),
    Lower(usize),
    Hoof(usize),
    Head,
    Tail,
    Body,
}

impl Part {
    /// Parts are recognized by their names in the model.
    fn named(name: &str) -> Option<Self> {
        let leg = |prefix| leg_index(name, prefix);
        if let Some(i) = leg("Upper leg") {
            return Some(Self::Upper(i));
        }
        if let Some(i) = leg("Lower leg") {
            return Some(Self::Lower(i));
        }
        if let Some(i) = leg("Hoof") {
            return Some(Self::Hoof(i));
        }
        match name {
            "Head" | "Muzzle" | "Nose" => Some(Self::Head),
            "Tail" => Some(Self::Tail),
            "Torso" | "Chest" | "Shoulders" | "Hindquarters" | "Neck" => Some(Self::Body),
            _ => ["Ear", "Eye", "Antler"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
                .then_some(Self::Head),
        }
    }
}

fn leg_index(name: &str, prefix: &str) -> Option<usize> {
    let suffix = name.strip_prefix(prefix)?;

    match suffix {
        "" => Some(0),
        ".001" => Some(1),
        ".002" => Some(2),
        ".003" => Some(3),
        _ => None,
    }
}

/// Find the joints once, when a model has loaded.
pub(super) fn find_joints(
    mut commands: Commands,
    named: Query<(Entity, &Name, &Transform), Added<Name>>,
    parents: Query<&ChildOf>,
    animals: Query<(), With<Reindeer>>,
) {
    for (entity, name, rest) in &named {
        let Some(part) = Part::named(name) else {
            continue;
        };
        if let Some(animal) = parents
            .iter_ancestors(entity)
            .find(|e| animals.contains(*e))
        {
            commands.entity(entity).insert(Joint {
                animal,
                rest: *rest,
                part,
            });
        }
    }
}

/// Turn a part about a point of the animal.
#[derive(Clone, Copy, Default)]
struct Turn {
    pivot: Vec3,
    rotation: Quat,
}

impl Turn {
    fn apply(self, pose: &mut Transform) {
        pose.translation = self.pivot + self.rotation * (pose.translation - self.pivot);
        pose.rotation = self.rotation * pose.rotation;
    }
}

/// How one animal holds itself in this frame.
#[derive(Component, Clone, Copy, Default)]
pub(super) struct Gait {
    /// Radians through the stride, or nothing before the first frame.
    cycle: Option<f32>,
    hips: [Turn; 4],
    knees: [Turn; 4],
    ankles: [Turn; 4],
    head: Turn,
    tail: Turn,
    body: Turn,
    bounce: f32,
}

impl Gait {
    fn step(&mut self, animal: &Reindeer, clock: f32, dt: f32) {
        let speed = animal.speed.max(0.0);
        let moving = (speed / 0.6).clamp(0.0, 1.0);
        let running = ((speed - 2.0) / 5.0).clamp(0.0, 1.0);
        let stride_length = 1.15 + running * 1.85;
        let frequency = (speed / stride_length).min(2.2);
        let cycle =
            (self.cycle.unwrap_or(animal.phase) + dt * frequency * TAU * moving).rem_euclid(TAU);
        self.cycle = Some(cycle);

        // Walk: four-beat gait.
        // Run: paired front and rear leg motion.
        #[expect(
            clippy::approx_constant,
            reason = "Keep the authored quarter-cycle offset bit for bit"
        )]
        let walk_offsets = [0.0_f32, 1.5707963, PI, 4.712389];
        let run_offsets = [0.0_f32, PI, 0.65, 3.7915927];
        for i in 0..4 {
            let left = i < 2;
            let rear = i % 2 == 0;
            let x = if left { -0.19 } else { 0.19 };
            let [hip, knee, ankle] = if rear {
                [(1.14, 0.36), (0.64, 0.42), (0.15, 0.48)]
            } else {
                [(1.10, -0.455), (0.61, -0.43), (0.15, -0.43)]
            }
            .map(|(y, z)| Vec3::new(x, y, z));
            let offset = walk_offsets[i] + (run_offsets[i] - walk_offsets[i]) * running;
            let leg_phase = cycle + offset;
            let swing = leg_phase.sin() * (0.24 + running * 0.36) * moving;
            let lift = leg_phase.cos().max(0.0);
            let bend_direction = if rear { -1.0 } else { 1.0 };
            let knee_bend = lift * (0.25 + running * 0.40) * bend_direction * moving;
            let turn = |pivot, angle| Turn {
                pivot,
                rotation: Quat::from_rotation_x(angle),
            };
            self.hips[i] = turn(hip, swing);
            self.knees[i] = turn(knee, knee_bend);
            // Keeps the hoof level at the end of the lower leg.
            self.ankles[i] = turn(ankle, -swing - knee_bend);
        }
        let head_pitch = cycle.sin() * (0.012 + running * 0.018) * moving
            + (clock * 1.4 + animal.phase).sin() * 0.018;
        self.head = Turn {
            pivot: Vec3::new(0.0, 1.60, -0.65),
            rotation: Quat::from_rotation_x(head_pitch),
        };
        self.tail = Turn {
            pivot: Vec3::new(0.0, 1.17, 0.70),
            rotation: Quat::from_rotation_y((clock * 3.0 + animal.phase).sin() * 0.12),
        };
        self.body = Turn {
            pivot: Vec3::new(0.0, 1.12, 0.0),
            rotation: Quat::from_rotation_x(cycle.sin() * 0.012 * running * moving),
        };
        self.bounce = (cycle * 2.0).sin() * (0.004 + running * 0.012) * moving;
    }

    fn pose(&self, joint: &Joint) -> Transform {
        let mut pose = joint.rest;
        // The lower leg and hoof follow the knee, and the entire leg follows the hip.
        match joint.part {
            Part::Upper(i) => self.hips[i].apply(&mut pose),
            Part::Lower(i) => {
                self.knees[i].apply(&mut pose);
                self.hips[i].apply(&mut pose);
            }
            Part::Hoof(i) => {
                self.ankles[i].apply(&mut pose);
                self.knees[i].apply(&mut pose);
                self.hips[i].apply(&mut pose);
            }
            Part::Head => self.head.apply(&mut pose),
            Part::Tail => self.tail.apply(&mut pose),
            Part::Body => {}
        }
        self.body.apply(&mut pose);
        pose.translation.y += self.bounce;
        pose
    }
}

pub(super) fn animate_reindeer(
    time: Res<Time>,
    mut animals: Query<(&Reindeer, &mut Gait)>,
    mut joints: Query<(&Joint, &mut Transform)>,
) {
    let (dt, clock) = (time.delta_secs().min(0.1), time.elapsed_secs());
    for (animal, mut gait) in &mut animals {
        gait.step(animal, clock, dt);
    }
    for (joint, mut pose) in &mut joints {
        if let Ok((_, gait)) = animals.get(joint.animal) {
            *pose = gait.pose(joint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_names_match_only_the_authored_joints() {
        for (index, suffix) in ["", ".001", ".002", ".003"].iter().enumerate() {
            let named = |name| Part::named(&format!("{name}{suffix}"));
            assert_eq!(named("Hoof"), Some(Part::Hoof(index)));
            assert_eq!(named("Lower leg"), Some(Part::Lower(index)));
            assert_eq!(named("Upper leg"), Some(Part::Upper(index)));
        }
        assert_eq!(Part::named("Antler.007"), Some(Part::Head));
        for other in ["Hoof.004", "Wild reindeer", "Tail.001", "Cube"] {
            assert_eq!(Part::named(other), None);
        }
    }

    #[test]
    fn a_running_animal_moves_its_legs_and_stands_at_rest_again() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .add_systems(Update, (find_joints, animate_reindeer).chain());
        let rest = Transform::from_xyz(-0.19, 0.15, 0.48);
        let world = app.world_mut();
        let animal = world.spawn(Reindeer::standing()).id();
        // Models have unnamed levels between the animal and its parts.
        let level = world.spawn(ChildOf(animal)).id();
        let hoof = world.spawn((Name::new("Hoof"), rest, ChildOf(level))).id();
        let other = world.spawn((Name::new("Hoof"), rest)).id();
        let offset = |app: &App, id| {
            let pose = app.world().get::<Transform>(id).unwrap();
            pose.translation.distance(rest.translation)
        };
        for (speed, moves) in [(0., false), (7., true), (0., false)] {
            app.world_mut().get_mut::<Reindeer>(animal).unwrap().speed = speed;
            let mut farthest = 0_f32;
            for _ in 0..60 {
                app.update();
                farthest = farthest.max(offset(&app, hoof));
            }
            assert_eq!(farthest > 0.2, moves, "{speed}: {farthest}");
            assert!(moves || farthest < 1e-5);
        }
        assert_eq!(offset(&app, other), 0.);
    }
}
