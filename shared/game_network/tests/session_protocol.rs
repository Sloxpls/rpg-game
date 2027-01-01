use game_network::{Connectivity, NetworkSession, NetworkState, SessionProtocol};
use std::time::{Duration, Instant};

const FIRST: SessionProtocol = SessionProtocol::new("first-game/session/1");
const SECOND: SessionProtocol = SessionProtocol::new("second-game/session/1");

#[test]
fn a_client_cannot_join_the_lobby_of_another_game() {
    let host = NetworkSession::host(FIRST, Connectivity::DirectOnly).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let invitation = loop {
        if let Ok(code) = host.invite_code() {
            break code;
        }
        assert!(Instant::now() < deadline, "host did not start");
        std::thread::sleep(Duration::from_millis(20));
    };
    let guest = NetworkSession::join(SECOND, &invitation, Connectivity::DirectOnly).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match guest.state() {
            NetworkState::Failed(_) => break,
            NetworkState::GuestConnected(_) => panic!("a different game unexpectedly joined"),
            _ => {}
        }
        assert!(Instant::now() < deadline, "wrong game was not rejected");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(host.lobby().players.len(), 1);
    guest.stop_and_join().unwrap();
    host.stop_and_join().unwrap();
}
