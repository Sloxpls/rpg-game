use bevy::prelude::*;
use game_core::{BodyKind, BoxSize, SurfaceMaterial, Walkable, read_ron, valid_id};
use serde::Deserialize;

#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    id: String,
    objects: Vec<Object>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Object {
    center: [f32; 3],
    size: [f32; 3],
    material: String,
    dynamic: bool,
    #[serde(default)]
    walkable: bool,
    #[serde(default)]
    pitch_degrees: f32,
    #[serde(default)]
    snowmobile: bool,
}

impl Area {
    /// The streamed area has a spawn marker, but no finite floor or boundary walls.
    pub fn wilderness() -> Self {
        Self {
            id: "wilderness".into(),
            objects: vec![],
        }
    }

    pub fn load(id: &str) -> Result<Self, String> {
        if !valid_id(id) {
            return Err(format!("Invalid area ID: {id}"));
        }
        let area: Self = read_ron(&format!("content/areas/{id}.ron"))?;
        area.validate(id)?;
        Ok(area)
    }

    fn validate(&self, id: &str) -> Result<(), String> {
        if self.id != id || self.objects.is_empty() {
            return Err(format!("Area {id}: ID mismatch or empty object list"));
        }
        if self.objects.iter().filter(|o| o.walkable).count() > 1 {
            return Err(format!("Area {id}: only one walking surface supported"));
        }
        for (i, obj) in self.objects.iter().enumerate() {
            if (obj.walkable && (obj.dynamic || obj.size[0] < 2. || obj.size[2] < 2.))
                || (obj.snowmobile && !obj.walkable)
                || !(-45.0..=45.0).contains(&obj.pitch_degrees)
                || (obj.walkable && obj.pitch_degrees != 0.)
                || !valid_id(&obj.material)
                || !obj.center.iter().all(|v| v.is_finite())
                || !obj.size.iter().all(|v| v.is_finite() && *v > 0.0)
            {
                return Err(format!(
                    "Area {id}: invalid material or geometry at index {i}"
                ));
            }
        }
        Ok(())
    }
}

#[derive(States, Default, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Phase {
    #[default]
    Loading,
    Menu,
    Sandbox,
}

pub struct WorldPlugin;

/// Marks the walkable start that requests a mounted player.
#[derive(Component)]
pub struct SnowmobileStart;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Phase>()
            .add_systems(Startup, start)
            .add_systems(OnEnter(Phase::Sandbox), spawn_area);
    }
}

fn start(current: Res<State<Phase>>, mut phase: ResMut<NextState<Phase>>) {
    if *current.get() == Phase::Loading {
        phase.set(Phase::Sandbox);
    }
}

fn spawn_area(mut commands: Commands, area: Res<Area>) {
    info!("Loading area {}", area.id);
    if area.id == "wilderness" {
        commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Walkable,
            SnowmobileStart,
            Transform::IDENTITY,
            BoxSize(Vec3::new(f32::INFINITY, 0., f32::INFINITY)),
        ));
        return;
    }
    for obj in &area.objects {
        let mut entity = commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Transform::from_translation(obj.center.into())
                .with_rotation(Quat::from_rotation_x(obj.pitch_degrees.to_radians())),
            BoxSize(obj.size.into()),
            SurfaceMaterial(obj.material.clone()),
            if obj.dynamic {
                BodyKind::Dynamic
            } else {
                BodyKind::Static
            },
        ));
        if obj.walkable {
            entity.insert(Walkable);
        }
        if obj.snowmobile {
            entity.insert(SnowmobileStart);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_geometry() {
        let mut area: Area = read_ron("../../content/areas/test.ron").unwrap();
        assert!(area.validate("test").is_ok());
        area.objects[0].pitch_degrees = f32::NAN;
        assert!(area.validate("test").is_err());
        area.objects[0].pitch_degrees = 0.;
        area.objects[0].snowmobile = true;
        assert!(area.validate("test").is_err());
        area.objects[0].snowmobile = false;
        area.objects[0].size[0] = 0.0;
        assert!(area.validate("test").is_err());
    }

    #[test]
    fn rejects_dynamic_or_ambiguous_walkable_surfaces() {
        let mut area: Area = read_ron("../../content/areas/test.ron").unwrap();
        area.objects[0].walkable = true;
        area.objects[0].dynamic = true;
        assert!(area.validate("test").is_err());
        area.objects[0].dynamic = false;
        area.objects[2].size = [4.0, 1.0, 4.0];
        area.objects[2].walkable = true;
        assert!(area.validate("test").is_err());
    }
}
