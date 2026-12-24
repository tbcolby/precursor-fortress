//! Finding a way. One search when a dwarf sets out, not one for every step.

use crate::world::{idx, CELLS, LEVEL, MAP_H, MAP_W};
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

/// Room to search in, kept between searches. It is no part of the fortress.
#[derive(Default)]
pub struct Finder {
    /// 0: not seen. Otherwise 1 + the way it was reached by, or START.
    from: Vec<u8>,
    now: Vec<u16>,
    next: Vec<u16>,
}

const START: u8 = 9;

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
    /// The shortest way from `start` to a cell that is a `goal`, breadth first over cells that
    /// can be walked. The last letter is the first step. Empty if already there.
    pub fn route(&mut self, map: &[Tile], start: usize, goal: impl Fn(usize) -> bool) -> Option<String> {
        if goal(start) {
            return Some(String::new());
        }
        self.from.clear();
        self.from.resize(CELLS, 0);
        self.now.clear();
        self.next.clear();
        self.from[start] = START;
        self.now.push(start as u16);
        while !self.now.is_empty() {
            for &at in &self.now {
                let at = at as usize;
                let ways = if map[at] == Tile::Stairs { 6 } else { 4 };
                for (n, way) in WAYS.iter().enumerate().take(ways) {
                    let Some(to) = step(at, *way) else { continue };
                    let open = if n < 4 { map[to].walkable() } else { map[to] == Tile::Stairs };
                    if !open || self.from[to] != 0 {
                        continue;
                    }
                    self.from[to] = n as u8 + 1;
                    if goal(to) {
                        return Some(self.back(to));
                    }
                    self.next.push(to as u16);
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
        while self.from[at] != START {
            let n = self.from[at] as usize - 1;
            route.push(WAYS[n] as char);
            match step(at, BACK[n]) {
                Some(b) => at = b,
                None => break,
            }
        }
        route
    }
}
