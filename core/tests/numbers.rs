//! One of something is never written as many: `1 day`, `1 spear`, `one person`.
#[path = "common/players.rs"]
mod players;

use fortress_core::{say, World};
use players::{play, Player};

/// Words that mean more than one.
const MANY: [&str; 33] = [
    "days", "years", "people", "cells", "beds", "times", "tiles", "trees", "crops", "logs", "guards", "spears", "traps", "doors", "slagbacks", "gleaners", "others", "drinks",
    "stones", "picks", "trinkets", "coats", "levels", "goals", "meals", "bars", "animals", "dwarves", "hearths", "are", "live", "come", "take",
];

/// The first place where one is followed by a word for many, if there is one.
fn wrong(text: &str) -> Option<String> {
    let clean = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    // Not across the end of a sentence, a comma or a colon.
    for part in text.split(['.', ',', ':', ';', '·', '!', '?']) {
        let all: Vec<String> = part.split_whitespace().map(clean).collect();
        for (k, w) in all.iter().enumerate().filter(|(_, w)| *w == "1" || *w == "one") {
            // `1 of 20 goals` and `one of the gleaners` are right.
            if all.get(k + 1).is_some_and(|n| n == "of") {
                continue;
            }
            // Something may stand between: `1 more day`, `1 young tree`, `1 bright stone`.
            if let Some(n) = all[k + 1..].iter().take(2).find(|n| MANY.contains(&n.as_str())) {
                return Some(format!("{w} .. {n}: {text}"));
            }
        }
    }
    None
}

#[test]
fn the_check_itself_finds_them() {
    for bad in ["In 1 days they are here.", "1 young trees on the surface.", "1 are missing", "Snow: 1 more days of winter", "One slagbacks came", "1 bright stones"] {
        assert!(wrong(bad).is_some(), "{bad}");
    }
    for good in ["In 1 day they are here.", "In 11 days", "Goal 1 of 20 goals", "One of the gleaners came", "Year 1, 2 guards", "1 guard, 2 spears"] {
        assert_eq!(wrong(good), None);
    }
}

#[test]
fn one_is_never_many() {
    for text in say::every_text(1) {
        assert_eq!(wrong(&text), None);
        assert!(!text.is_empty());
    }
    // And more than one is never one.
    for n in [2, 3, 11, 21] {
        for text in say::every_text(n) {
            let words: Vec<&str> = text.split_whitespace().collect();
            for w in words.windows(2).filter(|w| w[0] == n.to_string()) {
                let next = w[1].trim_matches(|c: char| !c.is_alphanumeric());
                assert!(!["day", "year", "person", "cell", "bed", "time", "tile", "tree", "crop", "log", "guard", "spear", "trap", "drink", "pick", "coat", "trinket", "is"].contains(&next), "{text}");
            }
        }
    }
}

fn sources() -> Vec<(String, String)> {
    let core = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let shell = concat!(env!("CARGO_MANIFEST_DIR"), "/../src");
    let mut all = Vec::new();
    for dir in [core.to_string(), shell.to_string(), format!("{shell}/app")] {
        for f in std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "rs")) {
            all.push((f.display().to_string(), std::fs::read_to_string(f).unwrap()));
        }
    }
    all
}

/// No text puts a number before a word for many by itself: that is what `say` is for.
#[test]
fn only_one_place_counts() {
    // Lines of a song, which begin with ten, five and five; a carving always takes four days.
    let fine = ["times the rock gave way", "trees came down for us", "times there was work at the bench", "stood at a wall with a chisel"];
    let all = sources();
    assert!(all.len() > 20, "{}", all.len());
    for (file, text) in all.iter().filter(|(f, _)| !f.ends_with("say.rs")) {
        for (k, line) in text.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//") && !fine.iter().any(|f| l.contains(f))) {
            // What `Display` prints is for whoever is looking for a bug.
            if line.contains("\"World(") {
                continue;
            }
            for (at, _) in line.match_indices("} ") {
                let next = line[at + 2..].split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
                let after_of = line[..at].rfind('{').is_some_and(|o| line[..o].ends_with(" of "));
                // `Odda picks up a pickaxe`: those follow a name.
                let verb = matches!(next, "are" | "come" | "take" | "live" | "picks");
                assert!(after_of || !MANY.contains(&next) || verb, "{file}:{}: {}", k + 1, line.trim());
            }
        }
    }
    // Whatever is in there is also looked at above.
    let say = &all.iter().find(|(f, _)| f.ends_with("say.rs")).unwrap().1;
    let (made, tried) = say.split_once("pub fn every_text").unwrap();
    for name in made.split("pub fn ").skip(1).map(|f| f.split('(').next().unwrap()) {
        assert!(tried.contains(&format!("{name}(")) || name == "some", "{name} is not tried");
    }
}

/// And whatever comes up in real games.
#[test]
fn nor_in_a_game() {
    let (mut texts, mut ones) = (0, 0);
    for seed in 0..if cfg!(debug_assertions) { 3 } else { 24 } {
        let mut w = World::new(seed);
        while w.year <= 6 && !w.is_over() {
            play(&mut w, if seed % 2 == 0 { Player::Average } else { Player::Careless });
            w.step();
            let mut all: Vec<String> = w.menace_line().into_iter().chain(w.messages().back().cloned()).collect();
            for p in w.warning_of_menace().into_iter().chain(w.warning_of_winter()) {
                all.push(p.text);
                all.extend(p.helps);
            }
            if w.tick % 100 == 0 {
                all.extend(w.dwarves.iter().map(|d| d.story()));
                all.extend(w.chapters().iter().map(|c| c.text.clone()));
            }
            for t in all {
                assert_eq!(wrong(&t), None, "seed {seed}");
                texts += 1;
                ones += (t.contains(" 1 ") || t.starts_with("1 ")) as u32;
            }
        }
    }
    assert!(texts > 1000 && ones > 20, "{ones} of {texts}");
}
