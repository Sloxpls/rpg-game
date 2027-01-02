//! A seed-derived chain of marked snowmobile routes between selected villages.
use super::{
    chunk::Geometry,
    land::{ICE, STEP, height},
    sector,
    village::{self, Village, YARD},
};
use bevy::prelude::*;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

const LEGS: usize = 3;
const GRID: f32 = 12.;
const DETOUR: i32 = 35;
const MAX_GRADE: f32 = 0.28;
const HALF_WIDTH: f32 = 1.25;
const SNOW_SHOULDER: f32 = 0.85;
const VERGE: f32 = HALF_WIDTH + 4.;
const SLOPE_CHECK_OFFSET: f32 = 1.25;
const ROUTE_SEPARATION: f32 = 5.75;
const MARKER_SPACING: f32 = 90.;
const MARKER_OFFSET: f32 = 3.;
const MARKER_CLEARANCE: f32 = 2.375;
const TOWN_EDGE: f32 = YARD + 5.;

pub(super) fn snow_scale(packed: f32) -> f32 {
    1. - packed * 0.82
}

#[derive(Default)]
pub(super) struct Routes {
    chunks: HashMap<IVec2, RouteChunk>,
}

#[derive(Clone, Default)]
pub(super) struct RouteChunk {
    segments: Vec<[Vec2; 2]>,
    signs: Vec<Sign>,
}

#[derive(Clone)]
struct Sign {
    at: Vec2,
    along: Vec2,
}

impl Routes {
    pub fn new(seed: u32) -> Self {
        let mut routes = Self::default();
        routes.plan(seed, |_, _, _| {});
        routes
    }

    fn plan(&mut self, seed: u32, mut leg: impl FnMut(Village, Village, &[Vec2])) {
        let mut towns = vec![village::home(seed)];
        for _ in 0..LEGS {
            let from = *towns.last().unwrap();
            let next = village::nearby(seed, from.at)
                .into_iter()
                .filter(|town| !towns.contains(town) && town.at.distance(from.at) <= 3600.)
                .take(6)
                .find_map(|to| self.route(seed, from, to).map(|path| (to, path)));
            let Some((to, path)) = next else { break };
            leg(from, to, &path);
            self.index(&path);
            towns.push(to);
        }
    }

    pub fn chunk(&self, key: IVec2) -> Option<&RouteChunk> {
        self.chunks.get(&key)
    }

    pub fn packed_snow(&self, at: Vec2) -> f32 {
        self.chunk(sector(at)).map_or(0., |c| c.packed_snow(at))
    }

    fn index(&mut self, path: &[Vec2]) {
        for segment in path.windows(2) {
            let (a, b) = (segment[0], segment[1]);
            let lo = sector(a.min(b) - Vec2::splat(ROUTE_SEPARATION));
            let hi = sector(a.max(b) + Vec2::splat(ROUTE_SEPARATION));
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    self.chunks
                        .entry(IVec2::new(x, z))
                        .or_default()
                        .segments
                        .push([a, b]);
                }
            }
        }

        let length: f32 = path.windows(2).map(|p| p[0].distance(p[1])).sum();
        let intervals = (length / MARKER_SPACING).ceil() as usize;
        if intervals == 0 {
            return;
        }
        let mut segments = path.windows(2);
        let mut segment = segments.next().unwrap();
        let mut start = 0.;
        let mut span = segment[0].distance(segment[1]);
        for i in 0..=intervals {
            let distance = length * i as f32 / intervals as f32;
            while distance > start + span {
                let Some(next) = segments.next() else { break };
                start += span;
                segment = next;
                span = segment[0].distance(segment[1]);
            }
            let along = (segment[1] - segment[0]) / span;
            let centre = segment[0] + along * (distance - start).clamp(0., span);
            let side = along.perp() * MARKER_OFFSET;
            let obstructs_lane = |point| {
                self.chunk(sector(point))
                    .is_some_and(|c| c.distance_squared(point) < MARKER_CLEARANCE.powi(2))
            };
            let mut at = centre + side;
            if obstructs_lane(at) {
                at = centre - side;
            }
            if obstructs_lane(at) {
                continue;
            }
            self.chunks
                .entry(sector(at))
                .or_default()
                .signs
                .push(Sign { at, along });
        }
    }

    fn route(&self, seed: u32, from: Village, to: Village) -> Option<Vec<Vec2>> {
        let start = (from.at / GRID).round().as_ivec2();
        let goal = (to.at / GRID).round().as_ivec2();
        let lo = start.min(goal) - IVec2::splat(DETOUR);
        let hi = start.max(goal) + IVec2::splat(DETOUR);
        let estimate = |cell: IVec2| ((goal - cell).as_vec2().length() * GRID * 10.) as u32;
        let mut open = BinaryHeap::from([Reverse((estimate(start), 0_u32, start.x, start.y))]);
        let mut visited = HashMap::from([(start, (0_u32, start))]);
        let mut edges = HashMap::new();
        while let Some(Reverse((_, cost, x, z))) = open.pop() {
            let here = IVec2::new(x, z);
            if cost != visited[&here].0 {
                continue;
            }
            if here == goal {
                let mut path = vec![goal.as_vec2() * GRID];
                let mut cell = goal;
                while cell != start {
                    cell = visited[&cell].1;
                    path.push(cell.as_vec2() * GRID);
                }
                path.reverse();
                let first = path
                    .iter()
                    .rposition(|p| p.distance(from.at) <= TOWN_EDGE)?;
                let last = path.iter().position(|p| p.distance(to.at) <= TOWN_EDGE)?;
                if last <= first + 1 {
                    return None;
                }
                // End at the clearing rather than keeping grid points among the houses.
                path[first] = town_edge(from.at, path[first], path[first + 1]);
                path[last] = town_edge(to.at, path[last], path[last - 1]);
                return Some(path[first..=last].to_vec());
            }
            for next in super::square(here, 1) {
                if next == here || next.cmplt(lo).any() || next.cmpgt(hi).any() {
                    continue;
                }
                let (a, b) = if (x, z) < (next.x, next.y) {
                    (here, next)
                } else {
                    (next, here)
                };
                let weight = edges.entry((a, b)).or_insert_with(|| {
                    self.edge_cost(seed, from, to, a.as_vec2() * GRID, b.as_vec2() * GRID)
                });
                let Some(weight) = *weight else { continue };
                let cost = cost + weight;
                if visited.get(&next).is_some_and(|&(best, _)| cost >= best) {
                    continue;
                }
                visited.insert(next, (cost, here));
                open.push(Reverse((cost + estimate(next), cost, next.x, next.y)));
            }
        }
        None
    }

    fn edge_cost(&self, seed: u32, from: Village, to: Village, a: Vec2, b: Vec2) -> Option<u32> {
        let distance = a.distance(b);
        let steps = (distance / STEP as f32).ceil() as u32;
        let run = distance / steps as f32;
        let across = (b - a).perp().normalize() * SLOPE_CHECK_OFFSET;
        let mut previous = height(seed, a);
        let mut rise = 0.;
        for i in 0..=steps {
            let at = a.lerp(b, i as f32 / steps as f32);
            let h = height(seed, at);
            if h <= ICE + 0.3
                || (h - previous).abs() > MAX_GRADE * run
                || village::near(seed, at)
                    .is_some_and(|town| town != from && town != to && at.distance(town.at) < 70.)
                || (at.distance(from.at) > YARD + 26.
                    && self
                        .chunk(sector(at))
                        .is_some_and(|c| c.distance_squared(at) < ROUTE_SEPARATION.powi(2)))
            {
                return None;
            }
            if i % 2 == 0 || i == steps {
                for side in [at - across, at + across] {
                    let edge = height(seed, side);
                    if edge <= ICE + 0.3 || (edge - h).abs() > MAX_GRADE * across.length() {
                        return None;
                    }
                }
            }
            rise += (h - previous).abs();
            previous = h;
        }
        Some(((distance + rise * 3.) * 10.).ceil() as u32)
    }
}

fn town_edge(centre: Vec2, inside: Vec2, outside: Vec2) -> Vec2 {
    let start = inside - centre;
    let dir = (outside - inside).normalize();
    let projection = start.dot(dir);
    let distance = (projection * projection + TOWN_EDGE * TOWN_EDGE - start.length_squared())
        .max(0.)
        .sqrt()
        - projection;
    inside + distance * dir
}

impl RouteChunk {
    fn distance_squared(&self, at: Vec2) -> f32 {
        self.segments
            .iter()
            .map(|&[a, b]| {
                let along = b - a;
                let t = ((at - a).dot(along) / along.length_squared()).clamp(0., 1.);
                at.distance_squared(a + along * t)
            })
            .fold(f32::INFINITY, f32::min)
    }

    pub fn clears(&self, at: Vec2) -> bool {
        self.distance_squared(at) < VERGE * VERGE
    }

    pub fn packed_snow(&self, at: Vec2) -> f32 {
        let distance = self.distance_squared(at).sqrt();
        1. - ((distance - HALF_WIDTH) / SNOW_SHOULDER).clamp(0., 1.)
    }

    pub fn touches_quad(&self, centre: Vec2) -> bool {
        let corner = Vec2::splat(STEP as f32 * 0.5).length();
        self.distance_squared(centre) < (HALF_WIDTH + SNOW_SHOULDER + corner).powi(2)
    }

    pub fn build(&self, g: &mut Geometry, seed: u32, origin: Vec2, solid: bool) {
        for sign in &self.signs {
            let at = sign.at - origin;
            let pose = Transform::from_xyz(at.x, height(seed, sign.at), at.y)
                .with_rotation(Quat::from_rotation_y(sign.along.x.atan2(sign.along.y)));
            g.block(
                pose,
                Vec3::Y * 0.95,
                Vec3::new(0.055, 1.26, 0.055),
                [0.24, 0.12, 0.060],
            );
            if solid {
                continue;
            }
            for (angle, depth) in [(-0.75, 0.060), (0.75, 0.093)] {
                let board = pose.mul_transform(
                    Transform::from_xyz(0., 2.02, depth)
                        .with_rotation(Quat::from_rotation_z(angle)),
                );
                g.block(
                    board,
                    Vec3::ZERO,
                    Vec3::new(0.085, 0.58, 0.022),
                    [0.73, 0.023, 0.018],
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wilds::DEFAULT_SEED;

    #[test]
    fn selected_villages_form_a_rideable_chain() {
        let mut widest_detour: f32 = 0.;
        for seed in [DEFAULT_SEED, 1, 42, 600] {
            let mut network = Routes::default();
            let mut reached = vec![village::home(seed)];
            let mut length = 0.;
            let mut ends = Vec::new();
            network.plan(seed, |from, to, path| {
                assert_eq!(Some(&from), reached.last());
                assert!(!reached.contains(&to));
                assert!((path[0].distance(from.at) - TOWN_EDGE).abs() < 0.001);
                assert!((path.last().unwrap().distance(to.at) - TOWN_EDGE).abs() < 0.001);
                ends.extend([path[0], *path.last().unwrap()]);
                let direct = (to.at - from.at).normalize();
                for &point in path {
                    widest_detour = widest_detour.max(direct.perp_dot(point - from.at).abs());
                }
                for edge in path.windows(2) {
                    let [a, b] = [edge[0], edge[1]];
                    assert!(Routes::default().edge_cost(seed, from, to, a, b).is_some());
                    length += a.distance(b);
                }
                reached.push(to);
            });
            assert_eq!(reached.len(), LEGS + 1, "seed {seed}, reached {reached:?}");
            assert!(
                village::nearby(seed, village::HOME)
                    .iter()
                    .any(|v| !reached.contains(v))
            );
            let signs = network.chunks.values().flat_map(|chunk| &chunk.signs);
            let count = signs
                .clone()
                .inspect(|s| assert!(network.packed_snow(s.at) <= 0.5))
                .count();
            assert!(
                count as f32 >= length / (MARKER_SPACING * 1.15),
                "seed {seed}"
            );
            for end in ends {
                assert!(
                    signs
                        .clone()
                        .any(|s| s.at.distance(end) < MARKER_OFFSET + 0.01)
                );
            }
        }
        assert!(widest_detour > 60.);
    }

    #[test]
    fn route_geometry_and_pack_cross_chunk_edges() {
        let mut network = Routes::default();
        let path = [Vec2::new(-87., -1.), Vec2::new(93., -1.)];
        network.index(&path);
        for x in [-0.01, 0.01] {
            let at = Vec2::new(x, -1.);
            assert_eq!(network.packed_snow(at), 1.);
            assert_eq!(network.packed_snow(at + Vec2::Y * 1.25), 1.);
            assert!((0.3..0.5).contains(&network.packed_snow(at + Vec2::Y * 1.75)));
            assert_eq!(network.packed_snow(at + Vec2::Y * 2.25), 0.);
            let chunk = network.chunk(sector(at)).unwrap();
            assert!(chunk.clears(at + Vec2::Y * 5.));
            assert!(!chunk.clears(at + Vec2::Y * 5.5));
        }
        let mut signs: Vec<_> = network
            .chunks
            .values()
            .flat_map(|chunk| chunk.signs.iter().map(|sign| sign.at.x))
            .collect();
        signs.sort_by(f32::total_cmp);
        assert_eq!(signs, [-87., 3., 93.]);
        let sign_key = sector(path[0] + Vec2::Y * MARKER_OFFSET);
        let chunk = network.chunk(sign_key).unwrap();
        assert_eq!(chunk.signs.len(), 1);
        for (solid, faces) in [(true, 12), (false, 36)] {
            let mut g = Geometry::default();
            chunk.build(
                &mut g,
                DEFAULT_SEED,
                (sign_key * super::super::SIDE).as_vec2(),
                solid,
            );
            assert_eq!(g.faces.len(), faces);
        }
    }

    #[test]
    fn packed_texture_follows_the_narrow_lane_and_survives_snow_redraw() {
        use bevy::mesh::VertexAttributeValues::Float32x4;

        fn tint(mesh: &Mesh, x: f32, z: f32) -> [f32; 4] {
            let positions = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let index = positions
                .iter()
                .position(|p| p[0] == x && p[2] == z)
                .unwrap();
            let Some(Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
                panic!("snow vertex colors");
            };
            colors[index]
        }

        let mut network = Routes::default();
        network.index(&[Vec2::new(-9., 0.5), Vec2::new(48., 0.5)]);
        let key = IVec2::ZERO;
        let route = network.chunk(key);
        let packed =
            Geometry::build(DEFAULT_SEED, key, false, route).meshes(DEFAULT_SEED, key, route);
        let base = Geometry::build(DEFAULT_SEED, key, false, None).meshes(DEFAULT_SEED, key, None);
        let field = super::super::trail::Field::default();
        let quad = IVec2::X;
        let base_quad = base.land.quad(quad, &field);
        let lane = packed.snow.unwrap();
        let rebuilt = packed.land.mesh(&field, |_| None);
        let center = tint(&lane, 4.5, 0.5);
        assert_ne!(center, tint(&base_quad, 4.5, 0.5));
        assert_eq!(center, tint(&rebuilt, 4.5, 0.5));
        assert_eq!(tint(&lane, 4.5, 3.), tint(&base_quad, 4.5, 3.));
    }
}
