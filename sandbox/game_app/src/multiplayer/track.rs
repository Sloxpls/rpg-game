//! Between Winter Valley's snowmobiles and the poses that travel over the network.
use bevy::prelude::*;
use game_network::VehiclePose;
use game_player::Snowmobile;
pub(super) use game_sessions::playback::{Track, transform};

pub(super) fn measure(pose: &Transform, sled: &Snowmobile, time: f64) -> VehiclePose {
    VehiclePose {
        time,
        position: pose.translation.to_array(),
        rotation: pose.rotation.to_array(),
        steer: sled.ski_angle,
        reverse: sled.reverse,
        grounded: sled.grounded,
    }
}

pub(super) fn play(
    time: Res<Time>,
    mut machines: Query<(&mut Transform, &mut Snowmobile, &mut Track)>,
) {
    for (mut shown, mut sled, mut track) in &mut machines {
        let pose = track.advance(time.delta_secs());
        *shown = transform(&pose);
        sled.ski_angle = pose.steer;
        sled.reverse = pose.reverse;
        sled.grounded = pose.grounded;
        (sled.speed, sled.slip, sled.skis) = default();
        // Poses do not carry the sinking. Show the spray of ordinary snow.
        sled.sink = 0.06;
    }
}
