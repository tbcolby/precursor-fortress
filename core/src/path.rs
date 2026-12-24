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
    /// Half a byte for each cell: 0 not seen, 1 + the way it was reached by, START or SHUT. Taken
    /// once and then kept: big pieces that come and go leave holes in the memory.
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
const EDGES: [u8; 4] = [1, 2, 4, 8];
/// Which edges of the map each cell of a level lies at.
static EDGE: [u8; LEVEL] = {
    let mut e = [0; LEVEL];
    let mut i = 0;
    while i < LEVEL {
        let (x, y) = (i % MAP_W, i / MAP_W);
        if x == 0 {
            e[i] |= EDGES[0];
        }
        if x == MAP_W - 1 {
            e[i] |= EDGES[1];
        }
        if y == 0 {
            e[i] |= EDGES[2];
        }
        if y == MAP_H - 1 {
            e[i] |= EDGES[3];
        }
        i += 1;
    }
    e
};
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

    /// Which cells of a level can be walked. Done when a search first gets there.
    fn chart(&mut self, map: &[Tile], z: usize) {
        let at = z * LEVEL;
        let shut = |t: Tile| if t.walkable() && !(self.stranger && t == Tile::Gate) { 0 } else { SHUT };
        for (f, t) in self.from[at / 2..(at + LEVEL) / 2].iter_mut().zip(map[at..at + LEVEL].chunks_exact(2)) {
            *f = shut(t[0]) | shut(t[1]) << 4;
        }
    }

    fn how(&self, at: usize) -> u8 { self.from[at / 2] >> (at % 2 * 4) & 15 }

    /// Only for a cell nobody has been to.
    fn reach(&mut self, at: usize, how: u8) { self.from[at / 2] |= how << (at % 2 * 4); }

    /// The shortest way from `start` to a cell that is a `goal`, breadth first over cells that
    /// can be walked. The last letter is the first step. Empty if already there.
    pub fn route(&mut self, map: &[Tile], start: usize, goal: impl Fn(usize) -> bool) -> Option<String> {
        self.looked = 0;
        if goal(start) {
            return Some(String::new());
        }
        if self.from.is_empty() {
            self.from = vec![0; CELLS / 2];
            self.now.reserve(512);
            self.next.reserve(512);
        }
        self.now.clear();
        self.next.clear();
        let mut charted = [false; LEVELS];
        let z = start / LEVEL;
        self.chart(map, z);
        charted[z] = true;
        self.from[start / 2] &= !(15 << (start % 2 * 4));
        self.reach(start, START);
        self.now.push(start as u16);
        while !self.now.is_empty() {
            self.looked += self.now.len();
            for k in 0..self.now.len() {
                let at = self.now[k] as usize;
                let edges = EDGE[at % LEVEL];
                for (n, by) in BY[..4].iter().enumerate() {
                    if edges & EDGES[n] != 0 {
                        continue;
                    }
                    let to = at.wrapping_add_signed(*by);
                    if self.how(to) != 0 {
                        continue;
                    }
                    self.reach(to, n as u8 + 1);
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
                        if self.how(to) != 0 {
                            continue;
                        }
                        self.reach(to, n + 1);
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

    fn back(&self, end: usize) -> String {
        const BACK: [u8; 6] = *b"ewsndu";
        let steps = || {
            let mut at = end;
            std::iter::from_fn(move || {
                let n = Some(self.how(at)).filter(|n| (1..=6).contains(n))? as usize - 1;
                at = step(at, BACK[n])?;
                Some(WAYS[n] as char)
            })
        };
        // Exactly as much room as it takes: it is kept for as long as somebody walks.
        let mut route = String::with_capacity(steps().count());
        route.extend(steps());
        route
    }
}
