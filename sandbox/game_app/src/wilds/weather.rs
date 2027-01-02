//! Host-owned weather scheduling and reliable transition snapshots.
use bevy::{
    prelude::*,
    time::{Real, Virtual},
};
use game_app::actors::NetworkPlay;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BLEND: Duration = Duration::from_secs(15);
const START_CLEAR: Duration = Duration::from_secs(12 * 60);
const SNAPSHOT_BYTES: usize = 21;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Kind {
    Clear,
    LightSnow,
    Blizzard,
    Foggy,
}

impl Kind {
    const ALL: [Self; 4] = [Self::Clear, Self::LightSnow, Self::Blizzard, Self::Foggy];

    fn weight(self) -> Vec4 {
        [Vec4::X, Vec4::Y, Vec4::Z, Vec4::W][self as usize]
    }

    pub(crate) fn decode(value: u8) -> Option<Self> {
        Self::ALL.get(usize::from(value)).copied()
    }
}

#[derive(Resource)]
pub(super) struct Weather {
    networked: bool,
    target: Kind,
    source: Vec4,
    anchor: Duration,
    age_at_anchor: Duration,
    expires: Duration,
    random: u64,
    pub(super) revision: u64,
}

pub(super) fn begin(
    mut commands: Commands,
    real: Res<Time<Real>>,
    game: Res<Time<Virtual>>,
    mode: Option<Res<NetworkPlay>>,
) {
    let networked = mode.is_some();
    let now = if networked {
        real.elapsed()
    } else {
        game.elapsed()
    };
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    commands.insert_resource(Weather::new(now, networked, seed));
}

pub(super) fn end(mut commands: Commands) {
    commands.remove_resource::<Weather>();
}

pub(super) fn advance(
    real: Res<Time<Real>>,
    game: Res<Time<Virtual>>,
    mode: Option<Res<NetworkPlay>>,
    mut weather: ResMut<Weather>,
) {
    if mode.is_none_or(|mode| mode.authoritative) {
        let now = weather.now(&real, &game);
        weather.advance(now);
    }
}

/// Keep one kind of weather from the start, without blending.
#[cfg(test)]
pub(crate) fn hold(app: &mut App, kind: Kind) {
    let hold = move |mut weather: ResMut<Weather>| {
        (weather.target, weather.source) = (kind, kind.weight());
        weather.expires = Duration::MAX;
    };
    app.add_systems(Update, hold.run_if(resource_added::<Weather>));
}

impl Weather {
    pub(super) fn fills_tracks(&self) -> bool {
        self.target == Kind::Blizzard
    }

    fn new(now: Duration, networked: bool, seed: u64) -> Self {
        Self {
            networked,
            target: Kind::Clear,
            source: Kind::Clear.weight(),
            anchor: now,
            age_at_anchor: BLEND,
            expires: now + START_CLEAR,
            random: seed,
            revision: 0,
        }
    }

    pub(super) fn now(&self, real: &Time<Real>, game: &Time<Virtual>) -> Duration {
        if self.networked {
            real.elapsed()
        } else {
            game.elapsed()
        }
    }

    fn age(&self, now: Duration) -> Duration {
        (self.age_at_anchor + now.saturating_sub(self.anchor)).min(BLEND)
    }

    /// Clear, light snow, blizzard and fog weights, in that order.
    pub(super) fn weights(&self, now: Duration) -> Vec4 {
        let t = self.age(now).as_secs_f32() / BLEND.as_secs_f32();
        self.source
            .lerp(self.target.weight(), t * t * (3. - 2. * t))
    }

    fn roll(&mut self, choices: u32) -> u64 {
        // A local pseudo-random sequence. Guests receive the outcome, never the seed.
        self.random = self
            .random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        (self.random >> 32) % u64::from(choices)
    }

    fn advance(&mut self, now: Duration) {
        if now < self.expires {
            return;
        }
        let next = if self.target == Kind::Blizzard {
            Kind::Clear
        } else {
            match self.roll(100) {
                0..70 => Kind::Clear,
                70..84 => Kind::LightSnow,
                84..97 => Kind::Foggy,
                _ => Kind::Blizzard,
            }
        };
        self.schedule(now, next);
    }

    fn schedule(&mut self, now: Duration, target: Kind) {
        if target != self.target {
            self.source = self.weights(now);
            self.target = target;
            self.anchor = now;
            self.age_at_anchor = Duration::ZERO;
            self.revision += 1;
        }
        let seconds = match target {
            Kind::Clear => 8 * 60 + self.roll(8 * 60 + 1),
            Kind::LightSnow => 8 * 60 + self.roll(6 * 60 + 1),
            Kind::Blizzard => 5 * 60 + self.roll(5 * 60 + 1),
            Kind::Foggy => 6 * 60 + self.roll(6 * 60 + 1),
        };
        self.expires = now + Duration::from_secs(seconds);
    }

    pub(super) fn sample(&self, now: Duration) -> [u8; SNAPSHOT_BYTES] {
        let mut bytes = [0; SNAPSHOT_BYTES];
        bytes[0] = self.target as u8;
        bytes[1..5].copy_from_slice(&(self.age(now).as_millis() as u32).to_le_bytes());
        let (slots, _) = bytes[5..].as_chunks_mut::<4>();
        for (slot, weight) in slots.iter_mut().zip(self.source.to_array()) {
            *slot = weight.to_le_bytes();
        }
        bytes
    }

    pub(super) fn receive(&mut self, now: Duration, bytes: &[u8]) {
        let Ok(bytes) = <&[u8; SNAPSHOT_BYTES]>::try_from(bytes) else {
            return;
        };
        let Some(target) = Kind::decode(bytes[0]) else {
            return;
        };
        let age = Duration::from_millis(u32::from_le_bytes(bytes[1..5].try_into().unwrap()).into());
        let weights = std::array::from_fn(|i| {
            let start = 5 + i * 4;
            f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        });
        if age > BLEND
            || !weights.iter().all(|w| (0. ..=1.).contains(w))
            || (weights.iter().sum::<f32>() - 1.).abs() > 0.001
        {
            return;
        }
        self.target = target;
        self.source = Vec4::from_array(weights);
        self.anchor = now;
        self.age_at_anchor = age;
    }
}

fn set(world: &mut World, kind: Kind) -> Result<(), &'static str> {
    let weather = world
        .get_resource::<Weather>()
        .ok_or("Enter Winter Valley first")?;
    if weather.target != kind {
        let now = weather.now(
            world.resource::<Time<Real>>(),
            world.resource::<Time<Virtual>>(),
        );
        world.resource_mut::<Weather>().schedule(now, kind);
    }
    Ok(())
}

pub(crate) fn accept(world: &mut World, command: &[u8]) {
    if let [value] = command
        && let Some(kind) = Kind::decode(*value)
    {
        let _ = set(world, kind);
    }
}

#[cfg(feature = "debug-tools")]
pub(crate) fn request(world: &mut World, kind: Kind) -> Result<bool, &'static str> {
    if world
        .get_resource::<NetworkPlay>()
        .is_some_and(|mode| !mode.authoritative)
    {
        let session = world
            .get_resource::<crate::menu::Selection>()
            .and_then(|menu| menu.session.as_ref())
            .ok_or("No multiplayer session")?;
        if !session.send_command(vec![crate::multiplayer::WEATHER_SET, kind as u8]) {
            return Err("Could not send weather change. Try again.");
        }
        return Ok(false);
    }
    set(world, kind)?;
    Ok(true)
}

#[cfg(test)]
pub(crate) fn current(world: &World) -> (Kind, Vec4) {
    let weather = world.resource::<Weather>();
    let now = weather.now(
        world.resource::<Time<Real>>(),
        world.resource::<Time<Virtual>>(),
    );
    (weather.target, weather.weights(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};
    use game_world::Phase;

    #[test]
    fn weather_starts_clear_and_resets_after_leaving_the_world() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                100,
            )))
            .init_state::<Phase>()
            .add_systems(OnEnter(Phase::Sandbox), begin)
            .add_systems(OnExit(Phase::Sandbox), end)
            .add_systems(Update, advance.run_if(in_state(Phase::Sandbox)));
        app.update();
        for _ in 0..2 {
            app.world_mut()
                .resource_mut::<NextState<Phase>>()
                .set(Phase::Sandbox);
            app.update();
            assert_eq!(current(app.world()), (Kind::Clear, Vec4::X));
            accept(app.world_mut(), &[Kind::Blizzard as u8]);
            app.update();
            assert_eq!(current(app.world()).0, Kind::Blizzard);
            app.world_mut()
                .resource_mut::<NextState<Phase>>()
                .set(Phase::Menu);
            app.update();
            assert!(!app.world().contains_resource::<Weather>());
        }
    }

    #[test]
    fn clear_start_weighted_schedule_and_bounded_blizzards() {
        let mut weather = Weather::new(Duration::ZERO, false, 27);
        weather.advance(START_CLEAR - Duration::from_millis(1));
        assert_eq!(weather.target, Kind::Clear);

        let mut count = [0; 4];
        for _ in 0..10_000 {
            let now = weather.expires;
            weather.advance(now);
            count[weather.target as usize] += 1;
            if weather.target == Kind::Blizzard {
                let length = weather.expires - now;
                assert!((Duration::from_secs(300)..=Duration::from_secs(600)).contains(&length));
                weather.advance(weather.expires);
                assert_eq!(weather.target, Kind::Clear);
            }
        }
        assert!(count[0] > count[1] + count[2] + count[3]);
        assert!(count[1] > count[2] * 3 && count[3] > count[2] * 3 && count[2] > 0);
    }

    #[test]
    fn retargeting_is_continuous_and_late_guests_get_the_current_blend() {
        let mut host = Weather::new(Duration::ZERO, true, 10);
        host.schedule(Duration::ZERO, Kind::Blizzard);
        let now = Duration::from_secs(6);
        let before = host.weights(now);
        assert!(before.z > 0. && before.x > 0.);
        host.schedule(now, Kind::Foggy);
        assert_eq!(host.weights(now), before);
        let now = now + Duration::from_secs(3);

        let mut guest = Weather::new(Duration::ZERO, true, 5);
        let joined = Duration::from_millis(100);
        let sample = host.sample(now);
        guest.receive(joined, &sample[..10]);
        assert_eq!(guest.target, Kind::Clear);
        let mut invalid = sample;
        invalid[5..9].copy_from_slice(&f32::NAN.to_le_bytes());
        guest.receive(joined, &invalid);
        assert_eq!(guest.target, Kind::Clear);
        guest.receive(joined, &sample);
        assert_eq!(guest.weights(joined), host.weights(now));
        assert_eq!(guest.weights(joined + BLEND), Kind::Foggy.weight());
    }
}
