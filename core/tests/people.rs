//! People: what they like, fear and remember, and that none of it is ever made up.
mod common;

use common::{check, meddle, Dice};
use fortress_core::life::{apart, Creature, Kind};
use fortress_core::mind::*;
use fortress_core::path::step;
use fortress_core::*;

fn games(n: u32) -> u32 {
    // Without optimization a tenth has to do: these compare everybody with a turn ago.
    let n = if cfg!(debug_assertions) { n / 10 } else { n };
    std::env::var("GAMES").ok().and_then(|g| g.parse().ok()).unwrap_or(n)
}

fn dwarf(w: &World, name: u8) -> &Dwarf { w.dwarves.iter().find(|d| d.name == name).unwrap() }

fn news_has(w: &World, from: usize, what: &str) -> bool { w.messages().iter().rev().take(from).any(|m| m.contains(what)) }

/// What must be true of the people at any time, given how it was a turn ago.
fn check_people(w: &World, before: &World) {
    for b in &w.to_saved().bonds {
        assert!(b.a < b.b && (-100..=100).contains(&b.warmth));
        assert!(w.dwarves.iter().any(|d| d.name == b.a) && w.dwarves.iter().any(|d| d.name == b.b));
        let was = before.warmth(b.a, b.b);
        let (x, y) = (dwarf(w, b.a), dwarf(w, b.b));
        if was < FRIENDS && b.warmth >= FRIENDS {
            assert!(news_has(w, 12, "are friends"), "{} {}", x.name(), y.name());
            for (d, o) in [(x, b.b), (y, b.a)] {
                // A worse thing in the same turn may already have pushed it out.
                let new = d.mind.memories.iter().filter(|m| m.fresh == 40).count();
                assert!(new >= 1 || d.mind.memories.iter().any(|m| m.what == What::Friends && m.who == o));
            }
        }
        if was > GRUDGE && b.warmth <= GRUDGE {
            assert!(news_has(w, 12, "not speaking"));
        }
        if was <= GRUDGE && b.warmth > GRUDGE {
            assert!(b.mended && news_has(w, 12, "are speaking again"));
        }
    }
    let nobody = w.dwarves.iter().map(|d| d.name()).collect::<std::collections::HashSet<_>>();
    assert_eq!(nobody.len(), w.dwarves.len(), "two people with one name");
    for d in &w.dwarves {
        assert!(d.mind.memories.len() <= 7);
        let Some(old) = before.dwarves.iter().find(|o| o.name == d.name) else { continue };
        for m in d.mind.memories.iter().filter(|m| !old.mind.memories.contains(m) && m.fresh == 40) {
            assert_eq!((m.year, m.season), (w.year, w.season));
            match m.what {
                What::FirstDown => assert!(m.n == d.z && m.n > old.deepest),
                What::Bitten => assert!(news_has(w, 12, &format!("A hookjaw bit {}", d.name()))),
                What::Lost => assert!(before.dwarves.iter().any(|o| o.name == m.who) && w.dwarves.iter().all(|o| o.name != m.who)),
                What::Gem => assert!(w.all_of(fortress_core::work::Good::Gems) > before.all_of(fortress_core::work::Good::Gems)),
                What::Cave => assert!(w.has_found_any_cave()),
                What::Overcame => assert!(old.mind.fear.is_some()),
                What::NewFear => assert!(d.mind.fear.is_some() && news_has(w, 14, &format!("Since then {} is afraid", d.name()))),
                What::Hungry => assert!(w.resources.food < 20 && d.hunger == 100),
                What::BrokeTable => assert!(w.how_many(Tile::Table) + w.how_many(Tile::Chair) < before.how_many(Tile::Table) + before.how_many(Tile::Chair)),
                What::Quarrel => assert!(before.warmth(d.name, m.who) <= GRUDGE || w.warmth(d.name, m.who) <= GRUDGE),
                // The other one may have died of it in the same turn.
                What::Bedside | What::Cared if w.dwarves.iter().all(|o| o.name != m.who) => {}
                What::Bedside | What::Cared => assert!(apart(d.at(), dwarf(w, m.who).at()).is_some_and(|n| n <= 6), "{} {m:?} {:?} {:?} {:?}", d.name(), old.mind.memories, d.errand, dwarf(w, m.who)),
                What::NamedAnimal => assert!(w.creatures.iter().any(|c| c.pet == m.n + 1)),
                _ => {}
            }
            assert!(!w.memory_text(m).contains('{'));
        }
        if old.mind.fear.is_some() && d.mind.fear.is_none() {
            assert!(d.mind.memories.iter().any(|m| m.what == What::Overcame));
        }
    }
    for g in &w.graves {
        assert_eq!(w.tile(g.at as usize), Tile::Grave);
        assert!(w.dwarves.iter().all(|d| d.name != g.name));
    }
    assert_eq!(w.graves.len(), w.how_many(Tile::Grave));
}

fn play_at_random(seeds: std::ops::Range<u32>) {
    for seed in seeds {
        let mut w = World::new(seed * 977 + 3);
        let mut d = Dice(seed + 1);
        for t in 0..1_500 {
            if d.below(3) == 0 {
                meddle(&mut w, &mut d);
            }
            if t % 300 == 0 {
                w.resources.food += d.below(60) as u32;
                w.resources.wood += 20;
                w.resources.stone += 20;
            }
            if d.below(60) == 0 && !w.dwarves.is_empty() {
                // Something with teeth, so that there is something to tell.
                let i = d.below(w.dwarves.len());
                w.creatures.truncate(40);
                w.creatures.push(Creature::new(Kind::Hookjaw, w.dwarves[i].at()));
            }
            let before = w.clone();
            w.step();
            check_people(&w, &before);
            if w.is_over() {
                break;
            }
        }
        check(&w);
        let back = World::from_saved(serde_json::from_str(&serde_json::to_string(&w.to_saved()).unwrap()).unwrap()).unwrap();
        let json = |w: &World| serde_json::to_string(&w.to_saved()).unwrap();
        assert_eq!(json(&back), json(&w));
        assert_eq!(back, w);
        for i in 0..w.dwarves.len() {
            assert!(w.because(i).ends_with('.') && !w.doing(i).is_empty());
        }
    }
}

#[test]
fn nothing_is_remembered_that_did_not_happen_a() { play_at_random(0..games(40)); }
#[test]
fn nothing_is_remembered_that_did_not_happen_b() { play_at_random(10_000..10_000 + games(40)); }

fn quiet(seed: u32) -> World {
    let mut w = World::new(seed);
    w.resources.food = 9_000;
    w.resources.drinks = 9_000;
    common::numbered(w)
}

#[test]
fn free_time_is_spent_where_it_says() {
    let mut seen = std::collections::HashMap::new();
    for seed in 0..40 {
        let mut w = quiet(seed);
        w.order_stairs(cell(20, 26, 0));
        w.set_job(0, Job::Mining);
        for _ in 0..1_500 {
            w.step();
            for d in &w.dwarves {
                // Just arrived. Later somebody may have felled the tree they sit under.
                let (Errand::Free { want, left: 13 }, true, Activity::Working) = (d.errand, d.route.is_empty(), d.activity) else { continue };
                let beside = |f: &dyn Fn(Tile) -> bool| f(w.tile(d.at())) || b"wens".iter().filter_map(|a| step(d.at(), *a)).any(|c| f(w.tile(c)));
                match want {
                    Want::Like(l) => {
                        *seen.entry(l.text()).or_insert(0) += 1;
                        assert!(d.mind.likes(l));
                        match l {
                            Like::Company => assert_eq!(w.tile(d.at()), Tile::Chair),
                            Like::Woods => assert!(beside(&|t| t == Tile::Tree)),
                            Like::Water => assert!(beside(&|t| t == Tile::Water)),
                            Like::Deep => assert!(d.z > 0),
                            _ => {}
                        }
                    }
                    Want::Friend(n) => assert!(w.warmth(d.name, n) > GRUDGE),
                    _ => {}
                }
            }
        }
    }
    assert!(seen.len() >= 6, "{seen:?}");
}

/// Nobody but two: Odda (0) hurt, and one other.
fn sickbed(seed: u32, warmth: i8) -> World {
    let mut s = quiet(seed).to_saved();
    s.dwarves.truncate(2);
    s.bonds = vec![Bond { a: 0, b: 1, warmth, why: Why::Before, n: 0, mended: false }];
    s.dwarves[0].health = 40;
    s.dwarves[1].job = Job::Mining;
    for d in &mut s.dwarves {
        d.mind.fear = None;
    }
    s.stairs = vec![cell(20, 26, 0) as u16];
    World::from_saved(s).unwrap()
}

#[test]
fn a_friend_leaves_everything_to_sit_with_the_hurt() {
    for seed in 0..20 {
        let mut w = sickbed(seed, 70);
        let mut sat = false;
        for _ in 0..400 {
            w.step();
            sat |= w.dwarves[1].doing() == "Sitting with Odda, who is hurt";
        }
        assert!(sat, "seed {seed}");
        assert!(w.dwarves[0].health > 75, "seed {seed}");
        assert!(w.dwarves[1].mind.memories.iter().any(|m| m.what == What::Bedside && m.who == 0));
        assert!(w.dwarves[0].mind.memories.iter().any(|m| m.what == What::Cared && m.who == 1));
        assert!(!w.is_order(cell(20, 26, 0)) || w.marked_count() == 0, "and then goes back to work");
    }
}

#[test]
fn a_grudge_ends_at_a_bedside_when_there_is_nobody_else() {
    for seed in 0..20 {
        let mut w = sickbed(seed, -60);
        for _ in 0..400 {
            w.step();
        }
        let b = *w.bond(0, 1).unwrap();
        assert!(b.mended && b.warmth > 0, "seed {seed}: {b:?}");
        assert!(w.chapters().iter().any(|c| c.text.contains("had not spoken for a long time")));
    }
}

#[test]
fn somebody_dies_and_is_missed() {
    let (mut visits, mut graves) = (0, 0);
    for seed in 0..20 {
        let mut s = quiet(seed).to_saved();
        s.bonds = vec![Bond { a: 0, b: 1, warmth: 80, why: Why::Meals, n: 0, mended: false }];
        (s.dwarves[0].health, s.dwarves[0].hunger) = (2, 100);
        s.resources.food = 0;
        s.dwarves[6].job = Job::Idle;
        let mut w = World::from_saved(s).unwrap();
        for _ in 0..5 {
            w.step();
        }
        assert_eq!(w.dwarves.len(), 6);
        w.resources.food = 5_000;
        assert!(w.bond(0, 1).is_none());
        assert_eq!(w.graves.len(), 1);
        graves += 1;
        let brum = dwarf(&w, 1);
        assert!(brum.mind.memories.iter().any(|m| m.what == What::Lost && m.who == 0));
        assert!(w.chapters().iter().any(|c| c.text == "Brum buried Odda."));
        for _ in 0..600 {
            w.step();
            visits += (dwarf(&w, 1).doing() == "At the grave of Odda") as u32;
        }
        // It can be read, walked over and not built on.
        let at = w.graves[0].at as usize;
        assert_eq!(w.grave_at(at).unwrap().name, 0);
        assert!(w.build_at(at, Tile::Bed).is_err());
        assert!(!w.dismantle_at(at));
    }
    assert!(visits > 0 && graves == 20, "{visits}");
}

#[test]
fn who_fears_the_deep_goes_last_but_goes_and_gets_over_it() {
    for seed in 0..12 {
        let mut s = quiet(seed).to_saved();
        s.dwarves.truncate(1);
        s.bonds.clear();
        s.dwarves[0].job = Job::Mining;
        s.dwarves[0].mind.fear = Some(Fear::Deep);
        let mut w = World::from_saved(s).unwrap();
        for z in 0..4 {
            w.order_stairs(cell(20 + z % 2, 26, z));
            for _ in 0..400 {
                w.step();
            }
        }
        if w.deepest() < 4 {
            continue;
        }
        // Down there, with work beside them and work far up: up first.
        let mut s = w.to_saved();
        let d = &mut s.dwarves[0];
        (d.x, d.y, d.z, d.errand) = (20, 26, 4, Errand::None);
        d.route.clear();
        if w.tile(cell(20, 26, 4)) != Tile::Stairs {
            continue;
        }
        let mut w = World::from_saved(s).unwrap();
        for x in 17..20 {
            w.order_dig(cell(x, 26, 4));
        }
        w.order_block((14, 27), (24, 28), 4);
        w.order_dig(cell(19, 26, 0));
        w.order_dig(cell(18, 26, 0));
        let mut first = None;
        for _ in 0..4_000 {
            let n = w.orders().iter().filter(|o| (**o as usize) < LEVEL).count();
            w.step();
            let left = w.orders().iter().filter(|o| (**o as usize) >= LEVEL).count();
            if first.is_none() && n == 0 {
                first = Some(left);
            }
        }
        assert!(first.is_some_and(|n| n >= 3), "seed {seed}: {first:?}");
        assert_eq!(w.dwarves[0].mind.fear, None, "seed {seed}");
        assert!(w.chapters().iter().any(|c| c.text.contains("the fear was gone")));
    }
}

#[test]
fn people_who_do_not_speak_quarrel_when_they_meet_but_not_all_day() {
    let mut quarrels = 0;
    for seed in 0..20 {
        let mut s = quiet(seed).to_saved();
        s.bonds = vec![Bond { a: 0, b: 1, warmth: -70, why: Why::Chair, n: 0, mended: false }];
        let mut w = World::from_saved(s).unwrap();
        for _ in 0..1_200 {
            let old = w.dwarves[0].mind.cross;
            w.step();
            let new = w.dwarves[0].mind.cross;
            if new > old {
                assert!(old <= 1 && new == 60);
                let close = |d: &Dwarf| w.warmth(0, d.name) <= GRUDGE && apart(w.dwarves[0].at(), d.at()).is_some_and(|n| n <= 1);
                assert!(w.dwarves[1..].iter().any(close));
                quarrels += 1;
            }
        }
        assert!(w.warmth(0, 1) <= GRUDGE, "time alone does not mend it");
    }
    assert!((5..200).contains(&quarrels), "{quarrels}");
}

#[test]
fn likes_and_fears_differ_and_do_not_contradict_each_other() {
    let mut kinds = std::collections::HashSet::new();
    let mut fears = [0; 5];
    for seed in 0..300 {
        let w = World::new(seed);
        for d in &w.dwarves {
            let m = &d.mind;
            assert_ne!(m.likes[0], m.likes[1]);
            assert!(!(m.likes(Like::Company) && m.likes(Like::Quiet)));
            for (l, f) in [(Like::Deep, Fear::Deep), (Like::Animals, Fear::Animals), (Like::Water, Fear::Water), (Like::Quiet, Fear::Alone)] {
                assert!(!m.likes(l) || m.fear != Some(f));
            }
            kinds.insert(format!("{:?}{:?}", m.likes, m.fear));
            fears[m.fear.map_or(4, |f| f as usize)] += 1;
        }
        // The first seven bring two friendships and one grudge.
        let b = w.to_saved().bonds;
        assert_eq!((b.iter().filter(|b| b.warmth >= FRIENDS).count(), b.iter().filter(|b| b.warmth <= GRUDGE).count()), (2, 1));
    }
    assert!(kinds.len() > 100 && fears.iter().all(|n| *n > 60), "{} {fears:?}", kinds.len());
}

#[test]
fn stories_go_to_the_people_they_fit() {
    let mut told = 0;
    for seed in 0..games(60) {
        let mut w = quiet(seed);
        for _ in 0..1_500 {
            w.step();
            let (season, p) = (w.season, w.to_saved().tale);
            if let Some(p) = p {
                told += 1;
                assert_ne!(p.who, p.other);
                match p.id {
                    // It may still be waiting when spring comes, but it was asked in time.
                    4 => assert!(matches!(season, Season::Autumn | Season::Winter), "{season:?}"),
                    7 => {
                        let worst = w.to_saved().bonds.iter().map(|b| b.warmth).min().unwrap_or(0);
                        assert_eq!(w.warmth(p.who, p.other), worst.min(0), "the chair is between the two who get on worst");
                    }
                    9 => assert!(w.how_many(Tile::Crop) > 0),
                    _ => {}
                }
                w.answer(1);
            }
        }
    }
    assert!(told > games(60) * 3, "{told}");
}
