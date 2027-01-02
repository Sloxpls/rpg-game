use super::*;
use crate::gear::{action::Action, places::LOCKER};
use game_network::HOST_ID as ID;
const AT: Vec3 = Vec3::new(72., -4., -86.);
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
        let now = index as f64 * 20.;
        for (op, t) in [
            (Input::Drill, now),
            (Input::Lower, now + 0.1),
            (Input::Strike, now + 12.),
        ] {
            advance(c.members.get_mut(&ID).unwrap(), &c.holes, at, t, &defs);
            seq += 1;
            let action = input(&c, &c.members[&ID], at, false).unwrap();
            assert_eq!(action as u8, op as u8);
            c.fish(&defs, ID, at, Action::Fish(action).request(seq), t);
            assert!(c.members[&ID].success);
        }
        assert_eq!(c.holes.len(), index + 1);
        assert!(matches!(c.members[&ID].line, Line::Landed(..)));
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
    tick(&mut c, AT, 14.);
    tick(&mut c, AT, 17.);
    assert_eq!(c.members[&ID].line, Line::Missed);
    send(&mut c, Input::Lower, 12, AT, 18.);
    tick(&mut c, AT, 30.);
    assert!(send(&mut c, Input::Strike, 13, AT, 30.1));
    assert!(!send(&mut c, Input::Strike, 13, AT, 30.1));
    assert_eq!(c.next, 16);
    let caught = c.members[&ID].pack.0[&15];
    assert_eq!(c.members[&ID].line, Line::Landed(caught.kind, caught.grams));
    assert!(defs.worth(caught).is_some());
    c.members
        .get_mut(&ID)
        .unwrap()
        .pack
        .0
        .get_mut(&15)
        .unwrap()
        .grams = PACK - 5165;
    send(&mut c, Input::Lower, 14, AT, 31.);
    tick(&mut c, AT, 43.);
    assert!(!send(&mut c, Input::Strike, 15, AT, 43.1));
    assert_eq!(c.members[&ID].line, Line::Full);
    assert_eq!(c.next, 16);
    assert!(c.valid(&defs));
}
#[test]
fn depth_decides_the_species_and_big_fish_are_rare() {
    let defs = Catalog::load("../../content/items.ron").unwrap();
    let share = |depth: f32, kind: Item| {
        let caught = (0..1000).filter(|i| species(&defs, depth, *i as f32 / 1000.) == kind);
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
fn invalid_fish_settings_fail_loading() {
    let path = std::env::temp_dir().join(format!("perch-{}.ron", std::process::id()));
    let data = include_str!("../../../../../content/items.ron");
    for invalid in [
        data.replace("1.4", "0.0"),
        data.replace("1350", "10"),
        data.replace("wait_s: 6.0", "wait_s: NaN"),
        data.replace("(1.5, 7.0)", "(7.0, 1.5)"),
        data.replace("sell: 90", "sell: 0"),
        data.replace("buy: Some(700)", "buy: Some(0)"),
    ] {
        std::fs::write(&path, invalid).unwrap();
        assert!(Catalog::load(path.to_str().unwrap()).is_err());
    }
    std::fs::remove_file(path).unwrap();
}
