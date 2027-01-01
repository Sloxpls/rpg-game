use bevy::prelude::*;
use game_core::MotionRequest;
use game_player::Snowmobile;

// Keep the skis and rear track clear of walls in the direction of travel.
// The regular capsule sweep still owns ground contact, sliding and slopes.
pub fn sled_clearance(
    scene: game_physics::SceneQuery,
    machines: Query<&Snowmobile>,
    mut riders: Query<(&Transform, &mut MotionRequest)>,
) {
    for rider in machines.iter().filter_map(|sled| sled.rider) {
        let Ok((pose, mut request)) = riders.get_mut(rider) else {
            continue;
        };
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
