//! Carvings, songs and things with a name say only what happened.
mod common;

use common::{check, meddle, Dice};
use fortress_core::lore::{can_be_carved, Did, NOBODY};
use fortress_core::mind::{Memory, What};
use fortress_core::work::Good;
use fortress_core::*;
use std::collections::HashMap;

fn games(n: u32) -> u32 { if cfg!(debug_assertions) { n.div_ceil(10) } else { n } }

/// A fortress where a lot happens, with somebody who writes everything down.
fn watch(seeds: std::ops::Range<u32>) -> (usize, usize, usize) {
    let (mut carved, mut sung, mut named) = (0, 0, 0);
    for seed in seeds {
        let mut w = World::new(seed);
        let mut d = Dice(seed + 77);
        // Everything anybody has ever remembered, and how everybody was when last seen.
        let mut known: Vec<(u8, Memory)> = Vec::new();
        let mut last: HashMap<u8, Dwarf> = HashMap::new();
        let mut blows: Vec<(u8, u8, u16)> = Vec::new();
        
        for i in 0..7 {
            w.set_job(i, [Job::Mining, Job::Helping, Job::Guarding, Job::Guarding, Job::Farming, Job::Mining, Job::Helping][i]);
        }
        for t in 0..9_000 {
            if t % 1_500 == 0 {
                (w.resources.spears, w.resources.picks, w.resources.metal) = (w.resources.spears.max(3), w.resources.picks.max(2), 60);
                (w.resources.food, w.resources.drinks, w.resources.wood) = (if t == 6_000 { 0 } else { 400 }, 300, 200);
                (w.band.next, w.band.below, w.band.temper) = (3, 9, -70);
                for i in 0..LEVEL {
                    if w.bed_count() < 12 && w.tile(i) == Tile::Floor && w.who(i).is_none() {
                        w.build_at(i, Tile::Bed).ok();
                    }
                }
            }
            if t % 200 == 0 {
                let z = w.deepest();
                w.order_stairs(cell(20 + z % 2, 26, z));
                w.order_block((14, 24), (24, 27), z);
            }
            if d.below(20) == 0 {
                meddle(&mut w, &mut d);
            }
            if w.at_the_gate().is_some() {
                w.answer_gate(2);
            }
            for x in &w.dwarves {
                last.insert(x.name, x.clone());
            }
            let fray = w.fray.clone();
            let people: Vec<u8> = w.dwarves.iter().map(|d| d.name).collect();
            w.step();
            for x in &w.dwarves {
                for m in &x.mind.memories {
                    if !known.iter().any(|(n, k)| *n == x.name && (k.what, k.who, k.n, k.year, k.season) == (m.what, m.who, m.n, m.year, m.season)) {
                        known.push((x.name, *m));
                    }
                }
            }
            if let Some(f) = fray {
                for b in f.blows {
                    if !blows.contains(&(b.0, f.kin as u8, w.year)) {
                        blows.push((b.0, f.kin as u8, w.year));
                    }
                }
            }
            for p in w.pieces().iter().filter(|p| (p.year, p.season) == (w.year, w.season)) {
                assert!(p.of.what == What::Came || known.iter().any(|(n, k)| *n == p.by && (k.what, k.who, k.n, k.year, k.season) == (p.of.what, p.of.who, p.of.n, p.of.year, p.of.season)), "seed {seed}: {p:?}");
                assert!(p.of.what != What::Came || people.contains(&p.by) || w.dwarves.iter().all(|d| d.name != p.by));
                assert!(p.is_song() || can_be_carved(p.of.what) || p.of.what == What::Came);
                if p.is_song() {
                    let l = &last[&p.of.who];
                    let g = w.graves.iter().find(|g| g.name == p.of.who).unwrap();
                    let life = g.life.as_ref().unwrap();
                    assert!((life.felled, life.made, life.deepest) == (l.felled, l.made, l.deepest) && life.dug.abs_diff(l.dug) <= 2, "seed {seed}: {life:?}");
                    assert!(w.dwarves.iter().all(|d| d.name != p.of.who));
                    assert!(!life.fought || blows.iter().any(|b| b.0 == p.of.who));
                    let all = w.verses(p).join("\n");
                    assert!(all.contains(g.name()) && w.verses(p).len() <= 10 && (life.dug >= 10) == all.contains("the rock gave way"), "{all}");
                }
            }
            for th in w.things() {
                for x in &th.deeds {
                    match x.what {
                        Did::Stood => assert!(blows.iter().any(|b| b.0 == x.who && b.1 == x.n && b.2.abs_diff(x.year) <= 1), "seed {seed}: {th:?}"),
                        Did::Cave => assert!(known.iter().any(|(n, m)| *n == x.who && m.what == What::Cave && m.n == x.n), "seed {seed}: {th:?}"),
                        Did::Taken => assert!(last.contains_key(&x.who) || w.dwarves.iter().any(|d| d.name == x.who)),
                        Did::Sold => assert!(th.gone && x.who == NOBODY),
                    }
                }
            }
            check(&w);
            if t % 499 == 0 {
                assert_eq!(World::from_bytes(w.to_bytes().unwrap()).unwrap(), w, "seed {seed}");
            }
            if w.is_over() {
                break;
            }
        }
        carved += w.carvings();
        sung += w.pieces().iter().filter(|p| p.is_song()).count();
        named += w.things().len();
    }
    (carved, sung, named)
}

#[test]
fn art_shows_what_happened_a() {
    let (carved, sung, named) = watch(0..games(30));
    println!("{carved} carvings, {sung} songs, {named} things");
    assert!(cfg!(debug_assertions) || (carved > 60 && sung > 5 && named > 10), "{carved} {sung} {named}");
}

#[test]
fn art_shows_what_happened_b() { watch(500..500 + games(30)); }

#[test]
fn a_wall_that_was_asked_for_gets_carved() {
    let mut done = 0;
    for seed in 0..games(40) {
        let mut w = World::new(seed);
        for i in 0..7 {
            w.set_job(i, [Job::Helping, Job::Mining, Job::Farming][i % 3]);
        }
        let wall = (0..LEVEL).find(|&i| w.tile(i) == Tile::Wall && w.tile(i + 40) == Tile::Floor).unwrap();
        // Not where nobody can stand, and not on what is no wall.
        assert!(!w.order_carving(CELLS - 5) && !w.order_carving(cell(20, 8, 0)));
        assert!(w.order_carving(wall) && w.is_carve_order(wall));
        assert!(w.order_carving(wall) && !w.is_carve_order(wall), "the second time calls it off");
        w.order_carving(wall);
        w.order_block((14, 24), (26, 27), 0);
        for _ in 0..1_800 {
            w.step();
            if w.tale().is_some() {
                w.answer(0);
            }
        }
        done += (w.tile(wall) == Tile::Carving) as u32;
        if let Some(k) = w.carving_at(wall) {
            assert!(!w.piece_text(&w.pieces()[k]).is_empty());
            // Gone with the wall.
            assert!(w.dismantle_at(wall) && w.carving_at(wall).is_none() && w.tile(wall) == Tile::Floor);
        }
    }
    assert_eq!(done, games(40));
}

#[test]
fn a_spear_with_a_name_goes_from_hand_to_hand() {
    let mut passed = 0;
    for seed in 0..games(60) {
        let mut w = common::numbered(World::new(seed));
        (w.resources.food, w.resources.drinks, w.resources.wood) = (9_000, 9_000, 900);
        w.dwarves.iter_mut().for_each(|d| d.job = Job::Helping);
        for k in [0, 1] {
            w.dwarves[k].job = Job::Guarding;
            w.dwarves[k].skill_fighting = 12;
        }
        w.dwarves[0].spear = Some(3);
        w.band.next = 1;
        w.band.temper = -100;
        for _ in 0..1_500 {
            if w.at_the_gate().is_some() && w.dwarves[0].at() < LEVEL {
                w.answer_gate(2);
            }
            w.step();
        }
        let Some(t) = w.things().iter().find(|t| t.holder == 0).cloned() else { continue };
        assert_eq!((t.maker, t.good, t.deeds[0].what), (3, Good::Spears, Did::Stood));
        // Odda dies of something else. Somebody takes the spear up.
        w.dwarves.iter_mut().find(|d| d.name == 0).unwrap().health = 0;
        w.step();
        assert_eq!(w.things()[0].holder, NOBODY);
        w.resources.spears = 0;
        for _ in 0..2_000 {
            w.step();
        }
        let after = w.things().iter().find(|o| o.name == t.name).unwrap();
        if after.holder != NOBODY {
            passed += 1;
            assert!(w.chapters().iter().any(|c| c.text.contains(t.name()) && c.text.contains("had been Odda's")));
            let k = w.dwarves.iter().position(|d| d.name == after.holder).unwrap();
            assert_eq!(w.dwarves[k].spear, Some(3), "the same one, by the same smith");
        }
    }
    assert!(passed >= games(60) / 8, "{passed}");
}

#[test]
fn every_fortress_has_its_own_people() {
    let first = |seed| World::new(seed).dwarves.iter().map(|d| d.name()).collect::<Vec<_>>();
    let mut starts = std::collections::HashSet::new();
    let mut met = std::collections::HashSet::new();
    for seed in 0..500 {
        let f = first(seed);
        assert_eq!(f, first(seed));
        starts.insert(f[0]);
        met.extend(f.iter().copied());
        let once: std::collections::HashSet<_> = f.iter().collect();
        assert_eq!(once.len(), 7);
        let w = World::new(seed);
        let friends: usize = w.dwarves.iter().map(|d| w.close_to(d.name, true).count()).sum();
        assert_eq!(friends, 4, "two pairs of friends");
    }
    assert!(starts.len() > 60 && met.len() == 72, "{} {}", starts.len(), met.len());
}
