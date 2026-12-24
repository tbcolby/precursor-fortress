//! Every text that counts something: one of it, or more. What the simulation writes down and what
//! the pages show both come from here, so that `tests/numbers.rs` can ask for each of them with 1.

use crate::lore::{capital, words};
use crate::trouble::count;
use crate::work::Good;

/// `1 day`, `2 days`
pub fn some(n: impl Into<u64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn days(n: u32) -> String { some(n, "day", "days") }

pub fn years(n: u32) -> String { some(n, "year", "years") }

pub fn people(n: u32) -> String { some(n, "person", "people") }

/// What a legend says: `under a year`, `8 years`
pub fn stood(n: u32) -> String { if n == 0 { "under a year".into() } else { years(n) } }

// ---- on the map ----

/// `3 slagbacks in 8 days: 1 guard, 0 spears, 2 traps`
pub fn menace(who: &str, n: u8, in_days: u8, guards: usize, spears: usize, traps: usize) -> String {
    let s = |n: usize, one: &str| some(n as u64, one, &format!("{one}s"));
    let when = if in_days <= 1 { "tomorrow".to_string() } else { format!("in {}", days(in_days as u32)) };
    format!("{} {when}: {}, {}, {}", s(n as usize, who), s(guards, "guard"), s(spears, "spear"), s(traps, "trap"))
}

pub fn snow(left: u32, winter: bool) -> String {
    match (winter, left) {
        (false, 1) => "Snow tomorrow".into(),
        (false, n) => format!("Snow in {}", days(n)),
        (true, 1) => "Last day of winter".into(),
        (true, n) => format!("{n} more {} of winter", if n == 1 { "day" } else { "days" }),
    }
}

pub fn cells_marked(n: usize) -> String { format!("{} marked for digging.", some(n as u64, "cell", "cells")) }

pub fn hearth(burning: bool, logs: u32) -> String {
    if burning { format!("Hearth: burning, {} a day", some(logs, "log", "logs")) } else { "Hearth: lit from the first snow, if there is wood".into() }
}

pub fn beds_for(beds: usize, all: usize) -> String { format!("{} for {}. Build another one here.", some(beds as u64, "bed", "beds"), people(all as u32)) }

/// When a story asks for more than there is.
pub fn too_little(stone: u32, food: u32, drinks: u32) -> String {
    format!("There is not enough for that. You have {}, {} and {}.", Good::Stone.amount(stone), Good::Food.amount(food), Good::Drinks.amount(drinks))
}

// ---- in the news ----

pub fn crops(n: usize) -> String { format!("{} planted.", some(n as u64, "crop", "crops")) }

pub fn young_trees(n: u32) -> String { format!("{} on the surface.", some(n, "young tree", "young trees")) }

/// `missing` is what there is too little of, in words.
pub fn before_the_snow(left: u32, missing: Option<&str>) -> String {
    match missing {
        None => format!("The snow comes in {}. There is enough food and wood.", days(left)),
        Some(m) => format!("The snow comes in {}. We need {m} more.", days(left)),
    }
}

/// `they` is the sentence about who is coming.
pub fn announced(they: &str, left: u8) -> String { format!("{they} In {} they are here.", days(left as u32)) }

pub fn deal_before_the_snow(left: u32, deal: &str) -> String { format!("{} before the snow {deal}", days(left)) }

// ---- warnings ----

pub fn slagbacks_coming(n: u8) -> String {
    if n == 1 { "A slagback is on its way up.".into() } else { format!("{} slagbacks are on their way up.", capital(&words(n as u32))) }
}

/// What the page about them says.
pub fn slagbacks_warning(n: u8, left: u8) -> String {
    let rest = if n == 1 {
        "It comes for metal and ore. When that is gone, or there is none, it goes for people."
    } else {
        "They come for metal and ore. When that is gone, or there is none, they go for people."
    };
    format!("{} In {} {} here. {rest}", slagbacks_coming(n), days(left as u32), if n == 1 { "it is" } else { "they are" })
}

pub fn gleaners_warning(chief: &str, n: u8, left: u8) -> String {
    let who = if n == 1 { "one gleaner comes, and will take what food one can carry".to_string() } else { format!("{} gleaners come, and they will take what food they can carry", words(n as u32)) };
    format!("{chief} is tired of asking. In {} {who}.", days(left as u32))
}

/// `40 are missing`, `enough`
pub fn missing(have: u32, need: u32) -> String {
    match need.saturating_sub(have) {
        0 => "enough".into(),
        1 => "1 is missing".into(),
        n => format!("{n} are missing"),
    }
}

// ---- at the gate, and in a fight ----

/// Whoever stands there with somebody, on the page.
pub fn with_others(n: usize) -> String {
    match n {
        1 => "one other".into(),
        n => format!("{n} others"),
    }
}

/// The same in the book.
pub fn with_them(n: usize) -> String {
    match n {
        1 => "somebody else".into(),
        n => format!("{} others", count(n as u32)),
    }
}

pub fn slagbacks_came(n: u8, level: u8) -> String {
    if n == 1 { format!("A slagback came up from level {level}, after metal.") } else { format!("{} slagbacks came up from level {level}, after metal.", capital(&count(n as u32))) }
}

pub fn slagbacks_climb(n: usize, level: usize) -> String {
    if n == 1 { format!("A slagback is coming up from level {level}. It smells metal.") } else { format!("{} slagbacks are coming up from level {level}. They smell metal.", capital(&count(n as u32))) }
}

pub fn traps_closed(n: u8) -> String {
    if n == 1 { " A trap caught one.".into() } else { format!(" Traps closed {} times.", count(n as u32)) }
}

// ---- in the book ----

/// Who lived there in a year.
pub fn lived(n: u8, running: bool) -> String {
    match n {
        0 => "Nobody was left at the end of it.".into(),
        1 if running => "One lives here.".into(),
        1 => "One was left at the end of it.".into(),
        n => format!("{} {} here.", people(n as u32), if running { "live" } else { "lived" }),
    }
}

/// How long a fortress stood, in a sentence.
pub fn for_years(n: u32) -> String {
    match n {
        0 => "less than a year".into(),
        1 => "a year".into(),
        n => years(n),
    }
}

/// What somebody did in their life, as far as it can be counted.
pub fn deeds(dug: u32, felled: u32, made: u32) -> Vec<String> {
    let mut all = Vec::new();
    if dug > 0 {
        all.push(format!("dug {}", some(dug, "tile", "tiles")));
    }
    if felled > 0 {
        all.push(format!("felled {}", some(felled, "tree", "trees")));
    }
    match made {
        0 => {}
        1 => all.push("made something at a workshop".into()),
        n => all.push(format!("made things at a workshop {}", some(n, "time", "times"))),
    }
    all
}

/// One text of each kind, with this many of whatever it counts. For the test.
pub fn every_text(n: u8) -> Vec<String> {
    let (u, z) = (n as u32, n as usize);
    let mut all = vec![
        days(u),
        years(u),
        people(u),
        stood(u),
        menace("slagback", n, n, z, z, z),
        menace("gleaner", n, n.max(2), z, z, z),
        snow(u, false),
        snow(u, true),
        cells_marked(z),
        hearth(true, u),
        beds_for(z, z),
        too_little(u, u, u),
        crops(z),
        young_trees(u),
        before_the_snow(u, None),
        announced(&slagbacks_coming(n), n),
        deal_before_the_snow(u, "."),
        slagbacks_warning(n, n),
        gleaners_warning("Corr", n, n),
        missing(5, 5 + u),
        with_others(z),
        with_them(z),
        slagbacks_came(n, 4),
        slagbacks_climb(z, 4),
        traps_closed(n),
        lived(n, true),
        lived(n, false),
        for_years(u),
    ];
    all.extend(deeds(u, u, u));
    all.extend(Good::ALL.iter().map(|g| g.amount(u)));
    all.extend(Good::ALL.iter().map(|g| format!("{n} {}", g.name_for(u))));
    all
}
