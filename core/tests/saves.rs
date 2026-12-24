//! Fortresses saved by every release so far, made by that release's own code.
mod common;

use common::{check, check_known};
use fortress_core::*;

fn open(name: &str) -> (Saved, World) {
    let path = format!("{}/tests/saves/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let s: Saved = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let w = World::from_saved(s.clone()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    (s, w)
}

#[test]
fn a_fortress_from_0_2_opens_with_nothing_lost() {
    for name in ["new", "early", "played", "old", "many"] {
        let (s, w) = open(&format!("0.2.0/{name}"));
        // The hill is the same to the last cell, and so are the people and their things.
        for (i, c) in s.map.chars().enumerate() {
            assert_eq!(w.tile(i).glyph(), c, "{name}: {:?}", xyz(i));
            assert!(w.is_known(i));
        }
        let marks: Vec<u16> = w.orders().to_vec();
        assert_eq!(marks, s.marks, "{name}");
        assert_eq!(w.resources, s.resources);
        assert_eq!(w.chapters().iter().cloned().collect::<Vec<_>>(), s.chapters);
        assert_eq!(w.messages().iter().cloned().collect::<Vec<_>>(), s.messages);
        assert_eq!((w.year, w.season, w.day, w.tick, w.best), (s.year, s.season, s.day, s.tick, s.best));
        assert_eq!((w.goals_met(), w.cat), (s.goals_met as usize, s.cat));
        assert_eq!(w.tale().is_some(), s.tale.is_some());
        assert_eq!(w.dwarves.len(), s.dwarves.len());
        for (a, b) in w.dwarves.iter().zip(&s.dwarves) {
            assert_eq!((a.x, a.y, a.z, a.job, a.activity), (b.x, b.y, 0, b.job, b.activity));
            assert_eq!((a.happiness, a.hunger, a.energy, a.health), (b.happiness, b.hunger, b.energy, b.health));
            assert_eq!((a.dug, a.felled, &a.known_for), (b.dug, b.felled, &b.known_for));
            // Everybody keeps the name they went by.
            assert_eq!(a.name(), world::NAMES[b.name as usize % 12]);
        }
        // There is something to look for below, the same each time it is opened.
        assert_eq!(w, open(&format!("0.2.0/{name}")).1);
        assert_eq!(w.deepest(), 0);
        assert!((LEVEL..CELLS).any(|i| w.tile(i) == Tile::Water) && !w.creatures.is_empty());
        assert!(w.goal().is_some(), "a new goal even for those who had met them all");
    }
}

#[test]
fn a_fortress_from_0_2_goes_on_and_down() {
    for name in ["new", "early", "played", "old", "many"] {
        let (_, mut w) = open(&format!("0.2.0/{name}"));
        for i in 0..w.dwarves.len() {
            w.set_job(i, if i % 2 == 0 { Job::Mining } else { Job::Farming });
        }
        w.order_stairs(cell(20, 26, 0));
        for t in 0..3_000 {
            w.step();
            if t % 100 == 0 {
                check(&w);
            }
        }
        assert!(w.deepest() >= 1, "{name}");
        check_known(&w);
        let text = serde_json::to_string(&w.to_saved()).unwrap();
        assert_eq!(World::from_saved(serde_json::from_str(&text).unwrap()).unwrap(), w);
    }
}

#[test]
fn a_fallen_fortress_from_0_2_stays_fallen() {
    let (_, w) = open("0.2.0/fallen");
    assert!(w.is_over());
}

#[test]
fn a_damaged_save_is_refused_and_never_panics() {
    let (_, mut w) = open("0.2.0/played");
    w.order_stairs(cell(20, 26, 0));
    for _ in 0..500 {
        w.step();
    }
    let good = serde_json::to_string(&w.to_saved()).unwrap();
    let mut d = common::Dice(5);
    let mut opened = 0;
    for _ in 0..3_000 {
        let mut b = good.clone().into_bytes();
        for _ in 0..1 + d.below(3) {
            let i = d.below(b.len());
            b[i] = b" 0129\"[]{},:^Xyn-"[d.below(17)];
        }
        if let Ok(s) = serde_json::from_slice::<Saved>(&b) {
            if let Ok(mut w) = World::from_saved(s) {
                opened += 1;
                for _ in 0..40 {
                    w.step();
                }
            }
        }
    }
    assert!(opened > 50, "{opened}");
}

#[test]
fn a_fortress_from_0_3_opens_with_nothing_lost() {
    for name in ["hall", "deep"] {
        let (s, mut w) = open(&format!("0.3.0/{name}"));
        let again = w.to_saved();
        assert_eq!((&again.map, &again.deep, &again.known, &again.marks, &again.stairs), (&s.map, &s.deep, &s.known, &s.marks, &s.stairs));
        assert_eq!((&again.creatures, &again.wet, &again.resources), (&s.creatures, &s.wet, &s.resources));
        assert_eq!((&again.chapters, &again.messages, again.goals, again.found), (&s.chapters, &s.messages, s.goals, s.found));
        assert_eq!(again.dwarves.len(), s.dwarves.len());
        for (a, b) in again.dwarves.iter().zip(&s.dwarves) {
            assert_eq!((a.x, a.y, a.z, a.job, a.activity, &a.errand, &a.route), (b.x, b.y, b.z, b.job, b.activity, &b.errand, &b.route));
        }
        for t in 0..3_000 {
            w.step();
            if t % 100 == 0 {
                check(&w);
            }
        }
        check_known(&w);
    }
}

/// Everything that is in `old` is in `new` as well. What a later release added may be there besides.
fn kept(old: &serde_json::Value, new: &serde_json::Value, path: &str) {
    use serde_json::Value::*;
    match (old, new) {
        (Object(a), Object(b)) => a.iter().filter(|(k, _)| *k != "version").for_each(|(k, v)| kept(v, b.get(k).unwrap_or(&Null), &format!("{path}.{k}"))),
        (Array(a), Array(b)) if a.len() == b.len() && !a.is_empty() => a.iter().zip(b).for_each(|(x, y)| kept(x, y, &format!("{path}[]"))),
        // New kinds of things may be asked for since.
        (Array(a), Array(b)) if path.starts_with(".plan") => assert_eq!(a[..], b[..a.len()], "{path}"),
        _ => assert_eq!(old, new, "{path}"),
    }
}

#[test]
fn a_fortress_since_0_4_opens_exactly_as_it_was() {
    let all = ["0.4.0/people", "0.4.0/deep", "0.4.0/grave", "0.5.0/work", "0.5.0/stores", "0.6.0/trader", "0.6.0/winter", "0.7.0/gate", "0.7.0/fight", "0.8.0/art", "0.8.0/spear", "0.9.0/hall", "0.9.0/book", "0.10.0/shaking", "0.10.0/geese"];
    for name in all {
        let path = format!("{}/tests/saves/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let old: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let (_, mut w) = open(name);
        kept(&old, &serde_json::to_value(w.to_saved()).unwrap(), "");
        for _ in 0..3_000 {
            w.step();
        }
        check(&w);
        // As it is stored, and back.
        let b = w.to_bytes().unwrap();
        assert!(b.len() < 20 * 1024, "{} bytes", b.len());
        assert_eq!(World::from_bytes(b).unwrap(), w);
    }
}

#[test]
fn what_the_app_has_stored_since_0_8_opens() {
    for name in ["0.8.0/art", "0.8.0/spear", "0.9.0/hall", "0.9.0/book", "0.10.0/shaking", "0.10.0/geese"] {
        let path = format!("{}/tests/saves/{name}.bin", env!("CARGO_MANIFEST_DIR"));
        let b = std::fs::read(path).unwrap();
        assert_eq!(World::from_bytes(b.clone()).unwrap(), open(name).1);
        // A damaged one is refused.
        let mut bad = b;
        let k = bad.len() / 2;
        bad[k] ^= 9;
        assert!(World::from_bytes(bad).is_err());
    }
}
