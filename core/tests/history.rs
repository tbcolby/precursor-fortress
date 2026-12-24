//! The book says what happened, and what lies below is what really stood there.
mod common;

use common::{check, check_known, meddle, Dice};
use fortress_core::history::{pages, Book, RUIN};
use fortress_core::lore::NOBODY;
use fortress_core::world::Chapter;
use fortress_core::*;

fn games(n: u32) -> u32 { if cfg!(debug_assertions) { n.div_ceil(10) } else { n } }

/// Somebody who digs down and keeps people fed, and does silly things in between.
fn play(w: &mut World, d: &mut Dice, ticks: u32) {
    for t in 0..ticks {
        if t % 400 == 0 {
            (w.resources.food, w.resources.drinks, w.resources.wood) = (w.resources.food.max(300), 200, 200);
            w.resources.spears = w.resources.spears.max(1);
            w.set_job(0, Job::Mining);
            w.set_job(1, Job::Mining);
            let z = w.deepest();
            w.order_stairs(cell(20 + z % 2, 26, z));
        }
        if d.below(12) == 0 {
            meddle(w, d);
        }
        w.step();
        if w.is_over() {
            break;
        }
    }
}

/// Dig from the bottom of the stairs into the old hall.
fn dig_to_it(w: &mut World) {
    let at = w.ruin().unwrap().at as usize;
    let (x, y, _) = xyz(at);
    for _ in 0..6_000 {
        (w.resources.food, w.resources.drinks, w.resources.wood) = (300, 200, 200);
        let z = w.deepest();
        if w.marked_count() > 0 {
            // Marking twice calls it off.
        } else if z < RUIN {
            w.order_stairs(cell(20 + z % 2, 26, z));
        } else {
            w.order_block((x + 5, y + 6), (22, 26), RUIN);
        }
        w.set_job(0, Job::Mining);
        w.set_job(1, Job::Mining);
        w.step();
        if w.ruin().unwrap().found {
            return;
        }
    }
    panic!("nobody got there");
}

#[test]
fn what_is_found_is_what_was_there() {
    let mut found = [0; 3];
    for seed in 0..games(40) {
        let mut d = Dice(seed + 9);
        let mut old = World::new(seed);
        play(&mut old, &mut d, 5_000);
        let book = old.book();
        // It comes back from the shelf as it was put there.
        assert_eq!(Book::from_bytes(&book.to_bytes().unwrap()).as_ref(), Some(&book));
        let Some(ruin) = book.ruin() else { panic!("four years, and nothing left") };
        let mut w = World::over(seed + 1_000, Some(ruin.clone()));
        assert_eq!(w, World::over(seed + 1_000, Some(ruin.clone())));
        check(&w);
        assert!(w.chapters().iter().any(|c| c.text.contains(&old.name())));
        dig_to_it(&mut w);
        check(&w);
        check_known(&w);
        let told: Vec<&str> = w.chapters().iter().map(|c| c.text.as_str()).collect();
        assert!(told.iter().any(|t| t.contains(&format!("The name over the door is {}.", old.name()))));
        let last = told.iter().find(|t| t.contains("The last thing anybody wrote")).unwrap();
        assert!(old.chapters().iter().any(|c| last.contains(&c.text)), "{last}");
        // Every carving there was a carving of theirs, word for word.
        for p in w.pieces().iter().filter(|p| p.old) {
            let was = old.pieces().iter().find(|o| (o.by, o.of, o.year) == (p.by, p.of, p.year)).expect("a carving nobody made");
            assert_eq!(old.piece_text(was), w.piece_text(p));
            found[0] += 1;
        }
        for g in &ruin.graves {
            assert!(old.graves.iter().any(|o| o.name == g.name && o.life == g.life));
            assert!(w.graves.iter().any(|o| o.name == g.name && w.tile(o.at as usize) == Tile::Grave));
            found[1] += 1;
        }
        if let Some(t) = &ruin.thing {
            let was = old.things().iter().find(|o| o.name == t.name).unwrap();
            assert_eq!(was.deeds, t.deeds);
            assert_eq!(t.holder, NOBODY);
            assert!(w.things().iter().any(|o| o.name == t.name && o.home == old.name()));
            found[2] += 1;
        }
        // Nobody alive has the name of somebody from there.
        for x in &w.dwarves {
            assert!(!ruin.graves.iter().any(|g| g.name == x.name) && !ruin.pieces.iter().any(|p| p.by == x.name), "{}", x.name());
        }
        // It goes on, and it opens again.
        play(&mut w, &mut d, 2_000);
        check(&w);
        assert_eq!(World::from_bytes(w.to_bytes().unwrap()).unwrap(), w);
        // And what is found is not found twice.
        assert_eq!(w.chapters().iter().filter(|c| c.text.contains("The name over the door")).count(), 1);
    }
    println!("carvings, graves, things: {found:?}");
    assert!(cfg!(debug_assertions) || found.iter().all(|n| *n > 0), "{found:?}");
}

#[test]
fn a_fortress_over_another_is_as_sound_as_any() {
    for seed in 0..games(60) {
        let mut d = Dice(seed + 5);
        let mut old = World::new(seed + 300);
        play(&mut old, &mut d, 2_600);
        let mut w = World::over(seed, old.book().ruin());
        for _ in 0..12 {
            play(&mut w, &mut d, 300);
            check(&w);
            check_known(&w);
        }
        assert_eq!(World::from_bytes(w.to_bytes().unwrap()).unwrap(), w);
    }
}

#[test]
fn every_line_is_on_one_page() {
    for seed in 0..games(20) {
        let mut d = Dice(seed);
        let mut w = World::new(seed);
        play(&mut w, &mut d, 7_000);
        let b = w.book();
        let lines: Vec<&Chapter> = b.chapters.iter().collect();
        for full in [60, 200, 420, 900] {
            let high = |c: &Chapter, new: bool| c.text.len() as isize / 3 + if new { 20 } else { 0 };
            let all = pages(&lines, &b.years, high, |y| if y.is_some() { full - 180 } else { full });
            let mut next = 0;
            for p in &all[1..] {
                if p.lines > 0 {
                    assert_eq!(p.first, next);
                    assert!(lines[p.first..p.first + p.lines].iter().all(|c| c.year == p.year));
                }
                next += p.lines;
            }
            assert_eq!(next, lines.len());
            // Each year opens once.
            for y in &b.years {
                assert_eq!(all.iter().filter(|p| p.year == y.year && p.opens).count(), 1);
            }
        }
        // The numbers add up.
        let (came, died) = b.years.iter().fold((0, 0), |n, y| (n.0 + y.came as usize, n.1 + y.died as usize));
        assert_eq!(7 + came - died, w.dwarves.len());
        assert_eq!(b.years.len(), w.year as usize);
    }
}

#[test]
fn a_damaged_book_or_ruin_does_no_harm() {
    let mut d = Dice(3);
    let mut old = World::new(14);
    play(&mut old, &mut d, 5_000);
    let bytes = old.book().to_bytes().unwrap();
    for k in (0..bytes.len()).step_by(7) {
        let mut bad = bytes.clone();
        bad[k] ^= 1 << (k % 8);
        assert!(Book::from_bytes(&bad).is_none_or(|b| b == old.book()));
        assert!(Book::from_bytes(&bytes[..k]).is_none());
    }
    // A ruin that says it is nowhere is left out, and the fortress opens.
    let w = World::over(2, old.book().ruin());
    let mut s = w.to_saved();
    s.ruin.as_mut().unwrap().at = 65_000;
    assert!(World::from_saved(s).is_ok_and(|w| w.ruin().is_none()));
}

#[test]
fn nobody_breaks_what_is_left() {
    let mut old = World::new(14);
    play(&mut old, &mut Dice(3), 6_000);
    let ruin = old.book().ruin().unwrap();
    let (walls, graves) = (ruin.pieces.len(), ruin.graves.len());
    assert!(walls > 0);
    for k in 0..walls + graves {
        let mut w = World::over(6, Some(ruin.clone()));
        let r = w.ruin().unwrap();
        // Straight at it, from above or from below.
        let at = if k < walls { r.pieces[k].at } else { r.graves[k - walls].at } as usize;
        let (x, y, _) = xyz(at);
        for z in 0..RUIN {
            let i = cell(20, 8, z);
            for _ in 0..3_000 {
                (w.resources.food, w.resources.drinks, w.resources.wood) = (300, 200, 200);
                if w.tile(i) == Tile::Stairs && w.tile(i + LEVEL) == Tile::Stairs {
                    break;
                }
                if w.marked_count() == 0 {
                    w.order_stairs(i);
                }
                w.step();
            }
        }
        let far = if k < walls { y.min(9) } else { y + 2 };
        // Along a row that is clear of the hall, and then at it.
        w.order_block((20, 8), (28, 8), RUIN);
        w.order_block((28, 8), (28, far), RUIN);
        w.order_block((28, far), (x, far), RUIN);
        w.order_block((x, far), (x, y), RUIN);
        for _ in 0..6_000 {
            w.set_job(0, Job::Mining);
            w.set_job(1, Job::Mining);
            (w.resources.food, w.resources.drinks, w.resources.wood) = (300, 200, 200);
            w.step();
        }
        check(&w);
        check_known(&w);
        assert!(w.ruin().unwrap().found, "{k}");
        assert_eq!(w.tile(at), if k < walls { Tile::Carving } else { Tile::Grave });
        assert_eq!(w.pieces().iter().filter(|p| p.old).count(), walls);
    }
}
