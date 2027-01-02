//! Where people can walk in a village without touching a house, a lamp or the workshop.
use super::*;

/// Free space around a walking person.
const ROOM: f32 = 0.45;

/// Places in the village's own plan that connect the houses.
const CORNERS: [[f32; 2]; 11] = [
    [0., 1.],
    [-9., -1.],
    [9., -1.],
    [-7.5, 11.],
    [7.5, 11.],
    [-22., -2.5],
    [22.5, -1.],
    [-9.7, -14.],
    [9.8, -14.],
    [-4., 21.],
    [4., 21.],
];

/// Something in the way: a box with its direction.
struct Block {
    at: Vec2,
    turn: f32,
    half: Vec2,
}

impl Block {
    fn local(&self, p: Vec2) -> Vec2 {
        (Quat::from_rotation_y(-self.turn) * (p - self.at).extend(0.).xzy()).xz()
    }

    fn meets(&self, a: Vec2, b: Vec2, room: f32) -> bool {
        let (a, half) = (self.local(a), self.half + room);
        let way = self.local(b) - a;
        let mut span = [0_f32, 1.];
        for axis in 0..2 {
            if way[axis].abs() < 1e-6 {
                if a[axis].abs() >= half[axis] {
                    return false;
                }
                continue;
            }
            let (s, t) = (
                (-half[axis] - a[axis]) / way[axis],
                (half[axis] - a[axis]) / way[axis],
            );
            span = [span[0].max(s.min(t)), span[1].min(s.max(t))];
        }
        span[0] < span[1]
    }
}

pub(super) struct Paths {
    blocks: Vec<Block>,
    nodes: Vec<Vec2>,
    /// In front of every door, in the order of the houses. These come first in `nodes`.
    doors: usize,
}

impl Paths {
    pub fn new(village: &Village, houses: &[House]) -> Self {
        let mut blocks: Vec<_> = houses
            .iter()
            .map(|h| Block {
                at: h.at,
                turn: h.turn,
                half: h.half.xz(),
            })
            .collect();
        blocks.push(Block {
            at: village.workshop(),
            turn: village.turn(),
            half: Vec2::new(3.5, 3.3),
        });
        blocks.extend(LAMPS.map(|at| Block {
            at: village.place(at.into()),
            turn: 0.,
            half: Vec2::splat(0.1),
        }));
        let doors = houses.iter().map(|h| h.place(Vec2::new(0., h.half.z + 2.)));
        let corners = CORNERS.map(|at| village.place(at.into()));
        let nodes = doors.chain(corners).collect();
        Self {
            blocks,
            nodes,
            doors: houses.len(),
        }
    }

    pub fn door(&self, house: usize) -> Vec2 {
        self.nodes[house]
    }

    /// Places outdoors where people stop, without the doors of other homes.
    pub fn stops(&self) -> impl Iterator<Item = Vec2> + '_ {
        // The shop is always the first house.
        self.nodes[..1]
            .iter()
            .chain(&self.nodes[self.doors..])
            .copied()
    }

    pub fn free(&self, a: Vec2, b: Vec2, room: f32) -> bool {
        !self.blocks.iter().any(|block| block.meets(a, b, room))
    }

    /// The shortest way between two places outdoors, without the start.
    pub fn route(&self, from: Vec2, to: Vec2) -> Vec<Vec2> {
        // Someone on their way can turn around anywhere, so allow for rounding.
        if self.free(from, to, ROOM - 0.02) {
            return vec![to];
        }
        let n = self.nodes.len();
        // Length of the way from each node to the goal, and the node after it.
        let mut ahead: Vec<_> = self
            .nodes
            .iter()
            .map(|&node| {
                let direct = self.free(node, to, ROOM - 0.02);
                (if direct { node.distance(to) } else { f32::MAX }, n)
            })
            .collect();
        for _ in 0..n {
            let mut better = false;
            for a in 0..n {
                for b in 0..n {
                    let length = ahead[b].0 + self.nodes[a].distance(self.nodes[b]);
                    if length < ahead[a].0 - 0.001 && self.free(self.nodes[a], self.nodes[b], ROOM)
                    {
                        ahead[a] = (length, b);
                        better = true;
                    }
                }
            }
            if !better {
                break;
            }
        }
        let first = (0..n)
            .filter(|&i| ahead[i].0 < f32::MAX && self.free(from, self.nodes[i], ROOM - 0.02))
            .min_by(|&a, &b| {
                let length = |i: usize| ahead[i].0 + from.distance(self.nodes[i]);
                length(a).total_cmp(&length(b))
            });
        let mut way = vec![];
        let mut next = first.unwrap_or(n);
        while next < n {
            way.push(self.nodes[next]);
            next = ahead[next].1;
        }
        way.push(to);
        way
    }
}

#[test]
fn every_place_in_every_village_can_be_reached_without_touching_anything() {
    use super::super::{DEFAULT_SEED, square};
    let villages = square(IVec2::ZERO, 6).filter_map(|key| find(DEFAULT_SEED, key));
    for village in villages.step_by(4) {
        let houses = village.houses();
        let paths = Paths::new(&village, &houses);
        for from in 0..houses.len() {
            for to in paths
                .stops()
                .chain((0..houses.len()).map(|i| paths.door(i)))
            {
                let mut at = paths.door(from);
                let way = paths.route(at, to);
                assert_eq!(way.last(), Some(&to));
                for next in way {
                    assert!(
                        paths.free(at, next, ROOM - 0.03),
                        "{} {from}: {at} {next}",
                        village.name()
                    );
                    at = next;
                }
            }
        }
    }
}
