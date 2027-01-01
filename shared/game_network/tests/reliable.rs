//! State and commands that must arrive, exercised over real local connections.
use game_network::{
    Connectivity, HOST_ID, MAX_COMMAND, MAX_MESSAGE, MAX_SHARED_STATE, NetworkSession,
    NetworkState, PlayerPose, SessionProtocol,
};
use std::time::{Duration, Instant};

const PROTOCOL: SessionProtocol = SessionProtocol::new("network-test/reliable/2");

fn until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !condition() {
        assert!(Instant::now() < deadline, "network test timed out");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn host() -> (NetworkSession, String) {
    let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
    until(|| host.invite_code().is_ok());
    let code = host.invite_code().unwrap();
    (host, code)
}

fn join(code: &str) -> NetworkSession {
    let guest = NetworkSession::join(PROTOCOL, code, Connectivity::DirectOnly).unwrap();
    until(|| matches!(guest.state(), NetworkState::GuestConnected(_)));
    guest
}

#[test]
fn large_state_reaches_current_and_late_guests_alongside_poses() {
    let (host, code) = host();
    let first = join(&code);
    assert!(first.shared_state().is_empty());
    let pattern =
        |salt: usize, len: usize| -> Vec<u8> { (0..len).map(|i| (i * 31 + salt) as u8).collect() };
    for (salt, len) in [(1, 641), (2, MAX_SHARED_STATE), (3, 5)] {
        let state = pattern(salt, len);
        assert!(host.set_shared_state(state.clone()));
        until(|| *first.shared_state() == *state);
    }
    // An oversized state is refused and the previous one stays in place.
    assert!(!host.set_shared_state(vec![0; MAX_SHARED_STATE + 1]));
    assert_eq!(*host.shared_state(), *pattern(3, 5));

    let latest = pattern(4, 40_000);
    assert!(host.set_shared_state(latest.clone()));
    let late = join(&code);
    until(|| *late.shared_state() == *latest && *first.shared_state() == *latest);

    assert!(host.start_game());
    let pose = PlayerPose {
        id: HOST_ID,
        position: [4., 5., 6.],
        rotation: [0., 0., 0., 1.],
        crouched: false,
    };
    host.set_poses(vec![pose]);
    until(|| {
        [&first, &late]
            .iter()
            .all(|g| g.world_snapshot().poses == [pose])
    });
    assert!(!first.set_shared_state(vec![1]));
}

#[test]
fn messages_reach_only_their_guest_once_and_in_order() {
    let (host, code) = host();
    let guests = [join(&code), join(&code)];
    until(|| guests.iter().all(|g| g.lobby().players.len() == 3));
    let ids = guests.each_ref().map(|g| g.lobby().local_id);
    assert!(!host.send_message(99, vec![1]));
    assert!(!host.send_message(ids[0], vec![0; MAX_MESSAGE + 1]));
    assert!(!guests[0].send_message(ids[1], vec![1]));
    const COUNT: u32 = 200;
    let mut received = [vec![], vec![]];
    for n in 0..COUNT {
        for (i, id) in ids.into_iter().enumerate() {
            let mut message = n.to_le_bytes().to_vec();
            message.resize(MAX_MESSAGE, i as u8);
            // The first guest does not read until the end, which must not delay the second.
            until(|| {
                received[1].extend(guests[1].take_messages());
                (i == 0 && n >= 40) || host.send_message(id, message.clone())
            });
        }
    }
    until(|| {
        for (guest, received) in guests.iter().zip(&mut received) {
            received.extend(guest.take_messages());
        }
        received[0].len() >= 40 && received[1].len() >= COUNT as usize
    });
    for (i, received) in received.iter().enumerate() {
        assert!(
            received
                .iter()
                .all(|m| m[4..].iter().all(|&b| b == i as u8))
        );
        let order = received
            .iter()
            .map(|m| u32::from_le_bytes(m[..4].try_into().unwrap()));
        assert!(order.eq(0..[40, COUNT][i]));
    }
    // A guest that left no longer has a queue.
    let [first, second] = guests;
    first.stop_and_join().unwrap();
    until(|| second.lobby().players.len() == 2);
    assert!(!host.send_message(ids[0], vec![1]));
}

#[test]
fn commands_arrive_once_in_order_with_the_authenticated_sender() {
    let (host, code) = host();
    let guests = [join(&code), join(&code)];
    until(|| guests.iter().all(|g| g.lobby().players.len() == 3));
    assert!(!host.send_command(vec![1]));
    assert!(!guests[0].send_command(vec![0; MAX_COMMAND + 1]));
    const COUNT: u32 = 300;
    let mut received = Vec::new();
    for n in 0..COUNT {
        for guest in &guests {
            let mut command = n.to_le_bytes().to_vec();
            command.resize(if n == 0 { MAX_COMMAND } else { 4 }, 7);
            // The queue is bounded, so the host has to keep draining it.
            until(|| {
                received.extend(host.take_commands());
                guest.send_command(command.clone())
            });
        }
    }
    until(|| {
        received.extend(host.take_commands());
        received.len() >= 2 * COUNT as usize
    });
    for guest in &guests {
        let id = guest.lobby().local_id;
        let order: Vec<_> = received
            .iter()
            .filter(|(sender, _)| *sender == id)
            .map(|(_, command)| u32::from_le_bytes(command[..4].try_into().unwrap()))
            .collect();
        assert_eq!(order, (0..COUNT).collect::<Vec<_>>());
    }
    assert!(host.take_commands().is_empty());
}
