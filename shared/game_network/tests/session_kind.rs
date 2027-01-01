use game_network::{Connectivity, NetworkSession, NetworkState, SessionKind};
use std::time::{Duration, Instant};

#[test]
fn a_snowmobile_client_cannot_join_a_courtyard_lobby() {
    let host = NetworkSession::host_for(SessionKind::Courtyard, Connectivity::DirectOnly).unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let invitation = loop {
        if let Ok(code) = host.invite_code() {
            break code;
        }
        assert!(Instant::now() < deadline, "host did not start");
        std::thread::sleep(Duration::from_millis(20));
    };
    let guest = NetworkSession::join_for(
        SessionKind::Snowmobile,
        &invitation,
        Connectivity::DirectOnly,
    )
    .unwrap();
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
