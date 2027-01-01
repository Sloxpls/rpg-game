use bevy::prelude::*;
use game_core::{MotionRequest, NetworkPlay, Player, RemotePlayer, SpawnPlayer, SteerPlayer};
use game_player::Snowmobile;
use game_world::SnowmobileStart;

pub struct MountedSpawnPlugin;

impl Plugin for MountedSpawnPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            mount_at_spawn.after(SpawnPlayer).before(SteerPlayer),
        );
    }
}

fn mount_at_spawn(
    mut commands: Commands,
    start: Query<(), With<SnowmobileStart>>,
    new_players: Query<Entity, (Added<Player>, Without<RemotePlayer>)>,
    network: Option<Res<NetworkPlay>>,
) {
    if network.is_none() && !start.is_empty() {
        for player in &new_players {
            commands.entity(player).insert(Snowmobile::default());
        }
    }
}

// Keep the skis and rear track clear of walls in the direction of travel.
// The regular capsule sweep still owns ground contact, sliding and slopes.
pub fn sled_clearance(
    scene: game_physics::SceneQuery,
    mut riders: Query<(&Transform, &Snowmobile, &mut MotionRequest)>,
) {
    for (pose, sled, mut request) in &mut riders {
        if sled.parked.is_some() {
            continue;
        }
        let delta = request.displacement;
        let Ok(dir) = Dir3::new(Vec3::new(delta.x, 0., delta.y)) else {
            continue;
        };
        let alignment = pose.forward().dot(*dir);
        let reach = 0.6 + if alignment >= 0. { 1.15 } else { 0.55 } * alignment.abs();
        let radius = 0.25;
        let length = delta.length();
        if let Some(hit) = scene.sphere(
            pose.translation + Vec3::Y * 1.1,
            dir,
            length + reach - radius,
            radius,
        ) {
            request.displacement *= ((hit.distance + radius - reach) / length).clamp(0., 1.);
        }
    }
}
