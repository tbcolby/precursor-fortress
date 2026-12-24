//! Finding a way. One search when a dwarf sets out, not one for every step.

use crate::world::{idx, CELLS, LEVEL, LEVELS, MAP_H, MAP_W};
use crate::Tile;

/// The six ways to step, as letters in a route.
pub const WAYS: [u8; 6] = *b"wensud";

/// The cell one step from `at`, or `None` at the edge of the world.
pub fn step(at: usize, way: u8) -> Option<usize> {
    let x = at % MAP_W;
    match way {
        b'w' => (x > 0).then(|| at - 1),
        b'e' => (x + 1 < MAP_W).then(|| at + 1),
        b'n' => (at % LEVEL >= MAP_W).then(|| at - MAP_W),
        b's' => (at % LEVEL < idx(0, MAP_H - 1)).then(|| at + MAP_W),
        b'u' => at.checked_sub(LEVEL),
        b'd' => Some(at + LEVEL).filter(|a| *a < CELLS),
        _ => None,
    }
}

/// A search that found nothing. As long as nothing in it changes, the next one won't either.
#[derive(PartialEq, Eq)]
pub(crate) struct Vain {
    pub who: u8,
    pub changes: u32,
    pub taken: Vec<u16>,
    /// Only looked near the top.
    pub picky: bool,
}

/// Room to search in, kept between searches. It is no part of the fortress.
#[derive(Default)]
pub struct Finder {
    /// For each cell, in the low half: 0 not seen, 1 + the way it was reached by, START or SHUT.
    /// In the high half: which edges of the map it lies at.
    from: Vec<u8>,
    now: Vec<u16>,
    next: Vec<u16>,
    /// Who looked for work in vain, and whether that took long.
    pub(crate) vain: Vec<(Vain, bool)>,
    /// For somebody who has no key to the strong doors.
    pub(crate) stranger: bool,
    /// Cells the last search looked at.
    pub(crate) looked: usize,
    /// Goes up when the map or the orders change.
    pub(crate) changes: u32,
}

const START: u8 = 9;
const SHUT: u8 = 15;
/// West, east, north and south edge, in the order of [`WAYS`].
const EDGES: [u8; 4] = [16, 32, 64, 128];
/// What to add for each way.
const BY: [isize; 6] = [-1, 1, -(MAP_W as isize), MAP_W as isize, -(LEVEL as isize), LEVEL as isize];

impl Clone for Finder {
    fn clone(&self) -> Self { Self::default() }
}
impl PartialEq for Finder {
    fn eq(&self, _: &Self) -> bool { true }
}
impl Eq for Finder {}
impl core::fmt::Debug for Finder {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.write_str("Finder") }
}

impl Finder {
    /// Whether the last search was so long that there should be no other in the same turn.
    pub(crate) fn was_long(&self) -> bool { self.looked > 2_500 }

    /// Give back the room, but keep what is known about searches in vain.
    pub(crate) fn rest(&mut self) { (self.from, self.now, self.next) = Default::default(); }

    /// Which cells of a level can be walked, and where it ends. Done when a search first gets there.
    fn chart(&mut self, map: &[Tile], z: usize) {
        let at = z * LEVEL;
        for (f, t) in self.from[at..at + LEVEL].iter_mut().zip(&map[at..at + LEVEL]) {
            *f = if t.walkable() && !(self.stranger && *t == Tile::Gate) { 0 } else { SHUT };
        }
        for y in 0..MAP_H {
            self.from[at + idx(0, y)] |= EDGES[0];
            self.from[at + idx(MAP_W - 1, y)] |= EDGES[1];
        }
        for x in 0..MAP_W {
            self.from[at + x] |= EDGES[2];
            self.from[at + idx(x, MAP_H - 1)] |= EDGES[3];
        }
    }

    /// The shortest way from `start` to a cell that is a `goal`, breadth first over cells that
    /// can be walked. The last letter is the first step. Empty if already there.
    pub fn route(&mut self, map: &[Tile], start: usize, goal: impl Fn(usize) -> bool) -> Option<String> {
        self.looked = 0;
        if goal(start) {
            return Some(String::new());
        }
        self.from.resize(CELLS, 0);
        self.now.clear();
        self.next.clear();
        let mut charted = [false; LEVELS];
        let z = start / LEVEL;
        self.chart(map, z);
        charted[z] = true;
        self.from[start] = self.from[start] & 0xF0 | START;
        self.now.push(start as u16);
        while !self.now.is_empty() {
            self.looked += self.now.len();
            for k in 0..self.now.len() {
                let at = self.now[k] as usize;
                let edges = self.from[at];
                for (n, by) in BY[..4].iter().enumerate() {
                    if edges & EDGES[n] != 0 {
                        continue;
                    }
                    let to = at.wrapping_add_signed(*by);
                    if self.from[to] & 15 != 0 {
                        continue;
                    }
                    self.from[to] |= n as u8 + 1;
                    if goal(to) {
                        return Some(self.back(to));
                    }
                    self.next.push(to as u16);
                }
                if map[at] == Tile::Stairs {
                    for (n, way) in [(4, b'u'), (5, b'd')] {
                        let Some(to) = step(at, way).filter(|to| map[*to] == Tile::Stairs) else { continue };
                        let z = to / LEVEL;
                        if !charted[z] {
                            self.chart(map, z);
                            charted[z] = true;
                        }
                        if self.from[to] & 15 != 0 {
                            continue;
                        }
                        self.from[to] |= n + 1;
                        if goal(to) {
                            return Some(self.back(to));
                        }
                        self.next.push(to as u16);
                    }
                }
            }
            self.now.clear();
            core::mem::swap(&mut self.now, &mut self.next);
        }
        None
    }

    fn back(&self, mut at: usize) -> String {
        const BACK: [u8; 6] = *b"ewsndu";
        let mut route = String::new();
        while self.from[at] & 15 != START {
            let n = (self.from[at] & 15) as usize - 1;
            route.push(WAYS[n] as char);
            match step(at, BACK[n]) {
                Some(b) => at = b,
                None => break,
            }
        }
        route
    }
}
