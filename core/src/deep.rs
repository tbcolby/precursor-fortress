//! What is under the hill, made from one number: veins, caves, water, and at the bottom a road.

use crate::life::{Creature, Kind};
use crate::path::step;
use crate::world::{cell, idx, CELLS, LEVEL, LEVELS, MAP_H, MAP_W};
use crate::Tile;

/// The level with the sea, and the one with the road.
pub const SEA: usize = 8;
pub const BOTTOM: usize = LEVELS - 1;

/// What the rock is, by level. The deeper, the darker and the harder.
pub fn stone(z: usize) -> &'static str {
    match z {
        0 => "the hill",
        1 | 2 => "clay",
        3..=5 => "limestone",
        6..=8 => "granite",
        9 | 10 => "slate",
        _ => "black rock",
    }
}

struct Dice(u32);

impl Dice {
    fn below(&mut self, n: u32) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        ((self.0 as u64 * n as u64) >> 32) as usize
    }
}

/// Fill levels 1 and down. Level 0 is left alone.
pub fn make(map: &mut [Tile], seed: u32) -> Vec<Creature> {
    let mut d = Dice(if seed == 0 { 0x51_7CC1 } else { seed });
    for _ in 0..8 {
        d.below(2);
    }
    map[LEVEL..CELLS].fill(Tile::Rock);
    for (z, open, at_least) in [(4, 47, 60), (5, 45, 50), (SEA, 58, 400), (9, 46, 60)] {
        cave(map, &mut d, z, open, at_least);
    }
    for (z, n) in [(4, 45), (5, 70), (SEA, 420), (9, 50)] {
        water(map, &mut d, z, n);
    }
    // Slopes from one cave down into the next.
    for z in [4, SEA] {
        let both: Vec<usize> = (cell(0, 0, z)..cell(0, 0, z + 1)).filter(|&i| map[i] == Tile::Cave && map[i + LEVEL] == Tile::Cave).collect();
        for _ in 0..if both.is_empty() { 0 } else { 2 } {
            let at = both[d.below(both.len() as u32)];
            map[at] = Tile::Stairs;
            map[at + LEVEL] = Tile::Stairs;
        }
    }
    for z in [4, 5, SEA, 9] {
        for i in cell(0, 0, z)..cell(0, 0, z) + LEVEL {
            // Never where it could stop up a passage.
            if map[i] == Tile::Cave && d.below(7) == 0 && roomy(map, i) {
                map[i] = Tile::Fungus;
            }
        }
    }
    for z in 1..LEVELS {
        for _ in 0..3 + z / 2 {
            vein(map, &mut d, z, Tile::Ore, 5, 9);
        }
        for _ in 0..(z + 1) / 3 {
            vein(map, &mut d, z, Tile::Gem, 2, 4);
        }
    }
    road(map);
    let mut out = Vec::new();
    for (kind, z, n) in [
        (Kind::Moth, 4, 4),
        (Kind::Mossback, 4, 1),
        (Kind::Newt, 5, 3),
        (Kind::Moth, 5, 2),
        (Kind::Newt, SEA, 5),
        (Kind::Mossback, SEA, 2),
        (Kind::Hookjaw, SEA, 1),
        (Kind::Hookjaw, 9, 2),
        (Kind::Moth, BOTTOM, 3),
    ] {
        let homes: Vec<usize> = (cell(0, 0, z)..cell(0, 0, z) + LEVEL).filter(|&i| kind.lives_on(map[i])).collect();
        for _ in 0..if homes.is_empty() { 0 } else { n } {
            out.push(Creature::new(kind, homes[d.below(homes.len() as u32)]));
        }
    }
    out
}

/// All eight cells around are open ground.
pub fn roomy(map: &[Tile], i: usize) -> bool {
    let (x, y) = (i % MAP_W, i % LEVEL / MAP_W);
    x > 0
        && y > 0
        && x + 1 < MAP_W
        && y + 1 < MAP_H
        && [i - MAP_W - 1, i - MAP_W, i - MAP_W + 1, i - 1, i + 1, i + MAP_W - 1, i + MAP_W, i + MAP_W + 1].iter().all(|&n| map[n] == Tile::Cave)
}

fn cave(map: &mut [Tile], d: &mut Dice, z: usize, open: u32, at_least: usize) {
    let base = cell(0, 0, z);
    let inside = |x: usize, y: usize| x > 0 && y > 0 && x + 1 < MAP_W && y + 1 < MAP_H;
    // Rather a small cave than none: try again with a little more space until it is big enough.
    for more in 0..12 {
        let mut a = vec![false; LEVEL];
        for y in 0..MAP_H {
            for x in 0..MAP_W {
                a[idx(x, y)] = inside(x, y) && d.below(100) < open as usize + more * 2;
            }
        }
        for _ in 0..4 {
            let b = a.clone();
            for y in 1..MAP_H - 1 {
                for x in 1..MAP_W - 1 {
                    let near = (y - 1..=y + 1).flat_map(|v| (x - 1..=x + 1).map(move |u| idx(u, v))).filter(|&i| b[i]).count();
                    a[idx(x, y)] = near >= 5;
                }
            }
        }
        // The largest piece stays, and any other that is worth finding.
        let mut seen = vec![false; LEVEL];
        let mut pieces: Vec<Vec<usize>> = Vec::new();
        for i in 0..LEVEL {
            if a[i] && !seen[i] {
                let mut piece = vec![i];
                seen[i] = true;
                let mut k = 0;
                while k < piece.len() {
                    for way in *b"wens" {
                        if let Some(n) = step(piece[k], way).filter(|&n| a[n] && !seen[n]) {
                            seen[n] = true;
                            piece.push(n);
                        }
                    }
                    k += 1;
                }
                pieces.push(piece);
            }
        }
        if pieces.iter().map(Vec::len).max().unwrap_or(0) < at_least && more < 11 {
            continue;
        }
        for p in pieces.iter().filter(|p| p.len() >= 25) {
            for &i in p {
                map[base + i] = Tile::Cave;
            }
        }
        return;
    }
}

/// A lake that spreads from somewhere in the cave.
fn water(map: &mut [Tile], d: &mut Dice, z: usize, n: usize) {
    let floor: Vec<usize> = (cell(0, 0, z)..cell(0, 0, z) + LEVEL).filter(|&i| map[i] == Tile::Cave).collect();
    if floor.is_empty() {
        return;
    }
    // There is always a shore.
    let n = n.min(floor.len() * 11 / 20);
    let mut size = 0;
    // A lake that began in a side cave is small, and there is another one.
    for _ in 0..8 {
        let first = floor[d.below(floor.len() as u32)];
        if map[first] != Tile::Cave {
            continue;
        }
        map[first] = Tile::Water;
        size += 1;
        // Grow from anywhere along the edge, so that it has bays.
        let mut edge = vec![first];
        while size < n && !edge.is_empty() {
            let k = d.below(edge.len() as u32);
            match b"wens".iter().filter_map(|w| step(edge[k], *w)).find(|&i| map[i] == Tile::Cave) {
                Some(i) => {
                    map[i] = Tile::Water;
                    edge.push(i);
                    size += 1;
                }
                None => {
                    edge.swap_remove(k);
                }
            }
        }
        if size >= n {
            break;
        }
    }
}

fn vein(map: &mut [Tile], d: &mut Dice, z: usize, what: Tile, least: u32, more: u32) {
    let mut at = 0;
    // It begins in the rock, not in the middle of a lake.
    for _ in 0..40 {
        at = cell(1 + d.below(MAP_W as u32 - 2), 1 + d.below(MAP_H as u32 - 2), z);
        if map[at] == Tile::Rock {
            break;
        }
    }
    let main = b"wens"[d.below(4)];
    for _ in 0..least as usize + d.below(more) {
        if map[at] == Tile::Rock {
            map[at] = what;
        }
        let way = if d.below(5) < 3 { main } else { b"wens"[d.below(4)] };
        if let Some(n) = step(at, way) {
            at = n;
        }
    }
}

/// Two lanes from one edge of the world to the other, between pillars. Nobody knows who built it.
fn road(map: &mut [Tile]) {
    let mid = MAP_H / 2;
    for x in 0..MAP_W {
        for y in [mid - 1, mid] {
            map[cell(x, y, BOTTOM)] = Tile::Road;
        }
        for y in [mid - 2, mid + 1] {
            map[cell(x, y, BOTTOM)] = if x % 4 == 1 { Tile::Wall } else { Tile::Road };
        }
    }
}
