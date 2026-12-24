//! Plays a fortress by itself and prints its chronicle and who the people have become: `years SEED YEARS`.
use fortress_core::{cell, Job, Tile, World, LEVEL, LEVELS};

fn main() {
    let mut a = std::env::args().skip(1).map(|a| a.parse::<u32>().expect("a number"));
    let (seed, years) = (a.next().unwrap_or(5), a.next().unwrap_or(4));
    let mut w = World::new(seed);
    let jobs = [Job::Mining, Job::Mining, Job::Farming, Job::Mining, Job::Woodcutting, Job::Idle, Job::Farming, Job::Mining];
    let mut news = 0;
    while (w.year as u32) <= years && !w.is_over() {
        let t = w.tick as usize;
        if t % 40 == 0 {
            for i in 0..w.dwarves.len() {
                w.set_job(i, jobs[i % 8]);
            }
            if w.marked_count() < 12 {
                let z = (0..LEVELS).rev().find(|&z| z <= w.deepest()).unwrap_or(0);
                w.order_stairs(cell(20 + z % 2, 26, z));
                // And something beside whoever happens to be next.
                let d = &w.dwarves[t / 40 % w.dwarves.len()];
                let (x, y, z) = (d.x as usize, d.y as usize, d.z as usize);
                if y > 18 || z > 0 {
                    w.order_block((x.saturating_sub(3), y.saturating_sub(1)), (x + 3, y + 1), z);
                }
                w.order_stairs(cell(x, y, z));
            }
            if w.resources.drinks < 6 {
                w.brew_drinks();
            }
            if w.bed_count() <= w.dwarves.len() {
                if let Some(i) = (0..LEVEL).find(|&i| w.tile(i) == Tile::Floor) {
                    let _ = w.build_at(i, Tile::Bed);
                }
            }
        }
        if w.tale().is_some() && t % 30 == 0 {
            w.answer(t / 30 % 2);
        }
        let last = w.messages().back().cloned();
        w.step();
        if std::env::var("NEWS").is_ok() && w.messages().back() != last.as_ref() {
            println!("  {:>5} {}", w.tick, w.messages().back().unwrap());
            news += 1;
        }
    }
    for c in w.chapters() {
        println!("{} {}: {}", c.season.name(), c.year, c.text);
    }
    for (i, d) in w.dwarves.iter().enumerate() {
        println!("\n{} ({}): {}. {}", d.name(), d.mood(), w.doing(i), w.because(i));
        println!("  likes {} and {}, fears {}", d.mind.likes[0].text(), d.mind.likes[1].text(), d.mind.fear.map_or("nothing", |f| f.text()));
        for b in w.close_to(d.name, true).chain(w.close_to(d.name, false)) {
            println!("  {}", w.bond_text(d.name, b));
        }
        for m in d.mind.memories.iter().rev() {
            println!("  {} {}: {}", m.season.name(), m.year, w.memory_text(m));
        }
    }
    println!("{:?} {news}", w.resources);
    if let Ok(to) = std::env::var("SAVE") {
        std::fs::write(to, serde_json::to_vec(&w.to_saved()).unwrap()).unwrap();
    }
}
