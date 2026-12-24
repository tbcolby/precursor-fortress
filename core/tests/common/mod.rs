//! What must hold in every fortress at every moment, and somebody who plays at random.
#![allow(dead_code)]

use fortress_core::path::step;
use fortress_core::work::{CARRY, MAX_HEAPS, RECIPES};
use fortress_core::*;

/// Cells that can be walked to from `start`.
pub fn reach(w: &World, start: usize) -> Vec<bool> {
    let mut seen = vec![false; CELLS];
    seen[start] = true;
    let mut todo = vec![start];
    while let Some(c) = todo.pop() {
        for way in *b"wensud" {
            let Some(n) = step(c, way) else { continue };
            let level = n / LEVEL == c / LEVEL;
            let open = if level { w.tile(n).walkable() } else { w.tile(n) == Tile::Stairs && w.tile(c) == Tile::Stairs };
            if open && !seen[n] {
                seen[n] = true;
                todo.push(n);
            }
        }
    }
    seen
}

pub fn check(w: &World) {
    let r = &w.resources;
    for v in [r.stone, r.wood, r.food, r.ore, r.metal, r.drinks, r.gems, r.picks, r.trinkets, r.cloth, r.coats, r.spears] {
        assert!(v <= RES_CAP);
    }
    assert!(w.dwarves.len() <= MAX_DWARVES && w.day >= 1 && w.day <= DAYS_PER_SEASON);
    for d in &w.dwarves {
        assert!((d.z as usize) < LEVELS, "{} on level {}", d.name(), d.z);
        assert!(w.tile(d.at()).walkable(), "{} stands in {:?} at {:?}", d.name(), w.tile(d.at()), xyz(d.at()));
        assert!(w.is_known(d.at()), "{} is where nobody has been", d.name());
        assert!([d.happiness, d.hunger, d.energy, d.health, d.chill].iter().all(|v| *v <= 100) && d.health > 0);
        assert!(d.load.is_none_or(|l| l.n > 0 && l.n <= CARRY), "{:?}", d.load);
        assert!([d.skill_mining, d.skill_farming, d.skill_cutting, d.skill_making, d.skill_fighting].iter().all(|v| *v <= 20));
    }
    assert!(w.heaps.len() <= MAX_HEAPS);
    for (k, h) in w.heaps.iter().enumerate() {
        assert!(h.n > 0 && w.tile(h.at as usize).walkable(), "{h:?} in {:?}", w.tile(h.at as usize));
        assert!(w.heaps[..k].iter().all(|o| (o.at, o.good) != (h.at, h.good)));
    }
    for k in &w.creatures {
        let t = w.tile(k.at as usize);
        assert!(!matches!(t, Tile::Rock | Tile::Ore | Tile::Gem | Tile::Wall), "a {} in {t:?}", k.kind.name());
    }
    for f in &w.foes {
        assert!(w.tile(f.at as usize).walkable() && w.tile(f.at as usize) != Tile::Gate, "a {:?} in {:?}", f.kin, w.tile(f.at as usize));
        assert!(f.health > 0 && f.load <= 12);
    }
    assert!(w.foes.len() <= 8 && (w.fray.is_none() || w.fray.as_ref().is_some_and(|f| f.turns <= 801)));
    assert!(w.band.asks.is_none() || !w.foes.is_empty());
    for (k, p) in w.pieces().iter().enumerate() {
        assert!(p.is_song() || w.tile(p.at as usize) == Tile::Carving, "a carving in {:?}", w.tile(p.at as usize));
        assert!(!p.is_song() || w.verses(p).len() >= 2);
        assert!(p.is_song() || w.carving_at(p.at as usize) == Some(k));
    }
    let hidden = w.ruin().map_or(0, |r| r.pieces.len());
    assert_eq!(w.pieces().iter().filter(|p| !p.is_song()).count() + hidden, w.how_many(Tile::Carving));
    for t in w.things() {
        let held = |d: &Dwarf| d.name == t.holder && if t.good == work::Good::Spears { d.spear == Some(t.maker) } else { d.pick == Some(t.maker) };
        assert!(t.gone || t.holder == lore::NOBODY || w.dwarves.iter().any(held), "{t:?}");
        assert!(!t.deeds.is_empty());
    }
    if let Some((x, y)) = w.cat {
        assert!(w.get(x as usize, y as usize).walkable(), "the cat is in a wall");
    }
    for &o in w.orders() {
        assert!(w.is_order(o as usize));
        let t = w.looks_like(o as usize);
        let down = w.is_stairs_order(o as usize) && matches!(t, Tile::Floor | Tile::Cave | Tile::Stairs | Tile::Road);
        assert!(t.diggable() || down, "an order to dig {t:?}");
    }
    let mut n = [0; Tile::ALL.len()];
    for i in 0..CELLS {
        n[w.tile(i) as usize] += 1;
    }
    for t in Tile::ALL {
        assert_eq!(n[t as usize], w.how_many(t), "{t:?}");
    }
}

/// Nobody can walk to a place that looks like solid rock on the map.
pub fn check_known(w: &World) {
    if let Some(d) = w.dwarves.first() {
        let seen = reach(w, d.at());
        for i in (0..CELLS).filter(|&i| seen[i]) {
            assert!(w.is_known(i), "{:?} at {:?} can be walked to but is not on the map", w.tile(i), xyz(i));
        }
    }
}

/// The same fortress, with its people numbered from 0: Odda, Brum, Tilde and so on.
pub fn numbered(w: World) -> World {
    let mut s = w.to_saved();
    let names: Vec<u8> = s.dwarves.iter().map(|d| d.name).collect();
    let to = |n: u8| names.iter().position(|m| *m == n).unwrap() as u8;
    for b in &mut s.bonds {
        let (x, y) = (to(b.a), to(b.b));
        (b.a, b.b) = (x.min(y), x.max(y));
    }
    s.dwarves.iter_mut().for_each(|d| d.name = to(d.name));
    s.order = 0;
    World::from_saved(s).unwrap()
}

pub struct Dice(pub u32);

impl Dice {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(0x915F_77F5).wrapping_add(0x3C6E_F35F);
        (((self.0 ^ (self.0 >> 16)) as u64 * n as u64) >> 32) as usize
    }
}

/// One thing a player could do, sensible or not.
pub fn meddle(w: &mut World, d: &mut Dice) {
    let z = d.below(w.deepest() + 1);
    // Mostly near somebody, because that is where people look.
    let i = match w.dwarves.get(d.below(16)) {
        Some(k) => {
            let (x, y) = ((k.x as usize + d.below(7)).saturating_sub(3).min(MAP_W - 1), (k.y as usize + d.below(7)).saturating_sub(3).min(MAP_H - 1));
            cell(x, y, k.z as usize)
        }
        None => cell(d.below(MAP_W), d.below(MAP_H), z),
    };
    match d.below(15) {
        14 => {
            w.order_carving(i);
        }
        0..=2 => {
            w.order_dig(i);
        }
        3 => {
            let (x, y, z) = xyz(i);
            w.order_block((x, y), (x + d.below(5), y + d.below(4)), z);
        }
        4 | 5 => {
            w.order_stairs(i);
        }
        6 => {
            let t = [Tile::Bed, Tile::Table, Tile::Chair, Tile::Door, Tile::Wall, Tile::Barrel, Tile::Anvil, Tile::Store, Tile::Furnace, Tile::Still, Tile::Bench, Tile::Hearth, Tile::Gate, Tile::Trap][d.below(14)];
            w.build_at(i, t).ok();
        }
        7 => {
            w.dismantle_at(i);
        }
        8 | 9 => w.set_job(d.below(13), Job::ALL[[1, 1, 1, 2, 2, 3, 0, 4, 5, 6, 6, 7][d.below(12)]]),
        10 => {
            w.ask_for(d.below(RECIPES.len()));
        }
        11 => {
            w.plan.shift(d.below(6), d.below(2) == 0);
            w.plan.more(d.below(8), d.below(2) == 0);
        }
        12 => {
            w.answer_gate(d.below(3));
        }
        _ => {
            w.answer(d.below(2));
        }
    }
}
