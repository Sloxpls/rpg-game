//! Simulation time, host samples and hour commands.
use super::*;

#[derive(Resource)]
pub(in crate::wilds) struct SkyClock {
    pub(super) anchor: Duration,
    pub(super) phase: Duration,
    pub(super) networked: bool,
    pub(in crate::wilds) revision: u64,
}

impl SkyClock {
    pub(super) fn now(&self, real: &Time<Real>, game: &Time<Virtual>) -> Duration {
        if self.networked {
            real.elapsed()
        } else {
            game.elapsed()
        }
    }

    pub(super) fn elapsed(&self, now: Duration) -> Duration {
        self.phase + now.saturating_sub(self.anchor)
    }

    /// Hour of the day from 0 to 24. The sun rises at 6 and sets at 18.
    pub(in crate::wilds) fn hour(&self, real: &Time<Real>, game: &Time<Virtual>) -> f32 {
        hour_of(self.elapsed(self.now(real, game)))
    }

    /// Seconds since sunrise, below the length of one day and night.
    pub(in crate::wilds) fn seconds(&self, real: &Time<Real>, game: &Time<Virtual>) -> f64 {
        self.elapsed(self.now(real, game)).as_secs_f64() % CYCLE.as_secs_f64()
    }

    /// The hour this many seconds after a sunrise.
    pub(in crate::wilds) fn hour_at(seconds: f64) -> f32 {
        hour_of(Duration::from_secs_f64(
            seconds.rem_euclid(CYCLE.as_secs_f64()),
        ))
    }

    #[cfg(test)]
    pub(in crate::wilds) fn started(seconds: f64) -> Self {
        Self {
            anchor: Duration::ZERO,
            phase: Duration::from_secs_f64(seconds),
            networked: false,
            revision: 0,
        }
    }

    fn set(&mut self, now: Duration, phase: Duration) {
        self.anchor = now;
        self.phase = phase;
        self.revision += 1;
    }

    pub(in crate::wilds) fn sample(&self, now: Duration) -> [u8; 4] {
        let millis = self.elapsed(now).as_millis() % CYCLE.as_millis();
        (millis as u32).to_le_bytes()
    }

    pub(in crate::wilds) fn receive(&mut self, now: Duration, message: &[u8]) {
        let Ok(bytes) = message.try_into() else {
            return;
        };
        let phase = Duration::from_millis(u32::from_le_bytes(bytes).into());
        if phase < CYCLE {
            self.set(now, phase);
        }
    }
}

pub(super) fn hour_of(elapsed: Duration) -> f32 {
    let phase = elapsed.as_secs_f64() % CYCLE.as_secs_f64();
    let (day, night) = (DAY.as_secs_f64(), NIGHT.as_secs_f64());
    let hour = if phase < day {
        6. + 12. * phase / day
    } else {
        18. + 12. * (phase - day) / night
    };
    (hour % 24.) as f32
}

pub(super) fn hour_phase(hour: u8) -> Option<Duration> {
    match hour {
        6..18 => Some(DAY * u32::from(hour - 6) / 12),
        0..24 => Some(DAY + NIGHT * u32::from((hour + 6) % 24) / 12),
        _ => None,
    }
}

fn set_phase(world: &mut World, phase: Duration) -> Result<(), &'static str> {
    let clock = world
        .get_resource::<SkyClock>()
        .ok_or("Enter Winter Valley first")?;
    let now = clock.now(
        world.resource::<Time<Real>>(),
        world.resource::<Time<Virtual>>(),
    );
    world.resource_mut::<SkyClock>().set(now, phase);
    Ok(())
}

pub(crate) fn accept_hour(world: &mut World, command: &[u8]) {
    if let [hour] = command
        && let Some(phase) = hour_phase(*hour)
    {
        let _ = set_phase(world, phase);
    }
}

#[cfg(feature = "debug-tools")]
pub(crate) fn request_hour(world: &mut World, hour: u8) -> Result<bool, &'static str> {
    let phase = hour_phase(hour).ok_or("Hour must be a whole number from 0 to 23")?;
    if world
        .get_resource::<NetworkPlay>()
        .is_some_and(|mode| !mode.authoritative)
    {
        let session = world
            .get_resource::<crate::menu::Selection>()
            .and_then(|menu| menu.session.as_ref())
            .ok_or("No multiplayer session")?;
        if !session.send_command(vec![crate::multiplayer::TIME_SET, hour]) {
            return Err("Could not send time change. Try again.");
        }
        return Ok(false);
    }
    set_phase(world, phase)?;
    Ok(true)
}

#[cfg(test)]
pub(crate) fn elapsed(world: &World) -> Duration {
    let clock = world.resource::<SkyClock>();
    clock.elapsed(clock.now(
        world.resource::<Time<Real>>(),
        world.resource::<Time<Virtual>>(),
    ))
}
