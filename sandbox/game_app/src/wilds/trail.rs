//! Snow that machines have pressed down. One fine grid per terrain quad, created on first use.
//! The physics and the visible surface read the same grid.
//! Strokes and quads merge in any order between blizzard resets. See decision 018.
use super::{
    land::{ICE, STEP, height, loose_snow},
    weather::Weather,
};
use bevy::prelude::*;
use game_core::ExternalMotion;
use game_physics::{Vehicle, VehicleState};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard},
};

/// Grid cells along one side of a terrain quad, 12.5 cm each.
pub const CELLS: i32 = 24;
pub const CELL: f32 = STEP as f32 / CELLS as f32;
/// Number of grid cells in a quad.
pub const AREA: usize = (CELLS * CELLS) as usize;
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
    shown: [i8; AREA],
    /// Packed depth for the physics.
    packed: [i8; AREA],
}

#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Shown,
    Packed,
}

/// Snow pressed down along a short line. Whole numbers give every computer the same result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// End and the way back to the start, in centimetres.
    to: IVec2,
    back: IVec2,
    /// In steps of `UNIT`.
    depth: u8,
    belt: bool,
}

impl Stroke {
    pub const BYTES: usize = 13;
    const LONGEST: f32 = 3.;

    fn new(seed: u32, from: Vec2, to: Vec2, depth: f32, belt: bool) -> Self {
        let cm = |p: Vec2| (p * 100.).round().as_ivec2();
        let end = cm(to);
        let mut stroke = Self {
            to: end,
            back: cm(from) - end,
            depth: 0,
            belt,
        };
        let depth = (depth / UNIT).round().clamp(0., 127.) as u8;
        stroke.depth = depth.min(stroke.deepest(seed));
        stroke
    }

    pub fn end(&self) -> Vec2 {
        self.to.as_vec2() / 100.
    }

    /// A machine never presses quite through the loose snow.
    fn deepest(&self, seed: u32) -> u8 {
        let p = self.end();
        (loose_snow(seed, p, height(seed, p)) * 0.9 / UNIT).clamp(0., 127.) as u8
    }

    /// Whether a machine could have made this stroke in this world.
    pub fn possible(&self, seed: u32) -> bool {
        self.back.as_vec2().length() / 100. < Self::LONGEST + 0.1
            && (1..=self.deepest(seed).saturating_add(1)).contains(&self.depth)
    }

    pub fn write(&self, bytes: &mut Vec<u8>) {
        bytes.extend(self.to.x.to_le_bytes());
        bytes.extend(self.to.y.to_le_bytes());
        bytes.extend((self.back.x as i16).to_le_bytes());
        bytes.extend((self.back.y as i16).to_le_bytes());
        bytes.push(self.depth | u8::from(self.belt) << 7);
    }

    /// None unless the bytes hold whole strokes.
    pub fn read_all(bytes: &[u8]) -> Option<Vec<Self>> {
        let (strokes, rest) = bytes.as_chunks::<{ Self::BYTES }>();
        rest.is_empty().then(|| {
            strokes
                .iter()
                .map(|&[a, b, c, d, e, f, g, h, i, j, k, l, depth]| Self {
                    to: IVec2::new(
                        i32::from_le_bytes([a, b, c, d]),
                        i32::from_le_bytes([e, f, g, h]),
                    ),
                    back: IVec2::new(
                        i16::from_le_bytes([i, j]).into(),
                        i16::from_le_bytes([k, l]).into(),
                    ),
                    depth: depth & 127,
                    belt: depth > 127,
                })
                .collect()
        })
    }

    fn half_width(&self) -> f32 {
        if self.belt { 0.13 } else { 0.07 }
    }

    /// Lowest and highest grid node that the stroke and its banks can change.
    fn nodes(&self) -> (IVec2, IVec2) {
        let (to, from) = (self.end(), (self.to + self.back).as_vec2() / 100.);
        let reach = self.half_width() + EDGE + BANK.0;
        (
            ((from.min(to) - reach) / CELL).floor().as_ivec2(),
            ((from.max(to) + reach) / CELL).ceil().as_ivec2(),
        )
    }

    /// Every quad the stroke can change.
    pub fn quads(&self) -> impl Iterator<Item = IVec2> + use<> {
        let (low, high) = self.nodes();
        let (low, high) = (split(low).0, split(high).0);
        (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| IVec2::new(x, y)))
    }
}

#[derive(Default)]
pub struct Field {
    seed: u32,
    generation: u64,
    /// None marks a quad with lake ice, which keeps its surface.
    tiles: HashMap<IVec2, Option<Box<Tile>>>,
    changed: HashSet<IVec2>,
    /// Strokes of the machines this computer simulates, for the other players.
    drawn: Vec<Stroke>,
    /// Changed since the last save.
    unsaved: bool,
}

fn split(node: IVec2) -> (IVec2, usize) {
    let tile = node.div_euclid(IVec2::splat(CELLS));
    let inner = node - tile * CELLS;
    (tile, (inner.y * CELLS + inner.x) as usize)
}

impl Field {
    pub fn new(seed: u32) -> Self {
        Self { seed, ..default() }
    }

    pub fn seed(&self) -> u32 {
        self.seed
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn reset(&mut self, generation: u64) {
        self.generation = generation;
        // Include the neighbours opened for shared edge nodes so their meshes are rebuilt too.
        self.changed.extend(
            self.tiles
                .drain()
                .filter_map(|(quad, tile)| tile.map(|_| quad)),
        );
        self.drawn.clear();
        self.unsaved = true;
    }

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
                        shown: [0; AREA],
                        packed: [0; AREA],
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

    pub fn take_drawn(&mut self) -> Vec<Stroke> {
        std::mem::take(&mut self.drawn)
    }

    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    pub fn set_unsaved(&mut self, unsaved: bool) {
        self.unsaved = unsaved;
    }

    /// Every quad with pressed snow, in no particular order.
    pub fn pressed(&self) -> Vec<IVec2> {
        self.tiles
            .iter()
            .filter(|(_, tile)| tile.as_ref().is_some_and(|tile| tile.shown != [0; AREA]))
            .map(|(&quad, _)| quad)
            .collect()
    }

    /// The visible depths of a quad. They hold everything others need to know about it.
    pub fn cells(&self, quad: IVec2) -> Option<&[i8; AREA]> {
        self.tiles.get(&quad)?.as_ref().map(|tile| &tile.shown)
    }

    /// Add a quad from a save or another player to what is known here.
    pub fn merge(&mut self, quad: IVec2, cells: &[i8; AREA]) {
        // Neighbours draw the nodes along the shared edges too.
        let side = CELLS as usize;
        let left = cells.iter().step_by(side).any(|&cell| cell != 0);
        let back = cells[..side].iter().any(|&cell| cell != 0);
        for (used, step) in [
            (left, IVec2::NEG_X),
            (back, IVec2::NEG_Y),
            (left && back, IVec2::NEG_ONE),
        ] {
            if used && self.open(quad + step) {
                self.changed.insert(quad + step);
            }
        }
        if !self.open(quad) {
            return;
        }
        let Some(Some(tile)) = self.tiles.get_mut(&quad) else {
            return;
        };
        for (i, &value) in cells.iter().enumerate() {
            for (cell, value) in [
                (&mut tile.shown[i], value),
                (&mut tile.packed[i], value.max(0)),
            ] {
                if deeper(value, *cell) {
                    *cell = value;
                }
            }
        }
        self.changed.insert(quad);
        self.unsaved = true;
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

    fn write(&mut self, node: IVec2, value: i8, layer: Layer) {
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
        if deeper(value, *cell) {
            *cell = value;
            if layer == Layer::Shown {
                self.changed.extend(sharing);
                self.unsaved = true;
            }
        }
    }

    /// Press a stroke from another player's machine. It is not under any machine here.
    pub fn follow(&mut self, stroke: Stroke) {
        self.press(stroke, Layer::Shown);
        self.press(stroke, Layer::Packed);
    }

    fn press(&mut self, stroke: Stroke, layer: Layer) {
        // Work from the end of the stroke. Small numbers keep the precision far from the start.
        let origin = stroke.to.div_euclid(IVec2::splat(STEP * 100)) * STEP;
        let to = (stroke.to - origin * 100).as_vec2() / 100.;
        let from = (stroke.to + stroke.back - origin * 100).as_vec2() / 100.;
        let first = origin / STEP * CELLS;
        let (half_width, depth) = (stroke.half_width(), f32::from(stroke.depth));
        let (low, high) = stroke.nodes();
        let along = to - from;
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let node = IVec2::new(x, y);
                let p = (node - first).as_vec2() * CELL;
                let t = (p - from).dot(along) / along.length_squared().max(1e-6);
                let beside = p.distance(from + along * t.clamp(0., 1.)) - half_width;
                let value = if beside < EDGE {
                    depth * (1. - beside.max(0.) / EDGE)
                } else {
                    let t = ((beside - EDGE) / BANK.0).min(1.);
                    -depth * BANK.1 * (t * std::f32::consts::PI).sin()
                };
                if value > 0. || layer == Layer::Shown {
                    self.write(node, value.round() as i8, layer);
                }
            }
        }
    }
}

/// Ruts only get deeper, and banks never fill a rut. The order of changes does not matter.
fn deeper(value: i8, cell: i8) -> bool {
    value > cell.max(0) || (value < cell && cell <= 0)
}

/// Shared with the physics, which asks for the ground at any point.
#[derive(Resource, Clone, Default)]
pub struct Trails(Arc<RwLock<Field>>);

impl Trails {
    pub fn new(seed: u32) -> Self {
        Self(Arc::new(RwLock::new(Field::new(seed))))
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
    generation: u64,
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
    Has<ExternalMotion>,
    Option<&'a mut Wake>,
);

/// Press the snow under every machine this computer simulates. Others send theirs.
pub fn mark(
    mut commands: Commands,
    trails: Option<Res<Trails>>,
    weather: Option<Res<Weather>>,
    mut machines: Query<Machine>,
) {
    let Some(trails) = trails else { return };
    if weather.is_some_and(|weather| weather.fills_tracks()) {
        return;
    }
    let (seed, generation) = {
        let field = trails.read();
        (field.seed(), field.generation())
    };
    for (entity, pose, vehicle, state, external, wake) in &mut machines {
        let Some(mut wake) = wake else {
            commands.entity(entity).insert(Wake::default());
            continue;
        };
        let wake = &mut *wake;
        if wake.generation != generation {
            *wake = Wake {
                generation,
                ..default()
            };
        }
        if external {
            wake.last.clear();
        }
        for (i, (point, belt)) in vehicle.runner_points().enumerate() {
            if external {
                break;
            }
            if wake.last.len() <= i {
                wake.last.push(None);
            }
            let p = pose.transform_point(point).xz();
            let Some(depth) = state.pressed.get(i).copied().flatten() else {
                wake.last[i] = None;
                continue;
            };
            let (from, before) = wake.last[i]
                .filter(|(last, _)| last.distance(p) < Stroke::LONGEST)
                .unwrap_or((p, 0.));
            if from.distance(p) < 0.04 && depth < before + 0.01 {
                continue;
            }
            wake.last[i] = Some((p, depth));
            let stroke = Stroke::new(seed, from, p, depth, belt);
            if stroke.depth < 2 {
                continue;
            }
            let mut field = trails.write();
            field.press(stroke, Layer::Shown);
            field.drawn.push(stroke);
            drop(field);
            wake.under.push_back(stroke);
        }
        let middle = pose.translation.xz();
        while let Some(stroke) = wake
            .under
            .pop_front_if(|stroke| stroke.end().distance(middle) > LEFT_BEHIND)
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
            to: IVec2::new(300, 200),
            back: IVec2::new(-600, -100),
            depth: 40,
            belt: true,
        }
    }

    #[test]
    fn strokes_and_quads_give_the_same_snow_in_any_order() {
        let strokes: Vec<_> = (0..40)
            .map(|i| Stroke {
                to: IVec2::new(i * 37 - 700, (i * 53) % 400 - 200),
                back: IVec2::new(-150 + i * 7, 90 - i * 5),
                depth: 10 + (i * 11 % 60) as u8,
                belt: i % 3 == 0,
            })
            .collect();
        let mut bytes = vec![];
        for stroke in &strokes {
            stroke.write(&mut bytes);
        }
        assert_eq!(bytes.len(), strokes.len() * Stroke::BYTES);
        assert_eq!(Stroke::read_all(&bytes).unwrap(), strokes);
        assert!(Stroke::read_all(&bytes[1..]).is_none());

        let field = || Field {
            seed: DEFAULT_SEED,
            ..default()
        };
        let (mut first, mut second) = (field(), field());
        strokes.iter().for_each(|&s| first.follow(s));
        // The other player gets half of the strokes twice, backwards, and the rest as quads.
        let mut half = field();
        strokes[..25].iter().for_each(|&s| half.follow(s));
        strokes[20..].iter().rev().for_each(|&s| second.follow(s));
        for quad in half.pressed() {
            second.merge(quad, half.cells(quad).unwrap());
            second.merge(quad, half.cells(quad).unwrap());
        }
        let quads = |field: &Field| {
            let mut quads = field.pressed();
            quads.sort_by_key(|quad| quad.to_array());
            quads
        };
        assert!(quads(&first).len() > 6);
        assert_eq!(quads(&first), quads(&second));
        for quad in quads(&first) {
            assert!(strokes.iter().any(|s| s.quads().any(|q| q == quad)));
            let [a, b] = [&first, &second].map(|f| f.tiles[&quad].as_ref().unwrap());
            assert!(a.shown == b.shown && a.packed == b.packed);
        }
    }

    #[test]
    fn impossible_strokes_are_recognized() {
        let seed = DEFAULT_SEED;
        // Firmly packed snow at the start, deep snow elsewhere.
        let fits = |at: Vec2, back, depth| {
            let stroke = Stroke {
                back,
                depth,
                ..Stroke::new(seed, at, at, 0., true)
            };
            stroke.possible(seed)
        };
        let deep = (0..400)
            .map(|i| Vec2::new(i as f32 * 3., 200.))
            .find(|&p| (0.4..0.6).contains(&loose_snow(seed, p, height(seed, p))))
            .unwrap();
        assert!(fits(deep, IVec2::new(40, 0), 50));
        assert!(!fits(deep, IVec2::new(900, 0), 50));
        assert!(!fits(deep, IVec2::new(40, 0), 127));
        assert!(!fits(deep, IVec2::new(40, 0), 0));
        assert!(!fits(Vec2::new(72., -86.), IVec2::new(40, 0), 50));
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
                depth: 20,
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
        field.press(
            Stroke {
                to: IVec2::new(7600, -8600),
                back: IVec2::new(-400, 0),
                ..stroke()
            },
            Layer::Shown,
        );
        assert!(field.tiles.values().all(Option::is_none));
    }
}
