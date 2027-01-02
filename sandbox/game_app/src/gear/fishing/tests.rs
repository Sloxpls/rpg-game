use super::*;
use crate::gear::{action::Action, places::LOCKER};
use game_network::HOST_ID as ID;
const AT: Vec3 = Vec3::new(72., -4., -86.);
fn finish(c: &mut WorldState, defs: &Catalog, at: Vec3, seq: &mut u32) {
    assert!(matches!(c.members[&ID].line, Line::Reeling(..)));
    for _ in 0..12 {
        let action = match c.members[&ID].line {
            Line::Reeling(..) => Action::Reel,
            Line::Caught(_, _, 0) => return,
            Line::Caught(..) => Action::Whack,
            _ => panic!("lost fish"),
        };
        *seq += 1;
        c.handle_catch(defs, ID, at, action.request(*seq), 0.);
        assert!(c.members[&ID].success);
    }
    panic!("catch did not finish")
}

#[test]
fn drill_again_after_landing_and_changing_lakes() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let mut c = WorldState::fresh(&defs);
    c.members.insert(ID, Member::default());
    for id in 2..=4 {
        assert!(c.carry(&defs, ID, LOCKER, Action::Take(id).request(id)));
    }
    let mut seq = 4;
    for (index, at) in [
        AT,
        AT + Vec3::X * 6.,
        (-100..100)
            .map(|i| Vec3::new(i as f32 * 30., -4., 600.))
            .find(|&at| placement(&c, &c.members[&ID], at).is_ok())
            .unwrap(),
    ]
    .into_iter()
    .enumerate()
    {
        let now = index as f64 * 65.;
        for (op, t) in [
            (Input::Drill, now),
            (Input::Lower, now + 0.1),
            (Input::Strike, now + 61.),
        ] {
            advance(c.members.get_mut(&ID).unwrap(), &c.holes, at, t, &defs);
            seq += 1;
            let action = input(&c, &c.members[&ID], at, false).unwrap();
            assert_eq!(action as u8, op as u8);
            c.fish(&defs, ID, at, Action::Fish(action).request(seq), t);
            assert!(c.members[&ID].success);
        }
        assert_eq!(c.holes.len(), index + 1);
        finish(&mut c, &defs, at, &mut seq);
        seq += 1;
        assert!(c.handle_catch(&defs, ID, at, Action::Keep.request(seq), now + 62.));
    }
}
#[test]
fn host_checks_ice_gear_distance_time_and_capacity() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let mut c = WorldState::fresh(&defs);
    c.members.insert(ID, Member::default());
    let send = |c: &mut WorldState, op, seq, at, now| {
        c.fish(&defs, ID, at, Action::Fish(op).request(seq), now)
    };
    let tick = |c: &mut WorldState, at, now| {
        advance(c.members.get_mut(&ID).unwrap(), &c.holes, at, now, &defs)
    };
    send(&mut c, Input::Drill, 1, AT, 0.);
    assert!(c.holes.is_empty());
    for id in 2..=4 {
        assert!(c.carry(&defs, ID, LOCKER, Action::Take(id).request(id)));
    }
    send(&mut c, Input::Drill, 5, Vec3::ZERO, 0.);
    assert!(c.holes.is_empty());
    send(&mut c, Input::Drill, 6, AT, 0.);
    send(&mut c, Input::Drill, 7, AT, 0.);
    assert_eq!(c.holes.len(), 1);
    send(&mut c, Input::Lower, 8, AT, 0.);
    send(&mut c, Input::Strike, 9, AT, 0.1);
    assert_eq!(c.members[&ID].line, Line::Missed);
    send(&mut c, Input::Lower, 10, AT, 1.);
    assert!(tick(&mut c, AT + Vec3::X * 4., 1.1));
    assert_eq!(c.members[&ID].line, Line::Idle);
    send(&mut c, Input::Lower, 11, AT, 2.);
    tick(&mut c, AT, 62.);
    tick(&mut c, AT, 65.);
    assert_eq!(c.members[&ID].line, Line::Missed);
    send(&mut c, Input::Lower, 12, AT, 66.);
    tick(&mut c, AT, 126.);
    assert!(!send(&mut c, Input::Strike, 13, AT, 126.1));
    assert!(c.members[&ID].success);
    let hooked = c.members[&ID].line;
    assert!(!send(&mut c, Input::Strike, 13, AT, 126.1));
    assert_eq!(c.members[&ID].line, hooked);
    let mut seq = 13;
    finish(&mut c, &defs, AT, &mut seq);
    assert!(c.handle_catch(&defs, ID, AT, Action::Keep.request(seq + 1), 126.9));
    assert_eq!(c.next, 16);
    let caught = c.members[&ID].pack.0[&15];
    assert_eq!(c.members[&ID].line, Line::Idle);
    assert!(defs.worth(caught).is_some());
    c.members
        .get_mut(&ID)
        .unwrap()
        .pack
        .0
        .get_mut(&15)
        .unwrap()
        .grams = PACK - 5165;
    send(&mut c, Input::Lower, 30, AT, 127.);
    tick(&mut c, AT, 187.);
    send(&mut c, Input::Strike, 31, AT, 187.1);
    let mut seq = 31;
    finish(&mut c, &defs, AT, &mut seq);
    assert!(!c.handle_catch(&defs, ID, AT, Action::Keep.request(seq + 1), 189.));
    assert!(matches!(c.members[&ID].line, Line::Caught(_, _, 0)));
    assert_eq!(c.next, 16);
    assert!(c.valid(&defs));
}
#[test]
fn depth_decides_the_species_and_big_fish_are_rare() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let share = |depth: f32, kind: Item| {
        let caught =
            (0..1000).filter(|i| species(&defs, depth, *i as f32 / 1000., None, false) == kind);
        caught.count() as f32 / 1000.
    };
    let (perch, pike, whitefish) = (5, 9, 10);
    assert!(share(1., pike) > 0.5 && share(1., whitefish) < 0.05);
    let most = share(4.5, pike).max(share(4.5, whitefish));
    assert!(share(4.5, perch) > most * 1.5);
    // Deep fishing should still produce more than one species in a session.
    // Check a continuum, not just the boundaries of the preferred ranges.
    for half_metre in 12..=60 {
        let depth = half_metre as f32 * 0.5;
        assert!(share(depth, perch) >= 0.08, "perch at {depth} m");
        assert!(share(depth, pike) >= 0.07, "pike at {depth} m");
        assert!(share(depth, whitefish) >= 0.40, "whitefish at {depth} m");
        if depth >= 9. {
            assert!(share(depth, whitefish) > 0.50);
        }
    }
    assert!(share(10., perch) > 0.18);
    assert!(share(10., pike) > 0.08);
    // Every species can be caught in the first lake.
    let depths: Vec<_> = (0..30)
        .map(|i| lakes::depth(crate::wilds::DEFAULT_SEED, Vec2::new(72., -86. + i as f32)))
        .collect();
    for kind in [perch, pike, whitefish] {
        assert!(
            depths
                .iter()
                .any(|&depth| depth > 0.3 && share(depth, kind) > 0.4)
        );
    }
    // The rolls are spread evenly and differ between neighbouring events.
    let rolls: Vec<_> = (0..4000).map(|i| chance([7, i / 50, i % 50, 3])).collect();
    for tenth in 0..10 {
        let count = rolls.iter().filter(|r| (**r * 10.) as i32 == tenth).count();
        assert!((330..470).contains(&count), "{tenth}: {count}");
    }
}
#[test]
fn repeated_drops_in_deep_water_offer_all_species() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let mut c = WorldState::fresh(&defs);
    c.members.insert(ID, Member::default());
    for id in 2..=4 {
        assert!(c.carry(&defs, ID, LOCKER, Action::Take(id).request(id)));
    }
    c.fish(&defs, ID, AT, Action::Fish(Input::Drill).request(5), 0.);
    let depth = lakes::depth(c.seed, c.holes[0].point.into());
    assert!(depth > 8.);
    let mut counts = std::collections::BTreeMap::new();
    for n in 0..200 {
        let seq = 6 + n * 2;
        let now = f64::from(n) * 2.;
        c.fish(&defs, ID, AT, Action::Fish(Input::Lower).request(seq), now);
        let Line::Waiting(_, _, kind) = c.members[&ID].line else {
            panic!("expected a waiting line");
        };
        *counts.entry(kind).or_insert(0) += 1;
        // Deliberately miss to test the next independent drop without
        // filling the pack or changing the lake or fishing equipment.
        c.fish(
            &defs,
            ID,
            AT,
            Action::Fish(Input::Strike).request(seq + 1),
            now + 0.1,
        );
        assert_eq!(c.members[&ID].line, Line::Missed);
    }
    assert!(counts[&5] >= 20, "{counts:?}");
    assert!(counts[&9] >= 10, "{counts:?}");
    assert!(
        counts[&10] > counts[&5] && counts[&10] > counts[&9],
        "{counts:?}"
    );
}
#[test]
fn upgraded_tackle_and_lake_affinity_change_the_catch() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let seed = crate::wilds::DEFAULT_SEED;
    let lakes: Vec<_> = (0..100).map(|x| favourite(seed, [x, 7])).collect();
    for (kind, depth) in [(11, 4.), (12, 12.)] {
        assert!(lakes.contains(&kind));
        let count = |local, glow| {
            (0..1000)
                .filter(|n| species(&defs, depth, *n as f32 / 1000., local, glow) == kind)
                .count()
        };
        assert!(count(Some(kind), false) > count(None, false));
        assert!(count(Some(kind), true) > count(Some(kind), false));
    }
    let mut c = WorldState::fresh(&defs);
    let mut m = Member::default();
    for kind in [CARBON, GLOW] {
        assert!(m.pack.insert(
            &defs,
            PACK,
            c.next,
            Instance::new(kind, defs.0[&kind].grams)
        ));
        c.next += 1;
    }
    c.members.insert(ID, m);
    c.holes.push(Hole {
        point: AT.xz().to_array(),
        lake: Some([1, 2]),
    });
    for n in 0..200 {
        let seq = n * 3 + 1;
        let now = f64::from(n) * 70.;
        c.fish(&defs, ID, AT, Action::Fish(Input::Lower).request(seq), now);
        let (_, t, kind) = c.members[&ID].line.active().unwrap();
        assert!((20.0..=60.).contains(&(t - now)));
        c.fish(
            &defs,
            ID,
            AT,
            Action::Fish(Input::Jig).request(seq + 1),
            now,
        );
        let m = c.members.get_mut(&ID).unwrap();
        let (_, jigged, _) = m.line.active().unwrap();
        assert!((now + 1. ..=now + 40.).contains(&jigged) && jigged < t);
        assert!(!advance(m, &c.holes, AT, jigged - 0.01, &defs));
        assert!(advance(m, &c.holes, AT, jigged, &defs));
        let (_, end, _) = m.line.active().unwrap();
        assert!(
            (end - jigged - defs.0[&kind].fish.as_ref().unwrap().strike_s - 0.45).abs() < 0.00001
        );
        assert!(advance(m, &c.holes, AT, end, &defs));
    }
}

#[test]
fn both_rods_can_be_held_and_stowed_but_never_deleted_as_fish() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    for kind in [ROD, CARBON] {
        let mut c = WorldState::fresh(&defs);
        let mut m = Member::default();
        let id = c.next;
        assert!(
            m.pack
                .insert(&defs, PACK, id, Instance::new(kind, defs.0[&kind].grams))
        );
        c.next += 1;
        c.members.insert(ID, m);
        c.carry(&defs, ID, AT, Action::Hold(id).request(1));
        assert_eq!(c.members[&ID].line, Line::Holding(id));
        assert!(c.valid(&defs));
        assert!(!c.carry(&defs, ID, AT, Action::Release(id).request(2)));
        c.carry(&defs, ID, AT, Action::Hold(id).request(3));
        assert_eq!(c.members[&ID].line, Line::Idle);
        assert!(c.members[&ID].pack.0.contains_key(&id));
    }
}

#[test]
fn held_catch_stays_unique_and_only_its_owner_can_release_it() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let mut c = WorldState::fresh(&defs);
    let mut m = Member::default();
    let serial = c.next;
    assert!(m.pack.insert(&defs, PACK, serial, Instance::new(12, 765)));
    c.next += 1;
    c.members.insert(ID, m);
    c.members.insert(ID + 1, Member::default());
    assert!(!c.carry(&defs, ID + 1, AT, Action::Release(serial).request(1)));
    assert!(!c.carry(&defs, ID, AT, Action::Hold(serial).request(1)));
    assert_eq!(c.members[&ID].line, Line::Holding(serial));
    assert_eq!(
        crate::gear::session::decode(&crate::gear::session::encode(&c), &defs),
        Some(c.clone())
    );
    assert!(c.carry(&defs, ID, LOCKER, Action::Store(serial).request(2)));
    assert_eq!(c.members[&ID].line, Line::Idle);
    assert!(c.carry(&defs, ID, LOCKER, Action::Take(serial).request(3)));
    assert!(c.carry(&defs, ID, LOCKER, Action::Take(2).request(4)));
    assert!(!c.carry(&defs, ID, AT, Action::Release(2).request(5)));
    c.carry(&defs, ID, AT, Action::Hold(serial).request(6));
    assert!(c.carry(&defs, ID, AT, Action::Release(serial).request(7)));
    assert!(!c.carry(&defs, ID, AT, Action::Release(serial).request(7)));
    let m = &c.members[&ID];
    assert_eq!(m.line, Line::Idle);
    assert_eq!(m.money, 0);
    assert!(!m.pack.0.contains_key(&serial));
    assert!(c.valid(&defs));
}

#[test]
fn invalid_fish_settings_fail_loading() {
    let path = std::env::temp_dir().join(format!("perch-{}.ron", std::process::id()));
    let data = include_str!("../../../../../content/items.ron");
    for invalid in [
        data.replace("1.4", "0.0"),
        data.replace("1350", "10"),
        data.replace("wait_s: 36.0", "wait_s: NaN"),
        data.replace("(1.5, 7.0)", "(7.0, 1.5)"),
        data.replace("sell: 90", "sell: 0"),
        data.replace("buy: Some(700)", "buy: Some(0)"),
    ] {
        std::fs::write(&path, invalid).unwrap();
        assert!(Catalog::load(path.to_str().unwrap()).is_err());
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn fish_are_longer_and_heavier_in_a_lake_that_people_tell_of() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    for fish in defs.0.values().filter_map(|d| d.fish.as_ref()) {
        let grams: [Vec<f32>; 2] = [false, true].map(|famous| {
            (0..1000)
                .map(|n| {
                    fish.min_g as f32
                        + (fish.max_g - fish.min_g) as f32 * size(n as f32 / 1000., famous)
                })
                .collect()
        });
        let mean = |all: &[f32]| all.iter().sum::<f32>() / all.len() as f32;
        let length = |all: &[f32]| {
            mean(
                &all.iter()
                    .map(|&g| fish.length_cm(g as u32))
                    .collect::<Vec<_>>(),
            )
        };
        let [usual, famous] = &grams;
        let heavier = mean(famous) / mean(usual);
        let longer = length(famous) / length(usual);
        assert!((1.5..2.2).contains(&heavier), "{heavier}");
        assert!((1.15..1.5).contains(&longer), "{longer}");
        // The one that people tell of stays far ahead.
        assert!(famous.iter().all(|&g| g < fish.max_g as f32 * 1.26));
        // Luck still decides.
        assert!(famous.iter().zip(usual).all(|(a, b)| a >= b) && famous[20] < mean(usual));
    }
}
