//! Trouble: it ends, it takes no more than it says, and what is told about it is what happened.
mod common;

use common::{check, meddle, Dice};
use fortress_core::mind::{Bond, What, Why};
use fortress_core::work::Good;
use fortress_core::*;

fn games(n: u32) -> u32 {
    let n = if cfg!(debug_assertions) { n / 5 } else { n };
    std::env::var("GAMES").ok().and_then(|g| g.parse().ok()).unwrap_or(n)
}

/// A fortress where the gleaners ask at the gate in a day or so.
fn asked(seed: u32, each: impl Fn(&mut World)) -> World {
    let mut w = World::new(seed);
    w.resources.food = 400;
    w.band.next = 2;
    w.band.below = 9_999;
    each(&mut w);
    for _ in 0..2_000 {
        if w.at_the_gate().is_some() {
            return w;
        }
        w.step();
        w.answer(1);
    }
    panic!("nobody came");
}

/// Send them away until they come in. `None` if they never do.
fn raid(seed: u32, each: impl Fn(&mut World)) -> Option<World> {
    let mut w = asked(seed, |w| {
        w.band.temper = -100;
        each(w);
    });
    w.answer_gate(2);
    w.alarm().then_some(w)
}

/// A fortress with a way down to a cave, and one of the others in it.
fn below(seed: u32) -> Option<World> {
    let mut w = World::new(seed);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Mining);
    }
    for z in 0..5 {
        w.order_stairs(cell(20 + z % 2, 26, z));
        for _ in 0..300 {
            w.resources.food = 200;
            w.step();
            w.answer(1);
        }
    }
    let z = w.deepest();
    w.order_block((2, 24), (37, 26), z);
    for _ in 0..3_000 {
        if w.has_found_any_cave() {
            break;
        }
        w.resources.food = 200;
        w.step();
        w.answer(1);
        if w.at_the_gate().is_some() {
            w.answer_gate(0);
        }
    }
    w.answer_gate(0);
    while !w.foes.is_empty() {
        w.step();
    }
    w.resources.metal = 60;
    w.band.next = 9_999;
    for _ in 0..4_000 {
        w.band.below = w.band.below.min(2);
        w.resources.food = 200;
        w.step();
        w.answer(1);
        if w.alarm() {
            return Some(w);
        }
    }
    None
}

fn last(w: &World, what: &str) -> String { w.chapters().iter().rev().find(|c| c.text.contains(what)).map(|c| c.text.clone()).unwrap_or_default() }

#[test]
fn nobody_comes_in_the_first_year() {
    for seed in 0..games(100) {
        let mut w = World::new(seed);
        while w.year == 1 && !w.is_over() {
            w.step();
            assert!(w.foes.is_empty(), "seed {seed}, day {} of {:?}", w.day, w.season);
        }
    }
}

#[test]
fn random_games_with_trouble_hold_together_and_it_always_ends() {
    let mut frays = 0;
    for seed in 0..games(60) {
        let mut w = asked(seed, |w| w.resources.metal = 60);
        let mut d = Dice(seed + 9);
        let mut since = 0;
        for t in 0..5_000 {
            if d.below(6) == 0 {
                meddle(&mut w, &mut d);
            }
            if t % 700 == 0 {
                (w.band.next, w.resources.metal, w.resources.food) = (2, 40, 200);
                w.band.temper = -60;
            }
            let before = w.alarm();
            w.step();
            check(&w);
            frays += (w.alarm() && !before) as u32;
            since = if w.foes.is_empty() { 0 } else { since + 1 };
            assert!(since < 1_400, "seed {seed}: still here after {since} turns: {:?}", w.foes);
            if t % 97 == 0 {
                let again = World::from_bytes(w.to_bytes().unwrap()).unwrap();
                assert_eq!(again, w, "seed {seed}");
            }
            if w.is_over() {
                break;
            }
        }
    }
    assert!(frays >= games(60), "{frays}");
}

#[test]
fn what_you_give_is_what_they_take() {
    for seed in 0..games(100) {
        for choice in 0..2 {
            let mut w = asked(seed, |_| {});
            let (who, others, want) = w.at_the_gate().unwrap();
            let (food, people, temper) = (w.resources.food, w.dwarves.len(), w.band.temper);
            let said = w.answer_gate(choice).unwrap();
            let gone = food - w.resources.food;
            assert_eq!(gone, if choice == 0 { want } else { want.div_ceil(2) });
            assert!(said.contains(&format!("{gone} food")) && said.contains(who), "{said}");
            assert_eq!(w.dwarves.len() > people, said.contains("asked to stay"), "{said}");
            assert!(w.band.temper > temper && others > 0 && !w.alarm() && w.at_the_gate().is_none());
            for _ in 0..200 {
                w.step();
            }
            assert!(w.foes.is_empty());
        }
    }
}

#[test]
fn what_you_do_not_have_you_cannot_give() {
    let mut w = asked(1, |_| {});
    w.resources.food = 1;
    let before = w.clone();
    assert!(w.answer_gate(0).is_none() && w.answer_gate(1).is_none());
    assert_eq!(w, before);
    assert!(w.answer_gate(2).is_some() && w.answer_gate(2).is_none());
}

#[test]
fn gifts_only_come_from_people_who_were_fed() {
    let (mut gifts, mut refused) = (0, 0);
    for seed in 0..games(100) {
        for choice in [0, 2] {
            let mut w = asked(seed, |_| {});
            w.answer_gate(choice);
            for _ in 0..2_000 {
                w.band.next = w.band.next.min(10);
                w.resources.food = 300;
                w.step();
                w.answer(1);
                w.answer_gate(choice);
            }
            let gift = w.chapters().iter().any(|c| c.text.contains("not to ask"));
            assert!(choice == 0 || !gift);
            gifts += (choice == 0 && gift) as u32;
            refused += (choice == 2) as u32;
        }
    }
    assert!(gifts * 5 > refused, "{gifts} of {refused}");
}

#[test]
fn a_strong_door_holds_them_up_and_traps_close() {
    let (mut with, mut without, mut caught, mut n) = (0u32, 0u32, 0, 0);
    for seed in 0..games(100) {
        let took = |doors: bool| {
            let mut w = raid(seed, |w| {
                w.resources.metal = 100;
                for x in [19, 20] {
                    if doors {
                        w.build_at(cell(x, 6, 0), Tile::Gate).unwrap();
                    }
                    w.build_at(cell(x, 5, 0), Tile::Trap).ok();
                }
            })?;
            let mut turns = 0;
            while w.fray.is_some() {
                w.step();
                turns += 1;
            }
            Some((turns, w))
        };
        let (Some(a), Some(b)) = (took(true), took(false)) else { continue };
        n += 1;
        with += a.0;
        without += b.0;
        let line = last(&b.1, "of the gleaners came in");
        caught += line.contains("rap") as u32;
        // Whoever has a door that was broken reads about it.
        let gates = a.1.how_many(Tile::Gate);
        assert_eq!(gates < 2, last(&a.1, "of the gleaners came in").contains("broke a strong door"));
    }
    assert!(n > 0 && with > without, "{with} {without}");
    assert!(caught * 2 > n, "{caught} of {n}");
}

#[test]
fn a_slagback_eats_what_the_story_says() {
    let (mut n, mut ate) = (0, 0);
    for seed in 0..games(15) {
        let Some(mut w) = below(seed) else { continue };
        for i in 0..w.dwarves.len() {
            w.set_job(i, Job::Idle);
        }
        w.plan.keep.iter_mut().for_each(|k| *k = 0);
        let all = |w: &World| w.all_of(Good::Metal) + w.all_of(Good::Ore);
        let (before, tale) = (all(&w), w.chapters().len());
        while w.fray.is_some() {
            w.step();
            check(&w);
        }
        let line = last(&w, "after metal");
        let gone = before.saturating_sub(all(&w));
        if w.chapters().len() > tale + 1 {
            continue; // Something else happened that may have cost metal.
        }
        n += 1;
        ate += gone;
        if gone > 0 {
            assert!(line.contains(&format!("ate {gone} metal and ore")), "seed {seed}: {gone}, {line}");
        } else {
            assert!(line.contains("nothing") || line.contains("died"), "seed {seed}: {line}");
        }
    }
    assert!(n > 0 && ate > 0, "{n} {ate}");
}

#[test]
fn guards_arm_themselves_practice_and_win_more_often() {
    let (mut calm, mut lost) = (0u32, 0u32);
    for seed in 0..games(60) {
        for guards in [0, 3] {
            let mut w = World::new(seed);
            w.resources.metal = 60;
            for i in 0..guards {
                w.set_job(i, Job::Guarding);
            }
            w.plan.keep[7] = 3;
            for _ in 0..1_000 {
                w.resources.food = 300;
                w.step();
                w.answer(1);
            }
            if guards > 0 {
                let g: Vec<_> = w.dwarves.iter().filter(|d| d.job == Job::Guarding).collect();
                assert!(g.iter().any(|d| d.spear.is_some()), "seed {seed}");
                assert!(g.iter().any(|d| d.skill_fighting > 0), "seed {seed}");
            }
            // Four of them at once.
            w.band.temper = -100;
            w.band.visits = 9;
            w.band.next = 2;
            for _ in 0..400 {
                w.step();
                w.answer(1);
                if w.at_the_gate().is_some() {
                    w.answer_gate(2);
                }
                if w.alarm() {
                    break;
                }
            }
            if !w.alarm() {
                continue;
            }
            while w.fray.is_some() {
                w.step();
                check(&w);
            }
            let line = last(&w, "came in for food");
            assert_eq!(line.contains(" fought "), w.dwarves.iter().any(|d| d.mind.memories.iter().any(|m| m.what == What::Fought)) || line.contains(" fought "), "{line}");
            if line.contains("got away") {
                if guards > 0 { calm += 1 } else { lost += 1 }
            }
        }
    }
    assert!(lost > calm * 2, "{lost} without, {calm} with guards");
}

#[test]
fn sprung_traps_are_set_again() {
    for seed in 0..games(40) {
        let mut w = World::new(seed);
        w.resources.metal = 10;
        let at = cell(19, 5, 0);
        w.build_at(at, Tile::Trap).unwrap();
        let mut s = w.to_saved();
        s.map = s.map.replace('v', "w");
        let mut w = World::from_saved(s).unwrap();
        assert_eq!(w.tile(at), Tile::Sprung);
        for _ in 0..1_500 {
            w.step();
        }
        assert_eq!(w.tile(at), Tile::Trap, "seed {seed}");
    }
}

#[test]
fn whoever_stays_is_told_of_only_if_it_happened() {
    let mut stayed = 0;
    // It is rare: play until it was seen, and at least a few games.
    for seed in 0..200 {
        if seed >= games(100) && stayed > 0 {
            break;
        }
        // Three pairs of friends.
        let mut s = common::numbered(World::new(seed)).to_saved();
        s.bonds = [(0, 1), (2, 3), (4, 5)].map(|(a, b)| Bond { a, b, warmth: 80, why: Why::Meals, n: 0, mended: false }).to_vec();
        let mut w = World::from_saved(s).unwrap();
        w.resources.food = 400;
        for i in 0..7 {
            w.set_job(i, Job::Guarding);
        }
        w.band.temper = -100;
        w.band.visits = 9;
        w.band.next = 2;
        for _ in 0..3_000 {
            w.step();
            w.answer(1);
            if w.at_the_gate().is_some() {
                w.dwarves.iter_mut().for_each(|d| d.health = d.health.min(26));
                w.answer_gate(2);
            }
            if let Some(f) = &w.fray {
                for (a, b) in &f.stayed {
                    assert!(a != b);
                }
            }
        }
        stayed += w.chapters().iter().filter(|c| c.text.contains("would not leave")).count();
    }
    assert!(stayed > 0);
}

#[test]
fn one_of_them_stays_if_there_is_a_bed() {
    for seed in 0..games(60) {
        for beds in [true, false] {
            let mut w = asked(seed, |w| {
                w.resources.wood = 100;
                for x in 12..=17 {
                    if beds {
                        w.build_at(cell(x, 9, 0), Tile::Bed).ok();
                    }
                }
            });
            let (people, room) = (w.dwarves.len(), w.bed_count() > w.dwarves.len());
            let said = w.answer_gate(0).unwrap();
            assert_eq!(said.contains("asked to stay"), room, "seed {seed}: {said}");
            assert_eq!(w.dwarves.len(), people + room as usize);
            check(&w);
        }
    }
}
