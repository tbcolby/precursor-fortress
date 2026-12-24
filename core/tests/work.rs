//! Work that runs itself: nothing appears or gets lost, and what is needed gets done.
mod common;

use common::{check, meddle, Dice};
use fortress_core::work::{Asked, Good, Labor, KEEP, LABORS, RECIPES};
use fortress_core::*;

fn games(n: u32) -> u32 {
    let n = if cfg!(debug_assertions) { n / 5 } else { n };
    std::env::var("GAMES").ok().and_then(|g| g.parse().ok()).unwrap_or(n)
}

fn everybody(w: &mut World, j: Job) {
    for i in 0..w.dwarves.len() {
        w.set_job(i, j);
    }
}

/// Stories and what turns up by itself bring things of their own, so look only at quiet turns.
fn quiet_step(w: &mut World) -> bool {
    let told = w.chapters().len();
    w.step();
    told == w.chapters().len() && w.tick % 50 != 0
}

#[test]
fn stone_and_metal_are_neither_lost_nor_made_from_nothing() {
    for seed in 0..games(150) {
        let mut w = World::new(seed + 40);
        let mut d = Dice(seed * 3 + 1);
        for t in 0..1_200 {
            if d.below(4) == 0 {
                meddle(&mut w, &mut d);
            }
            let (stone, dug) = (w.all_of(Good::Stone), w.dwarves.iter().map(|d| d.dug as u32).sum::<u32>());
            let (metal, ore, gems, trinkets, picks) =
                (w.all_of(Good::Metal), w.all_of(Good::Ore), w.all_of(Good::Gems), w.all_of(Good::Trinkets), w.all_of(Good::Picks));
            let spears = |w: &World| w.all_of(Good::Spears) + w.dwarves.iter().filter(|d| d.spear.is_some()).count() as u32;
            let armed = spears(&w);
            let (people, had) = (w.dwarves.len(), w.dwarves.iter().filter(|d| d.pick.is_some()).count() as u32);
            if !quiet_step(&mut w) || people != w.dwarves.len() {
                continue;
            }
            let more = w.dwarves.iter().map(|d| d.dug as u32).sum::<u32>() - dug;
            assert_eq!(w.all_of(Good::Stone), stone + 2 * more, "seed {seed}, turn {t}");
            let has = w.dwarves.iter().filter(|d| d.pick.is_some()).count() as u32;
            let (made, forged) = (w.all_of(Good::Trinkets) - trinkets, w.all_of(Good::Picks) + has - picks - had);
            let smelted = (w.all_of(Good::Metal) + made + 3 * forged + 2 * (spears(&w) - armed) - metal) / 2;
            if more == 0 {
                assert_eq!(w.all_of(Good::Ore) + 3 * smelted, ore, "seed {seed}, turn {t}");
                assert_eq!(w.all_of(Good::Gems) + made, gems, "seed {seed}, turn {t}");
            }
        }
        check(&w);
        assert_eq!(World::from_saved(w.to_saved()).unwrap(), w);
    }
}

#[test]
fn what_is_dug_ends_up_in_the_stores() {
    for seed in 0..games(100) {
        let mut w = World::new(seed);
        w.order_block((21, 18), (26, 21), 0);
        w.set_job(0, Job::Mining);
        w.set_job(1, Job::Mining);
        let had = w.resources.stone;
        for _ in 0..1_500 {
            w.step();
        }
        assert_eq!(w.lying(Good::Stone), 0, "seed {seed}");
        assert!(w.resources.stone >= had + 40 || w.chapters().len() > 2, "seed {seed}: {}", w.resources.stone);
        check(&w);
    }
}

#[test]
fn without_a_place_for_them_things_lie_where_they_fell() {
    let mut w = World::new(4);
    for i in 0..LEVEL {
        if matches!(w.tile(i), Tile::Store | Tile::Barrel) {
            assert!(w.dismantle_at(i));
        }
    }
    w.order_block((21, 18), (23, 19), 0);
    w.set_job(0, Job::Mining);
    for _ in 0..400 {
        w.step();
    }
    assert_eq!(w.lying(Good::Stone), 12);
    // One place is enough.
    let i = (0..LEVEL).find(|&i| w.tile(i) == Tile::Floor && i / MAP_W == 8 && i % MAP_W > 10 && w.who(i).is_none()).unwrap();
    assert_eq!(w.build_at(i, Tile::Store), Ok(()));
    for _ in 0..600 {
        w.step();
    }
    assert_eq!(w.lying(Good::Stone), 0);
}

/// A fortress with every workshop and something to work with.
fn workshops(seed: u32) -> World {
    let mut w = World::new(seed);
    w.resources = Resources { stone: 50, wood: 60, food: 300, ore: 60, metal: 0, drinks: 0, gems: 5, picks: 0, trinkets: 0, cloth: 0, coats: 0, spears: 0 };
    for (x, t) in [(12, Tile::Furnace), (25, Tile::Bench)] {
        assert!(w.build(x, 9, t).is_ok());
    }
    w
}

#[test]
fn the_plan_is_kept_without_a_word_from_you() {
    for seed in 0..games(60) {
        let mut w = workshops(seed);
        for _ in 0..2_400 {
            w.resources.food = w.resources.food.max(100);
            w.step();
        }
        let made: u32 = w.dwarves.iter().map(|d| d.made as u32).sum();
        assert!(made > 5, "seed {seed}");
        assert!(w.all_of(Good::Metal) >= 5, "seed {seed}: {:?}", w.resources);
        let picks = w.resources.picks + w.dwarves.iter().filter(|d| d.pick.is_some()).count() as u32;
        assert!(picks >= 2, "seed {seed}: {picks} picks");
        assert!(w.all_of(Good::Trinkets) >= 2, "seed {seed}: {:?}", w.resources);
        assert!(w.resources.drinks > 0, "seed {seed}");
    }
}

#[test]
fn a_miner_takes_a_good_pick_and_knows_who_made_it() {
    let mut thanked = 0;
    for seed in 0..games(40) {
        let mut w = workshops(seed);
        w.set_job(0, Job::Mining);
        w.order_block((21, 17), (30, 21), 0);
        for _ in 0..2_000 {
            w.resources.food = w.resources.food.max(100);
            w.step();
        }
        let maker = w.dwarves[0].pick;
        assert!(maker.is_some(), "seed {seed}");
        let m = w.dwarves.iter().find(|d| Some(d.name) == maker).unwrap();
        assert!(m.made > 0);
        thanked += (m.name != w.dwarves[0].name) as u32;
    }
    assert!(thanked > 0);
}

#[test]
fn asking_for_something_gets_it_or_says_why_not() {
    let mut w = World::new(9);
    everybody(&mut w, Job::Idle);
    assert_eq!(w.ask_for(0), Asked::Where(Tile::Furnace));
    assert_eq!(w.ask_for(1), Asked::Yes);
    w.resources.food = 4;
    assert_eq!(w.ask_for(1), Asked::OutOf(Good::Food));
    w.resources.food = 40;
    let had = w.resources.drinks;
    // Nobody makes anything unless it is somebody's work.
    for _ in 0..100 {
        w.step();
    }
    assert_eq!(w.plan.asked[1], 1);
    w.set_job(3, Job::Crafting);
    let mut most = 0;
    for _ in 0..300 {
        w.step();
        most = most.max(w.resources.drinks);
    }
    assert_eq!(w.plan.asked[1], 0);
    assert!(most > had, "{most}");
}

#[test]
fn people_do_first_what_you_put_first() {
    for (first, tile) in [(Labor::Wood, 0), (Labor::Dig, 1)] {
        let mut w = World::new(12);
        w.resources.food = 200;
        w.resources.drinks = 100;
        w.plan.keep[2] = 200;
        while w.plan.first[0] != first as u8 {
            let k = w.plan.first.iter().position(|l| *l == first as u8).unwrap();
            w.plan.shift(k, true);
        }
        w.order_block((21, 18), (26, 21), 0);
        for _ in 0..25 {
            w.step();
        }
        let (cut, dig): (u32, u32) = w.dwarves.iter().fold((0, 0), |(c, d), x| match x.errand {
            Errand::Cut(_) => (c + 1, d),
            Errand::Dig(_) => (c, d + 1),
            _ => (c, d),
        });
        assert!(if tile == 0 { cut > dig } else { dig > cut }, "{first:?}: {cut} at the trees, {dig} at the rock");
    }
}

#[test]
fn a_plan_from_anywhere_is_whole() {
    let mut w = World::new(2);
    w.plan.first = vec![3, 3, 99, 0];
    w.plan.keep = vec![7];
    w.plan.asked = vec![1; 40];
    let w = World::from_saved(w.to_saved()).unwrap();
    let mut all = w.plan.first.clone();
    assert_eq!(&all[..2], &[3, 0]);
    all.sort();
    assert_eq!(all, (0..LABORS.len() as u8).collect::<Vec<_>>());
    assert_eq!((w.plan.keep.len(), w.plan.keep[0], w.plan.asked.len()), (KEEP.len(), 7, RECIPES.len()));
}
