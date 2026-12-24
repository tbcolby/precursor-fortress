//! The map as a picture. Rock is drawn in layers that get denser with depth, open space is left
//! white with a hard edge, so tunnels read as tunnels. At the right is the whole hill from the
//! side: every level, who is on it, and which one you are looking at.

use crate::art;
use crate::canvas::{Canvas, Sprite};
use crate::path::step;
use crate::trouble::{Foe, Kin};
use crate::world::{cell, Season, CELLS, LEVEL, LEVELS, MAP_H, MAP_W};
use crate::mind::Want;
use crate::{Activity, Errand, Progress, Tile, World};

/// Side of a cell in pixels.
pub const TILE: i32 = 16;
/// Width of the hill from the side.
pub const GAUGE: i32 = 16;

/// What part of the world to draw, and what is laid over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub z: usize,
    pub origin: (usize, usize),
    pub cursor: (usize, usize),
    /// The other corner of a block being marked.
    pub corner: Option<(usize, usize)>,
}

/// Cells that fit into a picture of this size, beside the gauge.
pub fn fits(w: i32, h: i32) -> (usize, usize) {
    let n = |px: i32, max: usize| ((px / TILE).max(1) as usize).min(max);
    (n(w - GAUGE, MAP_W), n(h, MAP_H))
}

/// The first cell of the window so that `at` is well inside it. It moves by half a window at a time,
/// not by a cell with every step: the whole picture changes when it does. It only ever stands at
/// whole halves of a window or at the far edge, which is where the ground repeats (see [`rock`]).
pub fn follow(at: usize, origin: usize, view: usize, total: usize) -> usize {
    let room = 1.min(view / 4);
    let last = total.saturating_sub(view);
    let half = (view / 2).max(1);
    // Not a leap and then a cell more.
    let stand = |k: usize| if k * half + 2.min(half / 4) < last { k * half } else { last };
    let mut k = (0..).find(|k| stand(*k) >= origin.min(last)).unwrap_or(0);
    while k > 0 && at < stand(k) + room {
        k -= 1;
    }
    while stand(k) < last && at + room >= stand(k) + view {
        k += 1;
    }
    stand(k)
}

/// The cell under a pixel of the picture `map` draws.
pub fn cell_under(v: &View, (w, h): (i32, i32), (px, py): (i32, i32)) -> Option<(usize, usize)> {
    let (cols, rows) = fits(w, h);
    let (x, y) = (px.div_euclid(TILE), py.div_euclid(TILE));
    let inside = x >= 0 && y >= 0 && x < cols as i32 && y < rows as i32;
    inside.then(|| (x as usize + v.origin.0, y as usize + v.origin.1)).filter(|c| c.0 < MAP_W && c.1 < MAP_H)
}

/// Something that is always the same for the same cell.
fn hash(x: usize, y: usize, k: usize) -> usize {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B) ^ (k as u32).wrapping_mul(0xC2B2_AE35);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    (v ^ v >> 13) as usize
}

/// How far the ground goes on before it repeats.
const ACROSS: usize = 10;
const DOWN: usize = 4;

/// Where the layers lie within a cell, by level: more of them further down.
fn layers(z: usize) -> &'static [i32] {
    match z {
        0 => &[4, 12],
        1 | 2 => &[2, 8, 13],
        3..=5 => &[1, 5, 9, 13],
        6..=8 => &[1, 4, 7, 10, 13],
        9 | 10 => &[0, 3, 5, 8, 11, 13],
        _ => &[0, 2, 4, 6, 8, 10, 12, 14],
    }
}

/// The layers repeat every ten cells across and every four down. The window moves by as much, so
/// that nearly all of the rock is on the screen already when it does.
fn rock(c: &mut Canvas, (x, y, z): (usize, usize, usize), px: i32, py: i32) {
    let (x, y) = (x % ACROSS, y % DOWN);
    for (k, &l) in layers(z).iter().enumerate() {
        let h = hash(x / 4, y * 9 + k, z);
        // A layer rises and falls a little, and now and then it breaks off.
        let up = match h % 5 {
            0 if z < 9 => 1,
            _ => 0,
        };
        let (a, b) = match hash(x, y * 9 + k, z + 50) % 11 {
            0 => (0, 9),
            1 => (6, 15),
            _ => (0, 15),
        };
        c.fill((px + a, py + l + up, px + b, py + l + up), true);
    }
}

fn water(c: &mut Canvas, x: usize, y: usize, px: i32, py: i32) {
    c.fill((px, py, px + 15, py + 15), true);
    // Light on the waves, here and there.
    let h = hash(x % ACROSS, y, 7);
    if h % 5 < 2 {
        let (a, w) = ((h / 8 % 6) as i32, 4 + (h / 64 % 4) as i32);
        let row = py + 3 + (h / 512 % 10) as i32;
        c.fill((px + a, row, px + a + w, row), false);
        c.fill((px + a + w, row - 1, px + a + w + 2, row - 1), false);
    }
}

fn wall(c: &mut Canvas, px: i32, py: i32) {
    c.fill((px, py, px + 15, py + 15), true);
    for (k, row) in [4, 9, 15].into_iter().enumerate() {
        c.fill((px, py + row, px + 15, py + row), false);
        let joint = if k == 1 { 3 } else { 11 };
        c.fill((px + joint, py + row - 4, px + joint, py + row), false);
    }
}

fn grass(c: &mut Canvas, season: Season, n: usize, px: i32, py: i32) {
    let mut dash = |x: i32, y: i32, x1: i32, y1: i32| c.fill((px + x, py + y, px + x1, py + y1), true);
    match (season, n % 12) {
        (Season::Spring, 3 | 8) => {
            for (x, y) in [(6, 4), (4, 6), (8, 6), (6, 8)] {
                dash(x, y, x + 1, y + 1);
            }
            dash(7, 10, 7, 13);
            dash(5, 12, 6, 12);
        }
        (Season::Autumn, 1 | 5 | 9) => {
            dash(3, 11, 6, 11);
            dash(4, 10, 5, 12);
            dash(10, 5, 12, 5);
            dash(11, 4, 11, 6);
        }
        (Season::Winter, 0 | 5) => dash(3, 5, 4, 5),
        (Season::Winter, 2 | 7) => dash(10, 3, 11, 3),
        (Season::Winter, 3 | 10) => {
            dash(1, 12, 5, 12);
            dash(6, 11, 11, 11);
            dash(12, 12, 14, 12);
        }
        (Season::Winter, _) => {}
        (_, 0 | 4 | 8) => {
            for (x, h) in [(4, 3), (7, 5), (10, 3)] {
                dash(x, 13 - h, x, 13);
            }
        }
        (_, 6) => {
            dash(9, 5, 9, 7);
            dash(11, 4, 11, 7);
        }
        _ => {}
    }
}

/// Pebbles and cracks on the floor of a cave.
fn cave(c: &mut Canvas, n: usize, px: i32, py: i32) {
    let mut dash = |x: i32, y: i32, x1: i32, y1: i32| c.fill((px + x, py + y, px + x1, py + y1), true);
    match n % 7 {
        0 => {
            dash(4, 5, 6, 5);
            dash(3, 6, 3, 7);
            dash(7, 6, 7, 7);
            dash(4, 8, 6, 8);
        }
        1 => {
            dash(9, 10, 12, 10);
            dash(12, 11, 13, 11);
        }
        2 => {
            dash(3, 11, 4, 11);
            dash(11, 4, 12, 4);
        }
        3 => dash(7, 7, 8, 7),
        _ => {}
    }
}

/// Is there something solid here, for the look of an edge?
fn solid(t: Tile) -> bool { matches!(t, Tile::Rock | Tile::Ore | Tile::Gem) }

/// The hard edge between open space and the rock around it. The far wall shows its face.
fn edges(c: &mut Canvas, w: &World, (x, y, z): (usize, usize, usize), px: i32, py: i32) {
    let s = |dx: isize, dy: isize| {
        let (u, v) = (x as isize + dx, y as isize + dy);
        let inside = u >= 0 && v >= 0 && u < MAP_W as isize && v < MAP_H as isize;
        !inside || solid(w.looks_like(cell(u as usize, v as usize, z)))
    };
    let (n, e, so, we) = (s(0, -1), s(1, 0), s(0, 1), s(-1, 0));
    if n {
        c.fill((px, py, px + 15, py + 1), true);
        for k in 0..4 {
            let a = px + k * 4 + (hash(x % ACROSS, y % DOWN, k as usize) % 2) as i32;
            c.fill((a, py + 2, a, py + 4), true);
        }
    }
    if we {
        c.fill((px, py, px + 1, py + 15), true);
    }
    if e {
        c.fill((px + 14, py, px + 15, py + 15), true);
    }
    if so {
        c.fill((px, py + 14, px + 15, py + 15), true);
    }
    for (dx, dy, ax, ay) in [(-1, -1, 0, 0), (1, -1, 14, 0), (-1, 1, 0, 14), (1, 1, 14, 14)] {
        let (side, end) = (if dx < 0 { we } else { e }, if dy < 0 { n } else { so });
        if !side && !end && s(dx, dy) {
            c.fill((px + ax, py + ay, px + ax + 1, py + ay + 1), true);
        }
    }
}

/// Stairs: which way they go is what matters.
fn stairs(w: &World, i: usize) -> &'static Sprite {
    let there = |j: Option<usize>| j.is_some_and(|j| w.looks_like(j) == Tile::Stairs);
    match (there(step(i, b'u')), there(step(i, b'd'))) {
        (true, true) => &art::STAIRS_BOTH,
        (true, false) => &art::STAIRS_UP,
        _ => &art::STAIRS_DOWN,
    }
}

fn ground(c: &mut Canvas, w: &World, at: (usize, usize, usize), px: i32, py: i32) {
    let (x, y, z) = at;
    let i = cell(x, y, z);
    let t = w.looks_like(i);
    match t {
        Tile::Rock | Tile::Ore | Tile::Gem => {
            rock(c, at, px, py);
            match t {
                Tile::Ore => c.put(&art::ORE, px, py),
                Tile::Gem => c.put(&art::GEM, px, py),
                _ => {}
            }
            return;
        }
        Tile::Wall => return wall(c, px, py),
        Tile::Carving => return c.put(art::carving(w.carving_at(i).map(|p| w.pieces()[p].of.what)), px, py),
        Tile::Water => return water(c, x, y, px, py),
        Tile::Grass => return grass(c, w.season, x % ACROSS * 7 + y * 5, px, py),
        Tile::Tree => {
            return c.put(if w.season == Season::Winter { &art::TREE_SNOW } else { &art::TREE }, px, py);
        }
        Tile::Cave => cave(c, hash(x % ACROSS, y, z), px, py),
        Tile::Road => {
            c.fill((px, py + 7, px + 15, py + 7), true);
            c.fill((px, py + 15, px + 15, py + 15), true);
            c.fill((px + 5, py, px + 5, py + 7), true);
            c.fill((px + 13, py + 7, px + 13, py + 15), true);
        }
        Tile::Floor => {}
        Tile::Grave => c.put(&art::GRAVE, px, py),
        Tile::Farm => c.put(&art::FARM, px, py),
        Tile::Crop => c.put(&art::CROP, px, py),
        Tile::Door => c.put(&art::DOOR, px, py),
        Tile::Bed => c.put(&art::BED, px, py),
        Tile::Table => c.put(&art::TABLE, px, py),
        Tile::Chair => c.put(&art::CHAIR, px, py),
        Tile::Anvil => c.put(&art::ANVIL, px, py),
        Tile::Barrel => c.put(&art::BARREL, px, py),
        Tile::Fungus => c.put(&art::FUNGUS, px, py),
        Tile::Store => c.put(&art::STORE, px, py),
        Tile::Furnace => c.put(&art::FURNACE, px, py),
        Tile::Still => c.put(&art::STILL, px, py),
        Tile::Bench => c.put(&art::BENCH, px, py),
        Tile::Hearth => c.put(if w.fire_burns() { &art::FIRE } else { &art::HEARTH }, px, py),
        Tile::Gate => c.put(&art::GATE, px, py),
        Tile::Trap => c.put(&art::TRAP, px, py),
        Tile::Sprung => c.put(&art::SPRUNG, px, py),
        Tile::Stairs => c.put(stairs(w, i), px, py),
    }
    if w.is_wet(i) {
        for k in 0..3 {
            let a = (hash(x, y, k) % 7) as i32;
            let row = py + 3 + k as i32 * 5;
            c.fill((px + a, row, px + a + 4, row), true);
            c.fill((px + a + 5, row - 1, px + a + 8, row - 1), true);
        }
    }
    edges(c, w, at, px, py);
}

/// The pictures and what they are, for the help: ground first, then what lives there.
pub const LEGEND: [(&str, &Sprite); 32] = [
    ("Ore", &art::ORE),
    ("Bright stone", &art::GEM),
    ("Stairs down", &art::STAIRS_DOWN),
    ("Stairs up", &art::STAIRS_UP),
    ("Both ways", &art::STAIRS_BOTH),
    ("To be dug", &art::DIG),
    ("Stairs to cut", &art::DIG_STAIRS),
    ("Tree", &art::TREE),
    ("Giant mushroom", &art::FUNGUS),
    ("Farm plot", &art::FARM),
    ("Crop", &art::CROP),
    ("Bed", &art::BED),
    ("Somebody asleep", &art::ASLEEP),
    ("Lantern moth", &art::MOTH),
    ("Blind newt", &art::NEWT),
    ("Mossback", &art::MOSSBACK),
    ("Hookjaw: bites", &art::HOOKJAW),
    ("Cat", &art::CAT),
    ("Grave", &art::GRAVE),
    ("Store", &art::STORE),
    ("Furnace", &art::FURNACE),
    ("Still", &art::STILL),
    ("Bench", &art::BENCH),
    ("Hearth", &art::FIRE),
    ("Trader", &art::TRADER),
    ("Strong door", &art::GATE),
    ("Carving", &art::CARVED[0]),
    ("To be carved", &art::CHISEL),
    ("Trap", &art::TRAP),
    ("Gleaner", &art::GLEANER),
    ("Slagback", &art::SLAGBACK),
    ("Quarrel", &art::CROSS),
];

/// Who has come.
pub fn foe(f: &Foe) -> &'static Sprite {
    match (f.kin, f.chief) {
        (Kin::Gleaner, true) => &art::CHIEF,
        (Kin::Gleaner, false) => &art::GLEANER,
        (Kin::Slagback, _) => &art::SLAGBACK,
    }
}

/// Draw the map into the top left of `c`, and the gauge at its right edge.
pub fn map(c: &mut Canvas, w: &World, v: &View) {
    c.clear();
    let (cols, rows) = fits(c.w, c.h);
    let spot = |x: usize, y: usize| -> Option<(i32, i32)> {
        let (u, t) = (x.checked_sub(v.origin.0)?, y.checked_sub(v.origin.1)?);
        (u < cols && t < rows).then_some((u as i32 * TILE, t as i32 * TILE))
    };
    // Only what is in this strip, if it is one.
    let (top, end) = c.rows();
    let (first, last) = ((top / TILE) as usize, (end + TILE - 1) as usize / TILE as usize);
    for y in v.origin.1 + first..(v.origin.1 + rows.min(last)).min(MAP_H) {
        for x in v.origin.0..(v.origin.0 + cols).min(MAP_W) {
            let (px, py) = spot(x, y).unwrap_or_default();
            let i = cell(x, y, v.z);
            ground(c, w, (x, y, v.z), px, py);
            if w.is_stairs_order(i) {
                c.put(&art::DIG_STAIRS, px, py);
            } else if w.is_order(i) {
                c.put(&art::DIG, px, py);
            } else if w.is_carve_order(i) {
                c.put(&art::CHISEL, px, py);
            }
        }
    }
    let base = cell(0, 0, v.z);
    let here = |i: usize| (base..base + LEVEL).contains(&i).then(|| spot((i - base) % MAP_W, (i - base) / MAP_W)).flatten();
    // The same thing in the same place is drawn once: only the first heap of a cell shows.
    let mut last = CELLS;
    for h in w.heaps.iter().filter(|h| w.is_known(h.at as usize)) {
        if let Some((px, py)) = here(h.at as usize).filter(|_| last != h.at as usize) {
            c.put(&art::STORES[h.good as usize], px + 2, py + 4);
            last = h.at as usize;
        }
    }
    if let Some((px, py)) = w.cat.and_then(|(x, y)| here(cell(x as usize, y as usize, 0))) {
        c.put(&art::CAT, px, py);
    }
    if let Some((px, py)) = here(crate::winter::GATE).filter(|_| w.trader.is_some()) {
        c.put(&art::TRADER, px, py);
    }
    for k in w.creatures.iter().filter(|k| w.is_known(k.at as usize)) {
        if let Some((px, py)) = here(k.at as usize) {
            c.put(art::creature(k.kind), px, py);
        }
    }
    for f in &w.foes {
        if let Some((px, py)) = here(f.at as usize) {
            c.put(foe(f), px, py);
            if f.load > 0 && f.kin == Kin::Gleaner {
                c.put(&art::SACK, px, py);
            }
        }
    }
    for d in &w.dwarves {
        let Some((px, py)) = here(d.at()) else { continue };
        if d.activity == Activity::Sleeping || d.lies_hurt() {
            c.put(&art::ASLEEP, px, py);
            continue;
        }
        c.put(&art::person(d.looks()), px, py);
        if d.load.is_some() {
            c.put(&art::SACK, px, py);
        }
        if d.chill >= crate::winter::FREEZING {
            c.put(&art::SHIVER, px, py);
        }
        if d.errand == Errand::Fight && d.route.is_empty() {
            c.put(&art::CLASH, px, py);
        } else if matches!(d.activity, Activity::Eating(_)) {
            c.put(&art::MEAL, px, py);
        } else if let Errand::Free { want: Want::Friend(_) | Want::Bedside(_), .. } = d.errand {
            c.put(&art::TALK, px, py);
        } else if d.mind.cross > 45 {
            c.put(&art::CROSS, px, py);
        } else if d.job == crate::Job::Mining && d.progress == Progress::Busy && matches!(d.errand, Errand::Dig(_) | Errand::None) {
            c.put(&art::PICK, px, py);
        }
    }
    if let Some(corner) = v.corner {
        let clamp = |p: (usize, usize)| {
            let f = |a: usize, o: usize, n: usize| a.clamp(o, o + n - 1) - o;
            (f(p.0, v.origin.0, cols) as i32, f(p.1, v.origin.1, rows) as i32)
        };
        let (a, b) = (clamp(corner), clamp(v.cursor));
        let r = (a.0.min(b.0) * TILE, a.1.min(b.1) * TILE, a.0.max(b.0) * TILE + 15, a.1.max(b.1) * TILE + 15);
        c.frame((r.0 - 1, r.1 - 1, r.2 + 1, r.3 + 1), 1, false);
        c.frame(r, 3, true);
        c.frame((r.0 + 3, r.1 + 3, r.2 - 3, r.3 - 3), 1, false);
    }
    if let Some((px, py)) = spot(v.cursor.0, v.cursor.1) {
        cursor(c, px, py);
    }
    // Whatever stuck out to the right is under the gauge.
    gauge(c, w, v.z, cols as i32 * TILE);
}

/// Four corners, dark with a light edge, so that they show on anything and hide nothing.
fn cursor(c: &mut Canvas, px: i32, py: i32) {
    let (a, b, x, y) = (px - 3, py - 3, px + 18, py + 18);
    let all = |c: &mut Canvas, g: i32, dark: bool| {
        for (l, t, r, u) in [(a, b, a + 8, b + 2), (a, b, a + 2, b + 8), (x - 8, b, x, b + 2), (x - 2, b, x, b + 8)] {
            c.fill((l - g, t - g, r + g, u + g), dark);
        }
        for (l, t, r, u) in [(a, y - 2, a + 8, y), (a, y - 8, a + 2, y), (x - 8, y - 2, x, y), (x - 2, y - 8, x, y)] {
            c.fill((l - g, t - g, r + g, u + g), dark);
        }
    };
    all(c, 1, false);
    all(c, 0, true);
}

/// The hill from the side, one box for each level.
fn gauge(c: &mut Canvas, w: &World, z: usize, left: i32) {
    let (l, r) = (left.max(c.w - GAUGE), c.w - 1);
    c.fill((l, 0, r, c.h - 1), false);
    let each = c.h / LEVELS as i32;
    let mut busy = [0u8; LEVELS];
    for d in &w.dwarves {
        busy[d.z as usize] += 1;
    }
    let mut open = [false; LEVELS];
    for i in w.orders() {
        open[*i as usize / LEVEL] = true;
    }
    for k in 0..LEVELS {
        let (t, b) = (k as i32 * each, k as i32 * each + each - 2);
        if k > w.deepest() {
            // Nobody has been here.
            let mut y = t + 1;
            while y < b {
                c.fill((l + 3, y, r - 1, y), true);
                y += if k > 8 { 2 } else { 3 };
            }
        } else {
            c.frame((l + 2, t, r, b), 1, true);
            // One mark for each dwarf, in rows of three.
            for n in 0..busy[k] as i32 {
                let (x, y) = (l + 5 + n % 3 * 3, t + 4 + n / 3 * 4);
                c.fill((x, y, x + 1, y + 2), true);
            }
            if open[k] {
                // Work is waiting: a small cross at the bottom.
                for d in 0..5 {
                    c.fill((l + 6 + d, b - 7 + d, l + 6 + d, b - 7 + d), true);
                    c.fill((l + 10 - d, b - 7 + d, l + 10 - d, b - 7 + d), true);
                }
            }
        }
        if k == z {
            c.frame((l + 1, t - 1, r, b + 1), 3, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_looks_like_itself_and_nothing_else() {
        let mut w = World::new(3);
        let i = cell(20, 20, 0);
        let shot = |w: &World| {
            let mut c = Canvas::new(16 + GAUGE, 16);
            let v = View { z: 0, origin: (20, 20), cursor: (0, 0), corner: None };
            w.dwarves.iter().for_each(|d| assert_ne!(d.at(), i));
            map(&mut c, w, &v);
            c.pbm()
        };
        let mut seen: Vec<(Tile, Vec<u8>)> = Vec::new();
        for t in Tile::ALL {
            w.put(i, t);
            let s = shot(&w);
            // Bare floor and winter grass are both white; all else can be told apart.
            for (o, other) in &seen {
                assert!(other != &s || matches!((*o, t), (Tile::Grass, Tile::Floor)), "{o:?} looks like {t:?}");
            }
            seen.push((t, s));
        }
    }

    #[test]
    fn the_map_in_strips_is_the_same_map() {
        let mut w = World::new(5);
        for x in 10..30 {
            w.order_dig(cell(x, 20, 0));
        }
        for _ in 0..300 {
            w.step();
        }
        for (k, corner) in [(0, None), (3, Some((12, 9))), (9, None)] {
            let v = View { z: 0, origin: (k, k / 3), cursor: (k + 4, k + 7), corner };
            let mut whole = Canvas::new(336, 410);
            map(&mut whole, &w, &v);
            let (mut all, mut strip) = (Canvas::new(336, 410), Canvas::strip(336, 410, 4 * TILE));
            let mut top = 0;
            while strip.slide(top) {
                map(&mut strip, &w, &v);
                all.take(&strip);
                top += 4 * TILE;
            }
            assert!(all == whole);
        }
    }

    #[test]
    fn the_window_follows_in_leaps_and_never_loses_the_cursor() {
        assert_eq!((follow(20, 0, 20, MAP_W), follow(27, 0, 26, MAP_H)), (ACROSS, DOWN));
        for view in [1usize, 5, 20, 26, 40] {
            let mut o = 0;
            let mut since = 99;
            for at in (0..40usize).chain((0..40).rev()) {
                let n = follow(at, o, view, 40);
                assert!(at >= n && at < n + view && n + view <= 40, "{at} {n} {view}");
                since += 1;
                if n != o {
                    assert!(view < 20 || since >= 6, "again after {since} steps");
                    since = 0;
                }
                o = n;
            }
        }
        let v = View { z: 0, origin: (20, 4), cursor: (0, 0), corner: None };
        assert_eq!(cell_under(&v, (336, 416), (17, 33)), Some((21, 6)));
        assert_eq!(cell_under(&v, (336, 416), (325, 33)), None, "the gauge");
        assert_eq!(cell_under(&v, (336, 416), (-1, 3)), None);
    }

    #[test]
    fn deeper_rock_is_darker() {
        let w = World::new(3);
        let mut last = 0;
        for z in [0, 1, 3, 6, 9, 11] {
            let mut c = Canvas::new(160, 160);
            for y in 0..10 {
                for x in 0..10 {
                    rock(&mut c, (x, y, z), x as i32 * 16, y as i32 * 16);
                }
            }
            let ink = (0..160).flat_map(|y| (0..160).map(move |x| (x, y))).filter(|p| c.get(p.0, p.1)).count();
            assert!(ink > last, "level {z}: {ink}");
            assert!(ink < 160 * 160 / 2);
            last = ink;
        }
        assert_eq!(w.tick, 0);
    }

    #[test]
    fn twelve_dwarves_look_different() {
        for a in 0..24 {
            for b in 0..a {
                assert_ne!(art::person(a), art::person(b), "{a} {b}");
            }
        }
    }
}
