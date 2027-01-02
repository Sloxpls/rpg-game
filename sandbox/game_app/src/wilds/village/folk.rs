//! The people of a village. Each one has a home and a plan for the day that follows from the seed
//! and the shared clock, so every computer sees about the same. Nothing depends on where they are.
use super::{
    super::{DEFAULT_SEED, sky::SkyClock, weather::Weather},
    evening::Lamplight,
    paths::Paths,
    *,
};
use bevy::{
    ecs::system::SystemParam,
    time::{Real, Virtual},
};
use game_app::avatar::Figure;
use game_camera::CameraTarget;
use game_core::Player;
use game_world::Phase;
use std::sync::Arc;

/// Seconds until the next errand.
const ERRAND: f64 = 60.;
/// They appear this far from the middle of the village, in metres, and go away beyond `GONE`.
const SEEN: f32 = 190.;
const GONE: f32 = 220.;
/// People stop and look at a player this close.
const NOTICE: f32 = 3.2;
const FLOOR: f32 = 0.06;
/// How close someone has to be for a talk.
const TALK: f32 = 2.8;

/// Everything fixed about the people of one village.
pub(super) struct Folk {
    village: Village,
    houses: Vec<House>,
    paths: Paths,
    level: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goal {
    Home,
    /// A place outdoors.
    Spot(Vec2),
}

#[derive(Component)]
pub(in crate::wilds) struct Villager {
    folk: Arc<Folk>,
    index: usize,
    goal: Goal,
    /// Places still to walk to.
    way: Vec<Vec2>,
    at: Vec2,
}

impl Villager {
    /// Some walk briskly and some take their time, in metres per second.
    fn pace(&self) -> f32 {
        1.1 + 0.4 * self.folk.roll(self.index, 0)
    }

    fn home(&self) -> &House {
        &self.folk.houses[self.index + 1]
    }

    fn inside(&self) -> bool {
        let p = self.home().local(self.at);
        (p.abs() - self.home().half.xz()).max_element() < 0.
    }

    fn head_for(&mut self, goal: Goal) {
        self.goal = goal;
        let door = self.folk.paths.door(self.index + 1);
        let (from, indoors) = if self.inside() {
            (door, true)
        } else {
            (self.at, false)
        };
        self.way = match goal {
            Goal::Home if indoors => vec![],
            Goal::Home => self.folk.paths.route(from, door),
            Goal::Spot(to) => self.folk.paths.route(from, to),
        };
        if goal == Goal::Home {
            self.way.push(self.home().at);
        } else if indoors {
            self.way.insert(0, door);
        }
    }

    #[cfg(all(test, feature = "debug-tools"))]
    pub(super) fn knows(&self) -> bool {
        self.folk.teller() == self.index
    }

    #[cfg(all(test, feature = "debug-tools"))]
    pub(super) fn rush_home(&mut self) {
        (self.goal, self.at) = (Goal::Home, self.home().at);
        self.way.clear();
    }

    /// Walk this far. Returns whether there is more to go.
    fn walk(&mut self, mut left: f32) -> bool {
        while let Some(&next) = self.way.first() {
            let way = next - self.at;
            if way.length() > left {
                self.at += way.normalize() * left;
                return true;
            }
            left -= way.length();
            self.at = next;
            self.way.remove(0);
        }
        false
    }
}

impl Folk {
    fn new(village: Village) -> Self {
        let houses = village.houses();
        Self {
            paths: Paths::new(&village, &houses),
            level: height(village.seed, village.at),
            houses,
            village,
        }
    }

    /// One person in each of the first homes.
    fn count(&self) -> usize {
        let wanted = 3 + (self.village.roll(400) * 3.) as usize;
        wanted.min(self.houses.len() - 1)
    }

    fn roll(&self, person: usize, channel: u32) -> f32 {
        self.village.roll(410 + person as u32 * 20 + channel)
    }

    fn name(&self, person: usize) -> &'static str {
        let names = [
            "Kari", "Gunnar", "Ragnhild", "Sverre", "Turid", "Oskar", "Hedda", "Nils", "Berit",
            "Ivar", "Tove", "Magnus",
        ];
        names[((self.village.roll(401) * 12.) as usize + person) % names.len()]
    }

    /// The one who knows the rumours.
    fn teller(&self) -> usize {
        (self.village.roll(402) * self.count() as f32) as usize
    }

    /// What someone does at this time of the shared day, in seconds, and for how long already.
    fn plan(&self, person: usize, seconds: f64) -> (Goal, f64) {
        // Not everyone leaves at the same moment.
        let shifted = seconds + f64::from(self.roll(person, 1)) * ERRAND;
        let errand = (shifted / ERRAND).floor();
        let since = shifted - errand * ERRAND;
        let hour = SkyClock::hour_at(seconds - since);
        let awake = 7. + self.roll(person, 2)..18.5 + 2. * self.roll(person, 3);
        let choice = |channel| {
            let of = IVec2::new(errand as i32, person as i32);
            seeded_random(self.village.seed ^ self.village.key.x as u32, of, channel)
        };
        if !awake.contains(&hour) || choice(1) < 0.12 {
            return (Goal::Home, since);
        }
        let stops: Vec<_> = self.paths.stops().collect();
        let stop = stops[(choice(2) * stops.len() as f32) as usize];
        // Two people at the same place stand beside each other.
        let aside = Vec2::from_angle(person as f32 * 2.4) * 0.8;
        let spot = if self.paths.free(stop, stop + aside, 0.4) {
            stop + aside
        } else {
            stop
        };
        (Goal::Spot(spot), since)
    }

    /// Someone as they are at this time, as if they had been walking all day.
    fn villager(self: &Arc<Self>, index: usize, seconds: f64, storm: bool) -> Villager {
        let mut villager = Villager {
            folk: self.clone(),
            index,
            goal: Goal::Home,
            way: vec![],
            at: self.houses[index + 1].at,
        };
        let (goal, since) = self.plan(index, seconds);
        if !storm {
            if let (Goal::Spot(before), _) = self.plan(index, seconds - ERRAND) {
                villager.at = before;
            }
            villager.head_for(goal);
            villager.walk(since as f32 * villager.pace());
        }
        villager
    }

    fn figure(&self, person: usize) -> Figure {
        let pick = |channel, all: &[[f32; 3]]| {
            let [r, g, b] = all[(self.roll(person, channel) * all.len() as f32) as usize];
            Color::srgb(r, g, b)
        };
        Figure {
            coat: pick(
                4,
                &[
                    [0.50, 0.16, 0.12],
                    [0.20, 0.34, 0.24],
                    [0.24, 0.32, 0.46],
                    [0.56, 0.42, 0.20],
                    [0.40, 0.28, 0.42],
                    [0.46, 0.45, 0.42],
                ],
            ),
            hat: pick(
                5,
                &[
                    [0.72, 0.18, 0.14],
                    [0.88, 0.85, 0.76],
                    [0.18, 0.28, 0.44],
                    [0.24, 0.40, 0.28],
                    [0.80, 0.58, 0.20],
                ],
            ),
            hair: pick(
                6,
                &[
                    [0.80, 0.78, 0.74],
                    [0.42, 0.24, 0.12],
                    [0.84, 0.62, 0.30],
                    [0.16, 0.12, 0.10],
                ],
            ),
            beard: self.roll(person, 7) < 0.4,
            apron: false,
        }
    }
}

/// Someone to talk to.
pub(crate) struct Person {
    pub name: &'static str,
    pub index: usize,
    pub village: Village,
    /// Knows the rumour of the village.
    pub knows: bool,
    /// The name of the one who does.
    pub teller: &'static str,
    pub asleep: bool,
}

#[derive(SystemParam)]
pub(crate) struct People<'w, 's> {
    folk: Query<'w, 's, (&'static Villager, &'static Transform)>,
    clock: Clock<'w>,
}

impl People<'_, '_> {
    pub fn near(&self, at: Vec3) -> Option<Person> {
        let far = |pose: &Transform| pose.translation.distance(at);
        let (villager, pose) = self
            .folk
            .iter()
            .filter(|(_, pose)| far(pose) < TALK)
            .min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)))?;
        let folk = &villager.folk;
        Some(Person {
            name: folk.name(villager.index),
            index: villager.index,
            village: folk.village,
            knows: folk.teller() == villager.index,
            teller: folk.name(folk.teller()),
            asleep: pose.up().y < 0.5,
        })
    }

    /// The hour, and how much of each weather there is as in `Weather::weights`.
    pub fn outdoors(&self) -> (f32, Vec4) {
        let (clock, weather, real, game) = &self.clock;
        (
            clock.as_ref().map_or(12., |clock| clock.hour(real, game)),
            weather
                .as_ref()
                .map_or(Vec4::X, |weather| weather.weights(weather.now(real, game))),
        )
    }
}

type Clock<'w> = (
    Option<Res<'w, SkyClock>>,
    Option<Res<'w, Weather>>,
    Res<'w, Time<Real>>,
    Res<'w, Time<Virtual>>,
);

/// Bring the people of the village that is in sight.
pub(in crate::wilds) fn gather(
    mut commands: Commands,
    state: Option<Res<crate::gear::world::WorldState>>,
    (clock, weather, real, game): Clock,
    viewer: Query<&Transform, (With<Player>, With<CameraTarget>)>,
    folk: Query<(Entity, &Villager)>,
) {
    let (Some(clock), Ok(viewer)) = (clock, viewer.single()) else {
        return;
    };
    let seed = state.map_or(DEFAULT_SEED, |world| world.seed);
    let p = viewer.translation.xz();
    let mut present = false;
    for (person, villager) in &folk {
        let village = villager.folk.village;
        if village.seed != seed || village.at.distance(p) > GONE {
            commands.entity(person).despawn();
        } else {
            present = true;
        }
    }
    if present {
        return;
    }
    let Some(village) = within(seed, p, SEEN) else {
        return;
    };
    let (_, storm) = evening::now(&clock, weather.as_deref(), &real, &game);
    let folk = Arc::new(Folk::new(village));
    for index in 0..folk.count() {
        let villager = folk.villager(index, clock.seconds(&real, &game), storm);
        commands.spawn((
            Name::new("Villager"),
            DespawnOnExit(Phase::Sandbox),
            Transform::from_translation(villager.at.extend(folk.level).xzy())
                .with_scale(Vec3::splat(0.93 + 0.1 * folk.roll(index, 8))),
            folk.figure(index),
            villager,
        ));
    }
}

/// Follow the plan, stop for players and go to bed.
pub(in crate::wilds) fn live(
    time: Res<Time>,
    (clock, weather, real, game): Clock,
    players: Query<&Transform, (With<Player>, Without<Villager>)>,
    mut folk: Query<(&mut Villager, &mut Transform)>,
) {
    let Some(clock) = clock else { return };
    let (hour, storm) = evening::now(&clock, weather.as_deref(), &real, &game);
    let seconds = clock.seconds(&real, &game);
    let others: Vec<_> = folk.iter().map(|(v, _)| (v.at, v.way.is_empty())).collect();
    let blend = -(-time.delta_secs() * 6.).exp_m1();
    for (mut villager, mut pose) in &mut folk {
        let level = villager.folk.level;
        let goal = if storm {
            Goal::Home
        } else {
            villager.folk.plan(villager.index, seconds).0
        };
        if goal != villager.goal {
            villager.head_for(goal);
        }
        let before = villager.at;
        let player = players
            .iter()
            .filter(|player| (player.translation.y - level).abs() < 2.)
            .map(|player| player.translation.xz() - before)
            .filter(|way| way.length() < NOTICE)
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        let walking = player.is_none() && {
            let step = villager.pace() * time.delta_secs();
            villager.walk(step)
        };
        let inside = villager.inside();
        let house = villager.index + 1;
        let lit = Lamplight::home(&villager.folk.village, house).shines(hour, storm);
        if inside && villager.way.is_empty() && !lit && !(6. ..21.).contains(&hour) {
            let bed = villager.home().bed();
            let home = villager.home();
            let floor = Transform::from_translation(home.at.extend(level).xzy())
                .with_rotation(Quat::from_rotation_y(home.turn));
            let asleep = floor * bed;
            (pose.translation, pose.rotation) = (asleep.translation, asleep.rotation);
            continue;
        }
        pose.translation = (villager.at)
            .extend(level + if inside { FLOOR } else { 0. })
            .xzy();
        // Look at a player, where they walk, or at company.
        let company = || {
            others
                .iter()
                .filter(|(_, stands)| *stands)
                .map(|(at, _)| *at - villager.at)
                .filter(|way| (0.1..3.).contains(&way.length()))
                .min_by(|a, b| a.length().total_cmp(&b.length()))
        };
        let look = match player {
            Some(way) => Some(way),
            None if walking => Some(villager.at - before),
            None => company(),
        };
        if let Some(way) = look.and_then(Vec2::try_normalize) {
            let wanted = Quat::from_rotation_y((-way.x).atan2(-way.y));
            // Getting out of bed is not a slow turn.
            pose.rotation = if pose.up().y < 0.9 {
                wanted
            } else {
                pose.rotation.slerp(wanted, blend)
            };
        } else if pose.up().y < 0.9 {
            pose.rotation = Quat::IDENTITY;
        }
    }
}

/// Leave villages as they were before they had people, smoke and lit windows.
#[cfg(all(test, feature = "debug-tools"))]
pub(crate) fn empty(app: &mut App) {
    use super::smoke::Chimney;
    app.add_systems(
        Last,
        (
            |mut commands: Commands, people: Query<Entity, Added<Villager>>| {
                for person in &people {
                    commands.entity(person).insert(Visibility::Hidden);
                }
            },
            |mut commands: Commands, chimneys: Query<Entity, Added<Chimney>>| {
                for chimney in &chimneys {
                    commands.entity(chimney).despawn();
                }
            },
            |mut commands: Commands, panes: Query<(Entity, &Name), Added<Lamplight>>| {
                for (pane, name) in &panes {
                    if name.as_str() == "Lit windows" {
                        commands.entity(pane).despawn();
                    }
                }
            },
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::{super::super::square, *};

    fn folks() -> Vec<Arc<Folk>> {
        square(IVec2::ZERO, 4)
            .filter_map(|key| find(DEFAULT_SEED, key))
            .take(12)
            .map(|village| Arc::new(Folk::new(village)))
            .collect()
    }

    /// Seconds after sunrise at a daytime hour.
    fn at(hour: f64) -> f64 {
        (hour - 6.) * 150.
    }

    #[test]
    fn people_are_out_by_day_and_home_at_night_and_in_storms() {
        for folk in folks() {
            assert!((3..=5).contains(&folk.count()));
            let out = |seconds, storm| {
                (0..folk.count())
                    .filter(|&i| !folk.villager(i, seconds, storm).inside())
                    .count()
            };
            let noon: usize = (0..10)
                .map(|i| out(at(11.) + 47. * f64::from(i), false))
                .sum();
            assert!(noon >= 10 * folk.count() * 6 / 10, "{noon}");
            // The night lasts from 1800 to 2700 seconds.
            assert_eq!(out(2250., false), 0);
            assert_eq!(out(at(12.), true), 0);
        }
    }

    #[test]
    fn a_newcomer_finds_people_where_others_see_them() {
        let (mut same, mut all) = (0, 0);
        for folk in folks() {
            for index in 0..folk.count() {
                let mut seen = folk.villager(index, at(9.), false);
                for second in 1..900 {
                    let now = at(9.) + f64::from(second);
                    let (goal, _) = folk.plan(index, now);
                    if goal != seen.goal {
                        seen.head_for(goal);
                    }
                    seen.walk(seen.pace());
                    if second % 100 == 0 {
                        let fresh = folk.villager(index, now, false);
                        all += 1;
                        same += usize::from(fresh.at.distance(seen.at) < 3.);
                    }
                }
            }
        }
        assert!(same * 10 >= all * 8, "{same} of {all}");
    }

    #[test]
    fn they_stop_for_a_player_and_walk_on_afterwards() {
        let village = home(DEFAULT_SEED);
        let folk = Arc::new(Folk::new(village));
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(SkyClock::started(at(12.)))
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f64(1. / 60.),
            ))
            .add_systems(Update, (gather, live).chain());
        let viewer = app
            .world_mut()
            .spawn((
                Player,
                CameraTarget,
                Transform::from_translation(village.at.extend(folk.level).xzy() + Vec3::X * 60.),
            ))
            .id();
        for _ in 0..5 {
            app.update();
        }
        let world = app.world_mut();
        let mut query = world.query::<(Entity, &Villager)>();
        assert_eq!(query.iter(world).count(), folk.count());
        let found = (0..4000).find_map(|_| {
            app.update();
            let world = app.world_mut();
            let mut query = world.query::<(Entity, &Villager)>();
            query
                .iter(world)
                .find(|(_, v)| v.way.len() > 1 && !v.inside())
                .map(|(e, v)| (e, v.at))
        });
        let (person, at) = found.expect("nobody walked");
        let put = |app: &mut App, to: Vec2| {
            app.world_mut()
                .get_mut::<Transform>(viewer)
                .unwrap()
                .translation = to.extend(folk.level).xzy();
        };
        put(&mut app, at + Vec2::X * 1.5);
        for _ in 0..90 {
            app.update();
        }
        let pose = *app.world().get::<Transform>(person).unwrap();
        assert!(pose.translation.xz().distance(at) < 0.1);
        assert!(pose.forward().x > 0.95, "{:?}", pose.forward());
        put(&mut app, village.at + Vec2::X * 60.);
        for _ in 0..120 {
            app.update();
        }
        let now = app.world().get::<Villager>(person).unwrap().at;
        assert!(now.distance(at) > 0.5);
        // They go away with the player and come back.
        put(&mut app, village.at + Vec2::X * 300.);
        app.update();
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&Villager>().iter(world).count(), 0);
    }
}
