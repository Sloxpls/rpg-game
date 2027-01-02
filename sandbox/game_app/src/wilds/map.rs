use super::{land::*, sector, village};
use crate::gear::{items::Catalog, world::WorldState};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    text::FontSize,
};
use game_camera::CameraTarget;
use game_core::Player;
use game_world::Phase;

const WIDTH: i32 = 256;
const METRES: f32 = 3.;
const HIGH: [u8; 3] = [152, 156, 168];
const FELL: [u8; 3] = [214, 225, 222];
const THICKET: [u8; 3] = [14, 53, 38];
const SPRUCE: [u8; 3] = [37, 100, 92];
const PINE: [u8; 3] = [112, 147, 86];
const BIRCH: [u8; 3] = [214, 171, 89];
const WATER: [u8; 3] = [63, 153, 196];
const HOUSES: [u8; 3] = [148, 48, 168];
const RUMOUR: [u8; 3] = [255, 240, 40];

#[derive(Resource, Default)]
pub(super) struct Atlas {
    panel: Option<Entity>,
    caption: Option<Entity>,
    texture: Handle<Image>,
    origin: Option<(u32, IVec2)>,
    base: Vec<u8>,
    refresh: f64,
}

pub(super) fn setup(commands: &mut Commands) {
    commands.init_resource::<Atlas>();
}

fn label(value: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextColor(color),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
    )
}

fn open(commands: &mut Commands, atlas: &mut Atlas, images: &mut Assets<Image>) {
    let image = Image::new(
        Extent3d {
            width: WIDTH as u32,
            height: WIDTH as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; (WIDTH * WIDTH * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    atlas.texture = images.add(image);
    let white = Color::srgb(0.94, 0.97, 1.);
    let accent = Color::srgb(0.55, 0.87, 1.);
    let root = commands
        .spawn((
            DespawnOnExit(Phase::Sandbox),
            GlobalZIndex(80),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                // Stay clear of the item bar.
                padding: UiRect::bottom(px(70)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.046, 0.072, 0.74)),
        ))
        .with_children(|canvas| {
            canvas
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: px(8),
                        padding: UiRect::all(px(16)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.038, 0.108, 0.15)),
                ))
                .with_children(|card| {
                    card.spawn(label(
                        "W I N T E R   V A L L E Y      /      NORTH  ^",
                        16.,
                        accent,
                    ));
                    atlas.caption = Some(card.spawn(label("", 18., white)).id());
                    card.spawn((
                        ImageNode::new(atlas.texture.clone()),
                        Node {
                            width: Val::VMin(57.),
                            height: Val::VMin(57.),
                            ..default()
                        },
                    ));
                    card.spawn(Node {
                        column_gap: px(10),
                        ..default()
                    })
                    .with_children(|legend| {
                        for (title, [r, g, b]) in [
                            ("Dense", THICKET),
                            ("Spruce", SPRUCE),
                            ("Pine", PINE),
                            ("Birch", BIRCH),
                            ("Peaks", HIGH),
                            ("Fell", FELL),
                            ("Ice", WATER),
                            ("Village", HOUSES),
                            ("Huge fish", RUMOUR),
                        ] {
                            legend.spawn((
                                Node {
                                    width: px(13),
                                    height: px(13),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb_u8(r, g, b)),
                            ));
                            legend.spawn(label(title, 14., white));
                        }
                    });
                    card.spawn(label(
                        "Grid 96 m    /    Contours 4 m    /    M  Close",
                        13.,
                        accent,
                    ));
                });
        })
        .id();
    atlas.panel = Some(root);
    atlas.refresh = 0.;
}

fn chart(seed: u32, centre: Vec2) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((WIDTH * WIDTH * 4) as usize);
    let mut above = [0.; WIDTH as usize];
    for z in 0..WIDTH {
        let mut left = 0.;
        for x in 0..WIDTH {
            let p = centre + Vec2::new((x - WIDTH / 2) as f32, (z - WIDTH / 2) as f32) * METRES;
            let h = height(seed, p);
            let tint = match biome(seed, p, h) {
                Biome::Highland => HIGH,
                Biome::Fell => FELL,
                Biome::Thicket => THICKET,
                Biome::Spruce => SPRUCE,
                Biome::Pine => PINE,
                Biome::Birch => BIRCH,
                Biome::Lake => WATER,
            };
            let prev = above[x as usize];
            let mut shade = 1.;
            if x > 0 && z > 0 {
                shade += (h * 2. - left - prev).clamp(-1., 1.) * 0.12;
                if [left, prev]
                    .iter()
                    .any(|v| (*v / 4.).floor() != (h / 4.).floor())
                {
                    shade *= 0.77;
                }
            }
            if x % 32 == 0 || z % 32 == 0 {
                shade *= 0.91;
            }
            pixels.extend(tint.map(|v| (v as f32 * shade) as u8));
            pixels.push(255);
            left = h;
            above[x as usize] = h;
        }
    }
    pixels
}

fn marker(data: &mut [u8], pos: Vec2, forward: Vec2, local: bool) {
    let centre = pos.round().as_ivec2();
    for dy in -8..=8 {
        for dx in -8..=8 {
            let offset = IVec2::new(dx, dy);
            let point = centre + offset;
            if point.min_element() < 0 || point.max_element() >= WIDTH {
                continue;
            }
            let v = offset.as_vec2();
            let distance = if local {
                let axis = v.dot(forward);
                (v.perp_dot(forward).abs() * 1.7 + axis * 0.60).max(-axis - 0.8)
            } else {
                v.length()
            };
            if distance > 4.5 {
                continue;
            }
            let index = ((point.y * WIDTH + point.x) * 4) as usize;
            let rgb = if distance > 3.1 {
                [12, 31, 37]
            } else if local && distance < 1.9 {
                [255, 76, 45]
            } else {
                // Around the red too, which alone is lost on a forest for some eyes.
                [255, 255, 255]
            };
            data[index..index + 3].copy_from_slice(&rgb);
        }
    }
}

/// A square for a village, or a diamond for a rumour. Beyond the map it stays at the edge in its
/// direction.
fn sign(data: &mut [u8], pos: Vec2, color: [u8; 3]) {
    let limit = WIDTH as f32 / 2. - 7.;
    let out = pos - Vec2::splat(WIDTH as f32 / 2.);
    let out = out * (limit / out.abs().max_element().max(limit));
    let centre = (out + Vec2::splat(WIDTH as f32 / 2.)).as_ivec2();
    for dy in -5..=5_i32 {
        for dx in -5..=5_i32 {
            let point = centre + IVec2::new(dx, dy);
            let index = ((point.y * WIDTH + point.x) * 4) as usize;
            let out = if color == RUMOUR {
                dx.abs() + dy.abs() - 1
            } else {
                dx.abs().max(dy.abs())
            };
            if out <= 5 {
                let rim = out > 3;
                data[index..index + 3].copy_from_slice(&if rim { [12, 31, 37] } else { color });
            }
        }
    }
}

/// Distance and compass direction, such as "1.2 km NE".
pub(crate) fn bearing(from: Vec2, to: Vec2) -> String {
    let way = to - from;
    let eighth = (way.x.atan2(-way.y) / std::f32::consts::FRAC_PI_4).round() as i32;
    let name = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][eighth.rem_euclid(8) as usize];
    format!("{:.1} km {name}", way.length() / 1000.)
}

/// The closest huge fish that someone told of.
fn rumour(world: &WorldState, defs: &Catalog, here: Vec2) -> Option<String> {
    let giants = world.tales.values().filter_map(|tale| tale.giant);
    let far = |at: [f32; 2]| here.distance(at.into());
    let giant = giants.min_by(|a, b| far(a.at).total_cmp(&far(b.at)))?;
    let name = defs.0.get(&giant.kind)?.name.to_lowercase();
    let lake = giant.lake.map_or(String::new(), |lake| {
        format!(" in {}", super::lakes::name(world.seed, lake))
    });
    Some(format!(
        "\nHuge {name}{lake} {}",
        bearing(here, giant.at.into())
    ))
}

/// Names, distances and compass directions of the closest villages.
fn headings(seed: u32, here: Vec2) -> String {
    let all = village::closest(seed, here)
        .into_iter()
        .map(|village| format!("{} {}", village.name(), bearing(here, village.at)));
    all.collect::<Vec<_>>().join("    /    ")
}

pub(super) fn update(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    (mut atlas, mut images): (ResMut<Atlas>, ResMut<Assets<Image>>),
    (state, defs): (Option<Res<WorldState>>, Option<Res<Catalog>>),
    players: Query<(&Transform, Has<CameraTarget>), With<Player>>,
    #[cfg(feature = "debug-tools")] debug: Option<Res<game_app::debug_input::DebugControls>>,
) {
    #[cfg(feature = "debug-tools")]
    if debug.is_some_and(|d| d.console) {
        return;
    }
    if keys.just_pressed(KeyCode::KeyM) {
        if let Some(panel) = atlas.panel.take() {
            commands.entity(panel).despawn();
            return;
        }
        open(&mut commands, &mut atlas, &mut images);
    }
    if atlas.panel.is_none() || time.elapsed_secs_f64() < atlas.refresh {
        return;
    }
    let Some((pose, _)) = players.iter().find(|(_, local)| *local) else {
        return;
    };
    atlas.refresh = time.elapsed_secs_f64() + 0.12;
    let here = pose.translation.xz();
    let key = sector(here + Vec2::splat(SIDE as f32 / 2.));
    let centre = (key * SIDE).as_vec2();
    let seed = state.as_ref().map_or(DEFAULT_SEED, |c| c.seed);
    if atlas.origin != Some((seed, key)) {
        atlas.base = chart(seed, centre);
        atlas.origin = Some((seed, key));
    }
    let Some(mut image) = images.get_mut(&atlas.texture) else {
        return;
    };
    let Some(data) = image.data.as_mut() else {
        return;
    };
    data.copy_from_slice(&atlas.base);
    let on_map = |at: Vec2| (at - centre) / METRES + Vec2::splat(WIDTH as f32 / 2.);
    for village in village::closest(seed, here) {
        sign(data, on_map(village.at), HOUSES);
    }
    for giant in state.iter().flat_map(|world| world.tales.values()) {
        if let Some(giant) = giant.giant {
            sign(data, on_map(giant.at.into()), RUMOUR);
        }
    }
    let rumour = state
        .zip(defs)
        .and_then(|(world, defs)| rumour(&world, &defs, here));
    for (actor, local) in &players {
        let pixel = on_map(actor.translation.xz());
        marker(data, pixel, actor.forward().xz().normalize_or_zero(), local);
    }
    if let Some(caption) = atlas.caption {
        commands.entity(caption).insert(Text::new(format!(
            "{}    /    E {:.0}    N {:.0}    /    {:.0} m\n{}{}",
            biome(seed, here, height(seed, here)).name(),
            here.x,
            -here.y,
            pose.translation.y,
            headings(seed, here),
            rumour.unwrap_or_default()
        )));
    }
}

#[test]
fn atlas_matches_lake_and_clips_remote_markers() {
    let mut map = chart(DEFAULT_SEED, Vec2::new(72., -86.));
    let i = ((WIDTH / 2 * WIDTH + WIDTH / 2) * 4) as usize;
    assert!(map[i + 2] > map[i] && map[i + 1] > map[i]);
    let old = map.clone();
    marker(&mut map, Vec2::splat(-200.), Vec2::NEG_Y, false);
    assert_eq!(map, old);
    // The own arrow is white around the red.
    let mut own = old.clone();
    marker(&mut own, Vec2::splat(128.), Vec2::NEG_Y, true);
    let count = |color: [u8; 3]| {
        own.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[..3] == color)
            .count()
    };
    assert!(count([255, 76, 45]) >= 8 && count([255; 3]) >= 8);
    // The village far to the north stays on the upper edge.
    sign(&mut map, Vec2::new(150., -900.), HOUSES);
    let marked: Vec<_> = (0..(WIDTH * WIDTH) as usize)
        .filter(|i| map[i * 4..i * 4 + 3] == HOUSES)
        .collect();
    assert!(marked.len() == 49 && marked.iter().all(|i| i / (WIDTH as usize) < 12));
    let home = village::home(DEFAULT_SEED);
    for (away, expected) in [
        (Vec2::Y * 1234., "1.2 km N"),
        (Vec2::NEG_ONE * 100., "0.1 km SE"),
    ] {
        let text = headings(DEFAULT_SEED, home.at + away);
        assert!(
            text.contains(&format!("{} {expected}", home.name())),
            "{text}"
        );
        assert_eq!(text.matches(" km ").count(), 3);
    }
}

/// How different two colors look, in CIELAB steps.
#[cfg(all(test, feature = "debug-tools"))]
fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let lab = |[r, g, b]: [u8; 3]| Laba::from(Color::srgb_u8(r, g, b)).to_vec3() * 100.;
    lab(a).distance(lab(b))
}

#[cfg(feature = "debug-tools")]
#[test]
fn map_colors_differ_without_red_or_green() {
    use crate::smoke::sight::{EYES, seen};
    // What made the peaks and the ice look alike before.
    let [peaks, ice] = [[150, 154, 179], WATER].map(|color| seen(&EYES[0].1, color));
    assert!(contrast(peaks, ice) < 15.);
    let colors = [
        THICKET, SPRUCE, PINE, BIRCH, HIGH, FELL, WATER, HOUSES, RUMOUR,
    ];
    let views = EYES.map(|(_, eye)| colors.map(|color| seen(&eye, color)));
    for view in views.into_iter().chain([colors]) {
        for (i, a) in view.iter().enumerate() {
            for (j, b) in view.iter().enumerate().skip(i + 1) {
                let step = contrast(*a, *b);
                assert!(step > 17., "{i} and {j} look alike: {step}");
            }
        }
    }
}
