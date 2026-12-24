//! Trouble: hungry people at the gate, something from below that eats metal, and what helps
//! against both: food, strong doors, traps, spears, and people who learn to fight.
//!
//! Nothing here is told that did not happen. What is written about a fight is counted while it goes
//! on (see [`Fray`]).

use crate::deep::BOTTOM;
use crate::life::apart;
use crate::menace::FROM_YEAR;
use crate::mind::{Want, What, Why, FRIENDS};
use crate::path::step;
use crate::winter::{Harm, GATE};
use crate::work::Good;
use crate::world::{name_of, spend, CELLS, LEVEL, MAX_DWARVES, SKILL_MAX, STAT_MAX};
use crate::{Activity, Errand, Job, Tile, World};
use serde::{Deserialize, Serialize};

/// Who comes. The numbers are in the memories, so new ones go to the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kin {
    /// Hungry people without a home.
    Gleaner = 0,
    /// Comes up from the caves, eats ore and metal, and is warm to the touch.
    Slagback,
}

impl Kin {
    /// `the gleaners`
    pub fn them(self) -> &'static str {
        match self {
            Kin::Gleaner => "the gleaners",
            Kin::Slagback => "the slagback",
        }
    }

    fn of(n: u8) -> Kin { if n == 0 { Kin::Gleaner } else { Kin::Slagback } }

    fn harm(self) -> Harm {
        match self {
            Kin::Gleaner => Harm::Gleaners,
            Kin::Slagback => Harm::Slagback,
        }
    }

    /// Turns of the clock between two steps.
    fn pace(self) -> u32 { if self == Kin::Gleaner { 2 } else { 3 } }
}

/// What they are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    /// At the gate, waiting for an answer.
    Wait,
    In,
    Out,
}

/// One of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foe {
    pub kin: Kin,
    pub at: u16,
    pub health: u8,
    pub aim: Aim,
    /// Leads the others.
    #[serde(default)]
    pub chief: bool,
    /// Food on their back, or metal in its belly.
    #[serde(default)]
    pub load: u8,
    /// After people.
    #[serde(default)]
    pub after: bool,
    #[serde(default)]
    pub route: String,
}

/// What the gleaners ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asking {
    pub want: u16,
    /// Days they will wait.
    pub days: u8,
}

/// What there is between the gleaners and the fortress, and when somebody comes again.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Band {
    /// What they think of the fortress, -100 to 100.
    pub temper: i8,
    pub visits: u8,
    /// The last food they were given: how much, and in which year.
    pub fed: Option<(u16, u16)>,
    /// Days until they come, and until something comes from below. 0: nobody has thought of it yet.
    pub next: u16,
    pub below: u16,
    /// How many leaders they have lost.
    pub lost: u8,
    pub asks: Option<Asking>,
}

/// What has happened since they came in. The line in the chronicle is made of this alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fray {
    pub kin: Kin,
    pub came: u8,
    /// Food or metal that is gone for good.
    #[serde(default)]
    pub took: u16,
    /// Turns since it began.
    #[serde(default)]
    pub turns: u16,
    /// Who has struck a blow, by name, and how many.
    #[serde(default)]
    pub blows: Vec<(u8, u8)>,
    #[serde(default)]
    pub caught: u8,
    #[serde(default)]
    pub broke: u8,
    /// How many of them ran or died.
    #[serde(default)]
    pub ran: u8,
    #[serde(default)]
    pub died: u8,
    /// Who was badly hurt and stayed all the same, and for whom.
    #[serde(default)]
    pub stayed: Vec<(u8, u8)>,
    /// Which level it came from.
    #[serde(default)]
    pub from: u8,
    /// When the metal is gone they go for people, and whether they have.
    #[serde(default)]
    pub hunts: bool,
    #[serde(default)]
    pub hunted: bool,
    /// How it began is in the chronicle already.
    #[serde(default)]
    pub told: bool,
}

/// Leaders of the gleaners, one after another.
const CHIEFS: [&str; 8] = ["Sorrel", "Maddoc", "Wren", "Tamsel", "Old Fitch", "Isa", "Corr", "Brannoch"];

/// Food one of them can carry.
const SACK: u8 = 12;
/// Metal one of the others can eat.
const BELLY: u8 = 8;
/// What a trap does.
const SNAP: u8 = 45;
/// Below this most people run from a fight.
pub const ENOUGH: u8 = 20;
/// After so many turns they have had enough of it, and after so many more they are gone.
const PATIENCE: u16 = 500;
const GONE: u16 = 800;

fn count(n: u32) -> String {
    match n {
        1 => "one".into(),
        2 => "two".into(),
        3 => "three".into(),
        4 => "four".into(),
        5 => "five".into(),
        n => n.to_string(),
    }
}

fn nth(n: u8) -> String {
    match n {
        2 => "second".into(),
        3 => "third".into(),
        4 => "fourth".into(),
        5 => "fifth".into(),
        n if n % 10 == 1 && n % 100 != 11 => format!("{n}st"),
        n if n % 10 == 2 && n % 100 != 12 => format!("{n}nd"),
        n if n % 10 == 3 && n % 100 != 13 => format!("{n}rd"),
        n => format!("{n}th"),
    }
}

/// `Odda`, `Odda and Brum`, `Odda, Brum and Karv`
fn all(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

impl World {
    /// Somebody is inside who should not be.
    pub fn alarm(&self) -> bool { self.foes.iter().any(|f| self.is_trouble(f)) }

    /// Whoever only came to ask, or runs with empty hands, is let go.
    fn is_trouble(&self, f: &Foe) -> bool { self.fray.as_ref().is_some_and(|y| y.kin == f.kin) && (f.aim == Aim::In || (f.aim == Aim::Out && f.load > 0)) }

    pub fn foe_at(&self, i: usize) -> Option<&Foe> { self.foes.iter().find(|f| f.at as usize == i) }

    pub fn chief(&self) -> &'static str { CHIEFS[((self.title.wrapping_mul(40_503) >> 12) as usize + self.band.lost as usize) % CHIEFS.len()] }

    /// Who fights when it comes to it.
    fn guards(&self) -> usize { self.dwarves.iter().filter(|d| d.job == Job::Guarding && d.health >= ENOUGH).count() }

    // ---- who comes, and when ----

    /// Once a day.
    pub(crate) fn who_comes(&mut self) {
        if self.band.next == 0 {
            // Never in the first year, and an old fortress gets some time to prepare.
            let wait = if self.year == 1 { 125u16.saturating_sub(self.today()) } else { 0 };
            self.band.next = wait.max(35) + self.below(40) as u16;
            self.band.below = wait.max(35) + 30 + self.below(60) as u16;
        }
        if let Some(a) = &mut self.band.asks {
            a.days = a.days.saturating_sub(1);
            if a.days == 0 {
                self.turn_away(false);
            }
        }
        self.band.next = self.band.next.saturating_sub(1).max(1);
        self.band.below = self.band.below.saturating_sub(1).max(1);
        if self.they_draw_near() || !self.foes.is_empty() || self.fray.is_some() {
            return;
        }
        if self.band.next == 1 {
            if self.dwarves.len() < 4 || self.trader.is_some() || self.tale().is_some() {
                self.band.next = 5;
            } else {
                self.band.next = if self.year < FROM_YEAR { 100 + self.below(100) as u16 } else { 70 + self.below(60) as u16 };
                self.gleaners();
            }
        } else if self.band.below == 1 {
            self.band.below = 6;
            let now = self.year < FROM_YEAR;
            let worth_it = if now { self.resources.metal + self.resources.ore >= 8 && self.dwarves.len() >= 4 } else { self.dwarves.len() >= 2 };
            if self.has_found_any_cave() && worth_it {
                if !(if now { self.slagbacks(1) } else { self.way_up().is_some() }) {
                    return;
                }
                if !now {
                    self.threaten(Kin::Slagback, self.how_many_come());
                }
                self.band.below = if self.year < FROM_YEAR { 130 + self.below(130) as u16 } else { 65 + self.below(50) as u16 };
            }
        }
    }

    /// Days since the fortress was founded, within the first year.
    fn today(&self) -> u16 { self.season as u16 * crate::DAYS_PER_SEASON as u16 + self.day as u16 }

    fn foe(kin: Kin, at: usize, health: u8, aim: Aim) -> Foe { Foe { kin, at: at as u16, health, aim, chief: false, load: 0, after: false, route: String::new() } }

    fn gleaners(&mut self) {
        let n = 2 + (self.fortress_score() / 2500).min(2) + (self.band.visits / 3).min(1) as u32;
        let spots: Vec<usize> = (0..4 * crate::MAP_W).filter(|&c| self.tile(c) == Tile::Grass && self.who(c).is_none()).collect();
        let mut near = spots;
        near.sort_by_key(|&c| apart(c, GATE));
        for (k, at) in near.into_iter().take(n as usize).enumerate() {
            let mut f = World::foe(Kin::Gleaner, at, 60, Aim::Wait);
            f.chief = k == 0;
            self.foes.push(f);
        }
        if self.foes.is_empty() {
            return;
        }
        self.band.visits = self.band.visits.saturating_add(1);
        let who = self.chief();
        // Whoever was fed when it mattered may bring something back.
        if let Some((food, year)) = self.band.fed.filter(|_| self.band.temper >= 40 && self.below(2) == 0) {
            self.band.fed = None;
            let (cloth, metal) = (4 + self.below(4), 2 + self.below(4));
            self.leave(GATE, Good::Cloth, cloth);
            self.leave(GATE, Good::Metal, metal);
            self.look_again();
            self.foes.iter_mut().for_each(|f| f.aim = Aim::Out);
            self.add_message(&format!("{who} and the gleaners have left something at the gate."));
            let when = if year == self.year { String::new() } else { format!(" in year {year}") };
            self.write_down(format!("{who} and the gleaners came back, and not to ask. They left {cloth} cloth and {metal} metal at the gate, for the {food} food they were given{when}."));
            return;
        }
        let want = (n * 6 + self.food_left() / 8).min(60) as u16;
        self.band.asks = Some(Asking { want, days: 3 });
        self.add_message(&format!("{who} is at the gate with hungry people. Press T."));
    }

    /// Somewhere in a cave that has a way up. A strong door does not count: it can be broken.
    fn way_up(&mut self) -> Option<usize> {
        let deep: Vec<u16> = (LEVEL..CELLS).filter(|&c| matches!(self.tile(c), Tile::Cave | Tile::Road) && self.is_known(c) && c / LEVEL != crate::history::RUIN).map(|c| c as u16).collect();
        let far = |w: &World, c: usize| w.dwarves.iter().all(|d| apart(d.at(), c).is_none_or(|n| n > 8));
        for _ in 0..4 {
            if deep.is_empty() {
                break;
            }
            let c = deep[self.below(deep.len() as u32) as usize] as usize;
            if !far(self, c) {
                continue;
            }
            let mut finder = std::mem::take(&mut self.finder);
            // To where people live, not only to the last stairs.
            let up = finder.route(self.cells(), c, |c| c < LEVEL && matches!(self.tile(c), Tile::Grass | Tile::Store));
            self.finder = finder;
            // One long look a day is enough.
            return up.map(|_| c);
        }
        None
    }

    /// They come up. False if there is no way today.
    pub(crate) fn slagbacks(&mut self, n: u8) -> bool {
        let Some(at) = self.way_up() else { return false };
        let z = (at / LEVEL).min(BOTTOM) as u8;
        let health = 140 + (self.year.min(10) * 8) as u8;
        for k in 0..n {
            self.foes.push(World::foe(Kin::Slagback, at, health - 40 * (k > 0) as u8, Aim::In));
        }
        self.fray = Some(Fray { from: z, hunts: self.year >= FROM_YEAR, ..Fray::new(Kin::Slagback, n) });
        self.add_message(&if n > 1 { format!("{} slagbacks are coming up from level {z}. They smell metal.", capital(&count(n as u32))) } else { format!("A slagback is coming up from level {z}. It smells metal.") });
        true
    }

    /// The gleaners, all of them, and this time they don't ask.
    pub(crate) fn gleaners_break_in(&mut self, n: u8) -> bool {
        let mut near: Vec<usize> = (0..4 * crate::MAP_W).filter(|&c| self.tile(c) == Tile::Grass && self.who(c).is_none()).collect();
        near.sort_by_key(|&c| apart(c, GATE));
        for (k, at) in near.into_iter().take(n as usize).enumerate() {
            let mut f = World::foe(Kin::Gleaner, at, 60, Aim::In);
            f.chief = k == 0;
            self.foes.push(f);
        }
        if self.foes.is_empty() {
            return false;
        }
        self.fray = Some(Fray::new(Kin::Gleaner, self.foes.len() as u8));
        self.add_message(&format!("{} is back with the others. They are coming in!", self.chief()));
        true
    }

    // ---- at the gate ----

    /// What stands at the gate: who, how many are with them, and the food they want.
    pub fn at_the_gate(&self) -> Option<(&'static str, usize, u32)> {
        let a = self.band.asks?;
        Some((self.chief(), self.foes.len().saturating_sub(1), a.want as u32))
    }

    /// Give them all of it (0), half of it (1), or send them away (2). `None` if there is not
    /// enough, or nobody there. What came of it is said in words.
    pub fn answer_gate(&mut self, choice: usize) -> Option<String> {
        let (who, others, want) = self.at_the_gate()?;
        if choice >= 2 {
            return Some(self.turn_away(true));
        }
        let n = if choice == 0 { want } else { want.div_ceil(2) };
        if !spend(&mut self.resources.food, n) {
            return None;
        }
        self.band.asks = None;
        self.band.fed = Some((n as u16, self.year));
        self.warmer(if choice == 0 { 30 } else { 10 });
        self.foes.iter_mut().for_each(|f| f.aim = Aim::Out);
        let with = if others == 1 { "somebody else".to_string() } else { format!("{} others", count(others as u32)) };
        let mut line = match self.band.visits {
            0 | 1 => format!("{who} came to the gate with {with}, all of them hungry. They were given {n} food."),
            v => format!("The gleaners came for the {} time. {who} was given {n} food.", nth(v)),
        };
        if choice == 0 && self.band.temper >= 30 && self.dwarves.len() < MAX_DWARVES && self.bed_count() > self.dwarves.len() && self.foes.len() > 1 {
            let f = self.foes.pop().map_or(GATE, |f| f.at as usize);
            let name = self.settle_down(f);
            line.push_str(&format!(" One of them, {name}, asked to stay, and did."));
        }
        self.add_message(&format!("{who} took {n} food and thanked everybody."));
        if self.band.visits <= 2 || line.contains("asked to stay") {
            self.write_down(line.clone());
        } else {
            self.write_small(line.clone());
        }
        Some(line)
    }

    /// Nothing for them. Whether they come in all the same depends on what they think of the place,
    /// and on who stands at the door.
    fn turn_away(&mut self, told: bool) -> String {
        let Some((who, ..)) = self.at_the_gate() else { return String::new() };
        self.band.asks = None;
        self.warmer(if told { -25 } else { -15 });
        let guards = self.guards() as i32;
        let odds = (45 - self.band.temper as i32 / 2 - guards * 12).clamp(10, 90) as u32;
        let how = if told { format!("{who} was sent away with nothing.") } else { format!("{who} waited at the gate for three days, and nobody came.") };
        if self.year >= FROM_YEAR && self.band.temper <= -40 && self.menace.is_none() {
            self.foes.iter_mut().for_each(|f| f.aim = Aim::Out);
            let line = format!("{how} The next time they would not ask, {who} said.");
            self.write_down(line.clone());
            self.threaten(Kin::Gleaner, (self.foes.len() as u8 + 1 + (self.year / 3) as u8).min(8));
            return line;
        }
        let line = if self.below(100) < odds {
            self.foes.iter_mut().for_each(|f| f.aim = Aim::In);
            self.fray = Some(Fray::new(Kin::Gleaner, self.foes.len() as u8));
            self.add_message(&format!("{who} was not going to starve. They are coming in!"));
            format!("{how} Now they are coming in to take it.")
        } else {
            self.foes.iter_mut().for_each(|f| f.aim = Aim::Out);
            let line = if guards > 0 { format!("{how} The gleaners looked at the guard and went.") } else { format!("{how} The gleaners went.") };
            self.add_message(&line);
            line
        };
        self.write_down(line.clone());
        line
    }

    fn warmer(&mut self, by: i32) { self.band.temper = (self.band.temper as i32 + by).clamp(-100, 100) as i8; }

    // ---- their turn ----

    pub(crate) fn move_foes(&mut self) {
        if self.foes.is_empty() {
            if self.fray.is_some() {
                self.tell_of_it();
            }
            return;
        }
        if let Some(f) = &mut self.fray {
            f.turns = f.turns.saturating_add(1);
            if f.turns == PATIENCE {
                self.foes.iter_mut().for_each(|f| {
                    f.aim = Aim::Out;
                    f.route.clear();
                });
            } else if f.turns >= GONE {
                self.add_message("They have slipped away.");
                while !self.foes.is_empty() {
                    self.away(0);
                }
                return;
            }
        }
        for n in (0..self.foes.len()).rev() {
            if self.foes[n].aim == Aim::Wait {
                continue;
            }
            if self.tick % 3 == 0 && self.is_trouble(&self.foes[n]) {
                self.strike(n);
                if self.foes[n].health == 0 {
                    self.falls(n);
                    continue;
                }
            }
            // After people they run.
            if self.tick % self.foes[n].kin.pace() == 0 || self.hunting(n) {
                self.foe_walks(n);
            }
        }
    }

    fn foe_open(&self, i: usize) -> bool { self.tile(i).walkable() && self.tile(i) != Tile::Gate }

    fn foe_walks(&mut self, n: usize) {
        let at = self.foes[n].at as usize;
        // Whoever is in a fight stays in it.
        let held = self.dwarves.iter().any(|d| d.errand == Errand::Fight && apart(d.at(), at).is_some_and(|k| k <= 1));
        if held && self.foes[n].aim == Aim::In {
            return;
        }
        let Some(way) = self.foes[n].route.pop() else { return self.foe_there(n) };
        let level = !matches!(way, 'u' | 'd');
        let open = |to: &usize| self.foe_open(*to) && (level || (self.tile(at) == Tile::Stairs && self.tile(*to) == Tile::Stairs));
        let Some(to) = step(at, way as u8).filter(open) else {
            self.foes[n].route.clear();
            return;
        };
        self.foes[n].at = to as u16;
        if self.tile(to) != Tile::Trap {
            return;
        }
        self.put(to, Tile::Sprung);
        self.look_again();
        let f = &mut self.foes[n];
        f.health = f.health.saturating_sub(SNAP);
        let (dead, kin) = (f.health == 0, f.kin);
        f.route.clear();
        if let Some(fray) = &mut self.fray {
            fray.caught = fray.caught.saturating_add(1);
        }
        self.add_message(if kin == Kin::Gleaner { "A trap has caught a gleaner." } else { "A slagback has walked into a trap." });
        if dead {
            self.falls(n);
        } else {
            self.had_enough(n);
        }
    }

    /// What they came for, each cell of it.
    fn wanted(&self, kin: Kin) -> Vec<u16> {
        let r = &self.resources;
        let (mine, there): (fn(Good) -> bool, bool) = match kin {
            Kin::Gleaner => (|g| g == Good::Food, r.food > 0),
            Kin::Slagback => (|g| matches!(g, Good::Metal | Good::Ore), r.metal + r.ore > 0),
        };
        let mut cells: Vec<u16> = self.heaps.iter().filter(|h| mine(h.good)).map(|h| h.at).collect();
        if there {
            cells.extend(self.store_cells());
        }
        cells
    }

    /// At the end of the way, or with none yet.
    fn foe_there(&mut self, n: usize) {
        let (at, kin, aim) = (self.foes[n].at, self.foes[n].kin, self.foes[n].aim);
        let goals = match (aim, kin) {
            (Aim::Out, Kin::Gleaner) => (0..crate::MAP_W as u16).filter(|c| self.tile(*c as usize) == Tile::Grass).collect(),
            (Aim::Out, Kin::Slagback) => (LEVEL..CELLS).filter(|&c| matches!(self.tile(c), Tile::Cave | Tile::Road) && self.is_known(c) && c / LEVEL != crate::history::RUIN).map(|c| c as u16).collect(),
            _ if self.hunting(n) => self.near_people(),
            _ => self.wanted(kin),
        };
        if goals.contains(&at) {
            return match aim {
                Aim::Out => self.away(n),
                // It strikes at whoever is there: see `strike`.
                _ if self.hunting(n) => {}
                _ => self.help_themselves(n),
            };
        }
        if goals.is_empty() && aim == Aim::In && self.fray.as_ref().is_some_and(|f| f.hunts) && !self.hunting(n) {
            // Nothing to eat here.
            self.starts_to_hunt(n);
            return;
        }
        if goals.is_empty() && aim == Aim::In {
            self.foes[n].aim = Aim::Out;
            return;
        }
        // A door in the way is worked on until it gives.
        let door = World::around(at as usize).find(|c| self.tile(*c) == Tile::Gate);
        let tried = self.searches > 0;
        if self.foe_sets_out(n, &goals) || !tried {
            return;
        }
        if let Some(d) = door {
            if self.below(40) == 0 {
                self.put(d, Tile::Door);
                if let Some(f) = &mut self.fray {
                    f.broke = f.broke.saturating_add(1);
                }
                self.add_message(&format!("The strong door is broken! {} came through.", if kin == Kin::Gleaner { "The gleaners" } else { "A slagback" }));
            }
            return;
        }
        if self.searches == 0 {
            return;
        }
        let doors: Vec<u16> = (0..CELLS).filter(|&c| self.tile(c) == Tile::Gate).flat_map(World::around).filter(|&c| self.foe_open(c)).map(|c| c as u16).collect();
        if !self.foe_sets_out(n, &doors) && aim == Aim::In {
            // No way in.
            self.foes[n].aim = Aim::Out;
        }
    }

    fn foe_sets_out(&mut self, n: usize, cells: &[u16]) -> bool {
        if self.searches == 0 || cells.is_empty() {
            return false;
        }
        self.searches -= 1;
        self.mark(cells, true);
        let mut finder = std::mem::take(&mut self.finder);
        finder.stranger = true;
        let route = finder.route(self.cells(), self.foes[n].at as usize, |c| self.is_target(c));
        finder.stranger = false;
        self.finder = finder;
        if self.finder.was_long() {
            self.searches = 0;
        }
        self.mark(cells, false);
        let ok = route.is_some();
        self.foes[n].route = route.unwrap_or_default();
        ok
    }

    /// There it is.
    fn help_themselves(&mut self, n: usize) {
        let at = self.foes[n].at as usize;
        let store = self.tile(at) == Tile::Store || World::around(at).any(|c| self.tile(c) == Tile::Barrel);
        let kin = self.foes[n].kin;
        let (goods, most): (&[Good], u8) = if kin == Kin::Gleaner { (&[Good::Food], SACK) } else { (&[Good::Metal, Good::Ore], BELLY) };
        // They grab, it chews.
        let bite = if kin == Kin::Gleaner { SACK } else { 1 };
        let mut got = 0u16;
        for &g in goods {
            let room = bite.min(most - self.foes[n].load.min(most)) as u32 - got as u32;
            if let Some(k) = self.heaps.iter().position(|h| h.at as usize == at && h.good == g) {
                let some = room.min(self.heaps[k].n as u32) as u16;
                self.heaps[k].n -= some;
                got += some;
                self.heaps.retain(|h| h.n > 0);
            } else if store {
                let some = room.min(self.resources.get(g));
                spend(self.resources.slot(g), some);
                got += some as u16;
            }
            if got > 0 {
                break;
            }
        }
        self.foes[n].load += got as u8;
        if got == 0 || self.foes[n].load >= most || kin == Kin::Gleaner {
            if self.fray.as_ref().is_some_and(|f| f.hunts) {
                self.starts_to_hunt(n);
            } else {
                self.foes[n].aim = Aim::Out;
            }
        }
    }

    /// It is done with the metal, and there are people.
    fn starts_to_hunt(&mut self, n: usize) {
        self.foes[n].after = true;
        self.foes[n].route.clear();
        if let Some(f) = self.fray.as_mut().filter(|f| !f.hunted) {
            f.hunted = true;
            f.turns = f.turns.min(100);
            self.add_message("There is no more metal for them. Now they go for people!");
        }
    }

    fn hunting(&self, n: usize) -> bool { self.foes[n].after && self.foes[n].aim == Aim::In }

    fn near_people(&self) -> Vec<u16> { self.dwarves.iter().flat_map(|d| World::around(d.at())).filter(|&c| self.foe_open(c)).map(|c| c as u16).collect() }

    /// Gone, with whatever they have.
    fn away(&mut self, n: usize) {
        let f = self.foes.remove(n);
        if let Some(fray) = &mut self.fray {
            fray.took = fray.took.saturating_add(f.load as u16);
        }
    }

    /// They drop what they have.
    fn drops(&mut self, n: usize) {
        let (at, load, kin) = (self.foes[n].at as usize, self.foes[n].load, self.foes[n].kin);
        self.foes[n].load = 0;
        self.leave(at, if kin == Kin::Gleaner { Good::Food } else { Good::Metal }, load as u32);
        self.look_again();
    }

    /// Hurt enough to run?
    fn had_enough(&mut self, n: usize) {
        let f = &self.foes[n];
        let limit = if f.kin == Kin::Gleaner { 25 } else { 40 };
        if f.health > limit || f.aim == Aim::Out && f.load == 0 {
            return;
        }
        self.drops(n);
        self.foes[n].aim = Aim::Out;
        self.foes[n].route.clear();
        if let Some(f) = &mut self.fray {
            f.ran = f.ran.saturating_add(1);
        }
    }

    fn falls(&mut self, n: usize) {
        self.drops(n);
        let f = self.foes.remove(n);
        if let Some(fray) = &mut self.fray {
            fray.died = fray.died.saturating_add(1);
        }
        match f.kin {
            Kin::Gleaner => {
                self.warmer(-30);
                if f.chief {
                    let who = self.chief();
                    self.band.lost = self.band.lost.wrapping_add(1);
                    self.add_message(&format!("{who}, who led the gleaners, is dead."));
                    self.tell_beginning();
                    self.write_down(format!("{who}, who led the gleaners, died here. {} leads them now.", self.chief()));
                } else {
                    self.add_message("One of the gleaners is dead.");
                }
            }
            Kin::Slagback => self.add_message("A slagback is dead."),
        }
        // It is nothing to be proud of.
        if f.kin == Kin::Gleaner {
            let near: Vec<usize> = (0..self.dwarves.len()).filter(|&i| self.dwarves[i].errand == Errand::Fight && apart(self.dwarves[i].at(), f.at as usize).is_some_and(|k| k <= 1)).collect();
            for i in near {
                self.remember(i, What::Killed, 0, 0);
            }
        }
    }

    /// Three turns of a fight with one of them.
    fn strike(&mut self, n: usize) {
        let (at, kin) = (self.foes[n].at as usize, self.foes[n].kin);
        let close: Vec<usize> = (0..self.dwarves.len()).filter(|&i| apart(self.dwarves[i].at(), at).is_some_and(|k| k <= 1)).collect();
        let fighting: Vec<usize> = close.iter().copied().filter(|&i| self.dwarves[i].errand == Errand::Fight).collect();
        for &i in &fighting {
            let d = &self.dwarves[i];
            let (skill, spear, name) = (d.skill_fighting as u32, d.spear.is_some(), d.name);
            if self.below(100) >= 45 + skill * 2 {
                continue;
            }
            let hit = 4 + skill / 2 + if spear { 8 } else { 0 } + self.below(6);
            let f = &mut self.foes[n];
            f.health = f.health.saturating_sub(hit as u8);
            if let Some(fray) = &mut self.fray {
                match fray.blows.iter_mut().find(|b| b.0 == name) {
                    Some(b) => b.1 = b.1.saturating_add(1),
                    None => fray.blows.push((name, 1)),
                }
            }
            if self.below(5) == 0 {
                let d = &mut self.dwarves[i];
                d.skill_fighting = d.skill_fighting.saturating_add(1).min(SKILL_MAX);
            }
        }
        if self.foes[n].health > 0 {
            self.had_enough(n);
        }
        // They strike back at whoever fights. The other one doesn't look closely.
        let targets = if fighting.is_empty() && kin == Kin::Slagback && self.foes[n].aim == Aim::In { close } else { fighting };
        if targets.is_empty() || self.foes[n].health == 0 {
            return;
        }
        let i = targets[self.below(targets.len() as u32) as usize];
        let skill = self.dwarves[i].skill_fighting as u32;
        let (odds, hurt) = if kin == Kin::Gleaner { (45, 4 + self.below(6)) } else { (60, 10 + self.below(12)) };
        if self.below(100) < odds - skill {
            self.is_struck(i, kin, hurt as u8);
            if self.dwarves[i].health == 0 && self.hunting(n) {
                // It has had what it came for.
                self.foes[n].aim = Aim::Out;
                self.foes[n].route.clear();
            }
        }
    }

    fn is_struck(&mut self, i: usize, kin: Kin, by: u8) {
        let d = &mut self.dwarves[i];
        let was = d.health;
        d.health = d.health.saturating_sub(by);
        d.harm = kin.harm();
        d.happiness = d.happiness.saturating_sub(4);
        let (me, n) = (d.name, d.name());
        if d.errand != Errand::Fight {
            // Not their fight.
            d.activity = Activity::Working;
            d.errand = Errand::Flee(14);
            d.route.clear();
            return;
        }
        if d.health == 0 || d.health >= ENOUGH {
            return;
        }
        // Now most of them run, unless somebody is still there for whom they stay.
        match self.at_their_side(i) {
            Some(friend) => {
                if was >= ENOUGH {
                    self.add_message(&format!("{n} is badly hurt and won't leave {}.", name_of(friend)));
                    if let Some(f) = &mut self.fray {
                        f.stayed.push((me, friend));
                    }
                }
            }
            None => {
                let d = &mut self.dwarves[i];
                d.errand = Errand::Flee(20);
                d.route.clear();
                self.add_message(&format!("{n} is badly hurt and leaves the fight."));
            }
        }
    }

    /// A friend who is in the same fight.
    fn at_their_side(&self, i: usize) -> Option<u8> {
        let me = &self.dwarves[i];
        let there = |d: &&crate::Dwarf| d.name != me.name && d.errand == Errand::Fight && d.health > 0 && apart(d.at(), me.at()).is_some_and(|k| k <= 4);
        self.dwarves.iter().filter(there).find(|d| self.warmth(me.name, d.name) >= FRIENDS).map(|d| d.name)
    }

    // ---- what people do about it ----

    /// Everybody's first thought in every turn while somebody is inside. True if it is all they do.
    pub(crate) fn meets_trouble(&mut self, i: usize) -> bool {
        let fighting = self.dwarves[i].errand == Errand::Fight;
        if !self.alarm() {
            if fighting {
                self.dwarves[i].errand = Errand::None;
                self.dwarves[i].route.clear();
            }
            return false;
        }
        let at = self.dwarves[i].at();
        let inside = |f: &&Foe| self.is_trouble(f);
        let near = self.foes.iter().filter(inside).filter_map(|f| Some((apart(f.at as usize, at)?, f.at as usize))).min();
        if !self.stands_up(i, near.map(|n| n.0)) {
            if fighting {
                self.dwarves[i].errand = Errand::None;
                self.dwarves[i].route.clear();
            }
            if near.is_some_and(|n| n.0 <= 3) && self.dwarves[i].mind.shy == 0 {
                let d = &mut self.dwarves[i];
                d.mind.shy = 60;
                d.errand = Errand::Flee(12);
                d.route.clear();
                let z = d.z;
                self.remember(i, What::Frightened, 0, z);
                return true;
            }
            return false;
        }
        if near.is_some_and(|n| n.0 <= 1) {
            self.ready(i);
            self.dwarves[i].route.clear();
            return true;
        }
        let to = near.map(|n| n.1).or_else(|| self.foes.iter().find(inside).map(|f| f.at as usize));
        let Some(to) = to else { return false };
        if !fighting || self.dwarves[i].route.is_empty() || self.tick % 6 == i as u32 % 6 {
            let by: Vec<u16> = World::around(to).filter(|c| self.tile(*c).walkable()).map(|c| c as u16).collect();
            let old = std::mem::take(&mut self.dwarves[i].route);
            if self.set_out_at(i, &by) {
                self.ready(i);
            } else {
                self.dwarves[i].route = old;
                if !fighting {
                    return false;
                }
            }
        }
        self.walk(i);
        true
    }

    /// Whatever they were at has to wait.
    fn ready(&mut self, i: usize) {
        let d = &mut self.dwarves[i];
        d.errand = Errand::Fight;
        d.effort = 0;
        let at = d.at();
        if let Some(l) = d.load.take() {
            self.leave(at, l.good, l.n as u32);
        }
    }

    /// Guards fight, and so does whoever sees a friend in a fight close by.
    fn stands_up(&self, i: usize, near: Option<usize>) -> bool {
        let d = &self.dwarves[i];
        let friend = || self.at_their_side(i).is_some();
        if d.hunger >= 95 || (d.health < ENOUGH && !(d.errand == Errand::Fight && friend())) {
            return false;
        }
        d.job == Job::Guarding || (near.is_some_and(|n| n <= 6) && friend())
    }

    /// Nobody sleeps through it: guards wake at once, the others when it is beside them.
    pub(crate) fn wakes_up(&mut self, i: usize) {
        if !self.alarm() || self.dwarves[i].activity != Activity::Sleeping {
            return;
        }
        let at = self.dwarves[i].at();
        let close = self.foes.iter().any(|f| self.is_trouble(f) && apart(f.at as usize, at).is_some_and(|n| n <= 3));
        if close || self.dwarves[i].job == Job::Guarding {
            self.dwarves[i].activity = Activity::Working;
        }
    }

    // ---- getting ready ----

    /// Traps that have to be set again.
    pub(crate) fn look_for_traps(&mut self, i: usize) -> bool {
        if self.how_many(Tile::Sprung) == 0 || self.alarm() {
            return false;
        }
        let taken = |c: usize| self.dwarves.iter().any(|d| d.errand == Errand::Set(c as u16));
        let all: Vec<u16> = (0..CELLS).filter(|&c| self.tile(c) == Tile::Sprung && self.is_known(c) && !taken(c)).map(|c| c as u16).collect();
        let ok = !all.is_empty() && self.set_out_at(i, &all);
        if ok {
            self.dwarves[i].errand = Errand::Set(self.end_of_route(i) as u16);
            self.dwarves[i].effort = 0;
        }
        ok
    }

    pub(crate) fn work_trap(&mut self, i: usize, p: usize) {
        let d = &mut self.dwarves[i];
        d.effort = d.effort.saturating_add(1);
        let done = d.effort >= 5;
        if done || self.tile(p) != Tile::Sprung {
            self.dwarves[i].errand = Errand::None;
            self.dwarves[i].effort = 0;
        }
        if done && self.tile(p) == Tile::Sprung {
            self.put(p, Tile::Trap);
            let n = self.dwarves[i].name();
            self.add_message(&format!("{n} has set the trap again."));
        }
    }

    /// To a door on the hill, to practice there. Better with somebody else.
    pub(crate) fn look_for_practice(&mut self, i: usize) -> bool {
        let partner = self.dwarves.iter().enumerate().find(|(k, d)| *k != i && d.job == Job::Guarding && matches!(d.errand, Errand::Free { want: Want::Train, .. })).map(|(_, d)| d.at());
        let free = |w: &World, c: usize| matches!(w.tile(c), Tile::Floor | Tile::Store) && w.who(c).is_none_or(|k| k == i);
        let ok = match partner {
            Some(p) => self.set_out(i, |w, c| free(w, c) && apart(c, p).is_some_and(|n| n <= 2)),
            None => self.set_out(i, |w, c| c < LEVEL && free(w, c) && World::around(c).any(|n| matches!(w.tile(n), Tile::Door | Tile::Gate))),
        };
        if ok {
            self.dwarves[i].errand = Errand::Free { want: Want::Train, left: 40 };
        }
        ok
    }

    /// One turn of it.
    pub(crate) fn practice(&mut self, i: usize, left: u8) {
        let at = self.dwarves[i].at();
        let other = self.dwarves.iter().enumerate().find(|(k, d)| *k != i && matches!(d.errand, Errand::Free { want: Want::Train, .. }) && d.route.is_empty() && apart(d.at(), at).is_some_and(|n| n <= 3)).map(|(_, d)| d.name);
        let most = if other.is_some() { 14 } else { 8 };
        if left % 10 == 0 && self.dwarves[i].skill_fighting < most && self.below(7) == 0 {
            self.dwarves[i].skill_fighting += 1;
        }
        if let Some(o) = other.filter(|_| left == 1) {
            let me = self.dwarves[i].name;
            self.warm(me, o, 3, Why::Watch, 0);
        }
    }

    // ---- afterwards ----

    /// Before anybody's death is written down, how it came to that.
    pub(crate) fn tell_beginning(&mut self) {
        if let Some(f) = self.fray.as_mut().filter(|f| !f.told) {
            f.told = true;
            let line = format!("{}{}", f.beginning(), f.fought());
            self.write_down(line);
        }
    }

    /// Somebody died because they would not leave a friend: that comes before the death.
    pub(crate) fn tell_why_they_stayed(&mut self, name: u8) -> Option<u8> {
        let f = self.fray.as_mut()?;
        let k = f.stayed.iter().position(|s| s.0 == name)?;
        let friend = f.stayed.remove(k).1;
        f.stayed.retain(|s| s.0 != name);
        self.write_down(format!("{} was badly hurt and would not leave {}, who was still fighting.", name_of(name), name_of(friend)));
        Some(friend)
    }

    fn tell_of_it(&mut self) {
        let Some(f) = self.fray.take() else { return };
        let mut names: Vec<(u8, u8)> = f.blows.clone();
        names.sort_by_key(|b| std::cmp::Reverse(b.1));
        let alive: Vec<u8> = names.iter().map(|b| b.0).filter(|n| self.dwarves.iter().any(|d| d.name == *n)).collect();
        let many = f.came > 1;
        let (they, them) = f.they();
        let mut line = if f.told { format!("The fight with {} was over.", if f.kin == Kin::Slagback && many { "the slagbacks" } else { f.kin.them() }) } else { f.beginning() };
        if f.broke > 0 {
            line.push_str(&format!(" {they} broke a strong door."));
        }
        if f.caught > 0 {
            line.push_str(&match f.caught {
                _ if !many => format!(" A trap closed on {them}."),
                1 => " A trap caught one.".to_string(),
                n => format!(" Traps closed {} times.", count(n as u32)),
            });
        }
        if !f.told {
            line.push_str(&f.fought());
        }
        let what = if f.kin == Kin::Gleaner { "food" } else { "metal and ore" };
        line.push_str(&match (f.took, f.kin) {
            (0, _) if f.died >= f.came => String::new(),
            (0, _) if f.ran > 0 => format!(" {they} turned back with nothing."),
            (0, _) => format!(" {they} left with nothing."),
            (n, Kin::Gleaner) => format!(" {they} got away with {n} {what}."),
            (n, _) => format!(" {they} ate {n} {what} and went back down."),
        });
        if f.hunted {
            line.push_str(" When there was no more metal, people had to run.");
        }
        if f.died > 0 {
            line.push_str(&match (many, f.died) {
                (false, _) => format!(" {they} died here."),
                (true, 1) => " One of them died here.".to_string(),
                (true, n) if n >= f.came => " None of them left.".to_string(),
                (true, n) => format!(" {} of them died here.", capital(&count(n as u32))),
            });
        }
        self.write_down(line);
        self.fight_is_remembered(&f, alive.first().copied());
        for (a, b) in f.stayed {
            let lives = |n: u8| self.dwarves.iter().any(|d| d.name == n);
            if !lives(a) {
                continue;
            }
            let end = if lives(b) { "Both of them are alive.".to_string() } else { format!("{} did not live.", name_of(b)) };
            self.write_down(format!("{} was badly hurt and would not leave {}, who was still fighting. {end}", name_of(a), name_of(b)));
        }
        self.add_message(match (f.kin, f.took) {
            (Kin::Gleaner, 0) => "The gleaners are gone, with empty hands.",
            (Kin::Gleaner, _) => "The gleaners are gone.",
            (Kin::Slagback, _) => "It is quiet again.",
        });
        let won = f.ran + f.died > 0;
        for (k, &a) in alive.iter().enumerate() {
            self.remember_by_name(a, What::Fought, 0, f.kin as u8);
            for &b in &alive[..k] {
                self.warm(a, b, 20, Why::Side, f.kin as u8);
            }
            if let Some(d) = self.dwarves.iter_mut().find(|d| d.name == a) {
                d.happiness = d.happiness.saturating_add(if won { 12 } else { 0 }).min(STAT_MAX);
                if k == 0 && won {
                    d.known_for = format!("standing up to {}", f.kin.them());
                }
            }
        }
    }

    /// What makes no sense in a save about these things is left out.
    pub(crate) fn mend_trouble(&mut self) {
        let map = self.cells().to_vec();
        self.foes.retain(|f| map.get(f.at as usize).is_some_and(|t| t.walkable() && *t != Tile::Gate) && f.health > 0 && f.route.len() <= CELLS && f.load <= SACK);
        self.foes.truncate(8);
        if self.foes.is_empty() {
            self.band.asks = None;
        }
        if self.band.asks.is_none() {
            // Nobody waits for nothing.
            self.foes.iter_mut().filter(|f| f.aim == Aim::Wait).for_each(|f| f.aim = Aim::Out);
        }
    }

    /// One of them stays for good.
    fn settle_down(&mut self, at: usize) -> &'static str {
        let (x, y, _) = crate::xyz(at);
        let mut d = self.new_dwarf(x, y, Job::Helping);
        d.known_for = "coming with the gleaners and staying".into();
        d.hunger = 70;
        let n = d.name();
        self.dwarves.push(d);
        self.count_year(|y| y.came = y.came.saturating_add(1));
        n
    }
}

impl Fray {
    fn they(&self) -> (&'static str, &'static str) { if self.kin == Kin::Gleaner || self.came > 1 { ("They", "them") } else { ("It", "it") } }

    fn beginning(&self) -> String {
        match self.kin {
            Kin::Gleaner => format!("{} of the gleaners came in for food.", capital(&count(self.came as u32))),
            Kin::Slagback if self.came > 1 => format!("{} slagbacks came up from level {}, after metal.", capital(&count(self.came as u32)), self.from),
            Kin::Slagback => format!("A slagback came up from level {}, after metal.", self.from),
        }
    }

    /// Who struck a blow so far, the busiest first.
    fn fought(&self) -> String {
        let mut names = self.blows.clone();
        names.sort_by_key(|b| std::cmp::Reverse(b.1));
        let who: Vec<&str> = names.iter().map(|b| name_of(b.0)).take(4).collect();
        if who.is_empty() { String::new() } else { format!(" {} fought {}.", all(&who), self.they().1) }
    }

    fn new(kin: Kin, came: u8) -> Fray { Fray { kin, came, took: 0, turns: 0, blows: Vec::new(), caught: 0, broke: 0, ran: 0, died: 0, stayed: Vec::new(), from: 0, hunts: false, hunted: false, told: false } }
}

/// In a memory: `standing up to the gleaners`
pub(crate) fn stood_up(n: u8) -> String { format!("standing up to {}", Kin::of(n).them()) }

/// In a bond: `since they stood side by side against the slagback`
pub(crate) fn side_by_side(n: u8) -> String { format!("since they stood side by side against {}", Kin::of(n).them()) }

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
