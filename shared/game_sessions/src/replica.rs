//! Pose conversion and visual smoothing common to host-authoritative games.
use bevy::prelude::*;
use game_core::GroundContact;
use game_network::PlayerPose;

#[derive(Component)]
pub struct TargetPose {
    pose: Transform,
    sequence: u64,
}

impl TargetPose {
    pub fn from_sample(sample: &PlayerPose, sequence: u64) -> Self {
        Self {
            pose: Transform::from_translation(sample.position.into())
                .with_rotation(Quat::from_array(sample.rotation).normalize()),
            sequence,
        }
    }

    pub fn transform(&self) -> Transform {
        self.pose
    }

    /// Snap on arrival. Reject stale poses before applying any associated game state.
    pub fn accept(self, actor: &mut EntityWorldMut<'_>) -> bool {
        match actor.get::<Self>() {
            Some(previous) if previous.sequence >= self.sequence => return false,
            None => {
                actor.insert(self.pose);
            }
            _ => {}
        }
        actor.insert(self);
        true
    }
}

/// Keep each game's query filters and scheduling at its composition root.
pub fn interpolate_poses<'a>(
    delta_secs: f32,
    replicas: impl IntoIterator<Item = (Mut<'a, Transform>, &'a TargetPose)>,
) {
    let blend = -(-delta_secs / 0.075).exp_m1();
    for (mut transform, target) in replicas {
        transform.translation = transform.translation.lerp(target.pose.translation, blend);
        transform.rotation = transform.rotation.slerp(target.pose.rotation, blend);
    }
}

pub fn player_pose(id: u64, pose: &Transform, ground: Option<&GroundContact>) -> PlayerPose {
    PlayerPose {
        id,
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        crouched: ground.is_some_and(|ground| ground.crouched),
    }
}

#[test]
fn first_sample_snaps_later_samples_blend_and_stale_samples_are_ignored() {
    let mut world = World::new();
    let mut actor = world.spawn_empty();
    let start = Transform::from_xyz(2., 0., 0.);
    let sample = player_pose(
        7,
        &start,
        Some(&GroundContact {
            crouched: true,
            ..default()
        }),
    );
    assert!(sample.crouched);
    assert!(TargetPose::from_sample(&sample, 1).accept(&mut actor));
    assert_eq!(actor.get::<Transform>(), Some(&start));
    let end = player_pose(7, &Transform::from_xyz(8., 0., 0.), None);
    assert!(TargetPose::from_sample(&end, 3).accept(&mut actor));
    for sequence in [2, 3] {
        assert!(!TargetPose::from_sample(&sample, sequence).accept(&mut actor));
    }
    assert_eq!(actor.get::<Transform>(), Some(&start));
    let id = actor.id();
    let mut query = world.query::<(&mut Transform, &TargetPose)>();
    interpolate_poses(0.075, query.iter_mut(&mut world));
    let x = world.get::<Transform>(id).unwrap().translation.x;
    assert!((x - (8. - 6. * (-1.0_f32).exp())).abs() < 1e-5);
}
