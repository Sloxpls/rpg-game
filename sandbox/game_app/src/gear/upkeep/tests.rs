use super::*;

fn defs() -> Catalog {
    Catalog::load("../../content/items.ron").unwrap()
}
fn world() -> (Tuning, WorldState) {
    let defs = defs();
    let tuning = Tuning::default();
    tuning.validate().unwrap();
    let mut world = WorldState::fresh(&defs);
    world.members.insert(1, Member::default());
    world.sleds.insert(1, tuning.new_sled());
    for (seq, id) in [(1, 9), (2, 11), (3, 13)] {
        assert!(world.carry(&defs, 1, LOCKER, Action::Take(id).request(seq)));
    }
    (tuning, world)
}

#[test]
fn a_tank_lasts_a_long_drive_and_spinning_wears_the_belt() {
    let tuning = Tuning::default();
    let minutes = |used: f32, of: u32| of as f32 / used / 60.;
    let cruise = tuning.usage(1., 1., 24., 0., 0., 1.);
    assert!((10. ..16.).contains(&minutes(cruise[0], tuning.tank)));
    assert!(minutes(cruise[1], WHOLE) > 45.);
    let spin = tuning.usage(1., 1., 4., 4., 0., 1.);
    assert!(spin[0] < cruise[0] && spin[1] > cruise[1] * 2.);
    assert!(tuning.usage(1., 0., 0., 0., 0., 1.)[0] > 0.);
    // Normal bumps are free. A 10 m/s impact now costs 3.75% instead of 37.5%.
    assert_eq!(tuning.usage(1., 1., 20., 0., 2., 1.)[2], 0.);
    let tree = tuning.usage(1., 1., 20., 0., 10., 1.)[2] / WHOLE as f32;
    assert!((tree - 0.0375).abs() < 1e-6);
}

#[test]
fn stronger_and_faster_machines_use_more_fuel() {
    use game_physics::Vehicle;
    let tuning = Tuning::default();
    let fuel = |thirst, speed| tuning.usage(thirst, 1., speed, 0., 0., 1.)[0];
    // No speed is free, also beyond the old limit of 20 m/s.
    for speed in [5., 15., 20., 25., 35., 45.] {
        assert!(fuel(1., speed + 1.) > fuel(1., speed) * 1.01);
    }
    // Top speeds on firm snow, in m/s.
    let models = [
        ("snowmobile", 24.),
        ("saga_440", 29.4),
        ("fjell_600", 34.4),
        ("korp_850", 45.),
    ];
    let mut before = (0., f32::MAX);
    for (model, top) in models {
        let machine = Vehicle::load(&format!("../../config/{model}.ron")).unwrap();
        let thirst = tuning.thirst(machine.power());
        let minutes = tuning.tank as f32 / fuel(thirst, top) / 60.;
        assert!(thirst > before.0 && minutes < before.1, "{model}");
        before = (thirst, minutes);
        // Even the strongest gets well beyond the nearest villages on one tank.
        assert!(minutes * 60. * top > 10_000., "{model}: {minutes} min");
        if model == "snowmobile" {
            assert!((11.5..12.5).contains(&minutes));
        }
        println!("{model} {minutes:.1} min, {:.1} km", minutes * 0.06 * top);
    }
}

#[test]
fn only_an_empty_tank_or_a_broken_belt_stops_the_machine() {
    let tuning = Tuning::default();
    let whole = tuning.new_sled();
    let weak = |sled: Sled| tuning.weakness(sled.parts());
    assert_eq!(weak(whole), 0.);
    assert_eq!(
        weak(Sled {
            body: 6000,
            ..whole
        }),
        0.
    );
    let broken = weak(Sled { body: 0, ..whole });
    assert!(broken > 0.3 && broken < 0.7);
    // A worn belt loses pull gradually and keeps more than half until it breaks.
    let belt = |belt| weak(Sled { belt, ..whole });
    assert_eq!(belt(1500), 0.);
    assert!((belt(750) - 0.2).abs() < 1e-3);
    assert!((belt(1) - 0.4).abs() < 1e-3);
    // Together the worse of the two counts, so the machine still gets home.
    let tired = weak(Sled {
        belt: 1,
        body: 0,
        ..whole
    });
    assert_eq!(tired, broken);
    assert_eq!(weak(Sled { fuel: 0, ..whole }), 1.);
    assert_eq!(weak(Sled { belt: 0, ..whole }), 1.);
}

#[test]
fn carried_items_and_the_camp_put_a_machine_right() {
    let (tuning, mut world) = world();
    let away = Vec3::new(300., 0., 0.);
    let mut seq = 3;
    let mut act = |world: &mut WorldState, action: Action, at, machine| {
        seq += 1;
        world.repair(&defs(), &tuning, 1, at, action.request(seq), machine)
    };
    // Nothing to do yet, and the items stay.
    for id in [9, 11, 13] {
        assert!(!act(&mut world, Action::Use(id), away, Some(1)));
    }
    // A nearly whole machine is not worth a belt or a tool kit.
    world.sleds.insert(
        1,
        Sled {
            belt: GOOD,
            body: GOOD,
            ..tuning.new_sled()
        },
    );
    for id in [11, 13] {
        assert!(!act(&mut world, Action::Use(id), away, Some(1)));
    }
    assert_eq!(world.members[&1].pack.0.len(), 3);
    world.sleds.insert(
        1,
        Sled {
            fuel: 9000,
            belt: 0,
            body: 1000,
        },
    );
    assert!(!act(&mut world, Action::Use(9), away, None));
    // Three litres fit, so two stay in the can.
    assert!(act(&mut world, Action::Use(9), away, Some(1)));
    assert_eq!(world.sleds[&1].fuel, tuning.tank);
    let can = world.members[&1].pack.0[&9];
    assert_eq!((can.condition, can.grams), (40, 800 + 1480));
    assert!(world.valid(&defs()));
    assert!(act(&mut world, Action::Use(11), away, Some(1)));
    assert!(act(&mut world, Action::Use(13), away, Some(1)));
    assert_eq!((world.sleds[&1].belt, world.sleds[&1].body), (WHOLE, 6000));
    assert_eq!(world.members[&1].pack.0.len(), 1);
    // Someone else's item or an old request does nothing.
    assert!(!act(&mut world, Action::Use(10), away, Some(1)));
    let old = Action::Service.request(1);
    assert!(!world.repair(&defs(), &tuning, 1, SERVICE_POINT, old, Some(1)));

    let act = |world: &mut WorldState, at, seq| {
        world.repair(
            &defs(),
            &tuning,
            1,
            at,
            Action::Service.request(seq),
            Some(1),
        )
    };
    assert!(!act(&mut world, away, 50));
    assert!(act(&mut world, SERVICE_POINT, 51));
    assert_eq!(world.sleds[&1], tuning.new_sled());
    let can = world.members[&1].pack.0[&9];
    assert_eq!((can.condition, can.grams), (100, 4500));
    assert!(!act(&mut world, SERVICE_POINT, 52));
}

#[test]
fn a_heavy_backpack_gets_only_the_fuel_it_can_carry() {
    let (tuning, mut world) = world();
    let defs = defs();
    let pack = &mut world.members.get_mut(&1).unwrap().pack;
    let can = pack.0.get_mut(&9).unwrap();
    (can.condition, can.grams) = (0, 800);
    // A fish leaves room for one litre, which weighs 740 grams in this can.
    let fish = Instance::new(9, PACK - pack.grams() as u32 - 750);
    assert!(pack.insert(&defs, PACK, 500, fish));
    world.next = 501;
    let mut service = |seq| {
        let request = Action::Service.request(seq);
        let done = world.repair(&defs, &tuning, 1, SERVICE_POINT, request, Some(1));
        assert!(world.valid(&defs));
        let member = &world.members[&1];
        let can = member.pack.0[&9];
        (done, can.condition, can.grams, reply(member, SERVICE, None))
    };
    let done = "Done. You cannot carry more fuel in your cans".to_string();
    assert_eq!(service(50), (true, 20, 1540, done));
    let heavy = "Your backpack is too heavy for more fuel".to_string();
    assert_eq!(service(51), (false, 20, 1540, heavy));
}

#[test]
fn workshop_charges_once_only_for_needed_repairs() {
    let (tuning, mut world) = world();
    let bay = crate::wilds::village::home(world.seed)
        .workshop()
        .extend(0.)
        .xzy();
    let act = |w: &mut WorldState, at, seq, machine| {
        w.repair(
            &defs(),
            &tuning,
            1,
            at,
            Action::Workshop.request(seq),
            machine,
        )
    };
    world.sleds.insert(
        1,
        Sled {
            fuel: 120,
            belt: 0,
            body: 50,
        },
    );
    // A broken belt and a wrecked engine cost nearly the full price.
    assert_eq!(tuning.price(&world.sleds[&1]), Some(199));
    world.members.get_mut(&1).unwrap().money = 198;
    assert!(!act(&mut world, bay, 4, Some(1)));
    let price = tuning.price(&world.sleds[&1]);
    let member = &world.members[&1];
    assert_eq!(reply(member, WORKSHOP, price), "Need 199 kr for repairs");
    world.members.get_mut(&1).unwrap().money = 250;
    assert!(!act(&mut world, SERVICE_POINT, 5, Some(1)));
    assert!(!act(&mut world, bay, 6, None));
    assert!(act(&mut world, bay, 7, Some(1)));
    assert!(!act(&mut world, bay, 7, Some(1)));
    assert!(!act(&mut world, bay, 8, Some(1)));
    assert_eq!(world.members[&1].money, 51);
    assert_eq!(
        world.sleds[&1],
        Sled {
            fuel: 120,
            ..tuning.new_sled()
        }
    );
}

#[test]
fn the_workshop_price_follows_the_damage() {
    let tuning = Tuning::default();
    let price = |belt, body| {
        tuning.price(&Sled {
            fuel: 0,
            belt,
            body,
        })
    };
    assert_eq!(price(WHOLE, WHOLE), None);
    assert_eq!(price(WHOLE, WHOLE - 1), Some(25));
    assert_eq!(price(WHOLE / 2, WHOLE / 2), Some(112));
    assert_eq!(price(0, 0), Some(200));
    assert!(price(WHOLE, 5000) < price(WHOLE, 2000));
}

#[test]
fn protection_freezes_usage_and_overrides_a_disabled_sled_until_switched_off() {
    use game_physics::{VehicleControl, VehicleState};
    use game_player::Snowmobile;
    let (tuning, state) = world();
    let mut app = App::new();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_secs(1));
    app.insert_resource(time)
        .insert_resource(tuning)
        .insert_resource(state)
        .init_resource::<Meters>()
        .add_systems(Update, measure);
    let rider = app.world_mut().spawn_empty().id();
    let mut impact = VehicleState::default();
    impact.knock = 10.;
    let id = app
        .world_mut()
        .spawn((
            Snowmobile::ridden_by(rider),
            impact,
            VehicleControl {
                throttle: 1.,
                ..default()
            },
        ))
        .id();
    app.world_mut().resource_mut::<Meters>().protected = true;
    app.update();
    assert_eq!(
        app.world().resource::<Meters>().left(1),
        Some(Tuning::default().new_sled().parts())
    );
    app.world_mut()
        .resource_mut::<WorldState>()
        .sleds
        .insert(1, Sled::default());
    app.update();
    assert_eq!(app.world().get::<Snowmobile>(id).unwrap().weakness, 0.);
    app.world_mut().resource_mut::<Meters>().protected = false;
    app.update();
    assert_eq!(app.world().get::<Snowmobile>(id).unwrap().weakness, 1.);
}

/// One second at full throttle that ends in a 10 m/s impact.
fn crash(npc: bool) -> App {
    use game_physics::{VehicleControl, VehicleState};
    use game_player::{NpcSnowmobile, Snowmobile};
    let (tuning, mut state) = world();
    let slot = crate::gear::dealer::Slot {
        owner: 1,
        fleet: default(),
        trial: None,
    };
    state.garages.insert(1, slot);
    let mut app = App::new();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_secs(1));
    app.insert_resource(time)
        .insert_resource(tuning)
        .insert_resource(state)
        .init_resource::<Meters>()
        .init_resource::<crate::multiplayer::SledCommands>()
        .add_systems(Update, measure);
    let rider = app.world_mut().spawn_empty().id();
    let mut impact = VehicleState::default();
    impact.knock = 10.;
    let control = VehicleControl {
        throttle: 1.,
        ..default()
    };
    let mut machine = app.world_mut().spawn((
        Snowmobile::ridden_by(rider),
        Transform::default(),
        impact,
        control,
    ));
    if npc {
        machine.insert(NpcSnowmobile);
    }
    app.update();
    app
}

#[test]
fn a_machine_driven_by_the_game_never_uses_the_players_fuel() {
    assert!(crash(false).world().resource::<Meters>().left(1).is_some());
    assert!(crash(true).world().resource::<Meters>().left(1).is_none());
}

#[test]
fn damage_from_just_before_a_repair_does_not_return_after_it() {
    use bevy::ecs::system::RunSystemOnce;
    let mut app = crash(false);
    app.world_mut()
        .run_system_once(|mut garage: Garage, mut world: ResMut<WorldState>| {
            let whole = garage.tuning.new_sled();
            let wear = |garage: &mut Garage, world: &mut WorldState, flush| {
                garage.collect(world, |_, _| true, 0., flush)
            };
            // The crash is not reported yet, so the host would see nothing to repair.
            assert!(!wear(&mut garage, &mut world, false));
            assert_eq!(world.sleds[&1], whole);
            assert!(wear(&mut garage, &mut world, true));
            assert!((9625..=9626).contains(&world.sleds[&1].body));
            let request = Action::Service.request(4);
            let tuning = garage.tuning.clone();
            assert!(world.repair(&defs(), &tuning, 1, SERVICE_POINT, request, Some(1)));
            garage.settle(&world);
            assert!(!wear(&mut garage, &mut world, true));
            assert_eq!(world.sleds[&1], whole);
            let left = garage.gauges(1).unwrap();
            assert!(left.iter().zip(whole.parts()).all(|(a, b)| b - a < 1.));
        })
        .unwrap();
}

#[test]
fn bad_settings_name_the_field() {
    let good = include_str!("../../../../../config/upkeep.ron");
    for (from, to, field) in [
        ("tank: 12000", "tank: 0", "tank"),
        ("pace: 24.", "pace: 0.", "pace"),
        ("limp: 0.45", "limp: 2.", "limp"),
        ("wreck: 200", "wreck: 10", "wreck"),
        ("worn: 15.", "worn: 0.", "worn"),
        ("idle: 120.", "idle: 5000.", "full"),
    ] {
        assert!(good.contains(from));
        let tuning: Tuning = ron::from_str(&good.replace(from, to)).unwrap();
        assert!(tuning.validate().unwrap_err().contains(field));
    }
}
