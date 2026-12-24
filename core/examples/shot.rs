//! Pictures of the map, to look at: `shot <folder>`.
use fortress_core::canvas::Canvas;
use fortress_core::draw::{map, View};
use fortress_core::{cell, Job, Tile, World, LEVELS};

/// Everybody lives, everything is known, a few rooms on each level.
fn main() {
    let dir = std::env::args().nth(1).unwrap_or(".".into());
    let mut w = World::new(std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(11));
    for i in 0..7 {
        w.set_job(i, [Job::Mining, Job::Mining, Job::Farming, Job::Mining, Job::Woodcutting, Job::Farming, Job::Mining][i]);
    }
    for z in 0..LEVELS - 1 {
        w.order_stairs(cell(20, 20 + z % 2, z));
    }
    let shoot = |w: &World, name: &str, z: usize| {
        let mut c = Canvas::new(21 * 16, 418);
        map(&mut c, w, &View { z, origin: (10, 2), cursor: (18, 18), corner: None });
        std::fs::write(format!("{dir}/{name}.pbm"), c.pbm()).unwrap();
    };
    shoot(&w, "a0", 0);
    for t in 0..9000 {
        w.resources.food = 500;
        w.step();
        if t % 50 == 0 {
            for z in 1..LEVELS {
                for (x, y) in [(18, 20), (22, 19), (24, 18), (16, 22), (22, 23)] {
                    for (dx, dy) in [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)] {
                        let i = cell(x + dx, y + dy, z);
                        if w.is_known(i) && w.tile(i).diggable() && !w.is_order(i) && w.marked_count() < 30 {
                            w.order_dig(i);
                        }
                    }
                }
                w.order_stairs(cell(20, 20 + z % 2, z - 1));
                if w.is_stairs_order(cell(20, 20 + z % 2, z - 1)) && w.tile(cell(20, 20 + z % 2, z)) == Tile::Stairs {
                    w.order_stairs(cell(20, 20 + z % 2, z - 1));
                }
            }
        }
    }
    for z in 0..=w.deepest() {
        shoot(&w, &format!("b{z:02}"), z);
    }
    for c in w.chapters() {
        println!("{} {}: {}", c.season.name(), c.year, c.text);
    }
}
