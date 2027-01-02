//! Shopkeepers and lamplight. They appear together with the visible chunk, and only for looks:
//! the host decides about trades from the customer's place alone.
use super::{super::surface::Surfaces, evening::Lamplight, smoke::Chimney, *};
use game_app::avatar::Figure;
use game_core::Player;

/// A shopkeeper looks at customers this close.
const NOTICE: f32 = 7.;

#[derive(Component)]
pub(in crate::wilds) struct Keeper {
    /// Towards the door.
    rest: Quat,
}

/// Add the people and lights of a chunk as children of its entity.
pub(in crate::wilds) fn furnish(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    surfaces: &Surfaces,
    chunk: Entity,
    seed: u32,
    key: IVec2,
) {
    let Some(village) = in_chunk(seed, key) else {
        return;
    };
    let [lantern, bulb] =
        [house::FLAME, house::BULB].map(|half| meshes.add(Cuboid::from_size(half * 2.)));
    let light = |commands: &mut Commands,
                 pose: Transform,
                 at: Vec3,
                 shape: &Handle<Mesh>,
                 hours,
                 intensity,
                 range| {
        let at = Transform::from_translation(pose * at).with_rotation(pose.rotation);
        let bulb = (
            ChildOf(chunk),
            at,
            Mesh3d(shape.clone()),
            MeshMaterial3d(surfaces.glow.clone()),
            bevy::light::NotShadowCaster,
        );
        let bulb = commands.spawn(bulb).id();
        // A light on the drawn lamp would go out whenever the lamp is out of view.
        let shine = (
            ChildOf(chunk),
            at,
            PointLight {
                color: Color::srgb(1., 0.72, 0.42),
                intensity,
                range,
                ..default()
            },
        );
        let shine = commands.spawn(shine).id();
        for part in [bulb, shine] {
            if let Some(hours) = hours {
                commands.entity(part).insert(hours);
            }
        }
    };
    for (i, at) in LAMPS
        .map(|at| village.place(at.into()))
        .into_iter()
        .enumerate()
    {
        if inside(key, at) {
            light(
                commands,
                pose(seed, key, at, 0.),
                house::LANTERN,
                &lantern,
                Some(Lamplight::street(village.roll(290 + i as u32))),
                90_000.,
                14.,
            );
        }
    }
    for (i, house) in village.houses().iter().enumerate() {
        if !inside(key, house.at) {
            continue;
        }
        let pose = pose(seed, key, house.at, house.turn);
        let shop = house.usage == Use::Shop;
        let hours = if shop {
            Lamplight::shop()
        } else {
            Lamplight::home(&village, i)
        };
        light(
            commands,
            pose,
            house.light(),
            &bulb,
            // The keeper always has light to work by.
            (!shop).then_some(hours),
            130_000.,
            house.half.x + 3.5,
        );
        commands.spawn((
            ChildOf(chunk),
            pose,
            hours,
            Name::new("Lit windows"),
            Mesh3d(meshes.add(house.panes())),
            MeshMaterial3d(surfaces.pane.clone()),
            bevy::light::NotShadowCaster,
        ));
        commands.spawn((
            ChildOf(chunk),
            Chimney(village.roll(280 + i as u32)),
            Transform::from_translation(pose * house.chimney()),
        ));
        if shop {
            // Figures look along -Z.
            let rest = pose.rotation * Quat::from_rotation_y(std::f32::consts::PI);
            let coat = village.pick(
                5,
                &[[0.10, 0.20, 0.34], [0.36, 0.07, 0.05], [0.10, 0.24, 0.15]],
            );
            commands.spawn((
                ChildOf(chunk),
                Name::new(village.keeper()),
                Keeper { rest },
                Figure {
                    coat: Color::linear_rgb(coat[0], coat[1], coat[2]),
                    hat: village.pick(
                        6,
                        &[
                            Color::srgb(0.70, 0.16, 0.12),
                            Color::srgb(0.86, 0.83, 0.74),
                            Color::srgb(0.16, 0.26, 0.42),
                        ],
                    ),
                    hair: village.pick(
                        7,
                        &[
                            Color::srgb(0.80, 0.78, 0.74),
                            Color::srgb(0.42, 0.24, 0.12),
                            Color::srgb(0.84, 0.62, 0.30),
                        ],
                    ),
                    beard: village.roll(8) < 0.5,
                    apron: true,
                },
                Transform::from_translation(pose * house::KEEPER).with_rotation(rest),
            ));
        }
    }
}

/// Turn towards the nearest customer.
pub(in crate::wilds) fn greet(
    time: Res<Time>,
    players: Query<&Transform, (With<Player>, Without<Keeper>)>,
    chunks: Query<&Transform, (Without<Player>, Without<Keeper>)>,
    mut keepers: Query<(&Keeper, &ChildOf, &mut Transform), Without<Player>>,
) {
    for (keeper, chunk, mut pose) in &mut keepers {
        let Ok(origin) = chunks.get(chunk.parent()) else {
            continue;
        };
        let here = origin.translation + pose.translation;
        let customer = players
            .iter()
            .map(|p| p.translation - here)
            .filter(|way| way.length() < NOTICE)
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        let wanted = customer.map_or(keeper.rest, |way| {
            Transform::default()
                .looking_to(
                    way.with_y(0.).normalize_or(keeper.rest * Vec3::NEG_Z),
                    Vec3::Y,
                )
                .rotation
        });
        let blend = -(-time.delta_secs() * 5.).exp_m1();
        pose.rotation = pose.rotation.slerp(wanted, blend);
    }
}

#[test]
fn one_keeper_per_village_stands_behind_the_counter_and_faces_customers() {
    use super::super::{DEFAULT_SEED, square};
    for village in closest(DEFAULT_SEED, Vec2::ZERO) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(Update, greet);
        for key in square(super::super::sector(village.at), 2) {
            let chunk = app.world_mut().spawn(super::super::at(key)).id();
            furnish(
                &mut app.world_mut().commands(),
                &mut default(),
                &super::super::surface::create(&mut default(), &mut default()),
                chunk,
                DEFAULT_SEED,
                key,
            );
        }
        app.world_mut().flush();
        let world = app.world_mut();
        let lights = world.query::<&PointLight>().iter(world).count();
        assert_eq!(lights, village.houses().len() + LAMPS.len());
        let (chunk, pose) = world
            .query_filtered::<(&ChildOf, &Transform), With<Keeper>>()
            .single(world)
            .map(|(chunk, pose)| (chunk.parent(), *pose))
            .unwrap();
        let at = world.get::<Transform>(chunk).unwrap().translation + pose.translation;
        let shop = village.shop();
        let reach = at.xz().distance(shop);
        assert!((reach - (house::CUSTOMER - house::KEEPER.z)).abs() < 0.01);
        // At rest the keeper faces the place in front of the counter.
        let way = (shop - at.xz()).normalize();
        assert!(pose.forward().xz().dot(way) > 0.999);
        assert_eq!(
            super::super::sector(at.xz()).x * SIDE,
            (at.x / SIDE as f32).floor() as i32 * SIDE
        );
    }
}
