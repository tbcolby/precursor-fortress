//! What becomes of a fortress depends on who plays.
mod common;
#[path = "common/players.rs"]
mod players;

use common::check;
use fortress_core::*;
use players::{play, Player};

/// How it went: the year it fell (0 if it stands), the dead, and the people at the end.
fn game(seed: u32, who: Player, years: u16) -> (u16, usize, usize, World) {
    let mut w = World::new(seed);
    while w.year <= years && !w.is_over() {
        play(&mut w, who);
        w.step();
    }
    check(&w);
    let died = w.years_so_far().iter().map(|y| y.died as usize).sum();
    (if w.is_over() { w.year } else { 0 }, died, w.dwarves.len(), w)
}

#[test]
fn a_careless_player_loses_and_a_careful_one_does_not() {
    let more = std::env::var("GAMES").ok().and_then(|n| n.parse().ok());
    let games = more.unwrap_or(if cfg!(debug_assertions) { 3 } else { 40 });
    let mut fell = Vec::new();
    for who in [Player::Careless, Player::Average, Player::Careful] {
        let all: Vec<_> = (0..games).map(|s| game(s, who, 8)).collect();
        let lost = all.iter().filter(|g| g.0 > 0).count();
        let mut years = [0; 9];
        all.iter().filter(|g| g.0 > 0).for_each(|g| years[g.0 as usize] += 1);
        let died: usize = all.iter().map(|g| g.1).sum();
        let none = all.iter().filter(|g| g.1 == 0).count();
        let left: usize = all.iter().map(|g| g.2).sum();
        println!("{who:?}: {lost} of {games} fell (by year {:?}), {died} died, {none} games without a death, {left} alive at the end", &years[1..]);
        assert!(all.iter().all(|g| g.0 == 0 || g.0 >= 3), "nobody loses before the third year");
        println!("  seeds that fell: {:?}", (0..games).filter(|s| all[*s as usize].0 > 0).take(30).collect::<Vec<_>>());
        fell.push(lost);
    }
    if !cfg!(debug_assertions) {
        assert!(fell[0] * 2 > games as usize && fell[1] < fell[0] && fell[2] * 20 <= games as usize, "{fell:?}");
    }
}

/// One game, day by day: `SEED=3 WHO=0 cargo test one_game -- --ignored --nocapture`
#[test]
#[ignore]
fn one_game() {
    let set = |n: &str| std::env::var(n).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let mut w = World::new(set("SEED"));
    let who = [Player::Careless, Player::Average, Player::Careful][set("WHO") as usize];
    while w.year <= 9 && !w.is_over() {
        play(&mut w, who);
        let day = w.day;
        w.step();
        if w.day != day && matches!((w.season, w.day), (Season::Autumn | Season::Winter, 1 | 15)) {
            println!("{} {} {:?} hard {} people {} caves {} metal {}", w.year, w.season.name(), w.forecast(), w.hard_winter(), w.dwarves.len(), w.deepest(), w.resources.metal + w.resources.ore);
        }
    }
    for c in w.chapters() {
        println!("{} {}: {}", c.year, c.season.name(), c.text);
    }
}

/// `SAVE=dir cargo test warnings -- --ignored`: fortresses a moment before each warning.
#[test]
#[ignore]
fn warnings() {
    let to = std::env::var("SAVE").unwrap();
    let mut w = World::new(std::env::var("SEED").map_or(4, |s| s.parse().unwrap()));
    let (mut shaking, mut geese) = (false, false);
    while (!shaking || !geese) && !w.is_over() && w.year < 9 {
        let before = w.to_bytes().unwrap();
        play(&mut w, Player::Average);
        w.step();
        for (done, now, name) in [(&mut shaking, w.menace().is_some_and(|m| m.kin == fortress_core::trouble::Kin::Slagback), "shaking"), (&mut geese, w.hard_winter(), "geese")] {
            if now && !*done {
                *done = true;
                std::fs::write(format!("{to}/{name}.bin"), &before).unwrap();
                std::fs::write(format!("{to}/{name}.json"), serde_json::to_vec(&World::from_bytes(before.clone()).unwrap().to_saved()).unwrap()).unwrap();
            }
        }
    }
}
