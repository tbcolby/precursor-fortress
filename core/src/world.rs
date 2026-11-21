//! The fortress simulation. Time advances only through [`World::step`], one
//! tick at a time, so a stopped pump means a stopped game.
//!
//! Numbers: resources are `u32`, change only through [`gain`] / [`spend`]
//! (saturating, capped at [`RES_CAP`]); every dwarf stat is a `u8` changed with
//! saturating or clamped arithmetic. Randomness is a small xorshift generator
//! seeded from the hardware TRNG by the shell and stored in the save, so
//! tests and replays are deterministic.

use crate::tile::Tile;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const MAP_W: usize = 40;
pub const MAP_H: usize = 30;
/// No resource ever exceeds this.
pub const RES_CAP: u32 = 99_999;
pub const MAX_DWARVES: usize = 12;
pub const TICKS_PER_DAY: u32 = 10;
pub const DAYS_PER_SEASON: u8 = 30;
pub const MAX_MESSAGES: usize = 50;
pub const SAVE_VERSION: u32 = 1;
/// Highest value of any dwarf stat or skill.
pub const STAT_MAX: u8 = 100;
pub const SKILL_MAX: u8 = 20;

pub const NAMES: [&str; 12] =
    ["Urist", "Bomrek", "Etur", "Kadol", "Aban", "Doren", "Litast", "Mosus", "Zasit", "Ingiz", "Olin", "Thob"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    Idle,
    Mining,
    Farming,
    Woodcutting,
}

impl Job {
    pub const ALL: [Job; 4] = [Job::Idle, Job::Mining, Job::Farming, Job::Woodcutting];

    pub fn name(self) -> &'static str {
        match self {
            Job::Idle => "Idle",
            Job::Mining => "Mining",
            Job::Farming => "Farming",
            Job::Woodcutting => "Woodcutting",
        }
    }
}

/// What a dwarf is doing right now. Needs interrupt the assigned job and
/// then hand control back to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    Working,
    /// Cycles of eating left.
    Eating(u8),
    Sleeping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dwarf {
    /// Index into [`NAMES`] (wrapped).
    pub name: u8,
    pub x: u8,
    pub y: u8,
    /// The job the player assigned. Never overwritten by needs.
    pub job: Job,
    pub activity: Activity,
    pub happiness: u8,
    pub hunger: u8,
    pub energy: u8,
    pub health: u8,
    pub skill_mining: u8,
    pub skill_farming: u8,
    pub skill_cutting: u8,
}

impl Dwarf {
    pub fn name(&self) -> &'static str { NAMES[self.name as usize % NAMES.len()] }

    pub fn doing(&self) -> &'static str {
        match self.activity {
            Activity::Working => self.job.name(),
            Activity::Eating(_) => "Eating",
            Activity::Sleeping => "Sleeping",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resources {
    pub stone: u32,
    pub wood: u32,
    pub food: u32,
    pub ore: u32,
    pub metal: u32,
    pub drinks: u32,
}

impl Resources {
    pub fn new() -> Self { Self { stone: 30, wood: 20, food: 50, ore: 0, metal: 0, drinks: 20 } }
}

impl Default for Resources {
    fn default() -> Self { Self::new() }
}

/// Add `n` to a resource, saturating at [`RES_CAP`].
pub fn gain(slot: &mut u32, n: u32) { *slot = slot.saturating_add(n).min(RES_CAP); }

/// Remove `n` if there is enough. Returns whether it did.
pub fn spend(slot: &mut u32, n: u32) -> bool {
    if *slot >= n {
        *slot -= n;
        true
    } else {
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Winter,
            Season::Winter => Season::Spring,
        }
    }
}

/// What it costs to build a tile: (resource name, amount). `None` = can't be built.
pub fn build_cost(tile: Tile) -> Option<(&'static str, u32)> {
    Some(match tile {
        Tile::Bed | Tile::Table | Tile::Chair => ("wood", 3),
        Tile::Barrel | Tile::Door => ("wood", 2),
        Tile::Wall => ("stone", 3),
        Tile::Anvil => ("metal", 5),
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// Not bare floor.
    NotBuildable,
    /// A dwarf is standing there.
    Occupied,
    /// That tile can't be built.
    Unsupported,
    Unaffordable,
    OutOfMap,
}

impl BuildError {
    pub fn text(self) -> &'static str {
        match self {
            BuildError::NotBuildable => "Needs bare floor",
            BuildError::Occupied => "A dwarf is in the way",
            BuildError::Unsupported => "Can't build that",
            BuildError::Unaffordable => "Not enough materials",
            BuildError::OutOfMap => "Outside the map",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Designation {
    Marked,
    Unmarked,
    /// Not rock or ore.
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    NewerVersion(u32),
    Corrupt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub version: u32,
    /// MAP_W * MAP_H tile glyphs, row by row.
    pub map: String,
    /// Indices of tiles marked for digging.
    pub marks: Vec<u16>,
    pub dwarves: Vec<Dwarf>,
    pub resources: Resources,
    pub year: u16,
    pub season: Season,
    pub day: u8,
    pub tick: u32,
    pub messages: Vec<String>,
    pub rng: u32,
    pub arrivals: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    map: Vec<Tile>,
    marks: Vec<bool>,
    pub dwarves: Vec<Dwarf>,
    pub resources: Resources,
    pub year: u16,
    pub season: Season,
    pub day: u8,
    pub tick: u32,
    messages: VecDeque<String>,
    rng: u32,
    /// Dwarves that have ever lived here; picks the next name.
    arrivals: u8,
}

fn idx(x: usize, y: usize) -> usize { y * MAP_W + x }

impl World {
    /// A new fortress. `seed` should come from the TRNG.
    pub fn new(seed: u32) -> Self {
        let s = seed ^ 0x9E37_79B9;
        let mut w = World {
            map: vec![Tile::Rock; MAP_W * MAP_H],
            marks: vec![false; MAP_W * MAP_H],
            dwarves: Vec::new(),
            resources: Resources::new(),
            year: 1,
            season: Season::Spring,
            day: 1,
            tick: 0,
            messages: VecDeque::new(),
            rng: if s == 0 { 1 } else { s },
            arrivals: 0,
        };
        for _ in 0..8 {
            w.rand();
        }
        w.generate_map();
        w.spawn_dwarves();
        w.add_message("The fortress is founded!");
        w
    }

    // ---- randomness ----

    fn rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }

    /// Uniform-enough value in `0..n` (multiply-shift; the bias is below 2^-32 per
    /// outcome, irrelevant for a game).
    fn below(&mut self, n: u32) -> u32 { ((self.rand() as u64 * n as u64) >> 32) as u32 }

    // ---- map access ----

    pub fn get(&self, x: usize, y: usize) -> Tile {
        if x < MAP_W && y < MAP_H {
            self.map[idx(x, y)]
        } else {
            Tile::Wall
        }
    }

    pub fn is_marked(&self, x: usize, y: usize) -> bool { x < MAP_W && y < MAP_H && self.marks[idx(x, y)] }

    pub fn dwarf_at(&self, x: usize, y: usize) -> Option<usize> {
        self.dwarves.iter().position(|d| d.x as usize == x && d.y as usize == y)
    }

    fn set(&mut self, x: usize, y: usize, t: Tile) {
        if x < MAP_W && y < MAP_H {
            self.map[idx(x, y)] = t;
        }
    }

    /// Walled room: walls on the ring around `x0..=x1, y0..=y1`, floor inside.
    fn room(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        for x in x0 - 1..=x1 + 1 {
            for y in y0 - 1..=y1 + 1 {
                let edge = x < x0 || x > x1 || y < y0 || y > y1;
                self.set(x, y, if edge { Tile::Wall } else { Tile::Floor });
            }
        }
    }

    fn line(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, t: Tile) {
        for x in x0..=x1 {
            for y in y0..=y1 {
                self.set(x, y, t);
            }
        }
    }

    fn generate_map(&mut self) {
        // Surface: grass and trees, a pond.
        for x in 0..MAP_W {
            for y in 0..5 {
                let t = if self.below(10) < 3 { Tile::Tree } else { Tile::Grass };
                self.set(x, y, t);
            }
        }
        self.line(0, 3, 5, 3, Tile::Water);
        // Keep the way down to the entrance clear.
        self.line(19, 2, 20, 4, Tile::Grass);

        // Main hall with doors on every side that has something behind it.
        self.room(11, 7, 28, 9);
        self.line(19, 5, 20, 5, Tile::Floor); // entrance passage
        self.set(19, 6, Tile::Door);
        self.set(20, 6, Tile::Door);
        self.set(19, 10, Tile::Door);
        self.set(20, 10, Tile::Door);
        self.set(10, 8, Tile::Door);
        self.set(29, 8, Tile::Door);
        for x in [14usize, 18, 22] {
            self.set(x, 7, Tile::Table);
            self.set(x, 8, Tile::Chair);
        }

        // Bedroom wing on the left, reached by a corridor down x = 8.
        self.line(8, 8, 9, 8, Tile::Floor);
        self.line(8, 8, 8, 18, Tile::Floor);
        for (i, cy) in [8usize, 13, 18].into_iter().enumerate() {
            let _ = i;
            self.room(2, cy - 1, 6, cy + 1);
            self.set(7, cy, Tile::Door);
            self.set(3, cy, Tile::Bed);
        }

        // Workshop on the right.
        self.set(30, 8, Tile::Floor);
        self.room(32, 7, 37, 9);
        self.set(31, 8, Tile::Door);
        self.set(34, 8, Tile::Anvil);
        self.set(36, 8, Tile::Barrel);

        // Corridor under the hall, farm and storage hanging off it.
        self.line(11, 11, 25, 11, Tile::Floor);
        self.room(11, 13, 18, 15);
        self.set(15, 12, Tile::Door);
        for x in 11..=18 {
            for y in 13..=15 {
                self.set(x, y, Tile::Farm);
            }
        }
        for x in [12usize, 14, 16] {
            self.set(x, 14, Tile::Crop);
        }
        self.room(22, 13, 28, 15);
        self.set(25, 12, Tile::Door);
        self.set(23, 14, Tile::Barrel);
        self.set(27, 14, Tile::Barrel);

        // Mine shaft down x = 20 with a cross tunnel.
        self.line(20, 11, 20, 26, Tile::Floor);
        self.line(14, 22, 26, 22, Tile::Floor);

        // Ore: some next to the tunnels, the rest scattered in the deep rock.
        for (x, y) in [(13usize, 22usize), (27, 22), (20, 27), (19, 24)] {
            self.set(x, y, Tile::Ore);
        }
        for _ in 0..14 {
            let x = 1 + self.below(MAP_W as u32 - 2) as usize;
            let y = 17 + self.below(MAP_H as u32 - 18) as usize;
            if self.get(x, y) == Tile::Rock {
                self.set(x, y, Tile::Ore);
            }
        }
    }

    fn spawn_dwarves(&mut self) {
        let spots = [(12usize, 8usize), (16, 8), (24, 8), (4, 8), (4, 13), (33, 8), (12, 14)];
        let jobs = [Job::Idle, Job::Idle, Job::Idle, Job::Idle, Job::Idle, Job::Idle, Job::Farming];
        for (i, (x, y)) in spots.into_iter().enumerate() {
            let d = self.new_dwarf(x, y, jobs[i]);
            self.dwarves.push(d);
        }
    }

    fn new_dwarf(&mut self, x: usize, y: usize, job: Job) -> Dwarf {
        let name = self.arrivals;
        self.arrivals = self.arrivals.wrapping_add(1);
        Dwarf {
            name,
            x: x as u8,
            y: y as u8,
            job,
            activity: Activity::Working,
            happiness: 70 + self.below(30) as u8,
            hunger: 20 + self.below(30) as u8,
            energy: 50 + self.below(50) as u8,
            health: STAT_MAX,
            skill_mining: 1 + self.below(6) as u8,
            skill_farming: 1 + self.below(6) as u8,
            skill_cutting: 1 + self.below(6) as u8,
        }
    }

    // ---- messages ----

    pub fn add_message(&mut self, msg: &str) {
        self.messages.push_back(msg.to_string());
        while self.messages.len() > MAX_MESSAGES {
            self.messages.pop_front();
        }
    }

    pub fn messages(&self) -> &VecDeque<String> { &self.messages }

    pub fn is_over(&self) -> bool { self.dwarves.is_empty() }

    // ---- pathing ----

    /// First step toward the nearest tile satisfying `goal`, breadth-first over
    /// walkable tiles. `Some(start)` if already there; `None` if unreachable.
    fn next_step(&self, sx: usize, sy: usize, goal: &dyn Fn(&World, usize, usize) -> bool) -> Option<(usize, usize)> {
        if goal(self, sx, sy) {
            return Some((sx, sy));
        }
        let start = idx(sx, sy);
        let mut prev = vec![u16::MAX; MAP_W * MAP_H];
        prev[start] = start as u16;
        let mut q = VecDeque::new();
        q.push_back((sx, sy));
        while let Some((x, y)) = q.pop_front() {
            let mut nbrs = [(x + 1, y), (x, y + 1), (usize::MAX, y), (x, usize::MAX)];
            if x > 0 {
                nbrs[2] = (x - 1, y);
            }
            if y > 0 {
                nbrs[3] = (x, y - 1);
            }
            for (nx, ny) in nbrs {
                if nx >= MAP_W || ny >= MAP_H || prev[idx(nx, ny)] != u16::MAX || !self.get(nx, ny).walkable() {
                    continue;
                }
                prev[idx(nx, ny)] = idx(x, y) as u16;
                if goal(self, nx, ny) {
                    // Walk back to the first step.
                    let mut cur = idx(nx, ny);
                    while prev[cur] as usize != start {
                        cur = prev[cur] as usize;
                    }
                    return Some((cur % MAP_W, cur / MAP_W));
                }
                q.push_back((nx, ny));
            }
        }
        None
    }

    /// 4-neighbours of (x, y) inside the map.
    fn neighbours(x: usize, y: usize) -> impl Iterator<Item = (usize, usize)> {
        let mut v = Vec::with_capacity(4);
        if x > 0 {
            v.push((x - 1, y));
        }
        if y > 0 {
            v.push((x, y - 1));
        }
        if x + 1 < MAP_W {
            v.push((x + 1, y));
        }
        if y + 1 < MAP_H {
            v.push((x, y + 1));
        }
        v.into_iter()
    }

    fn next_to(&self, x: usize, y: usize, pred: impl Fn(&World, usize, usize) -> bool) -> Option<(usize, usize)> {
        World::neighbours(x, y).find(|&(nx, ny)| pred(self, nx, ny))
    }

    // ---- the tick ----

    pub fn step(&mut self) {
        if self.is_over() {
            return;
        }
        self.tick = self.tick.saturating_add(1);
        if self.tick % TICKS_PER_DAY == 0 {
            self.advance_day();
        }
        for i in 0..self.dwarves.len() {
            self.tick_dwarf(i);
        }
        // Remove the dead.
        let mut k = 0;
        while k < self.dwarves.len() {
            if self.dwarves[k].health == 0 {
                let d = self.dwarves.remove(k);
                self.add_message(&format!("{} has starved.", d.name()));
            } else {
                k += 1;
            }
        }
        if self.is_over() {
            self.add_message("The last dwarf is dead. The fortress has fallen.");
            return;
        }
        if self.tick % 20 == 0 {
            self.resources.food = self.resources.food.saturating_sub(1);
        }
        if self.tick % 30 == 0 {
            self.resources.drinks = self.resources.drinks.saturating_sub(1);
        }
        if self.tick % 50 == 0 {
            self.random_event();
        }
    }

    fn advance_day(&mut self) {
        self.day += 1;
        if self.day <= DAYS_PER_SEASON {
            return;
        }
        self.day = 1;
        self.season = self.season.next();
        if self.season == Season::Spring {
            self.year = self.year.saturating_add(1);
            self.add_message(&format!("Year {} begins!", self.year));
        }
        self.add_message(&format!("{} has arrived.", self.season.name()));
        match self.season {
            Season::Autumn => {
                let mut n = 0u32;
                for t in self.map.iter_mut() {
                    if *t == Tile::Crop {
                        *t = Tile::Farm;
                        n += 1;
                    }
                }
                if n > 0 {
                    gain(&mut self.resources.food, n * 5);
                    self.add_message(&format!("Harvest! +{} food.", n * 5));
                }
            }
            Season::Spring => {
                let farmers = self.dwarves.iter().filter(|d| d.job == Job::Farming).count();
                let capacity = 6 + 2 * farmers;
                let mut planted = 0;
                for t in self.map.iter_mut() {
                    if *t == Tile::Farm && planted < capacity {
                        *t = Tile::Crop;
                        planted += 1;
                    }
                }
                if planted > 0 {
                    self.add_message(&format!("{planted} crops planted."));
                }
            }
            _ => {}
        }
    }

    fn tick_dwarf(&mut self, i: usize) {
        let food = self.resources.food;
        let tick = self.tick;
        // Needs, every 5 ticks.
        if tick % 5 == 0 {
            let d = &mut self.dwarves[i];
            d.hunger = d.hunger.saturating_add(3).min(STAT_MAX);
            d.energy = d.energy.saturating_sub(2);
            if d.hunger >= STAT_MAX && food == 0 {
                d.health = d.health.saturating_sub(5);
            } else if d.hunger < 80 && d.health < STAT_MAX {
                d.health += 1;
            }
            if d.activity == Activity::Working {
                if d.hunger > 80 && food > 0 {
                    d.hunger = d.hunger.saturating_sub(40);
                    d.activity = Activity::Eating(2);
                    self.resources.food -= 1;
                } else if d.energy < 20 {
                    d.activity = Activity::Sleeping;
                }
            }
        }
        // Happiness every tick.
        {
            let drinks = self.resources.drinks > 0;
            let d = &mut self.dwarves[i];
            if d.hunger > 70 || d.energy < 30 {
                d.happiness = d.happiness.saturating_sub(1);
            }
            if d.hunger < 30 && d.energy > 50 && (drinks || tick % 2 == 0) {
                d.happiness = d.happiness.saturating_add(1).min(STAT_MAX);
            }
        }
        // Actions, every 3 ticks.
        if tick % 3 != 0 {
            return;
        }
        match self.dwarves[i].activity {
            Activity::Eating(n) => {
                let d = &mut self.dwarves[i];
                d.hunger = d.hunger.saturating_sub(10);
                d.activity = if n <= 1 { Activity::Working } else { Activity::Eating(n - 1) };
            }
            Activity::Sleeping => {
                let d = &mut self.dwarves[i];
                d.energy = d.energy.saturating_add(10).min(STAT_MAX);
                if d.energy > 80 {
                    d.activity = Activity::Working;
                }
            }
            Activity::Working => match self.dwarves[i].job {
                Job::Idle => self.wander(i),
                Job::Mining => self.work_mining(i),
                Job::Farming => self.work_farming(i),
                Job::Woodcutting => self.work_cutting(i),
            },
        }
    }

    fn wander(&mut self, i: usize) {
        let dx = self.below(3) as isize - 1;
        let dy = self.below(3) as isize - 1;
        let (x, y) = (self.dwarves[i].x as isize + dx, self.dwarves[i].y as isize + dy);
        if x >= 0 && y >= 0 && (x as usize) < MAP_W && (y as usize) < MAP_H && self.get(x as usize, y as usize).walkable() {
            self.dwarves[i].x = x as u8;
            self.dwarves[i].y = y as u8;
        }
    }

    fn move_to(&mut self, i: usize, (x, y): (usize, usize)) {
        self.dwarves[i].x = x as u8;
        self.dwarves[i].y = y as u8;
    }

    fn work_mining(&mut self, i: usize) {
        let (x, y) = (self.dwarves[i].x as usize, self.dwarves[i].y as usize);
        let goal = |w: &World, gx: usize, gy: usize| w.next_to(gx, gy, |w, nx, ny| w.is_marked(nx, ny)).is_some();
        match self.next_step(x, y, &goal) {
            Some(step) if step != (x, y) => self.move_to(i, step),
            Some(_) => {
                if let Some((tx, ty)) = self.next_to(x, y, |w, nx, ny| w.is_marked(nx, ny)) {
                    self.dig(i, tx, ty);
                }
            }
            None => self.wander(i),
        }
    }

    fn dig(&mut self, i: usize, tx: usize, ty: usize) {
        self.marks[idx(tx, ty)] = false;
        let t = self.get(tx, ty);
        if !t.diggable() {
            return;
        }
        self.set(tx, ty, Tile::Floor);
        gain(&mut self.resources.stone, 2);
        if t == Tile::Ore {
            gain(&mut self.resources.ore, 3);
        }
        // Ore turns up in ordinary rock now and then.
        let skill = self.dwarves[i].skill_mining;
        if t == Tile::Rock && self.below(10) < 2 {
            gain(&mut self.resources.ore, 1);
        }
        if self.below(10) == 0 {
            self.dwarves[i].skill_mining = skill.saturating_add(1).min(SKILL_MAX);
        }
    }

    fn work_farming(&mut self, i: usize) {
        let (x, y) = (self.dwarves[i].x as usize, self.dwarves[i].y as usize);
        let goal = |w: &World, gx: usize, gy: usize| matches!(w.get(gx, gy), Tile::Farm | Tile::Crop);
        match self.next_step(x, y, &goal) {
            Some(step) if step != (x, y) => self.move_to(i, step),
            Some(_) => {
                // Tending crops: winter is fallow.
                if self.season != Season::Winter {
                    let skill = self.dwarves[i].skill_farming;
                    gain(&mut self.resources.food, 1 + skill as u32 / 5);
                    if self.below(10) == 0 {
                        self.dwarves[i].skill_farming = skill.saturating_add(1).min(SKILL_MAX);
                    }
                }
            }
            None => self.wander(i),
        }
    }

    fn work_cutting(&mut self, i: usize) {
        let (x, y) = (self.dwarves[i].x as usize, self.dwarves[i].y as usize);
        let goal = |w: &World, gx: usize, gy: usize| w.next_to(gx, gy, |w, nx, ny| w.get(nx, ny) == Tile::Tree).is_some();
        match self.next_step(x, y, &goal) {
            Some(step) if step != (x, y) => self.move_to(i, step),
            Some(_) => {
                if let Some((tx, ty)) = self.next_to(x, y, |w, nx, ny| w.get(nx, ny) == Tile::Tree) {
                    self.set(tx, ty, Tile::Grass);
                    let skill = self.dwarves[i].skill_cutting;
                    gain(&mut self.resources.wood, 3 + skill as u32 / 5);
                    if self.below(10) == 0 {
                        self.dwarves[i].skill_cutting = skill.saturating_add(1).min(SKILL_MAX);
                    }
                }
            }
            None => self.wander(i),
        }
    }

    fn random_event(&mut self) {
        match self.below(10) {
            0 => {
                self.add_message("A caravan has arrived! +10 food, +5 wood.");
                gain(&mut self.resources.food, 10);
                gain(&mut self.resources.wood, 5);
            }
            1 => {
                if let Some(i) = (0..self.dwarves.len()).min_by_key(|&i| self.dwarves[i].happiness) {
                    let d = &mut self.dwarves[i];
                    d.happiness = d.happiness.saturating_sub(20);
                    let n = d.name();
                    self.add_message(&format!("{n} has thrown a tantrum!"));
                }
            }
            2 => {
                self.add_message("Ore discovered! +3 ore.");
                gain(&mut self.resources.ore, 3);
            }
            3 => self.migrant(),
            _ => {}
        }
    }

    pub fn bed_count(&self) -> usize { self.map.iter().filter(|t| **t == Tile::Bed).count() }

    fn migrant(&mut self) {
        if self.dwarves.len() >= MAX_DWARVES || self.bed_count() <= self.dwarves.len() {
            self.add_message("A migrant looked in, but there is no spare bed.");
            return;
        }
        // First free walkable floor tile in the hall.
        let spot = (11..=28usize)
            .flat_map(|x| (7..=9usize).map(move |y| (x, y)))
            .find(|&(x, y)| self.get(x, y) == Tile::Floor && self.dwarf_at(x, y).is_none());
        if let Some((x, y)) = spot {
            let d = self.new_dwarf(x, y, Job::Idle);
            let n = d.name();
            self.dwarves.push(d);
            self.add_message(&format!("{n} has joined the fortress."));
        }
    }

    // ---- player actions ----

    /// Mark (or unmark) rock or ore for digging.
    pub fn designate_mine(&mut self, x: usize, y: usize) -> Designation {
        if x >= MAP_W || y >= MAP_H || !self.get(x, y).diggable() {
            return Designation::Invalid;
        }
        let m = &mut self.marks[idx(x, y)];
        *m = !*m;
        if *m {
            Designation::Marked
        } else {
            Designation::Unmarked
        }
    }

    pub fn marked_count(&self) -> usize { self.marks.iter().filter(|m| **m).count() }

    pub fn build(&mut self, x: usize, y: usize, tile: Tile) -> Result<(), BuildError> {
        if x >= MAP_W || y >= MAP_H {
            return Err(BuildError::OutOfMap);
        }
        let Some((res, n)) = build_cost(tile) else { return Err(BuildError::Unsupported) };
        if !self.get(x, y).buildable() {
            return Err(BuildError::NotBuildable);
        }
        if !tile.walkable() && self.dwarf_at(x, y).is_some() {
            return Err(BuildError::Occupied);
        }
        let slot = match res {
            "wood" => &mut self.resources.wood,
            "stone" => &mut self.resources.stone,
            _ => &mut self.resources.metal,
        };
        if !spend(slot, n) {
            return Err(BuildError::Unaffordable);
        }
        self.set(x, y, tile);
        self.add_message(&format!("{} built at ({},{}).", tile.name(), x, y));
        Ok(())
    }

    pub fn set_job(&mut self, dwarf: usize, job: Job) {
        if let Some(d) = self.dwarves.get_mut(dwarf) {
            d.job = job;
            let n = d.name();
            self.add_message(&format!("{} assigned to {}.", n, job.name()));
        }
    }

    pub fn smelt_ore(&mut self) -> bool {
        if spend(&mut self.resources.ore, 3) {
            gain(&mut self.resources.metal, 2);
            self.add_message("Ore smelted into metal bars.");
            true
        } else {
            false
        }
    }

    pub fn brew_drinks(&mut self) -> bool {
        if spend(&mut self.resources.food, 5) {
            gain(&mut self.resources.drinks, 8);
            self.add_message("Food brewed into drinks.");
            true
        } else {
            false
        }
    }

    pub fn fortress_score(&self) -> u32 {
        let count = |f: &dyn Fn(Tile) -> bool| self.map.iter().filter(|t| f(**t)).count() as u64;
        let rooms = count(&|t| t == Tile::Floor);
        let furniture = count(&|t| matches!(t, Tile::Bed | Tile::Table | Tile::Chair | Tile::Anvil | Tile::Barrel));
        let r = &self.resources;
        let wealth = r.stone as u64 + r.wood as u64 * 2 + r.metal as u64 * 5 + r.food as u64;
        let happiness: u64 = self.dwarves.iter().map(|d| d.happiness as u64).sum();
        (rooms * 2 + furniture * 10 + wealth + happiness).min(u32::MAX as u64) as u32
    }

    // ---- save / restore ----

    pub fn to_saved(&self) -> Saved {
        Saved {
            version: SAVE_VERSION,
            map: self.map.iter().map(|t| t.glyph()).collect(),
            marks: self.marks.iter().enumerate().filter(|(_, m)| **m).map(|(i, _)| i as u16).collect(),
            dwarves: self.dwarves.clone(),
            resources: self.resources,
            year: self.year,
            season: self.season,
            day: self.day,
            tick: self.tick,
            messages: self.messages.iter().cloned().collect(),
            rng: self.rng,
            arrivals: self.arrivals,
        }
    }

    /// Validate and load. Anything out of range is `Corrupt`; nothing is clamped
    /// silently except messages beyond the cap.
    pub fn from_saved(s: &Saved) -> Result<World, LoadError> {
        if s.version > SAVE_VERSION {
            return Err(LoadError::NewerVersion(s.version));
        }
        let bad = LoadError::Corrupt;
        if s.map.chars().count() != MAP_W * MAP_H || s.rng == 0 || s.day == 0 || s.day > DAYS_PER_SEASON {
            return Err(bad);
        }
        let map: Option<Vec<Tile>> = s.map.chars().map(Tile::from_glyph).collect();
        let map = map.ok_or(LoadError::Corrupt)?;
        let mut marks = vec![false; MAP_W * MAP_H];
        for &m in &s.marks {
            let m = m as usize;
            if m >= marks.len() || !map[m].diggable() {
                return Err(bad);
            }
            marks[m] = true;
        }
        let r = &s.resources;
        if [r.stone, r.wood, r.food, r.ore, r.metal, r.drinks].iter().any(|v| *v > RES_CAP) {
            return Err(bad);
        }
        if s.dwarves.len() > MAX_DWARVES {
            return Err(bad);
        }
        for d in &s.dwarves {
            let stats = [d.happiness, d.hunger, d.energy, d.health];
            let skills = [d.skill_mining, d.skill_farming, d.skill_cutting];
            let x = d.x as usize;
            let y = d.y as usize;
            if x >= MAP_W
                || y >= MAP_H
                || !map[idx(x, y)].walkable()
                || stats.iter().any(|v| *v > STAT_MAX)
                || skills.iter().any(|v| *v > SKILL_MAX)
                || d.health == 0
            {
                return Err(bad);
            }
        }
        Ok(World {
            map,
            marks,
            dwarves: s.dwarves.clone(),
            resources: *r,
            year: s.year,
            season: s.season,
            day: s.day,
            tick: s.tick,
            messages: s.messages.iter().rev().take(MAX_MESSAGES).rev().cloned().collect(),
            rng: s.rng,
            arrivals: s.arrivals,
        })
    }
}

/// Keep `cursor` inside a window of `view` cells over `total`, moving the
/// window `origin` as little as possible.
pub fn scroll_origin(cursor: usize, origin: usize, view: usize, total: usize) -> usize {
    let view = view.max(1);
    let mut o = origin;
    if cursor < o {
        o = cursor;
    } else if cursor >= o + view {
        o = cursor + 1 - view;
    }
    o.min(total.saturating_sub(view))
}
