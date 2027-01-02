use bevy::prelude::*;
use game_core::{
    BodyKind, BoxSize, SurfaceMaterial, Walkable, read_ron,
    terrain::{HeightMap, Layer, Layers, Terrain},
    valid_id,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    id: String,
    #[serde(default)]
    terrain: Option<Ground>,
    objects: Vec<Object>,
}

/// Ground from a height map in `content/terrain`, with its middle at the origin.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ground {
    map: String,
    material: String,
    /// Painted over the material, the last one on top.
    #[serde(default)]
    layers: Vec<Layer>,
    #[serde(skip)]
    loaded: Option<(Arc<HeightMap>, Layers)>,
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
            terrain: None,
            objects: vec![],
        }
    }

    pub fn load(id: &str) -> Result<Self, String> {
        if !valid_id(id) {
            return Err(format!("Invalid area ID: {id}"));
        }
        let mut area: Self = read_ron(&format!("content/areas/{id}.ron"))?;
        area.validate(id)?;
        if let Some(ground) = &mut area.terrain {
            let map = HeightMap::load(&format!("content/terrain/{}.ron", ground.map))?;
            let layers = Layers::load(&map, &ground.layers, "content/terrain")
                .map_err(|e| format!("Area {id}: {e}"))?;
            ground.loaded = Some((Arc::new(map), layers));
        }
        Ok(area)
    }

    fn validate(&self, id: &str) -> Result<(), String> {
        if self.id != id || (self.objects.is_empty() && self.terrain.is_none()) {
            return Err(format!("Area {id}: ID mismatch or empty object list"));
        }
        if let Some(ground) = &self.terrain
            && !(valid_id(&ground.map) && valid_id(&ground.material))
        {
            return Err(format!("Area {id}: invalid terrain or material ID"));
        }
        let walkable = self.objects.iter().filter(|o| o.walkable).count();
        if walkable + usize::from(self.terrain.is_some()) > 1 {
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
    if let Some(ground) = &area.terrain
        && let Some((map, layers)) = &ground.loaded
    {
        let size = map.size();
        let mut terrain = commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Terrain(map.clone()),
            SurfaceMaterial(ground.material.clone()),
            Transform::from_xyz(-size.x / 2., 0., -size.y / 2.),
        ));
        if !layers.materials.is_empty() {
            terrain.insert(layers.clone());
        }
        // Where players start and how far they can walk.
        let level = map.height(size / 2.).unwrap_or_default();
        commands.spawn((
            DespawnOnExit(Phase::Sandbox),
            Walkable,
            Transform::from_xyz(0., level, 0.),
            BoxSize(Vec3::new(size.x, 0., size.y)),
        ));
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
    fn terrain_is_checked_and_gives_the_only_start() {
        let mut area: Area = read_ron("../../content/areas/hills.ron").unwrap();
        assert!(area.validate("hills").is_ok());
        let meadow: Area = read_ron("../../content/areas/meadow.ron").unwrap();
        area.objects = meadow.objects;
        assert!(area.validate("hills").is_err());
        area.objects.clear();
        area.terrain.as_mut().unwrap().map = "../hills".into();
        assert!(area.validate("hills").is_err());
        area.terrain = None;
        assert!(area.validate("hills").is_err());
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
