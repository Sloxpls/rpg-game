//! Lamps and windows that follow the time of day. Every home has its own habits.
use super::{
    super::{sky::SkyClock, weather::Weather},
    *,
};
use bevy::time::{Real, Virtual};

/// Something that shines at certain hours.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(in crate::wilds) struct Lamplight {
    /// From this hour in the evening until this hour, which may lie after midnight as 25 or more.
    evening: [f32; 2],
    /// The same in the morning.
    morning: [f32; 2],
    /// Also during a blizzard, when everyone stays in.
    storm: bool,
}

impl Lamplight {
    /// Street lamps burn all night. Each one starts a little differently.
    pub fn street(roll: f32) -> Self {
        Self {
            evening: [16.6 + roll * 0.4, 31. + roll * 0.4],
            morning: [0.; 2],
            storm: true,
        }
    }

    pub fn shop() -> Self {
        Self {
            evening: [16.5, 31.5],
            morning: [0.; 2],
            storm: true,
        }
    }

    pub fn home(village: &Village, house: usize) -> Self {
        let roll = |n| village.roll(300 + house as u32 * 4 + n);
        // One home in six is up all night.
        let bed = if roll(0) < 1. / 6. {
            31.
        } else {
            21.5 + roll(1) * 3.
        };
        Self {
            evening: [16.5 + roll(2) * 1.5, bed],
            morning: [5.2 + roll(3), 7.2 + roll(1) * 0.6],
            storm: true,
        }
    }

    pub fn shines(&self, hour: f32, storm: bool) -> bool {
        let during =
            |[from, to]: [f32; 2]| (from..to).contains(&hour) || (from..to).contains(&(hour + 24.));
        storm && self.storm || during(self.evening) || during(self.morning)
    }
}

/// Hour of the day and whether a blizzard blows.
pub(super) fn now(
    clock: &SkyClock,
    weather: Option<&Weather>,
    real: &Time<Real>,
    game: &Time<Virtual>,
) -> (f32, bool) {
    let storm = weather.is_some_and(|w| w.weights(w.now(real, game)).z > 0.5);
    (clock.hour(real, game), storm)
}

pub(in crate::wilds) fn light_up(
    (clock, weather): (Option<Res<SkyClock>>, Option<Res<Weather>>),
    (real, game): (Res<Time<Real>>, Res<Time<Virtual>>),
    mut lamps: Query<(&Lamplight, &mut Visibility)>,
) {
    let Some(clock) = clock else { return };
    let (hour, storm) = now(&clock, weather.as_deref(), &real, &game);
    for (lamp, mut visible) in &mut lamps {
        visible.set_if_neq(if lamp.shines(hour, storm) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[test]
fn homes_light_up_one_by_one_and_go_dark_at_night() {
    let village = home(super::super::DEFAULT_SEED);
    let homes: Vec<_> = (1..11).map(|i| Lamplight::home(&village, i)).collect();
    let lit = |hour| homes.iter().filter(|h| h.shines(hour, false)).count();
    assert_eq!(lit(12.), 0);
    assert!((1..10).contains(&lit(17.2)), "{}", lit(17.2));
    assert_eq!(lit(20.), 10);
    assert!(lit(3.) < 5, "{}", lit(3.));
    assert!(lit(6.5) == 10);
    assert!(homes.iter().all(|h| h.shines(12., true)));
    let street = Lamplight::street(0.5);
    assert!([18., 23.9, 0., 6.].iter().all(|&h| street.shines(h, false)));
    assert!(!street.shines(12., false));
}
