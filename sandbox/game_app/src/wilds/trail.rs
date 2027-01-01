//! Snow that machines have pressed down. One fine grid per terrain quad, created on first use.
//! The physics and the visible surface read the same grid.
use super::land::{ICE, STEP, height, loose_snow};
use bevy::prelude::*;
use game_core::ExternalMotion;
use game_physics::{Vehicle, VehicleState};
use game_player::Snowmobile;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard},
};

/// Grid cells along one side of a terrain quad, 12.5 cm each.
pub const CELLS: i32 = 24;
pub const CELL: f32 = STEP as f32 / CELLS as f32;
/// Depths are stored in steps of 5 mm.
const UNIT: f32 = 0.005;
/// Width of the slope from the bottom of a rut to the surface.
const EDGE: f32 = 0.12;
/// Width and height of the bank beside a rut. The height is a share of its depth.
const BANK: (f32, f32) = (0.36, 0.32);
/// The machine feels its own rut only after it has left it, so that it always drives on the
/// snow ahead as it was. In metres from the middle of the machine.
const LEFT_BEHIND: f32 = 2.4;

#[derive(Clone)]
struct Tile {
    /// Visible depth, negative for banks.
    shown: [i8; (CELLS * CELLS) as usize],
    /// Packed depth for the physics.
    packed: [i8; (CELLS * CELLS) as usize],
}

#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Shown,
    Packed,
}

#[derive(Clone, Copy, Debug)]
struct Stroke {
    from: Vec2,
    to: Vec2,
    half_width: f32,
    depth: f32,
}

#[derive(Default)]
pub struct Field {
    seed: u32,
    /// None marks a quad with lake ice, which keeps its surface.
    tiles: HashMap<IVec2, Option<Box<Tile>>>,
    changed: HashSet<IVec2>,
}

fn split(node: IVec2) -> (IVec2, usize) {
    let tile = node.div_euclid(IVec2::splat(CELLS));
    let inner = node - tile * CELLS;
    (tile, (inner.y * CELLS + inner.x) as usize)
}

impl Field {
    fn open(&mut self, tile: IVec2) -> bool {
        let seed = self.seed;
        self.tiles
            .entry(tile)
            .or_insert_with(|| {
                let frozen =
                    |x, y| height(seed, ((tile + IVec2::new(x, y)) * STEP).as_vec2()) <= ICE;
                let ice = frozen(1, 0) && frozen(0, 1) && (frozen(0, 0) || frozen(1, 1));
                (!ice).then(|| {
                    Box::new(Tile {
                        shown: [0; (CELLS * CELLS) as usize],
                        packed: [0; (CELLS * CELLS) as usize],
                    })
                })
            })
            .is_some()
    }

    pub fn touched(&self, tile: IVec2) -> bool {
        matches!(self.tiles.get(&tile), Some(Some(_)))
    }

    pub fn take_changed(&mut self) -> HashSet<IVec2> {
        std::mem::take(&mut self.changed)
    }

    fn read(&self, node: IVec2, layer: Layer) -> f32 {
        let (tile, index) = split(node);
        let Some(Some(tile)) = self.tiles.get(&tile) else {
            return 0.;
        };
        let cells = match layer {
            Layer::Shown => &tile.shown,
            Layer::Packed => &tile.packed,
        };
        f32::from(cells[index]) * UNIT
    }

    /// Visible depth below the untouched surface, negative for banks.
    pub fn shown(&self, node: IVec2) -> f32 {
        self.read(node, Layer::Shown)
    }

    /// Depth that earlier machines have packed down.
    pub fn packed(&self, at: Vec2) -> f32 {
        let p = at / CELL;
        let base = p.floor();
        let t = p - base;
        let node = base.as_ivec2();
        let row = |y| {
            let left = self.read(node + IVec2::new(0, y), Layer::Packed);
            left.lerp(self.read(node + IVec2::new(1, y), Layer::Packed), t.x)
        };
        row(0).lerp(row(1), t.y)
    }

    fn write(&mut self, node: IVec2, value: f32, layer: Layer) {
        let value = (value / UNIT).round().clamp(-127., 127.) as i8;
        let (tile, index) = split(node);
        // Quads share the nodes along their edges. All of them must be able to follow.
        let back = IVec2::new(
            i32::from(node.x.rem_euclid(CELLS) == 0),
            i32::from(node.y.rem_euclid(CELLS) == 0),
        );
        let sharing = [
            tile,
            tile - IVec2::new(back.x, 0),
            tile - IVec2::new(0, back.y),
            tile - back,
        ];
        if value == 0 || !sharing.into_iter().all(|tile| self.open(tile)) {
            return;
        }
        let Some(Some(cells)) = self.tiles.get_mut(&tile) else {
            return;
        };
        let cell = match layer {
            Layer::Shown => &mut cells.shown[index],
            Layer::Packed => &mut cells.packed[index],
        };
        // Ruts only get deeper, and banks never fill a rut.
        if value > (*cell).max(0) || (value < *cell && *cell <= 0) {
            *cell = value;
            if layer == Layer::Shown {
                self.changed.extend(sharing);
            }
        }
    }

    fn press(&mut self, stroke: Stroke, layer: Layer) {
        let Stroke {
            from,
            to,
            half_width,
            depth,
        } = stroke;
        let reach = half_width + EDGE + BANK.0;
        let low = ((from.min(to) - reach) / CELL).floor().as_ivec2();
        let high = ((from.max(to) + reach) / CELL).ceil().as_ivec2();
        let along = to - from;
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let node = IVec2::new(x, y);
                let p = node.as_vec2() * CELL;
                let t = (p - from).dot(along) / along.length_squared().max(1e-6);
                let beside = p.distance(from + along * t.clamp(0., 1.)) - half_width;
                let value = if beside < EDGE {
                    depth * (1. - beside.max(0.) / EDGE)
                } else {
                    let t = ((beside - EDGE) / BANK.0).min(1.);
                    -depth * BANK.1 * (t * std::f32::consts::PI).sin()
                };
                if value > 0. || layer == Layer::Shown {
                    self.write(node, value, layer);
                }
            }
        }
    }
}

/// Shared with the physics, which asks for the ground at any point.
#[derive(Resource, Clone, Default)]
pub struct Trails(Arc<RwLock<Field>>);

impl Trails {
    pub fn new(seed: u32) -> Self {
        Self(Arc::new(RwLock::new(Field { seed, ..default() })))
    }
    pub fn read(&self) -> RwLockReadGuard<'_, Field> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }
    pub fn write(&self) -> RwLockWriteGuard<'_, Field> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Component, Default)]
pub struct Wake {
    /// Where each runner last pressed, and how deep.
    last: Vec<Option<(Vec2, f32)>>,
    /// Strokes the machine still stands on.
    under: VecDeque<Stroke>,
}

type Machine<'a> = (
    Entity,
    &'a Transform,
    &'a Vehicle,
    &'a VehicleState,
    &'a Snowmobile,
    Has<ExternalMotion>,
    Option<&'a mut Wake>,
);

/// Press the snow under every machine, including those that other computers simulate.
pub fn mark(mut commands: Commands, trails: Option<Res<Trails>>, mut machines: Query<Machine>) {
    let Some(trails) = trails else { return };
    for (entity, pose, vehicle, state, sled, external, wake) in &mut machines {
        let Some(mut wake) = wake else {
            commands.entity(entity).insert(Wake::default());
            continue;
        };
        let wake = &mut *wake;
        let seed = trails.read().seed;
        for (i, (point, belt)) in vehicle.runner_points().enumerate() {
            if wake.last.len() <= i {
                wake.last.push(None);
            }
            let at = pose.transform_point(point);
            let p = at.xz();
            let h = height(seed, p);
            let pressed = if external {
                // Poses do not carry the sinking, but they show how low the machine rides.
                (sled.grounded && at.y < h + 0.15).then_some(h - at.y)
            } else {
                state.pressed.get(i).copied().flatten()
            };
            let Some(depth) = pressed else {
                wake.last[i] = None;
                continue;
            };
            let depth = depth.min(loose_snow(seed, p, h) * 0.9);
            let (from, before) = wake.last[i]
                .filter(|(last, _)| last.distance(p) < 3.)
                .unwrap_or((p, 0.));
            if from.distance(p) < 0.04 && depth < before + 0.01 {
                continue;
            }
            wake.last[i] = Some((p, depth));
            if depth < 0.01 {
                continue;
            }
            let stroke = Stroke {
                from,
                to: p,
                half_width: if belt { 0.13 } else { 0.07 },
                depth,
            };
            trails.write().press(stroke, Layer::Shown);
            wake.under.push_back(stroke);
        }
        let middle = pose.translation.xz();
        while let Some(stroke) = wake
            .under
            .pop_front_if(|stroke| stroke.to.distance(middle) > LEFT_BEHIND)
        {
            trails.write().press(stroke, Layer::Packed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wilds::land::DEFAULT_SEED;

    /// A stroke of 6 m on land, across several quads.
    fn stroke() -> Stroke {
        Stroke {
            from: Vec2::new(-3., 1.),
            to: Vec2::new(3., 2.),
            half_width: 0.13,
            depth: 0.2,
        }
    }

    #[test]
    fn ruts_have_banks_and_only_get_deeper() {
        let mut field = Field {
            seed: DEFAULT_SEED,
            ..default()
        };
        field.press(stroke(), Layer::Shown);
        // Visible at once, felt only when the machine has left.
        let node = IVec2::new(0, 12);
        assert!((field.shown(node) - 0.2).abs() < 0.01);
        assert_eq!(field.packed(Vec2::new(0., 1.5)), 0.);
        assert!((1..8).any(|y| field.shown(node + IVec2::Y * y) < -0.04));
        field.press(stroke(), Layer::Packed);
        assert!((field.packed(Vec2::new(0., 1.5)) - 0.2).abs() < 0.03);
        assert_eq!(field.packed(Vec2::new(0., 2.2)), 0.);
        field.take_changed();
        field.press(
            Stroke {
                depth: 0.1,
                ..stroke()
            },
            Layer::Shown,
        );
        assert!((field.shown(node) - 0.2).abs() < 0.01);
        assert!(field.take_changed().is_empty());
    }

    #[test]
    fn lake_ice_keeps_its_surface() {
        let mut field = Field {
            seed: DEFAULT_SEED,
            ..default()
        };
        let middle = Vec2::new(72., -86.);
        field.press(
            Stroke {
                from: middle,
                to: middle + Vec2::X * 4.,
                ..stroke()
            },
            Layer::Shown,
        );
        assert!(field.tiles.values().all(Option::is_none));
    }
}
