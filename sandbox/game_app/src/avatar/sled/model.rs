use super::*;
use crate::SledKind;
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SledVisual {
    model: Option<String>,
    scale: f32,
    forward: f32,
}

impl SledVisual {
    pub fn load(path: &str) -> Self {
        game_core::read_ron::<Self>(path)
            .and_then(Self::validate)
            .unwrap_or_else(|error| {
                warn!("{path}: {error}. Using procedural sled");
                Self {
                    model: None,
                    scale: 1.,
                    forward: 0.,
                }
            })
    }

    /// The model of the first snowmobile, or none for the procedural one.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    fn validate(self) -> Result<Self, String> {
        if self
            .model
            .as_deref()
            .is_some_and(|id| !game_core::valid_id(id))
            || !(0.1..=4.).contains(&self.scale)
            || !(-2.0..=2.).contains(&self.forward)
        {
            return Err("invalid model id, scale or forward offset".into());
        }
        Ok(self)
    }
}

#[derive(Component)]
pub(in crate::avatar) struct Procedural;

/// The machine shows its model instead of the procedural sled.
#[derive(Component)]
pub struct Imported;

#[derive(Component)]
pub(in crate::avatar) struct Scene;

#[derive(Component)]
pub(in crate::avatar) struct Displayed(SledKind);

type Shown<'a> = (
    Entity,
    Option<&'a SledKind>,
    Option<&'a Displayed>,
    &'a Children,
);

/// Replace only the authored scene. Lights, snow pool and fallback belong to the machine.
pub(in crate::avatar) fn select_model(
    mut commands: Commands,
    server: Option<Res<AssetServer>>,
    visual: Option<Res<SledVisual>>,
    machines: Query<Shown, With<Rig>>,
    scenes: Query<(), With<Scene>>,
    fallback: Query<(), With<Procedural>>,
) {
    let (Some(server), Some(visual)) = (server, visual) else {
        return;
    };
    for (owner, selected, shown, children) in &machines {
        let kind = selected.copied().unwrap_or_default();
        if shown.is_some_and(|shown| shown.0 == kind) {
            continue;
        }
        for child in children.iter() {
            if scenes.contains(child) {
                commands.entity(child).despawn();
            }
            if fallback.contains(child) {
                commands.entity(child).insert(Visibility::Inherited);
            }
        }
        commands
            .entity(owner)
            .remove::<Imported>()
            .insert(Displayed(kind));
        if kind == SledKind::Spitfire {
            request(&mut commands, owner, &server, &visual);
        } else {
            request(
                &mut commands,
                owner,
                &server,
                &SledVisual {
                    model: Some(kind.asset().to_owned()),
                    scale: 1.,
                    forward: 0.,
                },
            );
        }
    }
}

fn request(commands: &mut Commands, owner: Entity, server: &AssetServer, visual: &SledVisual) {
    if let Some(id) = &visual.model {
        commands
            .spawn((
                ChildOf(owner),
                Scene,
                game_rendering::model_scene(server, id),
                Transform::from_xyz(0., 0., -visual.forward).with_scale(Vec3::splat(visual.scale)),
                Visibility::Hidden,
            ))
            .observe(ready);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Ski(usize),
    Bars,
    Axle(u8),
}

impl Motion {
    fn parse(name: &str) -> Option<Self> {
        let part = name.rsplit(" | ").next()?.rsplit(" / ").next()?;
        match part {
            "Ski.L" => Some(Self::Ski(0)),
            "Ski.R" => Some(Self::Ski(1)),
            "Handlebar" | "Handlebar & brake levers" => Some(Self::Bars),
            _ => Some(Self::Axle(part.strip_prefix("Idlers ")?.parse().ok()?)),
        }
    }
}

#[derive(Component)]
pub(in crate::avatar) struct Binding {
    owner: Entity,
    rest: Transform,
    scale: f32,
    motion: Motion,
    angle: f32,
}

// Swap only after the entire instance exists, also when its file was read again. Other machines
// can load independently.
fn ready(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    scenes: Query<(&ChildOf, &Transform), With<Scene>>,
    children: Query<&Children>,
    nodes: Query<(&Name, &Transform)>,
    meshes: Query<(), With<Mesh3d>>,
    fallback: Query<(), With<Procedural>>,
) {
    let scene = event.entity;
    let Ok((parent, transform)) = scenes.get(scene) else {
        return;
    };
    let owner = parent.parent();
    let mut bindings = Vec::new();
    let mut drawable = false;
    for entity in children.iter_descendants(scene) {
        drawable |= meshes.contains(entity);
        if let Ok((name, rest)) = nodes.get(entity)
            && let Some(motion) = Motion::parse(name.as_str())
        {
            bindings.push((
                entity,
                Binding {
                    owner,
                    rest: *rest,
                    motion,
                    scale: transform.scale.x,
                    angle: 0.,
                },
            ));
        }
    }
    let required = [
        Motion::Ski(0),
        Motion::Ski(1),
        Motion::Bars,
        Motion::Axle(1),
    ];
    if !drawable
        || required
            .iter()
            .any(|m| bindings.iter().filter(|(_, b)| b.motion == *m).count() != 1)
    {
        warn!("Incomplete snowmobile rig, keeping procedural sled");
        commands.entity(scene).despawn();
        commands.entity(owner).remove::<Imported>();
        for child in children.get(owner).into_iter().flat_map(|list| list.iter()) {
            if fallback.contains(child) {
                commands.entity(child).insert(Visibility::Inherited);
            }
        }
        return;
    }
    for (entity, binding) in bindings {
        commands.entity(entity).insert(binding);
    }
    for child in children.get(owner).into_iter().flat_map(|list| list.iter()) {
        if fallback.contains(child) {
            commands.entity(child).insert(Visibility::Hidden);
        }
    }
    commands.entity(scene).insert(Visibility::Inherited);
    commands.entity(owner).insert(Imported);
}

pub(in crate::avatar) fn drive(
    rigs: Query<&Rig>,
    mut parts: Query<(&mut Binding, &mut Transform)>,
) {
    for (mut binding, mut pose) in &mut parts {
        let Ok(rig) = rigs.get(binding.owner) else {
            continue;
        };
        let rotation = match binding.motion {
            Motion::Ski(i) => {
                pose.translation.y = binding.rest.translation.y + rig.skis[i] / binding.scale;
                Quat::from_rotation_y(-rig.steering)
            }
            Motion::Bars => Quat::from_rotation_y(-rig.steering),
            Motion::Axle(index) => {
                // Approximate rolling radii in authored metres.
                let radius = match index {
                    1 => 0.10,
                    5 => 0.052,
                    6 => 0.08,
                    _ => 0.062,
                };
                binding.angle =
                    (binding.angle - rig.travel / (radius * binding.scale)).rem_euclid(2. * PI);
                Quat::from_rotation_x(binding.angle)
            }
        };
        pose.rotation = rotation * binding.rest.rotation;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_accepts_stock_and_rejects_bad_assets() {
        let stock = game_core::read_ron::<SledVisual>("../../config/sled_visual.ron").unwrap();
        assert!(stock.validate().is_ok());
        assert!(ron::from_str::<SledVisual>("(model:").is_err());
        for value in [
            r#"(model:Some("../outside"),scale:1.,forward:0.)"#,
            "(model:None,scale:0.,forward:0.)",
            "(model:None,scale:1.,forward:NaN)",
        ] {
            assert!(
                ron::from_str::<SledVisual>(value)
                    .unwrap()
                    .validate()
                    .is_err()
            );
        }
        assert!(SledVisual::load("missing-sled-config.ron").model.is_none());
    }

    #[test]
    fn pivots_follow_only_their_own_machine_and_reset_on_exit() {
        let mut app = App::new();
        app.add_systems(Update, drive);
        for _ in 0..2 {
            let world = app.world_mut();
            let mut owners = Vec::new();
            for steering in [-0.32, 0.22] {
                let owner = world
                    .spawn(Rig {
                        steering,
                        skis: [0.1, -0.1],
                        travel: 0.03,
                        ..default()
                    })
                    .id();
                owners.push(owner);
                for name in ["Ski.L", "Ski.R", "Handlebar", "Idlers 01"] {
                    let rest = Transform::from_xyz(0.4, 0.2, 0.7);
                    let motion = Motion::parse(&format!("Spitfire 340 | {name}")).unwrap();
                    world.spawn((
                        ChildOf(owner),
                        rest,
                        Binding {
                            owner,
                            rest,
                            scale: 2.,
                            motion,
                            angle: 0.,
                        },
                    ));
                }
            }
            app.update();
            let world = app.world_mut();
            for (b, t) in world.query::<(&Binding, &Transform)>().iter(world) {
                let rig = world.get::<Rig>(b.owner).unwrap();
                let expected = match b.motion {
                    Motion::Axle(_) => Quat::from_rotation_x(-0.15),
                    _ => Quat::from_rotation_y(-rig.steering),
                };
                assert!(expected.dot(t.rotation).abs() > 0.99999);
                if let Motion::Ski(side) = b.motion {
                    assert!((t.translation.y - [0.25, 0.15][side]).abs() < 0.00001);
                }
            }
            for owner in owners {
                world.despawn(owner);
            }
            assert_eq!(world.query::<&Binding>().iter(world).count(), 0);
        }
    }
}
