//! Ordered, lossless messages next to the datagrams. The host publishes one shared state and
//! guests send commands. Each direction uses its own QUIC stream, so a large state never
//! delays poses and a slow guest never delays the others.
use crate::{PlayerId, gameplay::GameState};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use std::sync::{Arc, Mutex};
use tokio::sync::{mpsc, watch};

/// Largest shared state the host can publish.
pub const MAX_SHARED_STATE: usize = 64 * 1024;
/// Largest single command a guest can send.
pub const MAX_COMMAND: usize = 1024;
/// A full queue pauses reading from the sender instead of dropping commands.
const QUEUE: usize = 64;

/// The frame loop's ends of the channels.
pub(crate) struct Handle {
    /// Written by the game on the host and by the network worker on a guest.
    pub shared: watch::Sender<Arc<[u8]>>,
    pub outgoing: mpsc::Sender<Vec<u8>>,
    pub incoming: Mutex<mpsc::Receiver<(PlayerId, Vec<u8>)>>,
}

/// The network worker's ends of the channels.
pub(crate) struct Worker {
    pub shared: watch::Sender<Arc<[u8]>>,
    pub outgoing: mpsc::Receiver<Vec<u8>>,
    pub incoming: mpsc::Sender<(PlayerId, Vec<u8>)>,
}

pub(crate) fn channels() -> (Handle, Worker) {
    let shared = watch::Sender::new(Arc::from([]));
    let (outgoing, outgoing_worker) = mpsc::channel(QUEUE);
    let (incoming_worker, incoming) = mpsc::channel(QUEUE);
    (
        Handle {
            shared: shared.clone(),
            outgoing,
            incoming: Mutex::new(incoming),
        },
        Worker {
            shared,
            outgoing: outgoing_worker,
            incoming: incoming_worker,
        },
    )
}

async fn write(stream: &mut SendStream, message: &[u8]) -> Option<()> {
    let length = u32::try_from(message.len()).ok()?;
    stream.write_all(&length.to_le_bytes()).await.ok()?;
    stream.write_all(message).await.ok()
}

/// Returns None when the stream ends or announces more than `limit` bytes.
async fn read(stream: &mut RecvStream, limit: usize) -> Option<Vec<u8>> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).await.ok()?;
    let length = usize::try_from(u32::from_le_bytes(length)).ok()?;
    if length > limit {
        return None;
    }
    let mut message = vec![0; length];
    stream.read_exact(&mut message).await.ok()?;
    Some(message)
}

async fn hold(game: &Mutex<GameState>) {
    let delay = game.lock().unwrap().receive_delay;
    if !delay.is_zero() {
        tokio::time::sleep(delay).await;
    }
}

// Each loop below owns its stream and runs until the connection or session ends. Reads are not
// cancel-safe, so poll these futures to completion rather than recreating them in a select loop.

/// Send the current state at once, then every change. A slow guest skips to the newest state.
pub(crate) async fn publish_state(
    connection: &Connection,
    mut shared: watch::Receiver<Arc<[u8]>>,
) -> Option<()> {
    let mut stream = connection.open_uni().await.ok()?;
    loop {
        let state = shared.borrow_and_update().clone();
        write(&mut stream, &state).await?;
        shared.changed().await.ok()?;
    }
}

pub(crate) async fn receive_state(
    connection: &Connection,
    shared: &watch::Sender<Arc<[u8]>>,
    game: &Mutex<GameState>,
) -> Option<()> {
    let mut stream = connection.accept_uni().await.ok()?;
    loop {
        let state = read(&mut stream, MAX_SHARED_STATE).await?;
        hold(game).await;
        shared.send_replace(state.into());
    }
}

pub(crate) async fn send_commands(
    connection: &Connection,
    commands: &mut mpsc::Receiver<Vec<u8>>,
) -> Option<()> {
    let mut stream = connection.open_uni().await.ok()?;
    loop {
        write(&mut stream, &commands.recv().await?).await?;
    }
}

/// The player ID comes from the authenticated connection, never from the message.
pub(crate) async fn receive_commands(
    connection: &Connection,
    id: PlayerId,
    commands: &mpsc::Sender<(PlayerId, Vec<u8>)>,
    game: &Mutex<GameState>,
) -> Option<()> {
    let mut stream = connection.accept_uni().await.ok()?;
    loop {
        let command = read(&mut stream, MAX_COMMAND).await?;
        hold(game).await;
        commands.send((id, command)).await.ok()?;
    }
}
