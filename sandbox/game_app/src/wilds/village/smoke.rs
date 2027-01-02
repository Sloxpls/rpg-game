//! Smoke from chimneys. A puff's place follows from the time and the wind, so nothing is simulated
//! and all smoke is one mesh.
use super::super::weather::Weather;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
    time::{Real, Virtual},
};
use game_world::Phase;

/// Seconds until a puff has dissolved.
const LIFE: f32 = 11.;
const PUFFS: usize = 14;
/// The fog hides what is farther away.
const REACH: f32 = 200.;
/// Enough for the largest village.
const MOST: usize = 12 * PUFFS;
const CALM: Vec3 = Vec3::new(0.55, 0.85, 0.2);
const STORM: Vec3 = Vec3::new(5., 0.25, 1.6);

/// Where smoke comes out, with a fixed number from 0 to 1 that sets this fire apart.
#[derive(Component)]
pub(super) struct Chimney(pub f32);

#[derive(Component)]
struct Cloud;

pub(in crate::wilds) fn install(app: &mut App) {
    // The local multiplayer tests use the same world plugin without a renderer.
    if app.get_sub_app(bevy::render::RenderApp).is_some() {
        app.add_systems(OnEnter(Phase::Sandbox), spawn).add_systems(
            PostUpdate,
            draw.after(TransformSystems::Propagate)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
                .run_if(in_state(Phase::Sandbox)),
        );
    }
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let indices = (0..MOST as u32)
        .flat_map(|i| [0, 1, 2, 0, 2, 3].map(|corner| 4 * i + corner))
        .collect();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_indices(Indices::U32(indices))
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; 4 * MOST])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            [[0., 0.], [0., 1.], [1., 1.], [1., 0.]].repeat(MOST),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.; 4]; 4 * MOST]);
    commands.spawn((
        Cloud,
        Name::new("Chimney smoke"),
        DespawnOnExit(Phase::Sandbox),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            base_color_texture: Some(images.add(game_app::avatar::smoke_texture())),
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

struct Puff {
    at: Vec3,
    radius: f32,
    /// How much it covers, from 0 to 1.
    cover: f32,
    angle: f32,
}

/// One puff of a fire at this time.
fn puff(fire: f32, index: usize, seconds: f64, storm: f32) -> Puff {
    let turn = seconds / f64::from(LIFE) + f64::from(fire) + index as f64 / PUFFS as f64;
    let t = turn.fract() as f32;
    let age = t * LIFE;
    // Differs from puff to puff, and each time a puff starts again.
    let odd = (turn.floor() as f32 * 0.618 + index as f32 * 0.377 + fire) % 1.;
    let drift = CALM.lerp(STORM, storm) * age;
    let sway = Vec3::new(
        (age * 0.7 + odd * 6.).sin(),
        0.,
        (age * 0.5 + odd * 9.).cos(),
    ) * (0.07 * age);
    let fade = (t / 0.06).min(1.) * (1. - t).powf(1.4);
    Puff {
        at: drift + sway,
        radius: 0.28 + (0.17 + odd * 0.07) * age,
        cover: (0.68 + fire * 0.22) * fade,
        angle: odd * std::f32::consts::TAU + age * (odd - 0.5) * 0.4,
    }
}

fn draw(
    (real, game): (Res<Time<Real>>, Res<Time<Virtual>>),
    weather: Option<Res<Weather>>,
    camera: Query<(&GlobalTransform, &AmbientLight, &DistanceFog), With<Camera3d>>,
    chimneys: Query<(&GlobalTransform, &Chimney)>,
    mut cloud: Query<(&Mesh3d, &mut Visibility), With<Cloud>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (Ok((camera, ambient, fog)), Ok((mesh, mut visible))) =
        (camera.single(), cloud.single_mut())
    else {
        return;
    };
    let eye = camera.translation();
    let storm = weather.map_or(0., |w| w.weights(w.now(&real, &game)).z);
    let seconds = game.elapsed_secs_f64();
    let mut puffs: Vec<_> = chimneys
        .iter()
        .filter(|(pose, _)| pose.translation().distance(eye) < REACH)
        .flat_map(|(pose, chimney)| {
            (0..PUFFS).map(move |i| {
                let mut puff = puff(chimney.0, i, seconds, storm);
                puff.at += pose.translation();
                (puff.at.distance_squared(eye), puff)
            })
        })
        .collect();
    visible.set_if_neq(if puffs.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    });
    if puffs.is_empty() {
        return;
    }
    let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
        return;
    };
    // The farthest first, as blending needs.
    puffs.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let (right, up) = (camera.right() * 1., camera.up() * 1.);
    // Grayer than the air by day, and paler than the sky at night.
    let day = (ambient.brightness / 900.).clamp(0., 1.);
    let air = fog.color.to_linear();
    let gray = Vec3::new(air.red, air.green, air.blue) * (2. - 1.25 * day) + 0.02 * (1. - day);
    let mut positions = vec![[0.; 3]; 4 * MOST];
    let mut colors = vec![[0.; 4]; 4 * MOST];
    for (slot, (_, puff)) in puffs.iter().take(MOST).enumerate() {
        let (sin, cos) = puff.angle.sin_cos();
        let x = (right * cos + up * sin) * puff.radius;
        let y = (up * cos - right * sin) * puff.radius;
        for (corner, way) in [y - x, -x - y, x - y, x + y].into_iter().enumerate() {
            positions[4 * slot + corner] = (puff.at + way).to_array();
            colors[4 * slot + corner] = gray.extend(puff.cover).to_array();
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

#[test]
fn smoke_rises_thins_out_and_bends_in_a_storm() {
    for i in 0..PUFFS {
        for step in 0..200 {
            let at = |storm| puff(0.3, i, 5000. + f64::from(step) * 0.1, storm);
            let (calm, storm) = (at(0.), at(1.));
            assert!(calm.at.y >= 0. && calm.at.y <= 10. && calm.radius < 3.5);
            assert!((0. ..0.91).contains(&calm.cover));
            assert!(storm.at.y <= calm.at.y && storm.at.x >= calm.at.x);
        }
    }
    // A puff only starts again once it is invisible.
    let jumps = (0..2000).filter(|&n| {
        let at = |n: i32| puff(0.3, 0, f64::from(n) / 60., 0.);
        let (before, after) = (at(n), at(n + 1));
        before.at.distance(after.at) > 0.1 && before.cover.max(after.cover) > 0.03
    });
    assert_eq!(jumps.count(), 0);
}
