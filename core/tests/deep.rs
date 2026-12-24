//! What is under the hill, and thousands of games played at random.
mod common;

use common::{check, check_known, meddle, reach, Dice};
use fortress_core::path::step;
use fortress_core::world::Found;
use fortress_core::*;

/// Games to play. `GAMES=20000 cargo test --release` for a long evening.
fn games(n: u32) -> u32 {
    // Without optimization a fifth has to do.
    let n = if cfg!(debug_assertions) { n / 5 } else { n };
    std::env::var("GAMES").ok().and_then(|g| g.parse().ok()).unwrap_or(n)
}

fn play(seed: u32, turns: u32) -> World {
    let mut w = World::new(seed);
    let mut d = Dice(seed ^ 0x55);
    for i in 0..7 {
        w.set_job(i, Job::ALL[[1, 1, 2, 1, 3, 2, 0][i]]);
    }
    for t in 0..turns {
        if d.below(3) == 0 {
            meddle(&mut w, &mut d);
        }
        w.step();
        if t % 97 == 0 {
            check(&w);
        }
    }
    check(&w);
    assert_eq!(World::from_saved(w.to_saved()).expect("it can be opened again"), w, "seed {seed}");
    w
}

fn many(from: u32) {
    let n = games(1200);
    let mut deep = 0;
    for seed in (from..n).step_by(3) {
        let w = play(seed, 600);
        check_known(&w);
        deep += (w.deepest() > 0) as u32;
    }
    assert!(deep * 3 > n / 2, "only {deep} went down: the games are too tame to prove anything");
}

#[test]
fn random_games_keep_every_rule_a() { many(0) }
#[test]
fn random_games_keep_every_rule_b() { many(1) }
#[test]
fn random_games_keep_every_rule_c() { many(2) }

#[test]
fn every_order_that_can_be_reached_is_carried_out() {
    for seed in 0..games(1200) / 4 {
        let mut w = play(seed, 400);
        if w.is_over() {
            continue;
        }
        for i in 0..w.dwarves.len() {
            w.set_job(i, if i < 2 { Job::Mining } else { Job::Farming });
        }
        let open_orders = |w: &World| -> Vec<usize> {
            let seen: Vec<_> = w.dwarves.iter().take(2).map(|d| reach(w, d.at())).collect();
            let can = |o: usize| b"wens".iter().filter_map(|a| step(o, *a)).chain([o]).any(|c| seen.iter().any(|s| s[c]));
            w.orders().iter().map(|&o| o as usize).filter(|&o| can(o)).collect()
        };
        // Digging opens the way to more of them, so ask again when the rest have had their time.
        for _ in 0..40 {
            if open_orders(&w).is_empty() {
                break;
            }
            for _ in 0..400 {
                w.resources.food = 300;
                w.step();
            }
        }
        let left: Vec<_> = open_orders(&w).into_iter().map(xyz).collect();
        assert!(left.is_empty(), "seed {seed}: {left:?} could be reached and nobody went");
    }
}

#[test]
fn a_game_can_be_played_again_and_stopped_anywhere() {
    for seed in 0..games(60) {
        let a = play(seed, 500);
        assert_eq!(a, play(seed, 500), "seed {seed}");
        let text = serde_json::to_string(&a.to_saved()).unwrap();
        let mut b = World::from_saved(serde_json::from_str(&text).unwrap()).unwrap();
        assert_eq!(a, b, "seed {seed}");
        let mut a = a;
        let (mut c, mut d) = (Dice(seed), Dice(seed));
        for _ in 0..300 {
            meddle(&mut a, &mut c);
            meddle(&mut b, &mut d);
            a.step();
            b.step();
        }
        assert_eq!(a, b, "seed {seed}: a saved game went on differently");
    }
}

#[test]
fn every_hill_has_something_under_it() {
    for seed in 0..games(1200) / 2 {
        let w = World::new(seed.wrapping_mul(0x01F3_5A7B));
        let on = |z: usize, f: &dyn Fn(Tile) -> bool| (cell(0, 0, z)..cell(0, 0, z) + LEVEL).filter(|&i| f(w.tile(i))).count();
        assert!(on(4, &|t| t.open_cave()) >= 50, "seed {seed}: no cave on level 4");
        assert!(on(8, &|t| t == Tile::Water) >= 150, "seed {seed}: {} cells of sea", on(8, &|t| t == Tile::Water));
        assert!(on(8, &|t| t == Tile::Cave) >= 60, "seed {seed}: a sea without a shore");
        for z in 1..LEVELS {
            assert!(on(z, &|t| t == Tile::Ore) >= 5, "seed {seed}: no ore on level {z}");
        }
        for x in 0..MAP_W {
            assert!(w.tile(cell(x, MAP_H / 2, LEVELS - 1)) == Tile::Road);
        }
        assert!(w.creatures.len() >= 12);
        assert_eq!(w.deepest(), 0, "nobody has seen any of it");
        // A slope always leads somewhere: up or down.
        for i in (LEVEL..CELLS).filter(|&i| w.tile(i) == Tile::Stairs) {
            assert!(w.tile(i - LEVEL) == Tile::Stairs || w.tile((i + LEVEL).min(CELLS - 1)) == Tile::Stairs);
        }
    }
}

/// Miners, plenty of food, and stairs from the bottom of the shaft to wherever.
fn go_down(seed: u32, to: usize) -> World {
    let mut w = World::new(seed);
    for i in 0..7 {
        w.set_job(i, Job::Mining);
    }
    for _ in 0..9_000 {
        // The end of these stairs, which may be higher than what can be seen from a slope.
        let z = (1..LEVELS).rev().find(|&z| w.tile(cell(20, 26, z)) == Tile::Stairs && w.is_known(cell(20, 26, z))).unwrap_or(0);
        let i = cell(20, 26, z);
        if w.marked_count() == 0 && z < to {
            w.order_stairs(i);
        } else if z >= to {
            break;
        }
        w.resources.food = 500;
        w.step();
    }
    w
}

#[test]
fn stairs_lead_all_the_way_down_and_people_come_back() {
    for seed in [1, 2, 3, 4, 5, 6] {
        let mut w = go_down(seed, 11);
        assert_eq!(w.deepest(), 11, "seed {seed}");
        w.order_block((20, 25), (20, 17), 11);
        for _ in 0..1_500 {
            w.resources.food = 500;
            w.step();
        }
        assert!(w.has_found(Found::Bottom) && w.has_found(Found::Road), "seed {seed}");
        let seen = reach(&w, cell(20, 8, 0));
        assert!(w.dwarves.iter().all(|d| seen[d.at()]), "somebody can't get home");
        for i in 0..7 {
            w.set_job(i, Job::Farming);
        }
        for _ in 0..900 {
            w.resources.food = 500;
            w.step();
        }
        // Except for whoever goes down there because they like it, or fetches something, or fell asleep on the way.
        for (i, d) in w.dwarves.iter().enumerate() {
            assert!(d.z == 0 || d.load.is_some() || d.activity == Activity::Sleeping || matches!(d.errand, Errand::Free { .. }), "seed {seed}: farmers belong upstairs, but {} is {}", d.name(), w.doing(i));
        }
        check(&w);
    }
}

#[test]
fn a_cave_is_a_secret_until_somebody_breaks_in() {
    let mut w = go_down(7, 3);
    let cave: Vec<usize> = (cell(0, 0, 4)..cell(0, 0, 5)).filter(|&i| w.tile(i) == Tile::Cave).collect();
    assert!(cave.iter().all(|&i| !w.is_known(i) && w.looks_like(i) == Tile::Rock));
    assert!(!w.has_found(Found::CaveHigh));
    // Straight down through its roof.
    w.order_stairs(cell(20, 26, 3));
    let near = |w: &World| (cell(0, 0, 4)..cell(0, 0, 5)).filter(|&i| w.is_known(i) && w.tile(i).open_cave()).count();
    let mut block = false;
    for _ in 0..6_000 {
        w.resources.food = 500;
        w.step();
        if w.marked_count() == 0 && !w.has_found(Found::CaveHigh) {
            assert!(!block, "level 4 is dug up and there is no cave");
            w.order_block((1, 1), (38, 28), 4);
            block = true;
        }
        if w.has_found(Found::CaveHigh) {
            break;
        }
    }
    assert!(near(&w) >= 25, "seen as a whole");
    assert!(w.chapters().iter().any(|c| c.text.contains("on level 4")));
}

#[test]
fn a_lake_runs_into_the_tunnel_and_dries_again() {
    let mut floods = 0;
    for seed in 0..games(40) {
        let mut w = go_down(seed, 5);
        w.order_block((1, 1), (38, 28), 5);
        let mut was = false;
        for t in 0..5_000 {
            w.resources.food = 500;
            w.step();
            // It takes a hundred turns to dry, so a look now and then is enough.
            if t % 25 > 0 {
                continue;
            }
            let wet: Vec<usize> = (0..CELLS).filter(|&i| w.is_wet(i)).collect();
            assert!(wet.len() <= fortress_core::life::MAX_WET);
            was |= wet.len() > 3;
        }
        for o in w.orders().to_vec() {
            w.order_dig(o as usize);
        }
        for _ in 0..400 {
            w.step();
        }
        assert!((0..CELLS).all(|i| !w.is_wet(i)), "seed {seed}: still wet");
        floods += was as u32;
        assert_eq!(was, w.has_found(Found::Flood), "seed {seed}");
        if was {
            assert!(w.chapters().iter().any(|c| c.text.contains("the lake came to meet them")));
        }
    }
    assert!(floods * 2 > games(40), "{floods}");
}

#[test]
fn a_hookjaw_hurts_but_never_kills_and_people_run() {
    let mut bitten = 0;
    for seed in 0..12 {
        let mut w = go_down(seed, 8);
        w.order_block((14, 20), (26, 28), 8);
        let (mut ran, mut scared) = (false, false);
        for _ in 0..4_000 {
            // Nobody else comes who bites.
            (w.resources.food, w.band.below, w.band.next) = (500, 90, 90);
            w.step();
            ran |= w.dwarves.iter().any(|d| d.doing() == "Running away");
            scared |= w.dwarves.iter().any(|d| d.mind.memories.iter().any(|m| m.what == mind::What::Frightened));
            assert_eq!(w.dwarves.len(), 7);
            assert!(w.dwarves.iter().all(|d| d.health >= 25));
        }
        // Some run before they are bitten.
        assert!(ran == w.has_found(Found::Bitten) || (ran && scared), "seed {seed}");
        bitten += w.has_found(Found::Bitten) as u32;
    }
    assert!(bitten >= 4, "{bitten}");
}

#[test]
fn deep_rock_takes_longer_and_skill_helps() {
    assert_eq!(World::hardness(0, 0), 1);
    assert!((1..LEVELS).all(|z| World::hardness(z, 0) >= World::hardness(z - 1, 0)));
    assert!(World::hardness(11, 0) > World::hardness(0, 0) && World::hardness(11, 20) < World::hardness(11, 0));
}

#[test]
fn a_block_is_marked_and_called_off_as_one() {
    let mut w = World::new(3);
    assert_eq!(w.order_block((22, 24), (25, 19), 0), (20, true), "the cross tunnel is dug already");
    assert_eq!(w.marked_count(), 20);
    w.order_dig(cell(22, 19, 0));
    assert_eq!(w.order_block((22, 19), (25, 24), 0), (1, true));
    assert_eq!(w.order_block((22, 19), (25, 24), 0), (20, false));
    assert_eq!(w.marked_count(), 0);
    assert_eq!(w.order_block((11, 7), (12, 8), 0).0, 0);
}

#[test]
fn stairs_only_where_they_make_sense() {
    let mut w = World::new(3);
    assert_eq!(w.order_stairs(cell(20, 20, 0)), Designation::Marked);
    assert_eq!(w.order_stairs(cell(20, 20, 0)), Designation::Unmarked);
    assert_eq!(w.order_stairs(cell(10, 8, 0)), Designation::Invalid, "a door");
    assert_eq!(w.order_stairs(cell(5, 25, 11)), Designation::NoDeeper);
    let w = go_down(3, 2);
    let mut w = w;
    assert_eq!(w.order_stairs(cell(20, 26, 0)), Designation::Already);
    assert_eq!(w.order_stairs(cell(20, 26, 2)), Designation::Marked);
}
