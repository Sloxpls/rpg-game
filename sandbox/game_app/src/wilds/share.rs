//! Reliable world messages for pressed snow, the sky clock and weather.
use super::{
    save::{read_quad, write_quad},
    sky::SkyClock,
    trail::{Field, Stroke, Trails},
    weather::Weather,
};
use crate::{
    menu::Selection,
    multiplayer::{SNOW, SnowCommands},
};
use bevy::{prelude::*, time::Real};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use game_app::actors::{NetworkPlay, SessionPlayer};
use game_network::{MAX_COMMAND, MAX_MESSAGE, NetworkSession};
use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

/// Seconds between messages, as often as poses.
const TICK: f32 = 0.05;
/// Other players' machines are shown this much late, and so are their tracks.
const DELAY: f32 = 0.1;
/// How far from its player a stroke can be, in metres. Covers a slow connection at full speed.
const REACH: f32 = 60.;
/// Quads per message. Limits a newcomer to roughly 100 kB per second.
const BATCH: usize = 16;
/// A guest this many strokes behind gets whole quads instead.
const BACKLOG: usize = 4000;
/// The newest strokes always travel as strokes, since quads may not include them yet.
const RECENT: usize = 1000;

// Snow messages carry the world seed after their tag.
const STROKES: u8 = 1;
const QUADS: u8 = 2;
const HEAD: usize = 5;
const RESET: u8 = 5;
const GENERATION_BYTES: usize = size_of::<u64>();

const CLOCK: u8 = 3;
const WEATHER: u8 = 4;
const CLOCK_INTERVAL: Duration = Duration::from_secs(1);

/// What one guest has not received yet.
struct Feed {
    id: u64,
    /// Messages can be lost with a connection, so everyone who comes back gets a new feed.
    connection: u32,
    strokes: Vec<Stroke>,
    /// The next one is last.
    quads: Vec<IVec2>,
    clock_update: Option<(u64, Duration)>,
    weather_revision: Option<u64>,
    snow_generation: u64,
}

#[derive(Resource, Default)]
pub struct Exchange {
    clock: f32,
    now: f32,
    blizzard: bool,
    /// The host's list of guests.
    feeds: Vec<Feed>,
    /// Strokes from others, waiting for the machine to arrive in the picture.
    arrivals: VecDeque<(f32, Vec<Stroke>)>,
    /// A guest's own strokes and its unread messages.
    outgoing: Vec<Stroke>,
    inbox: VecDeque<Vec<u8>>,
}

pub fn begin(mut commands: Commands) {
    commands.insert_resource(Exchange::default());
}

fn head(kind: u8, seed: u32) -> Vec<u8> {
    let mut message = vec![kind];
    message.extend(seed.to_le_bytes());
    message
}

fn pack_quads(field: &Field, quads: &[IVec2]) -> Vec<u8> {
    let mut data = ZlibEncoder::new(head(QUADS, field.seed()), Compression::fast());
    for &quad in quads {
        if let Some(cells) = field.cells(quad) {
            write_quad(&mut data, quad, cells).expect("memory accepts every write");
        }
    }
    data.finish().expect("memory accepts every write")
}

fn unpack_quads(field: &mut Field, packed: &[u8]) -> std::io::Result<()> {
    use std::io::{BufRead, BufReader};
    let mut data = BufReader::new(ZlibDecoder::new(packed));
    for _ in 0..BATCH {
        if data.fill_buf()?.is_empty() {
            break;
        }
        let (quad, cells) = read_quad(&mut data)?;
        field.merge(quad, &cells);
    }
    Ok(())
}

impl Feed {
    fn new((id, connection): (u64, u32), at: Vec2, field: &Field) -> Self {
        let mut quads = field.pressed();
        let centre = (at / super::land::STEP as f32).as_ivec2();
        quads.sort_by_key(|quad| std::cmp::Reverse((quad - centre).length_squared()));
        Self {
            id,
            connection,
            strokes: vec![],
            quads,
            clock_update: None,
            weather_revision: None,
            snow_generation: 0,
        }
    }

    fn send_clock(&mut self, session: &NetworkSession, clock: &SkyClock, now: Duration) {
        if self.clock_update.is_none_or(|(revision, sent)| {
            revision != clock.revision || now - sent >= CLOCK_INTERVAL
        }) {
            let mut message = vec![CLOCK];
            message.extend(clock.sample(now));
            if session.send_message(self.id, message) {
                self.clock_update = Some((clock.revision, now));
            }
        }
    }

    fn send_weather(&mut self, session: &NetworkSession, weather: &Weather, now: Duration) {
        if self.weather_revision != Some(weather.revision) {
            let mut message = vec![WEATHER];
            message.extend(weather.sample(now));
            if session.send_message(self.id, message) {
                self.weather_revision = Some(weather.revision);
            }
        }
    }

    fn send_reset(&mut self, session: &NetworkSession, seed: u32, generation: u64) -> bool {
        if self.snow_generation != generation {
            let mut message = head(RESET, seed);
            message.extend(generation.to_le_bytes());
            if !session.send_message(self.id, message) {
                return false;
            }
            self.snow_generation = generation;
        }
        true
    }

    fn send(&mut self, field: &Field, session: &NetworkSession) {
        if self.strokes.len() > BACKLOG {
            let old = self.strokes.len() - RECENT;
            let mut known: HashSet<_> = self.quads.iter().copied().collect();
            for quad in self.strokes.drain(..old).flat_map(|stroke| stroke.quads()) {
                if known.insert(quad) {
                    self.quads.push(quad);
                }
            }
        }
        while !self.strokes.is_empty() {
            let count = self.strokes.len().min((MAX_MESSAGE - HEAD) / Stroke::BYTES);
            let mut message = head(STROKES, field.seed());
            for stroke in &self.strokes[..count] {
                stroke.write(&mut message);
            }
            if !session.send_message(self.id, message) {
                return;
            }
            self.strokes.drain(..count);
        }
        if !self.quads.is_empty() {
            let rest = self.quads.len().saturating_sub(BATCH);
            if session.send_message(self.id, pack_quads(field, &self.quads[rest..])) {
                self.quads.truncate(rest);
            }
        }
    }
}

impl Exchange {
    fn reset_in_blizzard(&mut self, trails: &Trails, weather: &Weather) {
        let starting = weather.fills_tracks() && !self.blizzard;
        self.blizzard = weather.fills_tracks();
        if starting {
            let mut field = trails.write();
            let generation = field.generation() + 1;
            field.reset(generation);
            self.arrivals.clear();
            for feed in &mut self.feeds {
                feed.strokes.clear();
                feed.quads.clear();
            }
        }
    }

    /// Collect what the guests pressed and give everyone what they miss.
    fn host(
        &mut self,
        trails: &Trails,
        session: &NetworkSession,
        commands: Vec<(u64, Vec<u8>)>,
        players: &[(u64, Vec2)],
        send: bool,
        (clock, weather, now): (&SkyClock, &Weather, Duration),
    ) {
        self.feeds.retain(|feed| {
            players.iter().any(|(id, _)| *id == feed.id)
                && session.reconnections(feed.id) == feed.connection
        });
        for &(id, at) in players {
            if self.feeds.iter().all(|feed| feed.id != id) {
                let mut feed = Feed::new((id, session.reconnections(id)), at, &trails.read());
                // These are not in the quads yet.
                feed.strokes
                    .extend(self.arrivals.iter().flat_map(|(_, strokes)| strokes));
                self.feeds.push(feed);
            }
        }
        let own = trails.write().take_drawn();
        for feed in &mut self.feeds {
            feed.strokes.extend(&own);
        }
        let (seed, generation) = {
            let field = trails.read();
            (field.seed(), field.generation())
        };
        for (id, command) in commands.into_iter().filter(|_| !self.blizzard) {
            let Some((_, at)) = players.iter().find(|(player, _)| *player == id) else {
                continue;
            };
            let Some((sent, body)) = command.split_first_chunk::<GENERATION_BYTES>() else {
                continue;
            };
            if u64::from_le_bytes(*sent) != generation {
                continue;
            }
            let Some(mut strokes) = Stroke::read_all(body) else {
                continue;
            };
            strokes.retain(|stroke| stroke.end().distance(*at) < REACH && stroke.possible(seed));
            for feed in self.feeds.iter_mut().filter(|feed| feed.id != id) {
                feed.strokes.extend(&strokes);
            }
            self.arrivals.push_back((self.now + DELAY, strokes));
        }
        for feed in &mut self.feeds {
            feed.send_clock(session, clock, now);
            // The ordered stream must carry the reset before weather and snow for the new field.
            if !feed.send_reset(session, seed, generation) {
                continue;
            }
            feed.send_weather(session, weather, now);
            if send {
                feed.send(&trails.read(), session);
            }
        }
    }

    fn guest(
        &mut self,
        trails: &Trails,
        session: &NetworkSession,
        send: bool,
        (clock, weather, now): (&mut SkyClock, &mut Weather, Duration),
    ) {
        // Unread messages wait in the network queue, which slows the host down.
        if self.inbox.is_empty() {
            for message in session.take_messages() {
                match message.split_first() {
                    Some((&CLOCK, bytes)) => clock.receive(now, bytes),
                    Some((&WEATHER, bytes)) => weather.receive(now, bytes),
                    _ => self.inbox.push_back(message),
                }
            }
        }
        let seed = trails.read().seed();
        while let Some(message) = self.inbox.front() {
            let (kind, body) = match message.split_first_chunk::<HEAD>() {
                // The host's seed arrives separately and may still be on its way.
                Some((&[kind, a, b, c, d], body)) if u32::from_le_bytes([a, b, c, d]) == seed => {
                    (kind, body)
                }
                Some(_) => break,
                None => (0, &message[..]),
            };
            let understood = match kind {
                STROKES => Stroke::read_all(body).map(|strokes| {
                    self.arrivals.push_back((self.now + DELAY, strokes));
                }),
                QUADS => unpack_quads(&mut trails.write(), body).ok(),
                RESET => body.try_into().ok().map(|bytes| {
                    let mut field = trails.write();
                    let generation = u64::from_le_bytes(bytes);
                    if generation > field.generation() {
                        field.reset(generation);
                        self.arrivals.clear();
                        self.outgoing.clear();
                    }
                }),
                _ => None,
            };
            if understood.is_none() {
                warn!("Ignoring damaged snow from the host");
            }
            self.inbox.pop_front();
        }
        let mut field = trails.write();
        self.outgoing.extend(field.take_drawn());
        let generation = field.generation();
        drop(field);
        while send && !weather.fills_tracks() && !self.outgoing.is_empty() {
            let count = self
                .outgoing
                .len()
                .min((MAX_COMMAND - 1 - GENERATION_BYTES) / Stroke::BYTES);
            let mut command = vec![SNOW];
            command.extend(generation.to_le_bytes());
            for stroke in &self.outgoing[..count] {
                stroke.write(&mut command);
            }
            if !session.send_command(command) {
                break;
            }
            self.outgoing.drain(..count);
        }
    }
}

pub fn exchange(
    (time, real): (Res<Time>, Res<Time<Real>>),
    mode: Option<Res<NetworkPlay>>,
    (selection, mut commands): (Option<Res<Selection>>, Option<ResMut<SnowCommands>>),
    trails: Option<Res<Trails>>,
    mut exchange: ResMut<Exchange>,
    (mut clock, mut weather): (ResMut<SkyClock>, ResMut<Weather>),
    players: Query<(&SessionPlayer, &Transform)>,
) {
    let Some(trails) = trails else { return };
    if mode.as_ref().is_none_or(|mode| mode.authoritative) {
        exchange.reset_in_blizzard(&trails, &weather);
    }
    let session = selection.as_ref().and_then(|menu| menu.session.as_ref());
    let (Some(mode), Some(session)) = (mode, session) else {
        // Nobody to tell in singleplayer.
        trails.write().take_drawn();
        return;
    };
    let exchange = &mut *exchange;
    exchange.now += time.delta_secs();
    exchange.clock += time.delta_secs();
    let send = exchange.clock >= TICK;
    if send {
        exchange.clock = 0.;
    }
    if mode.authoritative {
        let commands = commands
            .as_mut()
            .map(|commands| std::mem::take(&mut commands.0))
            .unwrap_or_default();
        let players: Vec<_> = players
            .iter()
            .filter(|(player, _)| player.0 != mode.local_id)
            .map(|(player, pose)| (player.0, pose.translation.xz()))
            .collect();
        exchange.host(
            &trails,
            session,
            commands,
            &players,
            send,
            (&clock, &weather, real.elapsed()),
        );
    } else {
        exchange.guest(
            &trails,
            session,
            send,
            (&mut clock, &mut weather, real.elapsed()),
        );
    }
    while exchange
        .arrivals
        .front()
        .is_some_and(|(due, _)| *due <= exchange.now)
    {
        let (_, strokes) = exchange.arrivals.pop_front().unwrap();
        let mut field = trails.write();
        for stroke in strokes {
            field.follow(stroke);
        }
    }
}
