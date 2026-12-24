use fortress_core::world::{gain, spend, Dwarf, SAVE_VERSION, STAT_MAX};
use fortress_core::*;
use std::collections::VecDeque;

fn reachable_from(w: &World, sx: usize, sy: usize) -> Vec<bool> {
    let mut seen = vec![false; MAP_W * MAP_H];
    let mut q = VecDeque::new();
    seen[sy * MAP_W + sx] = true;
    q.push_back((sx, sy));
    while let Some((x, y)) = q.pop_front() {
        let mut n = vec![(x + 1, y), (x, y + 1)];
        if x > 0 {
            n.push((x - 1, y));
        }
        if y > 0 {
            n.push((x, y - 1));
        }
        for (nx, ny) in n {
            if nx < MAP_W && ny < MAP_H && !seen[ny * MAP_W + nx] && w.get(nx, ny).walkable() {
                seen[ny * MAP_W + nx] = true;
                q.push_back((nx, ny));
            }
        }
    }
    seen
}

fn count(w: &World, t: Tile) -> usize {
    (0..MAP_H).flat_map(|y| (0..MAP_W).map(move |x| (x, y))).filter(|&(x, y)| w.get(x, y) == t).count()
}

fn check_invariants(w: &World) {
    let r = &w.resources;
    for v in [r.stone, r.wood, r.food, r.ore, r.metal, r.drinks] {
        assert!(v <= RES_CAP);
    }
    assert!(w.dwarves.len() <= MAX_DWARVES);
    assert!(w.day >= 1 && w.day <= DAYS_PER_SEASON);
    for d in &w.dwarves {
        assert!((d.x as usize) < MAP_W && (d.y as usize) < MAP_H);
        assert!(w.get(d.x as usize, d.y as usize).walkable(), "{} stands on {:?}", d.name(), w.get(d.x as usize, d.y as usize));
        for v in [d.happiness, d.hunger, d.energy, d.health] {
            assert!(v <= STAT_MAX);
        }
        assert!(d.skill_mining <= 20 && d.skill_farming <= 20 && d.skill_cutting <= 20);
        assert!(d.health > 0);
    }
    assert!(w.messages().len() <= 50);
}

#[test]
fn every_room_is_connected_regression() {
    // Audit: every door opened onto a wall or rock, so rooms were sealed.
    for seed in [1u32, 2, 3, 99, 0, 0x9E37_79B9, u32::MAX] {
        let w = World::new(seed);
        let seen = reachable_from(&w, 19, 4);
        for y in 5..MAP_H {
            for x in 0..MAP_W {
                if w.get(x, y).walkable() {
                    assert!(seen[y * MAP_W + x], "seed {seed}: {:?} at ({x},{y}) unreachable", w.get(x, y));
                }
            }
        }
        for d in &w.dwarves {
            assert!(seen[d.y as usize * MAP_W + d.x as usize], "{} is sealed in", d.name());
        }
        assert!(count(&w, Tile::Door) >= 10);
    }
}

#[test]
fn seeds_give_different_fortresses_regression() {
    // Audit: constant seed 42 -> identical trees, skills and events every game.
    let a = World::new(1).to_saved();
    let b = World::new(2).to_saved();
    assert_ne!(a.map, b.map);
    assert_ne!(a.dwarves, b.dwarves);
    // Same seed is reproducible.
    assert_eq!(World::new(7).to_saved(), World::new(7).to_saved());
}

#[test]
fn starting_conditions() {
    let w = World::new(5);
    assert_eq!(w.dwarves.len(), 7);
    assert_eq!(w.bed_count(), 3);
    assert_eq!(count(&w, Tile::Crop), 3);
    assert!(count(&w, Tile::Ore) >= 4);
    assert!(!w.is_over());
    assert_eq!(w.get(MAP_W, 0), Tile::Wall);
}

#[test]
fn long_run_keeps_every_bound() {
    for (seed, job) in [(1u32, Job::Idle), (2, Job::Mining), (3, Job::Farming), (4, Job::Woodcutting)] {
        let mut w = World::new(seed);
        for i in 0..w.dwarves.len() {
            w.set_job(i, job);
        }
        for y in 17..MAP_H - 1 {
            for x in 1..MAP_W - 1 {
                w.designate_mine(x, y);
            }
        }
        for t in 0..20_000u32 {
            w.step();
            if t % 1000 == 0 {
                check_invariants(&w);
            }
        }
        check_invariants(&w);
    }
}

#[test]
fn well_fed_fortress_runs_for_years_without_overflow() {
    let mut w = World::new(11);
    for i in 0..w.dwarves.len() {
        w.set_job(i, if i % 2 == 0 { Job::Mining } else { Job::Farming });
    }
    for y in 17..MAP_H - 1 {
        for x in 1..MAP_W - 1 {
            w.designate_mine(x, y);
        }
    }
    for t in 0..100_000u32 {
        w.step();
        // Keep everyone alive: the economy bounds are what's under test.
        if t % 50 == 0 {
            w.resources.food = RES_CAP;
        }
        if t % 5000 == 0 {
            check_invariants(&w);
        }
    }
    check_invariants(&w);
    assert!(w.year > 20, "year {}", w.year);
    assert!(w.resources.stone > 300, "stone {}", w.resources.stone);
    assert!(w.fortress_score() > 0);
}

#[test]
fn resources_saturate_instead_of_wrapping() {
    let mut v = RES_CAP - 1;
    gain(&mut v, 5);
    assert_eq!(v, RES_CAP);
    let mut v = 7;
    gain(&mut v, u32::MAX);
    assert_eq!(v, RES_CAP);
    let mut v = 3;
    assert!(!spend(&mut v, 4));
    assert_eq!(v, 3);
    assert!(spend(&mut v, 3));
    assert_eq!(v, 0);
}

#[test]
fn score_math_does_not_overflow() {
    let mut w = World::new(1);
    w.resources = Resources { stone: RES_CAP, wood: RES_CAP, food: RES_CAP, ore: RES_CAP, metal: RES_CAP, drinks: RES_CAP, gems: RES_CAP };
    assert!(w.fortress_score() > 0);
}

#[test]
fn needs_do_not_overwrite_the_assigned_job_regression() {
    // Audit: eating or sleeping replaced the job and ended in Idle, so a miner
    // stopped mining for good after its first meal.
    let mut w = World::new(3);
    w.set_job(0, Job::Mining);
    w.dwarves[0].hunger = 85;
    w.dwarves[0].energy = 15;
    for _ in 0..200 {
        w.step();
        assert_eq!(w.dwarves[0].job, Job::Mining);
    }
    // And it was in fact resting/eating at some point, then back to work.
    let mut w = World::new(3);
    w.set_job(0, Job::Mining);
    w.dwarves[0].energy = 15;
    w.step();
    w.step();
    w.step();
    w.step();
    w.step();
    assert_eq!(w.dwarves[0].activity, Activity::Sleeping);
    for _ in 0..60 {
        w.step();
    }
    assert_eq!(w.dwarves[0].activity, Activity::Working);
    assert_eq!(w.dwarves[0].job, Job::Mining);
}

#[test]
fn starvation_kills_and_ends_the_game() {
    let mut w = World::new(4);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Idle); // no farmer to feed anyone
    }
    for d in w.dwarves.iter_mut() {
        d.hunger = STAT_MAX;
    }
    for _ in 0..400 {
        w.resources.food = 0; // and no caravan either
        w.step();
        w.resources.food = 0;
        check_invariants(&w);
    }
    assert!(w.is_over());
    assert!(w.messages().iter().any(|m| m.contains("has fallen")));
    let tick = w.tick;
    w.step();
    assert_eq!(w.tick, tick, "a dead fortress doesn't tick");
}

#[test]
fn food_prevents_starvation() {
    let mut w = World::new(4);
    for d in w.dwarves.iter_mut() {
        d.hunger = STAT_MAX;
        d.health = 50;
    }
    // Eat what's there; health must recover rather than fall.
    for _ in 0..100 {
        w.step();
    }
    assert_eq!(w.dwarves.len(), 7);
}

#[test]
fn mining_digs_marked_tiles_only() {
    let mut w = World::new(8);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Mining);
    }
    let stone = w.resources.stone;
    for _ in 0..50 {
        w.step();
    }
    assert_eq!(w.resources.stone, stone, "no orders, no stone (Audit: free stone from idle miners)");
    assert_eq!(w.designate_mine(21, 20), Designation::Marked);
    assert!(w.is_marked(21, 20));
    assert_eq!(w.marked_count(), 1);
    assert_eq!(w.get(21, 20), Tile::Rock);
    for _ in 0..300 {
        w.step();
    }
    assert_eq!(w.get(21, 20), Tile::Floor);
    assert!(!w.is_marked(21, 20));
    assert!(w.resources.stone >= stone + 2);
}

#[test]
fn designation_rules() {
    let mut w = World::new(8);
    assert_eq!(w.designate_mine(21, 20), Designation::Marked);
    assert_eq!(w.designate_mine(21, 20), Designation::Unmarked);
    assert_eq!(w.designate_mine(20, 20), Designation::Invalid); // floor
    assert_eq!(w.designate_mine(10, 8), Designation::Invalid); // door
    assert_eq!(w.designate_mine(MAP_W, 3), Designation::Invalid);
    assert_eq!(w.designate_mine(3, MAP_H), Designation::Invalid);
}

#[test]
fn digging_ore_gives_ore() {
    let mut w = World::new(8);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Mining);
    }
    assert_eq!(w.get(19, 24), Tile::Ore);
    w.designate_mine(19, 24);
    let ore = w.resources.ore;
    for _ in 0..400 {
        w.step();
    }
    assert_eq!(w.get(19, 24), Tile::Floor);
    assert!(w.resources.ore >= ore + 3);
}

#[test]
fn unreachable_marks_do_not_hang_or_panic() {
    let mut w = World::new(8);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Mining);
    }
    w.designate_mine(1, 28); // deep rock, nothing walkable next to it
    for _ in 0..500 {
        w.step();
    }
    check_invariants(&w);
    assert!(w.is_marked(1, 28));
}

#[test]
fn woodcutting_produces_wood_from_trees() {
    let mut w = World::new(12);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Woodcutting);
    }
    let wood = w.resources.wood;
    let trees = count(&w, Tile::Tree);
    assert!(trees > 0);
    for _ in 0..600 {
        w.step();
    }
    assert!(w.resources.wood > wood);
    assert!(count(&w, Tile::Tree) < trees);
}

#[test]
fn farming_feeds_the_fortress_outside_winter() {
    let mut w = World::new(13);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Farming);
    }
    w.resources.food = 0;
    for d in w.dwarves.iter_mut() {
        d.hunger = 0;
    }
    for _ in 0..30 {
        w.step();
    }
    assert!(w.resources.food > 0);
}

#[test]
fn build_rules() {
    let mut w = World::new(9);
    let wood = w.resources.wood;
    // bare floor next to the entrance passage inside the hall
    assert_eq!(w.get(12, 9), Tile::Floor);
    assert_eq!(w.build(12, 9, Tile::Table), Ok(()));
    assert_eq!(w.get(12, 9), Tile::Table);
    assert_eq!(w.resources.wood, wood - 3);
    assert_eq!(w.build(12, 9, Tile::Table), Err(BuildError::NotBuildable));
    assert_eq!(w.build(0, 10, Tile::Table), Err(BuildError::NotBuildable)); // rock
    assert_eq!(w.build(13, 9, Tile::Water), Err(BuildError::Unsupported));
    assert_eq!(w.build(MAP_W, 0, Tile::Bed), Err(BuildError::OutOfMap));
    // a dwarf in the way
    let (dx, dy) = (w.dwarves[0].x as usize, w.dwarves[0].y as usize);
    assert_eq!(w.get(dx, dy), Tile::Floor);
    assert_eq!(w.build(dx, dy, Tile::Wall), Err(BuildError::Occupied));
    // walkable furniture is fine under a dwarf
    assert_eq!(w.build(dx, dy, Tile::Bed), Ok(()));
    // costs
    w.resources.wood = 1;
    assert_eq!(w.build(13, 9, Tile::Door), Err(BuildError::Unaffordable));
    assert_eq!(w.resources.wood, 1);
    w.resources.metal = 5;
    assert_eq!(w.build(13, 9, Tile::Anvil), Ok(()));
    assert_eq!(w.resources.metal, 0);
    w.resources.stone = 3;
    assert_eq!(w.build(15, 9, Tile::Wall), Ok(()));
    assert_eq!(w.resources.stone, 0);
    assert_eq!(build_cost(Tile::Rock), None);
}

#[test]
fn smelting_and_brewing() {
    let mut w = World::new(9);
    assert!(!w.smelt_ore());
    w.resources.ore = 6;
    assert!(w.smelt_ore());
    assert_eq!((w.resources.ore, w.resources.metal), (3, 2));
    w.resources.metal = RES_CAP;
    w.smelt_ore();
    assert_eq!(w.resources.metal, RES_CAP);
    w.resources.food = 4;
    assert!(!w.brew_drinks());
    w.resources.food = 10;
    let d = w.resources.drinks;
    assert!(w.brew_drinks());
    assert_eq!((w.resources.food, w.resources.drinks), (5, d + 8));
}

#[test]
fn calendar_and_harvest() {
    let mut w = World::new(14);
    // keep everyone fed and idle in the hall for the test
    let total = (DAYS_PER_SEASON as u32) * TICKS_PER_DAY;
    assert_eq!(w.season, Season::Spring);
    for t in 1..=total * 2 {
        w.step();
        w.resources.food = RES_CAP / 2;
        for d in w.dwarves.iter_mut() {
            d.hunger = 0;
        }
        if t == total {
            assert_eq!(w.season, Season::Summer);
            assert_eq!(w.day, 1);
        }
    }
    assert_eq!(w.season, Season::Autumn);
    assert_eq!(count(&w, Tile::Crop), 0);
    assert!(w.messages().iter().any(|m| m.contains("Harvest! +15 food")), "{:?}", w.messages());
    for _ in 0..total * 2 {
        w.step();
        w.resources.food = RES_CAP / 2;
        for d in w.dwarves.iter_mut() {
            d.hunger = 0;
        }
    }
    assert_eq!(w.season, Season::Spring);
    assert_eq!(w.year, 2);
    assert!(count(&w, Tile::Crop) >= 6, "spring planting");
}

#[test]
fn migrants_need_beds() {
    let mut w = World::new(15);
    let keep_fed = |w: &mut World| {
        w.resources.food = RES_CAP / 2;
        for d in w.dwarves.iter_mut() {
            d.hunger = 0;
        }
    };
    for _ in 0..3000 {
        w.step();
        keep_fed(&mut w);
    }
    assert_eq!(w.dwarves.len(), 7, "3 beds for 7 dwarves: nobody moves in");
    w.resources.wood = RES_CAP;
    let mut placed = 0;
    'outer: for y in 7..=9 {
        for x in 11..=28 {
            if w.get(x, y) == Tile::Floor && w.dwarf_at(x, y).is_none() && w.build(x, y, Tile::Bed).is_ok() {
                placed += 1;
                if placed == 10 {
                    break 'outer;
                }
            }
        }
    }
    assert!(w.bed_count() >= 11);
    for _ in 0..8_000 {
        w.step();
        keep_fed(&mut w);
    }
    assert!(w.dwarves.len() > 7 && w.dwarves.len() <= MAX_DWARVES, "{}", w.dwarves.len());
    check_invariants(&w);
    // Names are distinct for the first twelve dwarves.
    let mut names: Vec<_> = w.dwarves.iter().map(|d| d.name()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), w.dwarves.len());
}

#[test]
fn set_job_ignores_bad_index() {
    let mut w = World::new(1);
    w.set_job(99, Job::Mining);
    assert!(w.dwarves.iter().all(|d| d.job != Job::Mining));
}

#[test]
fn save_round_trip_continues_identically() {
    let mut a = World::new(21);
    a.set_job(0, Job::Mining);
    a.designate_mine(21, 20);
    for _ in 0..500 {
        a.step();
    }
    let json = serde_json::to_string(&a.to_saved()).unwrap();
    assert!(json.len() < 20_000, "save is {} bytes", json.len());
    let saved: Saved = serde_json::from_str(&json).unwrap();
    let mut b = World::from_saved(&saved).unwrap();
    assert_eq!(a, b);
    for _ in 0..500 {
        a.step();
        b.step();
    }
    assert_eq!(a, b, "restored game diverged");
}

#[test]
fn restore_rejects_bad_data() {
    let good = World::new(2).to_saved();
    assert!(World::from_saved(&good).is_ok());
    let t = |f: &dyn Fn(&mut Saved)| {
        let mut s = good.clone();
        f(&mut s);
        World::from_saved(&s)
    };
    assert_eq!(t(&|s| s.version = SAVE_VERSION + 1), Err(LoadError::NewerVersion(SAVE_VERSION + 1)));
    assert_eq!(t(&|s| s.map.pop().map(|_| ()).unwrap_or(())), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.map.replace_range(0..1, "Z")), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.marks.push(60_000)), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.marks.push(20)), Err(LoadError::Corrupt)); // top row is grass/tree, not diggable
    assert_eq!(t(&|s| s.rng = 0), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.day = 0), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.day = 31), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.resources.food = RES_CAP + 1), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.dwarves[0].x = 200), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.dwarves[0].x = 0), Err(LoadError::Corrupt)); // (0, y) is rock
    assert_eq!(t(&|s| s.dwarves[0].hunger = 101), Err(LoadError::Corrupt));
    assert_eq!(t(&|s| s.dwarves[0].health = 0), Err(LoadError::Corrupt));
    let extra: Dwarf = good.dwarves[0].clone();
    assert_eq!(t(&|s| s.dwarves.extend(std::iter::repeat_n(extra.clone(), 10))), Err(LoadError::Corrupt));
}

#[test]
fn restore_caps_messages_and_tick_saturates() {
    let mut s = World::new(3).to_saved();
    s.messages = (0..500).map(|i| format!("m{i}")).collect();
    s.tick = u32::MAX;
    let mut w = World::from_saved(&s).unwrap();
    assert_eq!(w.messages().len(), 50);
    assert_eq!(w.messages().back().unwrap(), "m499");
    w.step();
    assert_eq!(w.tick, u32::MAX);
}

#[test]
fn scroll_origin_follows_cursor() {
    assert_eq!(scroll_origin(5, 0, 10, 30), 0);
    assert_eq!(scroll_origin(10, 0, 10, 30), 1);
    assert_eq!(scroll_origin(29, 1, 10, 30), 20);
    assert_eq!(scroll_origin(2, 20, 10, 30), 2);
    assert_eq!(scroll_origin(0, 5, 100, 30), 0);
    assert_eq!(scroll_origin(5, 0, 0, 30), 5);
}

#[test]
fn messages_are_capped() {
    let mut w = World::new(1);
    for i in 0..200 {
        w.add_message(&format!("m{i}"));
    }
    assert_eq!(w.messages().len(), 50);
}

#[test]
fn well_fed_dwarves_stay_happy() {
    // Regression: happiness fell every tick above hunger 70 but rose only below 30, and nobody ate
    // until 80, so every fortress ended up at 0 however much food and drink it had.
    let mut w = World::new(42);
    for _ in 0..1500 {
        w.resources.food = 500;
        w.resources.drinks = 500;
        w.step();
    }
    let h: Vec<u8> = w.dwarves.iter().map(|d| d.happiness).collect();
    assert!(h.iter().all(|&h| h >= 50), "{h:?}");
}

#[test]
fn hardship_makes_them_miserable_and_comfort_makes_them_happy() {
    let run = |food: u32, drinks: u32, beds: usize| {
        let mut w = World::new(5);
        w.resources.wood = RES_CAP;
        let mut n = 0;
        for x in 11..=28 {
            if n < beds && w.build(x, 9, Tile::Bed).is_ok() {
                n += 1;
            }
        }
        for _ in 0..600 {
            w.resources.food = food;
            w.resources.drinks = drinks;
            for d in w.dwarves.iter_mut() {
                d.health = STAT_MAX;
            }
            w.step();
        }
        w.dwarves.iter().map(|d| d.happiness as u32).sum::<u32>() / w.dwarves.len() as u32
    };
    let (poor, plain, good) = (run(0, 0, 0), run(500, 500, 0), run(500, 500, 6));
    assert!(poor < 35 && poor < plain && plain < good && good >= 70, "{poor} {plain} {good}");
}

#[test]
fn nobody_throws_a_tantrum_in_a_comfortable_fortress() {
    let mut w = World::new(6);
    for _ in 0..6000 {
        w.resources.food = 500;
        w.resources.drinks = 500;
        w.step();
        assert!(!w.messages().iter().any(|m| m.contains("tantrum")));
    }
}

#[test]
fn brewing_and_smelting_raise_the_score() {
    // Regression: drinks and ore counted for nothing, so brewing lowered the score.
    let mut w = World::new(6);
    w.resources.ore = 3;
    let s = w.fortress_score();
    assert!(w.brew_drinks());
    let brewed = w.fortress_score();
    assert!(brewed > s);
    assert!(w.smelt_ore());
    assert!(w.fortress_score() > brewed);
}

#[test]
fn trees_come_back_in_spring_without_fencing_anyone_in() {
    let mut w = World::new(12);
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Woodcutting);
    }
    for _ in 0..(DAYS_PER_SEASON as u32 * TICKS_PER_DAY * 4 - 5) {
        w.resources.food = 500;
        w.step();
    }
    assert_eq!(count(&w, Tile::Tree), 0, "all felled in the first year");
    for i in 0..w.dwarves.len() {
        w.set_job(i, Job::Idle);
    }
    for _ in 0..10 {
        w.step();
    }
    assert_eq!((w.season, w.year), (Season::Spring, 2));
    assert!(count(&w, Tile::Tree) >= 5);
    let seen = reachable_from(&w, 19, 4);
    for y in 0..MAP_H {
        for x in 0..MAP_W {
            assert!(!w.get(x, y).walkable() || seen[y * MAP_W + x], "({x},{y}) is cut off");
        }
    }
}

#[test]
fn a_miner_walks_a_tile_a_tick_and_says_what_it_is_doing() {
    let mut w = World::new(8);
    w.set_job(0, Job::Mining);
    w.step();
    w.step();
    w.step();
    assert_eq!(w.dwarves[0].doing(), "Waiting for dig orders");
    w.dwarves[0].x = 20;
    w.dwarves[0].y = 11;
    w.designate_mine(21, 20);
    for _ in 0..8 {
        w.step();
    }
    assert_eq!((w.dwarves[0].y, w.dwarves[0].doing().as_str()), (19, "Walking to the dig"));
    for _ in 0..4 {
        w.step();
    }
    assert_eq!(w.get(21, 20), Tile::Floor, "dug at once on arrival");
}

#[test]
fn goals_are_met_in_order_and_saved() {
    let mut w = World::new(8);
    assert_eq!(w.goal(), Some(&GOALS[0]));
    w.resources.metal = 9; // a later goal's condition doesn't skip ahead
    w.step();
    assert_eq!(w.goals_met(), 0);
    w.set_job(0, Job::Mining);
    w.step();
    assert_eq!(w.goals_met(), 1);
    assert!(w.messages().iter().any(|m| m.starts_with("Goal met!")));
    for y in 18..25 {
        w.designate_mine(21, y);
    }
    for _ in 0..200 {
        w.resources.food = 100;
        w.step();
    }
    assert_eq!(w.goals_met(), 2);
    let s: Saved = serde_json::from_str(&serde_json::to_string(&w.to_saved()).unwrap()).unwrap();
    assert_eq!(World::from_saved(&s).unwrap(), w);
}

#[test]
fn saves_from_before_goals_still_load() {
    let mut v = serde_json::to_value(World::new(8).to_saved()).unwrap();
    let o = v.as_object_mut().unwrap();
    for k in ["goals_met", "dug", "best"] {
        assert!(o.remove(k).is_some());
    }
    for d in o["dwarves"].as_array_mut().unwrap() {
        d.as_object_mut().unwrap().remove("progress");
    }
    let s: Saved = serde_json::from_value(v).unwrap();
    assert_eq!(World::from_saved(&s).unwrap().goals_met(), 0);
}

#[test]
fn dismantle_clears_what_was_built_and_nothing_else() {
    let mut w = World::new(8);
    assert!(w.dismantle(34, 8), "the anvil");
    assert_eq!(w.get(34, 8), Tile::Floor);
    assert!(w.dismantle(31, 7), "a wall");
    assert!(!w.dismantle(20, 20) && !w.dismantle(0, 10) && !w.dismantle(MAP_W, 0) && !w.dismantle(12, 14));
}

#[test]
fn an_untouched_fortress_lasts_its_first_year() {
    for seed in 1..=8 {
        let mut w = World::new(seed);
        for _ in 0..(DAYS_PER_SEASON as u32 * TICKS_PER_DAY * 4) {
            w.step();
        }
        assert_eq!(w.dwarves.len(), 7, "seed {seed}, food {}", w.resources.food);
    }
}

/// Run with full stores until a story comes up.
fn until_tale(w: &mut World) {
    for _ in 0..2_000 {
        if w.tale().is_some() {
            return;
        }
        w.resources.food = w.resources.food.max(500);
        w.step();
    }
    panic!("no story in 200 days");
}

#[test]
fn every_story_comes_once_and_both_answers_work() {
    for choice in 0..2 {
        let mut w = World::new(5 + choice as u32);
        let mut titles = std::collections::HashSet::new();
        for _ in 0..12 {
            until_tale(&mut w);
            let (t, a, b) = w.tale().unwrap();
            assert!(titles.insert(t.title), "{} came twice", t.title);
            assert_ne!(a, b);
            w.resources.stone = 50;
            w.resources.drinks = 50;
            assert!(w.can_answer(0) && w.can_answer(1));
            let n = w.chapters().len();
            let said = w.answer(choice).unwrap();
            assert!(said.ends_with('.') && !said.contains('{') && said.len() <= 240, "{said}");
            assert_eq!(w.chapters().back().unwrap().text, said);
            assert!(w.chapters().len() > n || n == 60);
            assert!(w.tale().is_none() && w.answer(choice).is_none());
            check_invariants(&w);
        }
        assert_eq!(w.cat.is_some(), choice == 0, "the cat stays if it may");
        let back = World::from_saved(&w.to_saved()).unwrap();
        assert_eq!(back, w);
    }
}

#[test]
fn a_story_nobody_answers_ends_by_itself() {
    let mut w = World::new(77);
    until_tale(&mut w);
    assert_eq!(w.chapters().len(), 1);
    let first = w.tale().unwrap().0.title;
    for _ in 0..300 {
        w.resources.food = 500;
        w.step();
    }
    assert_ne!(w.tale().map(|t| t.0.title), Some(first));
    assert!(w.chapters().len() >= 2);
}

#[test]
fn an_answer_you_cannot_pay_for_costs_nothing() {
    let mut w = World::new(3);
    for _ in 0..12 {
        until_tale(&mut w);
        let before = Resources { stone: 0, wood: 0, food: 0, ore: 0, metal: 0, drinks: 0, gems: 0 };
        w.resources = before;
        w.answer(0);
        let r = w.resources;
        assert!([r.stone, r.wood, r.food, r.ore, r.metal, r.drinks].iter().all(|v| *v < 100), "{r:?}");
        for d in w.dwarves.iter_mut() {
            (d.hunger, d.health) = (0, 100);
        }
    }
}

#[test]
fn the_dead_are_remembered_with_what_they_did() {
    let mut w = World::new(9);
    w.set_job(0, Job::Mining);
    w.designate_mine(21, 20);
    for _ in 0..200 {
        w.step();
    }
    assert_eq!(w.dwarves[0].story(), "Has dug 1 tile.");
    w.dwarves[0].known_for = "knocking back".into();
    w.dwarves[0].health = 0;
    let name = w.dwarves[0].name();
    w.step();
    let last = w.chapters().back().unwrap();
    assert_eq!(last.text, format!("{name} starved. Has dug 1 tile. Known for knocking back."));
}

#[test]
fn a_fortress_from_before_the_stories_still_opens() {
    let mut w = World::new(4);
    for _ in 0..700 {
        w.step();
    }
    let mut v = serde_json::to_value(w.to_saved()).unwrap();
    for k in ["title", "chapters", "tale", "told", "quiet_days", "cat"] {
        v.as_object_mut().unwrap().remove(k);
    }
    for d in v["dwarves"].as_array_mut().unwrap() {
        for k in ["dug", "felled", "known_for"] {
            d.as_object_mut().unwrap().remove(k);
        }
    }
    let mut old = World::from_saved(&serde_json::from_value::<Saved>(v.clone()).unwrap()).unwrap();
    assert_eq!((old.tick, old.name(), old.chapters().len()), (w.tick, "Coppergate".into(), 1));
    until_tale(&mut old);
    // Nonsense in the story is left out, and the fortress still opens.
    v["cat"] = serde_json::json!([200, 200]);
    v["tale"] = serde_json::json!({"id": 99, "who": 1, "other": 250});
    v["chapters"] = serde_json::json!([{"year": 1, "season": "Spring", "text": "x".repeat(5000)}]);
    let odd = World::from_saved(&serde_json::from_value::<Saved>(v).unwrap()).unwrap();
    assert!(odd.cat.is_none() && odd.tale().is_none() && odd.chapters().len() == 1);
}

#[test]
fn the_chronicle_keeps_the_founding() {
    let mut w = World::new(8);
    for _ in 0..90 {
        until_tale(&mut w);
        w.answer(1);
    }
    assert_eq!(w.chapters().len(), 60);
    assert!(w.chapters()[0].text.contains(&w.name()));
    assert!(serde_json::to_string(&w.to_saved()).unwrap().len() < 24_000);
}
