//! Ordered, lossless messages next to the datagrams. The host publishes one shared state and
//! sends messages to single guests. Guests send commands. Each kind uses its own QUIC stream, so
//! a large state never delays poses and a slow guest never delays the others.
use crate::{PlayerId, gameplay::GameState};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tokio::sync::{mpsc, watch};

/// Largest shared state the host can publish.
pub const MAX_SHARED_STATE: usize = 64 * 1024;
/// Largest single command a guest can send.
pub const MAX_COMMAND: usize = 1024;
/// Largest single message the host can send to a guest.
pub const MAX_MESSAGE: usize = 16 * 1024;
/// A full queue pauses reading from the sender instead of dropping commands.
const QUEUE: usize = 64;

/// The host's queue to each connected guest.
pub(crate) type Outboxes = Arc<Mutex<BTreeMap<PlayerId, mpsc::Sender<Vec<u8>>>>>;

/// The frame loop's ends of the channels.
pub(crate) struct Handle {
    /// Written by the game on the host and by the network worker on a guest.
    pub shared: watch::Sender<Arc<[u8]>>,
    pub outgoing: mpsc::Sender<Vec<u8>>,
    pub incoming: Mutex<mpsc::Receiver<(PlayerId, Vec<u8>)>>,
    /// Used by the host.
    pub outboxes: Outboxes,
    /// Used by a guest.
    pub messages: Mutex<mpsc::Receiver<Vec<u8>>>,
}

/// The network worker's ends of the channels.
pub(crate) struct Worker {
    pub shared: watch::Sender<Arc<[u8]>>,
    pub outgoing: mpsc::Receiver<Vec<u8>>,
    pub incoming: mpsc::Sender<(PlayerId, Vec<u8>)>,
    pub outboxes: Outboxes,
    pub messages: mpsc::Sender<Vec<u8>>,
}

pub(crate) fn channels() -> (Handle, Worker) {
    let shared = watch::Sender::new(Arc::from([]));
    let (outgoing, outgoing_worker) = mpsc::channel(QUEUE);
    let (incoming_worker, incoming) = mpsc::channel(QUEUE);
    let (messages_worker, messages) = mpsc::channel(QUEUE);
    let outboxes = Outboxes::default();
    (
        Handle {
            shared: shared.clone(),
            outgoing,
            incoming: Mutex::new(incoming),
            outboxes: outboxes.clone(),
            messages: Mutex::new(messages),
        },
        Worker {
            shared,
            outgoing: outgoing_worker,
            incoming: incoming_worker,
            outboxes,
            messages: messages_worker,
        },
    )
}

/// Open the queue to a guest that just joined.
pub(crate) fn outbox(outboxes: &Outboxes, id: PlayerId) -> mpsc::Receiver<Vec<u8>> {
    let (sender, receiver) = mpsc::channel(QUEUE);
    outboxes.lock().unwrap().insert(id, sender);
    receiver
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
/// Queued messages travel next to it and are never skipped.
pub(crate) async fn publish(
    connection: &Connection,
    mut shared: watch::Receiver<Arc<[u8]>>,
    mut messages: mpsc::Receiver<Vec<u8>>,
) -> Option<()> {
    // The guest tells the streams apart by the order they were opened in.
    let mut states = connection.open_uni().await.ok()?;
    let mut stream = connection.open_uni().await.ok()?;
    let publish_state = async {
        loop {
            let state = shared.borrow_and_update().clone();
            write(&mut states, &state).await?;
            shared.changed().await.ok()?;
        }
    };
    let send_messages = async {
        loop {
            write(&mut stream, &messages.recv().await?).await?;
        }
    };
    tokio::select! {
        end = publish_state => end,
        end = send_messages => end,
    }
}

pub(crate) async fn receive(
    connection: &Connection,
    shared: &watch::Sender<Arc<[u8]>>,
    messages: &mpsc::Sender<Vec<u8>>,
    game: &Mutex<GameState>,
) -> Option<()> {
    let mut states = connection.accept_uni().await.ok()?;
    let receive_state = async {
        loop {
            let state = read(&mut states, MAX_SHARED_STATE).await?;
            hold(game).await;
            shared.send_replace(state.into());
        }
    };
    let receive_messages = async {
        let mut stream = connection.accept_uni().await.ok()?;
        loop {
            let message = read(&mut stream, MAX_MESSAGE).await?;
            hold(game).await;
            messages.send(message).await.ok()?;
        }
    };
    tokio::select! {
        end = receive_state => end,
        end = receive_messages => end,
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
