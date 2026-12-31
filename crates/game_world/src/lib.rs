use bevy::prelude::*;
use game_core::{Block, Phase, read_ron, valid_id};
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
}

impl Area {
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
        for (i, obj) in self.objects.iter().enumerate() {
            if !valid_id(&obj.material)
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

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Phase>()
            .add_systems(Startup, spawn_area)
            .add_systems(OnExit(Phase::Sandbox), unload);
    }
}

#[derive(Component)]
struct AreaMember;

fn spawn_area(mut commands: Commands, area: Res<Area>, mut next: ResMut<NextState<Phase>>) {
    info!("Loading area {}", area.id);
    for obj in &area.objects {
        commands.spawn((
            AreaMember,
            Transform::from_translation(obj.center.into()),
            Block {
                size: obj.size.into(),
                material: obj.material.clone(),
                dynamic: obj.dynamic,
            },
        ));
    }
    next.set(Phase::Sandbox);
}

fn unload(mut commands: Commands, members: Query<Entity, With<AreaMember>>) {
    for entity in &members {
        commands.entity(entity).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_geometry() {
        let mut area: Area = read_ron("../../content/areas/test.ron").unwrap();
        assert!(area.validate("test").is_ok());
        area.objects[0].size[0] = 0.0;
        assert!(area.validate("test").is_err());
    }
}
