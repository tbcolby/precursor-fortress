//! Danger is announced, the numbers on the page are true, and what helps does help.
mod common;
#[path = "common/players.rs"]
mod players;

use common::check;
use fortress_core::trouble::{Aim, Kin};
use fortress_core::*;
use players::{play, Player};

fn games(n: u32) -> u32 { if cfg!(debug_assertions) { n.div_ceil(10) } else { n } }

/// Nobody comes in numbers who was not announced, and none before the third year.
#[test]
fn nobody_comes_without_a_warning() {
    let (mut raids, mut winters) = (0, 0);
    for seed in 0..games(30) {
        let mut w = World::new(seed);
        // Who was announced, on which day.
        let mut told: Option<(Kin, u8, u32)> = None;
        let mut days = 0u32;
        while w.year <= 6 && !w.is_over() {
            play(&mut w, Player::Average);
            let (day, calm, was) = (w.day, w.fray.is_none(), w.menace().copied());
            w.step();
            days += (w.day != day) as u32;
            match (was, w.menace()) {
                (None, Some(m)) => {
                    assert!(w.year >= 3, "seed {seed}: in year {}", w.year);
                    assert!(w.menace_line().is_some_and(|l| l.contains(&m.n.to_string())) && w.warning_of_menace().is_some_and(|p| !p.helps.is_empty()));
                    told = Some((m.kin, m.n, days));
                }
                (Some(m), Some(n)) => assert!(m.kin == n.kin && m.n == n.n && n.days <= m.days),
                _ => {}
            }
            if calm && w.fray.is_some() && w.foes.iter().all(|f| f.aim == Aim::In) && w.year >= 3 {
                let kin = w.fray.as_ref().unwrap().kin;
                if kin == Kin::Slagback || w.foes.len() > 5 {
                    let (k, n, when) = told.take().unwrap_or_else(|| panic!("seed {seed}: nobody said a word"));
                    assert_eq!((k, n as usize), (kin, w.foes.len()));
                    assert!(days >= when + 7, "{} days", days - when);
                    raids += 1;
                }
            }
            if w.hard_winter() && w.season == Season::Autumn && w.day == 1 && w.day != day {
                let f = w.forecast().unwrap();
                assert_eq!(f.food.1, w.dwarves.len() as u32 * 15);
                assert!(w.warning_of_winter().is_some());
                winters += 1;
            }
            assert!(w.year >= 3 || !w.hard_winter());
        }
        check(&w);
    }
    assert!(cfg!(debug_assertions) || (raids > 30 && winters > 30), "{raids} raids, {winters} winters");
}

/// The page says how much food a hard winter takes. Whoever has it gets everybody through.
#[test]
fn what_the_page_says_is_enough() {
    for seed in 0..games(40) {
        let mut w = World::new(seed);
        w.year = 3;
        while !(w.season == Season::Autumn && w.hard_winter()) {
            w.resources.food = 200;
            w.answer(1);
            (w.band.next, w.band.below) = (90, 90);
            w.step();
            if w.year > 9 {
                break;
            }
        }
        while w.season != Season::Winter {
            (w.band.next, w.band.below) = (90, 90);
            w.step();
        }
        let f = w.forecast().unwrap();
        (w.resources.food, w.resources.wood) = (f.food.1, f.wood.1);
        w.heaps.clear();
        let n = w.dwarves.len();
        while w.season == Season::Winter {
            (w.band.next, w.band.below) = (90, 90);
            w.step();
        }
        assert_eq!(w.dwarves.len(), n, "seed {seed}");
    }
}

/// A wall across the way out, and they stay down there.
#[test]
fn a_wall_keeps_them_below() {
    let mut kept = 0;
    for seed in 0..games(40) {
        let mut w = World::new(seed);
        while w.menace().is_none_or(|m| m.kin != Kin::Slagback) && w.year < 7 && !w.is_over() {
            play(&mut w, Player::Average);
            w.step();
        }
        if w.menace().is_none_or(|m| m.kin != Kin::Slagback) {
            continue;
        }
        // Everybody up, and no more digging: a wall on the first stairs.
        let shaft: Vec<usize> = (0..LEVEL).filter(|&i| w.tile(i) == Tile::Stairs).collect();
        for _ in 0..60 {
            w.step();
        }
        let ways: Vec<usize> = shaft.iter().flat_map(|&s| [s - 1, s + 1, s - MAP_W, s + MAP_W]).filter(|&c| w.tile(c).walkable() && w.tile(c) != Tile::Stairs).collect();
        for o in w.orders().to_vec() {
            w.order_dig(o as usize);
        }
        if !ways.iter().all(|&c| w.build_at(c, Tile::Wall).is_ok()) {
            continue;
        }
        while w.menace().is_some() {
            w.step();
            let up = shaft.iter().map(|&s| (xyz(s), [s - 1, s + 1, s - MAP_W, s + MAP_W].map(|c| w.tile(c)))).collect::<Vec<_>>();
            assert!(w.fray.as_ref().is_none_or(|f| f.kin != Kin::Slagback), "seed {seed} {up:?} {:?} {:?}", w.foes, (0..LEVEL).filter(|&i| w.tile(i) == Tile::Stairs).map(xyz).collect::<Vec<_>>());
        }
        assert!(w.chapters().iter().any(|c| c.text.contains("found no way up")));
        kept += 1;
    }
    assert!(cfg!(debug_assertions) || kept > 5, "{kept}");
}
