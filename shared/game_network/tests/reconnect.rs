//! A guest whose connection breaks gets its own place back. Nobody else does.
use game_network::{
    Connectivity, HOST_ID, NetworkSession, NetworkState, PlayerInput, PlayerPose, SessionProtocol,
};
use std::time::{Duration, Instant};

const PROTOCOL: SessionProtocol = SessionProtocol::new("network-test/reconnect/1");

#[track_caller]
fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn connected(session: &NetworkSession) -> bool {
    matches!(session.state(), NetworkState::GuestConnected(_))
}

fn pair() -> (NetworkSession, NetworkSession, String) {
    let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
    until("hosting", || host.invite_code().is_ok());
    let code = host.invite_code().unwrap();
    let guest = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
    until("joining", || {
        connected(&guest) && guest.lobby().players.len() == 2
    });
    assert!(host.start_game());
    (host, guest, code)
}

fn stand_at(host: &NetworkSession, x: f32) {
    let pose = PlayerPose {
        id: HOST_ID,
        position: [x, 0., 0.],
        rotation: [0., 0., 0., 1.],
        crouched: false,
    };
    host.set_poses(vec![pose]);
}

#[test]
fn a_lost_guest_returns_to_the_same_place_and_everything_flows_again() {
    let (host, guest, _) = pair();
    let id = guest.lobby().local_id;
    for (round, noticed) in [(1, true), (2, false), (3, true)] {
        guest.cut_connection(noticed, Duration::from_millis(400));
        until("losing the connection", || {
            guest.state() == NetworkState::Reconnecting
        });
        // The host keeps the place, whether or not it has heard of it.
        for _ in 0..30 {
            assert_eq!(host.lobby().players, [HOST_ID, id]);
            std::thread::sleep(Duration::from_millis(5));
        }
        until("coming back", || {
            connected(&guest) && host.reconnections(id) == round
        });
        assert_eq!(guest.reconnections(id), round);
        assert_eq!(guest.lobby().local_id, id);
        assert_eq!(host.lobby().players, [HOST_ID, id]);
        // Poses, state, messages, input and commands all work again, each once.
        let mark = round as u8;
        stand_at(&host, round as f32);
        assert!(host.set_shared_state(vec![mark; 3]));
        until("poses and state", || {
            let poses = guest.world_snapshot().poses;
            poses.first().is_some_and(|p| p.position[0] == round as f32)
                && *guest.shared_state() == [mark; 3]
        });
        assert!(host.send_message(id, vec![mark]) && guest.send_command(vec![mark]));
        let (mut messages, mut commands) = (vec![], vec![]);
        until("messages and input", || {
            guest.set_input(PlayerInput {
                drive: 0.25 * round as f32,
                ..Default::default()
            });
            messages.extend(guest.take_messages());
            commands.extend(host.take_commands());
            let driven = host.remote_inputs()[0].1.drive == 0.25 * round as f32;
            !messages.is_empty() && !commands.is_empty() && driven
        });
        assert_eq!(
            (messages, commands),
            (vec![vec![mark]], vec![(id, vec![mark])])
        );
    }
    guest.stop_and_join().unwrap();
    // Leaving on purpose frees the place at once.
    until("leaving", || host.lobby().players == [HOST_ID]);
    host.stop_and_join().unwrap();
}

#[test]
fn a_host_that_quits_ends_the_session_at_once() {
    let (host, guest, _) = pair();
    let quit = Instant::now();
    host.stop_and_join().unwrap();
    until("the end", || guest.state() == NetworkState::Disconnected);
    assert!(quit.elapsed() < Duration::from_secs(4));
    guest.stop_and_join().unwrap();
}

#[test]
fn starting_over_with_an_invitation_replaces_the_lost_place() {
    let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
    until("hosting", || host.invite_code().is_ok());
    let code = host.invite_code().unwrap();
    let key = std::env::temp_dir().join(format!("reconnect-{}.key", std::process::id()));
    let join = || {
        let (way, key) = (Connectivity::DirectOnly, key.clone());
        NetworkSession::join_with_profile(PROTOCOL, &code, way, key).unwrap()
    };
    let guest = join();
    until("joining", || connected(&guest));
    let id = guest.lobby().local_id;
    guest.cut_connection(true, Duration::from_secs(30));
    until("losing the connection", || {
        guest.state() == NetworkState::Reconnecting
    });
    let again = join();
    until("joining again", || {
        connected(&again) || matches!(again.state(), NetworkState::Failed(_))
    });
    let new = again.lobby().local_id;
    assert!(new > id);
    assert_eq!(host.lobby().players, [HOST_ID, new]);
    for session in [guest, again, host] {
        session.stop_and_join().unwrap();
    }
    std::fs::remove_file(key).unwrap();
}
