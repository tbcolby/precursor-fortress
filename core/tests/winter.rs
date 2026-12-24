//! Winter: what the game says about it must be true, and it can be survived by whoever prepares.
mod common;

use common::{check, meddle, Dice};
use fortress_core::mind::What;
use fortress_core::winter::*;
use fortress_core::work::Good;
use fortress_core::*;

fn games(n: u32) -> u32 {
    let n = if cfg!(debug_assertions) { n / 5 } else { n };
    std::env::var("GAMES").ok().and_then(|g| g.parse().ok()).unwrap_or(n)
}

fn until(w: &mut World, season: Season, day: u8, mut each: impl FnMut(&mut World)) {
    for _ in 0..20_000 {
        if w.season == season && w.day == day {
            return;
        }
        w.step();
        each(w);
    }
    panic!("{season:?} {day} never came");
}

fn news<'a>(w: &'a World, what: &'a str) -> impl Iterator<Item = &'a String> { w.messages().iter().filter(move |m| m.contains(what)) }

#[test]
fn the_forecast_is_what_the_winter_takes() {
    for seed in 0..games(100) {
        let mut w = World::new(seed);
        until(&mut w, Season::Autumn, 30, |w| w.resources.food = 100);
        for i in 0..w.dwarves.len() {
            w.set_job(i, Job::Idle);
        }
        let f = w.forecast().unwrap();
        assert_eq!(f.food.1, w.dwarves.len() as u32 * 9);
        w.resources.food = 1000;
        w.resources.wood = 1000;
        until(&mut w, Season::Spring, 1, |_| {});
        let (food, wood) = (1000 - w.resources.food as i64, 1000 - w.resources.wood);
        if w.chapters().iter().any(|c| c.season == Season::Winter) {
            // A story took or brought something.
            continue;
        }
        assert_eq!(wood, f.wood.1);
        assert!(food <= f.food.1 as i64 && food * 4 >= f.food.1 as i64 * 3, "seed {seed}: {food} of {}", f.food.1);
    }
}

#[test]
fn with_a_fire_nobody_freezes() {
    for seed in 0..games(60) {
        let mut w = common::numbered(World::new(seed));
        until(&mut w, Season::Winter, 1, |w| w.resources.food = 200);
        until(&mut w, Season::Spring, 1, |w| {
            w.resources.food = 200;
            w.resources.wood = 100;
            assert!(w.fire_burns() || w.day == 1 || w.season != Season::Winter);
            assert!(w.dwarves.iter().all(|d| d.harm != Harm::Cold), "seed {seed}, day {}: {:?}", w.day, w.dwarves.iter().map(|d| (d.name(), d.chill, d.doing())).collect::<Vec<_>>());
        });
        assert_eq!(w.dwarves.iter().filter(|d| d.name < 7).count(), 7);
    }
}

#[test]
fn without_a_fire_they_suffer_and_with_food_they_live() {
    for seed in 0..games(40) {
        let mut w = common::numbered(World::new(seed));
        let hearth = (0..LEVEL).find(|&i| w.tile(i) == Tile::Hearth).unwrap();
        assert!(w.dismantle_at(hearth));
        until(&mut w, Season::Winter, 1, |w| w.resources.food = 200);
        assert!(news(&w, "There is no hearth").count() >= 1);
        let mut froze = false;
        until(&mut w, Season::Spring, 1, |w| {
            w.resources.food = 200;
            froze |= w.dwarves.iter().any(|d| d.chill == 100);
        });
        assert!(froze, "seed {seed}");
        assert_eq!(w.dwarves.iter().filter(|d| d.name < 7).count(), 7, "seed {seed}");
        // It passes.
        until(&mut w, Season::Summer, 1, |w| w.resources.food = 200);
        assert!(w.dwarves.iter().all(|d| d.chill == 0));
    }
}

#[test]
fn a_coat_is_warm_and_comes_from_somebody() {
    let mut w = World::new(5);
    w.resources.cloth = 30;
    assert!(w.build(12, 9, Tile::Bench).is_ok());
    until(&mut w, Season::Winter, 28, |w| {
        w.resources.food = 200;
        w.resources.wood = 100;
    });
    assert!(w.dwarves.iter().filter(|d| d.coat.is_some()).count() >= 6, "{:?}", w.dwarves.iter().map(|d| d.coat).collect::<Vec<_>>());
    assert!(w.dwarves.iter().filter_map(|d| d.coat).all(|m| w.dwarves.iter().any(|d| d.name == m && d.made > 0)));
    check(&w);
}

#[test]
fn the_fire_goes_out_with_the_last_log() {
    let mut w = World::new(8);
    until(&mut w, Season::Winter, 1, |w| w.resources.food = 200);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Idle);
    }
    w.resources.wood = 5;
    assert!(w.fire_burns());
    until(&mut w, Season::Winter, 10, |w| w.resources.food = 200);
    if w.resources.wood == 0 {
        assert!(!w.fire_burns());
        assert!(w.chapters().iter().any(|c| c.text == "On day 7 of the winter the last log was burned and the fire went out."), "{:?}", w.chapters());
    }
    w.resources.wood = 5;
    until(&mut w, Season::Winter, 11, |_| {});
    assert!(w.fire_burns() && news(&w, "burns again").count() == 1);
}

#[test]
fn somebody_comes_every_autumn_before_the_snow_and_keeps_their_word() {
    for seed in 0..games(40) {
        let mut w = World::new(seed);
        let name = w.trader_name();
        for year in 1..=3 {
            until(&mut w, Season::Autumn, 7, |w| {
                w.resources.food = 200;
                assert!(w.trader.is_none());
            });
            until(&mut w, Season::Autumn, 8, |_| {});
            assert!(w.trader.is_some() && w.trader_name() == name, "seed {seed}, year {year}");
            let cloth = |w: &World| w.trader.as_ref().unwrap().stock.iter().find(|s| s.0 == Good::Cloth).unwrap().1;
            if year > 1 {
                assert!(cloth(&w) >= 20 && w.wish.is_none());
                assert!(news(&w, "you asked for").count() >= 1);
            }
            assert!(w.wish_for(Good::Cloth));
            until(&mut w, Season::Autumn, 21, |w| w.resources.food = 200);
            assert!(w.trader.is_none());
            until(&mut w, Season::Winter, 1, |w| w.resources.food = 200);
        }
    }
}

#[test]
fn a_deal_is_a_deal() {
    let mut deals = 0;
    for seed in 0..games(300) {
        let mut w = World::new(seed % 7);
        let mut d = Dice(seed);
        until(&mut w, Season::Autumn, 8, |_| {});
        w.resources = Resources { stone: 90, wood: 80, food: 70, ore: 60, metal: 20, drinks: 30, gems: 5, picks: 2, trinkets: 3, cloth: 0, coats: 0, spears: 0 };
        for _ in 0..12 {
            let mut pick = |n: usize| (0..d.below(4)).map(|_| (Good::ALL[d.below(11)], d.below(n) as u32)).collect::<Vec<_>>();
            let (mut give, mut get) = (pick(40), pick(12));
            for l in [&mut give, &mut get] {
                l.sort_by_key(|x| x.0 as u8);
                l.dedup_by_key(|x| x.0);
            }
            let before = w.clone();
            let has = |w: &World, g: Good| w.resources.get(g) + w.trader.as_ref().unwrap().stock.iter().find(|s| s.0 == g).map_or(0, |s| s.1 as u32);
            match w.deal(&give, &get) {
                Err(_) => assert_eq!(w, before),
                Ok(line) => {
                    deals += 1;
                    assert_eq!(World::short_by(&give, &get), 0);
                    for g in Good::ALL {
                        let n = |l: &[(Good, u32)]| l.iter().find(|x| x.0 == g).map_or(0, |x| x.1);
                        assert_eq!(w.resources.get(g), before.resources.get(g) - n(&give) + n(&get));
                        assert_eq!(has(&w, g) + n(&give), has(&before, g), "nothing comes from nowhere");
                    }
                    assert!(w.chapters().iter().any(|c| c.text.starts_with("23 days before the snow")), "{line}");
                }
            }
        }
        check(&w);
        assert_eq!(World::from_saved(w.to_saved()).unwrap(), w);
    }
    assert!(deals >= games(300) / 15, "{deals}");
}

#[test]
fn what_is_told_by_the_fire_is_in_the_chronicle() {
    let mut told = 0;
    for seed in 0..games(40) {
        let mut w = World::new(seed);
        for _ in 0..2_400 {
            let before = w.clone();
            w.step();
            w.resources.food = 200;
            w.resources.wood = 100;
            for m in w.messages().iter().rev().take(12).filter(|m| m.starts_with("By the fire") && !before.messages().contains(m)) {
                told += 1;
                let (who, rest) = m["By the fire ".len()..].split_once(" told of year ").unwrap();
                let (year, text) = rest.split_once(": ").unwrap();
                assert!(before.chapters().iter().any(|c| c.text == text && c.year.to_string() == year), "{m}");
                let teller = w.dwarves.iter().find(|d| d.name() == who).unwrap().name;
                assert!(w.dwarves.iter().filter(|d| d.mind.memories.iter().any(|m| m.what == What::Told && m.who == teller)).count() >= 1);
            }
        }
    }
    assert!(told as u32 >= games(40), "{told}");
}

#[test]
fn food_left_lying_goes_bad() {
    let mut w = World::new(3);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Idle);
    }
    until(&mut w, Season::Autumn, 1, |w| w.resources.food = 200);
    let lying = w.lying(Good::Food);
    assert_eq!(lying, 15);
    until(&mut w, Season::Autumn, 4, |w| w.resources.food = 200);
    assert_eq!(w.lying(Good::Food), 6);
    until(&mut w, Season::Autumn, 7, |w| w.resources.food = 200);
    assert_eq!(w.lying(Good::Food), 0);
    check(&w);
}

#[test]
fn random_years_keep_every_rule() {
    for seed in 0..games(60) {
        let mut w = World::new(seed + 900);
        let mut d = Dice(seed);
        for t in 0..2_600 {
            if d.below(6) == 0 {
                meddle(&mut w, &mut d);
            }
            w.step();
            if t % 97 == 0 {
                check(&w);
            }
            if w.is_over() {
                break;
            }
        }
        check(&w);
        assert_eq!(World::from_saved(w.to_saved()).unwrap(), w, "seed {seed}");
    }
}
