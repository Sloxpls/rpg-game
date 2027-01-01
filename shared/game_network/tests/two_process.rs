use game_network::{
    Connectivity, HOST_ID, NetworkSession, NetworkState, PathKind, PlayerInput, PlayerPose,
    SessionProtocol,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const PROTOCOL: SessionProtocol = SessionProtocol::new("network-test/session/1");

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !condition() {
        assert!(Instant::now() < deadline, "network test timed out");
        thread::sleep(Duration::from_millis(20));
    }
}

fn wait_state(session: &NetworkSession, is_ready: impl Fn(NetworkState) -> bool) {
    wait_until(|| {
        let state = session.state();
        assert!(!matches!(state, NetworkState::Failed(_)), "{state:?}");
        is_ready(state)
    });
}

struct TestDir(PathBuf);
impl Drop for TestDir {
    fn drop(&mut self) {
        for file in [
            "invite",
            "invite.tmp",
            "guest-connected",
            "host-connected",
            "stop",
        ] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

impl Process {
    fn spawn(role: &str, dir: &Path, relay: bool) -> Self {
        Self(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "endpoint_child", "--nocapture"])
                .env("RPG_NETWORK_TEST_ROLE", role)
                .env("RPG_NETWORK_TEST_DIR", dir)
                .env("RPG_NETWORK_TEST_RELAY", if relay { "1" } else { "0" })
                .spawn()
                .unwrap(),
        )
    }

    fn assert_success(&mut self) {
        wait_until(|| match self.0.try_wait().unwrap() {
            Some(status) => {
                assert!(status.success(), "child failed: {status}");
                true
            }
            None => false,
        });
    }
}

#[test]
fn direct_connection_between_two_processes_and_host_shutdown() {
    two_processes(false);
}

#[test]
#[ignore = "requires access to public Iroh relay infrastructure"]
fn forced_relay_between_two_processes_and_host_shutdown() {
    two_processes(true);
}

fn two_processes(relay: bool) {
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        TestDir(std::env::temp_dir().join(format!("rpg-network-{}-{id}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    let mut host = Process::spawn("host", &dir.0, relay);
    let code_path = dir.0.join("invite");
    wait_until(|| {
        assert!(
            host.0.try_wait().unwrap().is_none(),
            "host exited before publishing invite"
        );
        code_path.is_file()
    });
    let mut guest = Process::spawn("guest", &dir.0, relay);
    wait_until(|| {
        assert!(
            host.0.try_wait().unwrap().is_none(),
            "host exited before connecting"
        );
        assert!(
            guest.0.try_wait().unwrap().is_none(),
            "guest exited before connecting"
        );
        dir.0.join("guest-connected").is_file() && dir.0.join("host-connected").is_file()
    });
    fs::write(dir.0.join("stop"), []).unwrap();
    host.assert_success();
    guest.assert_success();
}

// The same test executable is used as a host or guest process. The ordinary
// test runner also calls this function without a role, in which case it returns.
#[test]
fn endpoint_child() {
    let Ok(role) = std::env::var("RPG_NETWORK_TEST_ROLE") else {
        return;
    };
    let path = PathBuf::from(std::env::var_os("RPG_NETWORK_TEST_DIR").unwrap());
    let relay = std::env::var("RPG_NETWORK_TEST_RELAY").as_deref() == Ok("1");
    let (connectivity, expected_path) = if relay {
        (Connectivity::RelayOnly, PathKind::Relay)
    } else {
        (Connectivity::DirectOnly, PathKind::Direct)
    };
    if role == "host" {
        let session = NetworkSession::host(PROTOCOL, connectivity).unwrap();
        wait_state(&session, |state| {
            state == NetworkState::Hosting { relay_ready: relay }
        });
        let code = session.invite_code().unwrap();
        // Never print or pass the bearer token on a command line.
        fs::write(path.join("invite.tmp"), code).unwrap();
        fs::rename(path.join("invite.tmp"), path.join("invite")).unwrap();
        wait_state(&session, |state| {
            state == NetworkState::HostConnected(expected_path)
        });
        assert!(session.start_game());
        wait_until(|| {
            session
                .remote_inputs()
                .iter()
                .any(|(_, input)| input.drive == 1.)
        });
        let id = session.lobby().players[1];
        session.set_poses(vec![PlayerPose {
            id,
            position: [1., 2., 3.],
            rotation: [0., 0., 0., 1.],
            crouched: false,
        }]);
        fs::write(path.join("host-connected"), []).unwrap();
        wait_until(|| path.join("stop").is_file());
        session.stop_and_join().unwrap();
    } else {
        assert_eq!(role, "guest");
        let code = fs::read_to_string(path.join("invite")).unwrap();
        let session = NetworkSession::join(PROTOCOL, &code, connectivity).unwrap();
        wait_state(&session, |state| {
            state == NetworkState::GuestConnected(expected_path)
        });
        wait_until(|| {
            session.set_input(PlayerInput {
                drive: 1.,
                ..Default::default()
            });
            session.lobby().started
                && session.world_snapshot().poses.iter().any(|pose| {
                    pose.id == session.lobby().local_id && pose.position == [1., 2., 3.]
                })
        });
        fs::write(path.join("guest-connected"), []).unwrap();
        wait_state(&session, |state| state == NetworkState::Disconnected);
        session.stop_and_join().unwrap();
    }
}

#[test]
fn full_private_lobby_departure_and_late_join() {
    use game_network::{CAPACITY, NetworkError, player_name};
    let host = NetworkSession::host(PROTOCOL, Connectivity::DirectOnly).unwrap();
    wait_state(&host, |s| matches!(s, NetworkState::Hosting { .. }));
    let code = host.invite_code().unwrap();
    let mut guests = Vec::new();
    for _ in 1..CAPACITY {
        let guest = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
        wait_state(&guest, |s| matches!(s, NetworkState::GuestConnected(_)));
        guests.push(guest);
    }
    wait_until(|| {
        host.lobby().players.len() == CAPACITY
            && guests.iter().all(|g| g.lobby().players.len() == CAPACITY)
    });
    let players = host.lobby().players;
    assert_eq!(players[0], HOST_ID);
    let mut names: Vec<_> = players.iter().map(|&id| player_name(id)).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), CAPACITY);
    let rejected = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
    wait_until(|| rejected.state() == NetworkState::Failed(NetworkError::Full));
    let departed = guests.pop().unwrap();
    let old_id = departed.lobby().local_id;
    departed.stop_and_join().unwrap();
    wait_until(|| host.lobby().players.len() == CAPACITY - 1);
    assert!(host.start_game());
    let existing_pose = PlayerPose {
        id: HOST_ID,
        position: [5., 1., -8.],
        rotation: [0., 0., 0., 1.],
        crouched: true,
    };
    host.set_poses(vec![existing_pose]);
    let late = NetworkSession::join(PROTOCOL, &code, Connectivity::DirectOnly).unwrap();
    wait_state(&late, |s| matches!(s, NetworkState::GuestConnected(_)));
    wait_until(|| late.lobby().started && late.lobby().players.len() == CAPACITY);
    wait_until(|| late.world_snapshot().poses == vec![existing_pose]);
    assert!(late.lobby().local_id > old_id);
    assert!(!late.lobby().players.contains(&old_id));
    assert!(!late.start_game());
    host.stop_and_join().unwrap();
    wait_state(&late, |s| s == NetworkState::Disconnected);
}
