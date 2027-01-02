//! Reindeer joint animation. Herd movement and spawning stay in the parent module.
use super::Reindeer;
use bevy::prelude::*;

#[derive(Component, Clone, Copy)]
pub(super) struct ReindeerRestPose(Transform);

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

fn rotate_joint(pose: &mut Transform, pivot: Vec3, rotation: Quat) {
    pose.translation = pivot + rotation * (pose.translation - pivot);

    pose.rotation = rotation * pose.rotation;
}

pub(super) fn animate_reindeer(
    mut commands: Commands,
    time: Res<Time>,
    animals: Query<(Entity, &Reindeer)>,
    children: Query<&Children>,
    mut parts: Query<(&Name, &mut Transform, Option<&ReindeerRestPose>), Without<Reindeer>>,
    mut cycles: Local<std::collections::HashMap<Entity, f32>>,
) {
    let dt = time.delta_secs().min(0.1);
    let clock = time.elapsed_secs();

    cycles.retain(|entity, _| animals.get(*entity).is_ok());

    for (entity, animal) in &animals {
        let speed = animal.speed.max(0.0);

        let moving = (speed / 0.6).clamp(0.0, 1.0);

        let running = ((speed - 2.0) / 5.0).clamp(0.0, 1.0);

        let stride_length = 1.15 + running * 1.85;
        let frequency = (speed / stride_length).min(2.2);

        let phase = cycles.entry(entity).or_insert(animal.phase);

        *phase = (*phase + dt * frequency * std::f32::consts::TAU * moving)
            .rem_euclid(std::f32::consts::TAU);

        let cycle = *phase;

        // Walk: four-beat gait.
        // Run: paired front and rear leg motion.
        #[expect(
            clippy::approx_constant,
            reason = "Keep the authored quarter-cycle offset bit for bit"
        )]
        let walk_offsets = [0.0_f32, 1.5707963, std::f32::consts::PI, 4.712389];

        let run_offsets = [0.0_f32, std::f32::consts::PI, 0.65, 3.7915927];

        let bounce = (cycle * 2.0).sin() * (0.004 + running * 0.012) * moving;

        let body_pitch = cycle.sin() * 0.012 * running * moving;

        let head_pitch = cycle.sin() * (0.012 + running * 0.018) * moving
            + (clock * 1.4 + animal.phase).sin() * 0.018;

        let mut stack = vec![entity];

        while let Some(node) = stack.pop() {
            if let Ok(descendants) = children.get(node) {
                for child in descendants.iter() {
                    stack.push(child);
                }
            }

            let Ok((name, mut transform, rest)) = parts.get_mut(node) else {
                continue;
            };

            let name = name.as_str();

            let upper = leg_index(name, "Upper leg");
            let lower = leg_index(name, "Lower leg");
            let hoof = leg_index(name, "Hoof");

            let head_part = name == "Head"
                || name == "Muzzle"
                || name == "Nose"
                || name.starts_with("Ear")
                || name.starts_with("Eye")
                || name.starts_with("Antler");

            let body_part = matches!(
                name,
                "Torso" | "Chest" | "Shoulders" | "Hindquarters" | "Neck" | "Tail"
            );

            if upper.is_none() && lower.is_none() && hoof.is_none() && !head_part && !body_part {
                continue;
            }

            let base = match rest {
                Some(rest) => rest.0,
                None => {
                    let base = *transform;

                    commands.entity(node).insert(ReindeerRestPose(base));

                    base
                }
            };

            let mut pose = base;

            if let Some(i) = upper.or(lower).or(hoof) {
                let left = i < 2;
                let rear = i % 2 == 0;

                let x = if left { -0.19 } else { 0.19 };

                let hip = if rear {
                    Vec3::new(x, 1.14, 0.36)
                } else {
                    Vec3::new(x, 1.10, -0.455)
                };

                let knee = if rear {
                    Vec3::new(x, 0.64, 0.42)
                } else {
                    Vec3::new(x, 0.61, -0.43)
                };

                let ankle = if rear {
                    Vec3::new(x, 0.15, 0.48)
                } else {
                    Vec3::new(x, 0.15, -0.43)
                };

                let offset = walk_offsets[i] + (run_offsets[i] - walk_offsets[i]) * running;

                let leg_phase = cycle + offset;

                let swing = leg_phase.sin() * (0.24 + running * 0.36) * moving;

                let lift = leg_phase.cos().max(0.0);

                let bend_direction = if rear { -1.0 } else { 1.0 };

                let knee_bend = lift * (0.25 + running * 0.40) * bend_direction * moving;

                let hip_rotation = Quat::from_rotation_x(swing);

                let knee_rotation = Quat::from_rotation_x(knee_bend);

                // Keep hoof connected to lower leg.
                if hoof.is_some() {
                    rotate_joint(&mut pose, ankle, Quat::from_rotation_x(-swing - knee_bend));
                }

                // Lower leg and hoof follow the knee.
                if lower.is_some() || hoof.is_some() {
                    rotate_joint(&mut pose, knee, knee_rotation);
                }

                // Entire leg follows the hip.
                rotate_joint(&mut pose, hip, hip_rotation);
            }

            if head_part {
                rotate_joint(
                    &mut pose,
                    Vec3::new(0.0, 1.60, -0.65),
                    Quat::from_rotation_x(head_pitch),
                );
            }

            if name == "Tail" {
                rotate_joint(
                    &mut pose,
                    Vec3::new(0.0, 1.17, 0.70),
                    Quat::from_rotation_y((clock * 3.0 + animal.phase).sin() * 0.12),
                );
            }

            rotate_joint(
                &mut pose,
                Vec3::new(0.0, 1.12, 0.0),
                Quat::from_rotation_x(body_pitch),
            );

            pose.translation.y += bounce;

            *transform = pose;
        }
    }
}

#[test]
fn leg_names_match_only_the_four_authored_joints() {
    for (index, suffix) in ["", ".001", ".002", ".003"].iter().enumerate() {
        assert_eq!(leg_index(&format!("Hoof{suffix}"), "Hoof"), Some(index));
    }
    assert_eq!(leg_index("Hoof.004", "Hoof"), None);
    assert_eq!(leg_index("Upper leg.001", "Hoof"), None);
}
