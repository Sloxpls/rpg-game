use bevy::prelude::*;
use game_camera::{CameraTarget, FollowCamera};
use game_core::{ExternalMotion, Player, PreparePlayer, SpawnPlayer, SteerPlayer};
use game_player::{PlaceSnowmobiles, RemotePlayer, Snowmobile};
use game_world::{Phase, SnowmobileStart};

/// Session identity on the app side of the network worker.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub struct SessionPlayer(pub u64);

#[derive(Resource)]
pub struct NetworkPlay {
    pub local_id: u64,
    pub authoritative: bool,
}

pub struct SandboxPlayerPlugin;

impl Plugin for SandboxPlayerPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(Update, PreparePlayer.after(SpawnPlayer).before(SteerPlayer))
            .configure_sets(PostUpdate, FollowCamera.after(PlaceSnowmobiles))
            .add_systems(Update, prepare_local_player.in_set(PreparePlayer));
    }
}

type NewLocalPlayer = (Added<Player>, Without<RemotePlayer>);

fn prepare_local_player(
    mut commands: Commands,
    start: Query<(), With<SnowmobileStart>>,
    new_players: Query<(Entity, &Transform), NewLocalPlayer>,
    network: Option<Res<NetworkPlay>>,
) {
    for (player, pose) in &new_players {
        let mut entity = commands.entity(player);
        entity.insert((DespawnOnExit(Phase::Sandbox), CameraTarget));
        if let Some(network) = &network {
            entity.insert(SessionPlayer(network.local_id));
            if !network.authoritative {
                // The host supplies the pose and the machines.
                entity.insert(ExternalMotion);
                continue;
            }
        }
        if !start.is_empty() {
            commands.spawn((
                Snowmobile::ridden_by(player),
                *pose,
                DespawnOnExit(Phase::Sandbox),
            ));
        }
    }
}
