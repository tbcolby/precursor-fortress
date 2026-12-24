//! Three people who play: one who doesn't look, one who does what the screen says when it says so,
//! and one who gets ready in time. They only use what the keys can do.
#![allow(dead_code)]

use fortress_core::work::Good;
use fortress_core::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Player {
    Careless,
    Average,
    Careful,
}

/// Bare floor on the hill that is no passage: nothing built there can shut anybody in.
fn roomy(w: &World, i: usize) -> bool {
    let (x, y, _) = xyz(i);
    let open = |x: usize, y: usize| w.get(x, y).walkable();
    w.tile(i) == Tile::Floor && x > 0 && y > 4 && w.heap_at(i).is_none() && (y == 7 || y == 9 || y > 16) && open(x - 1, y) && open(x + 1, y) && (open(x, y - 1) || open(x, y + 1)) && !(19..=20).contains(&x)
}

pub fn build(w: &mut World, t: Tile) -> bool {
    let spot = (0..LEVEL).find(|&i| roomy(w, i) && w.who(i).is_none());
    spot.is_some_and(|i| w.build_at(i, t).is_ok())
}

/// Food for whatever can be spared, then cloth.
fn trade(w: &mut World) {
    let Some(t) = w.trader.clone() else { return };
    let missing = w.forecast().map_or(0, |f| f.food.1.saturating_sub(f.food.0));
    let has = |g: Good| t.stock.iter().find(|s| s.0 == g).map_or(0, |s| s.1 as u32);
    let r = w.resources;
    let give = [(Good::Trinkets, r.trinkets), (Good::Gems, r.gems), (Good::Ore, r.ore / 2), (Good::Metal, r.metal.saturating_sub(5)), (Good::Wood, r.wood.saturating_sub(60))];
    let bare = w.dwarves.iter().filter(|d| d.coat.is_none()).count() as u32;
    for (food, cloth) in [(missing, bare * 2), (missing, 0), (missing / 2, 0), (missing / 4, 0), (0, bare * 2), (0, 4)] {
        let get = [(Good::Food, food.min(has(Good::Food))), (Good::Cloth, cloth.min(has(Good::Cloth)))];
        for n in 1..=give.len() {
            if get.iter().any(|g| g.1 > 0) && w.deal(&give[..n], &get).is_ok() {
                return;
            }
        }
    }
}

/// What one of them does now and then.
pub fn play(w: &mut World, who: Player) {
    let t = w.tick as usize;
    if w.tale().is_some() && t % 30 == 0 && w.answer(t / 30 % 2).is_none() {
        w.answer(1);
    }
    if let Some((_, _, want)) = w.at_the_gate().filter(|_| t % 15 == 0) {
        let have = w.resources.food;
        w.answer_gate(match who {
            Player::Careless => 2,
            Player::Average if have > want * 2 => 1,
            Player::Average => 2,
            Player::Careful if have > want * 2 => 0,
            Player::Careful if have > want => 1,
            Player::Careful => 2,
        });
    }
    if t % 40 != 0 || w.dwarves.is_empty() {
        return;
    }
    let danger = w.menace().is_some() || w.alarm();
    let n = w.dwarves.len();
    let guards = match who {
        Player::Careless => 0,
        // When the map says so, and not before.
        Player::Average => if danger { w.guards_wanted().max(2).min(n * 2 / 3) } else { 0 },
        Player::Careful => match w.year { 1 => 0, 2 => 1 + n / 8, _ if danger => n / 2, _ => n / 4 },
    };
    for i in 0..n {
        let job = if i < 2 { Job::Mining } else if i >= n - guards.min(n) { Job::Guarding } else if who == Player::Careless || (i / 3) % 2 == 1 { Job::Helping } else { Job::Farming };
        w.set_job(i, job);
    }
    // Everybody likes to dig.
    if w.marked_count() < 8 {
        let z = w.deepest();
        w.order_stairs(cell(20 + z % 2, 26, z));
        let d = &w.dwarves[t / 40 % n];
        let (x, y, z) = (d.x as usize, d.y as usize, d.z as usize);
        if y > 17 || z > 0 {
            w.order_block((x.saturating_sub(3), y.saturating_sub(1)), (x + 3, y + 1), z);
        }
    }
    if w.bed_count() <= n && n < MAX_DWARVES {
        build(w, Tile::Bed);
    }
    if w.how_many(Tile::Furnace) == 0 {
        build(w, Tile::Furnace);
    }
    if who == Player::Careless {
        return;
    }
    // What the map says the winter will take.
    if let Some(f) = w.forecast().filter(|f| f.food.0 < f.food.1) {
        w.plan.keep[0] = (f.food.1 + 10).min(250) as u16;
        trade(w);
    }
    if who == Player::Average {
        // And the traps the page about them speaks of.
        for x in [19, 20] {
            let i = cell(x, 21, 0);
            if w.menace().is_some() && w.resources.metal >= 2 && w.tile(i) == Tile::Floor {
                w.build_at(i, Tile::Trap).ok();
            }
        }
        return;
    }
    let people = n as u32;
    let mouths = if w.year >= 2 { 16 } else { 10 };
    w.plan.keep[0] = if w.season == Season::Winter { 60 } else { (people * mouths).max(100) as u16 };
    w.plan.keep[1] = 90;
    w.plan.keep[2] = 40;
    trade(w);
    if w.how_many(Tile::Bench) == 0 && w.tick > 100 {
        build(w, Tile::Bench);
    }
    if w.how_many(Tile::Anvil) == 0 && w.resources.metal >= 5 {
        build(w, Tile::Anvil);
    }
    for (x, y, tile) in [(19, 6, Tile::Gate), (20, 6, Tile::Gate), (19, 5, Tile::Trap), (20, 5, Tile::Trap), (19, 21, Tile::Trap), (20, 21, Tile::Trap), (19, 23, Tile::Trap), (20, 23, Tile::Trap)] {
        let i = cell(x, y, 0);
        if w.resources.metal >= 5 && matches!(w.tile(i), Tile::Door | Tile::Floor) {
            w.build_at(i, tile).ok();
        }
    }
    let armed = w.dwarves.iter().filter(|d| d.spear.is_some()).count() as u32 + w.resources.spears;
    if armed < people / 2 {
        if let Some(r) = work::RECIPES.iter().position(|r| r.makes.0 == Good::Spears) {
            w.ask_for(r);
        }
    }
}
