//! Plays a fortress by itself and prints its chronicle and who the people have become: `years SEED YEARS`.
//! What kind of player it is depends on the seed: careful, generous without a guard, or hard on beggars.
//! NEWS=1 prints the daily news as well, SAVE=path keeps the fortress, YEARLY=1 sums up each year, TICKS=n stops there,
//! OLD=path founds it where the saved fortress stood.
use fortress_core::history::RUIN;
use fortress_core::work::Good;
use fortress_core::{cell, xyz, Job, Season, Tile, World, LEVEL, LEVELS};

/// Bare floor on the hill that is no passage: nothing built there can shut anybody in.
fn roomy(w: &World, i: usize) -> bool {
    let (x, y, _) = xyz(i);
    let open = |x: usize, y: usize| w.get(x, y).walkable();
    w.tile(i) == Tile::Floor && x > 0 && y > 4 && w.heap_at(i).is_none() && (y == 7 || y == 9 || y > 16) && open(x - 1, y) && open(x + 1, y) && (open(x, y - 1) || open(x, y + 1)) && !(19..=20).contains(&x)
}

fn build(w: &mut World, t: Tile) -> bool {
    let spot = (0..LEVEL).find(|&i| roomy(w, i) && w.who(i).is_none());
    spot.is_some_and(|i| w.build_at(i, t).is_ok())
}

/// Food first if it is short, then cloth, for whatever can be spared.
fn trade(w: &mut World) {
    let Some(t) = w.trader.clone() else { return };
    let Some(f) = w.forecast() else { return };
    let missing = f.food.1.saturating_sub(f.food.0);
    let has = |g: Good| t.stock.iter().find(|s| s.0 == g).map_or(0, |s| s.1 as u32);
    let r = w.resources;
    let give = [(Good::Trinkets, r.trinkets), (Good::Gems, r.gems / 2), (Good::Ore, r.ore / 2), (Good::Metal, r.metal.saturating_sub(5)), (Good::Wood, r.wood.saturating_sub(40))];
    let bare = w.dwarves.iter().filter(|d| d.coat.is_none()).count() as u32;
    for (food, cloth) in [(missing, bare * 2), (missing, 0), (missing / 2, 0), (0, bare * 2), (0, 4), (10, 0)] {
        let get = [(Good::Food, food.min(has(Good::Food))), (Good::Cloth, cloth.min(has(Good::Cloth)))];
        // No more than it takes.
        for n in 1..=give.len() {
            if get.iter().any(|g| g.1 > 0) && w.deal(&give[..n], &get).is_ok() {
                w.wish = Some(if missing > 0 { Good::Food } else { Good::Cloth });
                return;
            }
        }
    }
}

/// What a sensible player does now and then.
fn play(w: &mut World, kind: u32) {
    let t = w.tick as usize;
    if t % 40 == 0 {
        for i in 0..w.dwarves.len() {
            let job = [Job::Mining, Job::Helping, Job::Farming, Job::Helping, Job::Helping, Job::Mining, Job::Helping, Job::Guarding][i % 8];
            // Two at the door from the second year on.
            let job = if w.year > 1 && i == 4 && kind == 0 { Job::Guarding } else { job };
            let job = if kind == 1 && job == Job::Guarding { Job::Helping } else { job };
            w.set_job(i, job);
        }
        // Before the snow there should be enough for everybody.
        w.plan.keep[0] = if matches!(w.season, Season::Summer | Season::Autumn) { 100 } else { 60 };
        w.plan.keep[2] = 60;
        trade(w);
        for t in [Tile::Furnace, Tile::Bench] {
            if w.how_many(t) == 0 && w.tick > 100 {
                build(w, t);
            }
        }
        // Strong doors to the hill, and traps behind them.
        for (x, tile) in [(19, Tile::Gate), (20, Tile::Gate), (19, Tile::Trap), (20, Tile::Trap)] {
            let i = cell(x, if tile == Tile::Gate { 6 } else { 5 }, 0);
            if w.resources.metal >= 8 && (kind == 0 || (kind == 2 && tile == Tile::Trap)) && matches!(w.tile(i), Tile::Door | Tile::Floor) {
                w.build_at(i, tile).ok();
            }
        }
        // A wall for whoever has something to tell.
        if t % 1200 == 400 {
            let free = (0..LEVEL).find(|&i| w.tile(i) == Tile::Wall && i > 7 * 40 && w.tile(i - 40) == Tile::Floor && !w.is_carve_order(i));
            free.map(|i| w.order_carving(i));
        }
        // The old hall, once the stairs have got there.
        if let Some(at) = w.ruin().filter(|r| !r.found && w.deepest() >= RUIN && t % 400 == 0).map(|r| r.at as usize) {
            let (x, y, _) = xyz(at);
            w.order_block((x + 5, y + 6), (22, 26), RUIN);
        }
        if w.marked_count() < 8 {
            let z = (0..LEVELS).rev().find(|&z| z <= w.deepest()).unwrap_or(0);
            w.order_stairs(cell(20 + z % 2, 26, z));
            // And something beside whoever happens to be next.
            let d = &w.dwarves[t / 40 % w.dwarves.len()];
            let (x, y, z) = (d.x as usize, d.y as usize, d.z as usize);
            if y > 17 || z > 0 {
                w.order_block((x.saturating_sub(3), y.saturating_sub(1)), (x + 3, y + 1), z);
            }
        }
        if w.bed_count() <= w.dwarves.len() && w.dwarves.len() < 12 {
            build(w, Tile::Bed);
        }
    }
    // Whoever has plenty gives.
    if let Some((_, _, want)) = w.at_the_gate().filter(|_| t % 15 == 0) {
        let plenty = w.resources.food > want * 3;
        let choice = match kind {
            2 => 2,
            _ if plenty => 0,
            1 => 1,
            _ => 1 + (w.band.visits as usize) % 2,
        };
        w.answer_gate(choice);
    }
    if w.tale().is_some() && t % 30 == 0 {
        w.answer(t / 30 % 2);
    }
}

fn main() {
    let mut a = std::env::args().skip(1).map(|a| a.parse::<u32>().expect("a number"));
    let (seed, years) = (a.next().unwrap_or(5), a.next().unwrap_or(4));
    let set = |n: &str| std::env::var(n).is_ok();
    let old = std::env::var("OLD").ok().map(|p| World::from_bytes(std::fs::read(p).unwrap()).unwrap().book());
    let mut w = World::over(seed, old.and_then(|b| b.ruin()));
    let stop = std::env::var("TICKS").ok().and_then(|t| t.parse().ok()).unwrap_or(u32::MAX);
    let mut book: Vec<String> = w.chapters().iter().map(|c| format!("{} {}: {}", c.season.name(), c.year, c.text)).collect();
    while (w.year as u32) <= years && !w.is_over() && w.tick < stop {
        play(&mut w, seed % 3);
        let last = w.messages().back().cloned();
        let year = w.year;
        let newest = w.chapters().back().cloned();
        w.step();
        // The fortress only keeps the last sixty.
        let new: Vec<_> = w.chapters().iter().rev().take_while(|c| Some(*c) != newest.as_ref()).map(|c| format!("{} {}: {}", c.season.name(), c.year, c.text)).collect();
        book.extend(new.into_iter().rev());
        if set("NEWS") && w.messages().back() != last.as_ref() {
            println!("  {:>5} {}", w.tick, w.messages().back().unwrap());
        }
        if set("YEARLY") && w.year != year {
            println!("  year {year}: {} people, level {}, {:?}", w.dwarves.len(), w.deepest(), Good::ALL.map(|g| w.all_of(g)));
        }
    }
    for line in &book {
        println!("{line}");
    }
    for (i, d) in w.dwarves.iter().enumerate() {
        println!("\n{} ({}): {}. {} {}", d.name(), d.mood(), w.doing(i), w.because(i), d.story());
        println!("  likes {} and {}, fears {}", d.mind.likes[0].text(), d.mind.likes[1].text(), d.mind.fear.map_or("nothing", |f| f.text()));
        for b in w.close_to(d.name, true).chain(w.close_to(d.name, false)) {
            println!("  {}", w.bond_text(d.name, b));
        }
        for m in d.mind.memories.iter().rev() {
            println!("  {} {}: {}", m.season.name(), m.year, w.memory_text(m));
        }
    }
    for p in w.pieces() {
        println!("\n{} {}, by {}: {}", p.season.name(), p.year, w.piece_by(p), w.piece_text(p));
        for l in w.verses(p) {
            println!("    {l}");
        }
    }
    for t in w.things() {
        println!("\n{}: {}", t.name(), w.thing_text(t).join(" "));
    }
    println!("{:?}", w.resources);
    if let Ok(to) = std::env::var("SAVE") {
        // As the app stores it, or as text.
        let b = if to.ends_with(".json") { serde_json::to_vec(&w.to_saved()).unwrap() } else { w.to_bytes().unwrap() };
        std::fs::write(to, b).unwrap();
    }
}
