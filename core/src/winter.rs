//! Winter: cold and what helps against it, what it takes to get through, the trader who comes
//! before the snow, and evenings by the fire.

use crate::life::apart;
use crate::mind::{Want, What};
use crate::work::Good;
use crate::world::{gain, name_of, spend, CELLS, DAYS_PER_SEASON, LEVEL, RES_CAP, STAT_MAX};
use crate::{Activity, Errand, Season, Tile, World};
use serde::{Deserialize, Serialize};

/// From here on it is always the same, summer and winter.
pub const WARM_LEVEL: usize = 3;
/// How far a fire warms.
pub const GLOW: usize = 8;
/// Colder than this they leave everything and look for somewhere warm.
pub const FREEZING: u8 = 60;
/// What a meal takes, and what it takes when it is cold.
pub const MEAL: u32 = 2;
pub const WINTER_MEAL: u32 = 3;
/// And in a hard winter.
pub const HARD_MEAL: u32 = 5;
/// Meals one person eats in a winter.
const MEALS: u32 = 3;

/// What last took somebody's health, and so what they die of.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Harm {
    #[default]
    Hunger,
    Cold,
    // Since 0.7.
    Gleaners,
    Slagback,
}

impl Harm {
    /// `Odda starved`
    pub fn died(self) -> &'static str {
        match self {
            Harm::Hunger => "starved",
            Harm::Cold => "froze to death",
            Harm::Gleaners => "died fighting the gleaners",
            Harm::Slagback => "was killed by the slagback",
        }
    }
}

/// Whoever comes up the road in autumn, and what is on the cart.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trader {
    /// Days until they leave.
    pub days: u8,
    pub stock: Vec<(Good, u16)>,
    /// There has been a deal this year.
    #[serde(default)]
    pub dealt: bool,
}

/// It is one and the same who comes every year.
const TRADERS: [&str; 8] = ["Sela", "Marrick", "Old Junia", "Tobbin", "Hanne", "Radic", "Ovie", "Bettrys"];

/// Where the cart stands.
pub const GATE: usize = 3 * crate::MAP_W + 20;

/// What a thing is worth on the road.
pub fn worth(g: Good) -> u32 {
    match g {
        // Nobody drags stone up and down hills.
        Good::Stone => 0,
        Good::Wood | Good::Food | Good::Drinks | Good::Ore => 2,
        Good::Metal => 6,
        Good::Cloth => 5,
        Good::Gems => 10,
        Good::Coats => 14,
        Good::Spears => 12,
        Good::Picks => 16,
        Good::Trinkets => 26,
    }
}

/// Why there was no deal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoDeal {
    Nobody,
    Nothing,
    /// The trader wants this much more.
    TooLittle(u32),
    /// More of it than there is.
    NotThere(Good),
}

/// What the winter will take, and what there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forecast {
    /// Days until the snow, or until it is over.
    pub days: u32,
    pub food: (u32, u32),
    pub wood: (u32, u32),
}

/// `2 trinkets, 5 metal and 3 cloth`
fn list(things: &[(Good, u32)]) -> String {
    let all: Vec<String> = things.iter().map(|(g, n)| g.amount(*n)).collect();
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => all.concat(),
    }
}

impl World {
    // ---- the cold ----

    /// The fire is burning. It burns all winter as long as there is wood.
    pub fn fire_burns(&self) -> bool { self.fire && self.how_many(Tile::Hearth) > 0 }

    /// Logs a hearth burns in a day.
    pub fn logs(&self) -> u32 { 1 + self.hard_winter as u32 }

    /// Food for one meal in this year's winter.
    pub fn winter_meal(&self) -> u32 { if self.hard_winter { HARD_MEAL } else { WINTER_MEAL } }

    pub(crate) fn hearths(&self) -> Vec<usize> {
        if self.how_many(Tile::Hearth) == 0 {
            return Vec::new();
        }
        (0..CELLS).filter(|&i| self.tile(i) == Tile::Hearth).collect()
    }

    /// Each morning in winter the fires take a log each.
    pub(crate) fn feed_the_fire(&mut self) {
        let n = self.how_many(Tile::Hearth) as u32 * self.logs();
        if self.season != Season::Winter || n == 0 {
            self.fire = false;
            return;
        }
        let was = self.fire;
        self.fire = spend(&mut self.resources.wood, n);
        if self.fire && !was {
            self.add_message(if self.day == 1 { "The fire is lit." } else { "The fire burns again." });
        } else if !self.fire && (was || self.day == 1) {
            self.add_message("The last log is gone and the fire is out!");
            let day = self.day;
            self.write_down(format!("On day {day} of the winter the last log was burned and the fire went out."));
        }
    }

    /// Every five turns: how cold it is where they are, and what it does to them.
    pub(crate) fn feel_the_cold(&mut self, i: usize, fires: &[usize]) {
        let (at, z) = (self.dwarves[i].at(), self.dwarves[i].z as usize);
        let coat = self.dwarves[i].coat.is_some();
        let by_fire = self.fire && fires.iter().any(|f| apart(*f, at).is_some_and(|n| n <= GLOW));
        let outside = matches!(self.tile(at), Tile::Grass);
        let by: i32 = if self.season != Season::Winter || by_fire {
            -10
        } else if z >= WARM_LEVEL {
            -5
        } else if z > 0 {
            0
        } else {
            match (outside, coat) {
                (true, false) => 4,
                (true, true) => 1,
                (false, false) => 2 + 2 * self.hard_winter as i32,
                (false, true) => self.hard_winter as i32 - 1,
            }
        };
        let d = &mut self.dwarves[i];
        d.chill = (d.chill as i32 + by).clamp(0, 100) as u8;
        if self.too_cold(i) && self.dwarves[i].activity == Activity::Sleeping {
            self.dwarves[i].activity = Activity::Working;
        }
        let d = &mut self.dwarves[i];
        if d.chill < 100 {
            return;
        }
        d.harm = Harm::Cold;
        d.health = d.health.saturating_sub(1);
        if !d.mind.memories.iter().any(|m| m.what == What::Froze && m.fresh > 25) {
            let n = d.name();
            self.remember(i, What::Froze, 0, 0);
            self.add_message(&format!("{n} is freezing!"));
        }
    }

    /// Time to look for somewhere warm. Out in the snow, a good while before it hurts: the way back
    /// is long.
    pub(crate) fn too_cold(&self, i: usize) -> bool {
        let d = &self.dwarves[i];
        d.chill >= if self.tile(d.at()) == Tile::Grass { FREEZING / 2 } else { FREEZING }
    }

    /// Too cold to go on: to the fire, or down to where it is never cold. True if there is a way.
    pub(crate) fn look_for_warmth(&mut self, i: usize) -> bool {
        if self.searches == 0 {
            return false;
        }
        let fires = if self.fire { self.hearths() } else { Vec::new() };
        if fires.is_empty() && self.deepest() < WARM_LEVEL {
            return false;
        }
        let near: Vec<u16> = fires
            .iter()
            .flat_map(|&f| {
                let (x, y, z) = crate::xyz(f);
                let cells = (y.saturating_sub(2)..=(y + 2).min(crate::MAP_H - 1)).flat_map(move |v| (x.saturating_sub(2)..=(x + 2).min(crate::MAP_W - 1)).map(move |u| crate::cell(u, v, z)));
                cells.map(|c| c as u16)
            })
            .filter(|c| self.tile(*c as usize).walkable() && self.who(*c as usize).is_none_or(|k| k == i))
            .collect();
        let ok = if near.is_empty() { self.set_out(i, |_, c| c >= WARM_LEVEL * LEVEL) } else { self.set_out_at(i, &near) };
        if ok {
            self.dwarves[i].errand = Errand::Free { want: Want::Fire, left: 60 };
        }
        ok
    }

    // ---- what it takes ----

    /// What the coming winter will take, or the rest of the one that is here. In spring and summer
    /// nobody thinks of it.
    pub fn forecast(&self) -> Option<Forecast> {
        let left = (DAYS_PER_SEASON - self.day + 1) as u32;
        let part = match self.season {
            Season::Autumn => DAYS_PER_SEASON as u32,
            Season::Winter => left,
            _ => return None,
        };
        let share = |n: u32| (n * part).div_ceil(DAYS_PER_SEASON as u32);
        Some(Forecast {
            days: left,
            food: (self.all_of(Good::Food), share(self.dwarves.len() as u32 * MEALS * self.winter_meal())),
            wood: (self.all_of(Good::Wood), share(self.logs() * self.how_many(Tile::Hearth) as u32 * DAYS_PER_SEASON as u32)),
        })
    }

    pub(crate) fn warn_of_winter(&mut self) {
        let Some(f) = self.forecast() else { return };
        let mut missing = Vec::new();
        for (g, (have, need)) in [(Good::Food, f.food), (Good::Wood, f.wood)] {
            if have < need {
                missing.push((g, need - have));
            }
        }
        let line = if missing.is_empty() {
            format!("The snow comes in {} days. There is enough food and wood.", f.days)
        } else {
            format!("The snow comes in {} days. We need {} more.", f.days, list(&missing))
        };
        self.add_message(&line);
        if self.how_many(Tile::Hearth) == 0 {
            self.add_message("There is no hearth. Press B on bare floor and build one.");
        }
    }

    /// Food that lies about goes bad, a little every day.
    pub(crate) fn spoil(&mut self) {
        let mut lost = 0;
        for h in self.heaps.iter_mut().filter(|h| h.good == Good::Food) {
            h.n -= 1;
            lost += 1;
        }
        self.heaps.retain(|h| h.n > 0);
        if lost >= 4 {
            self.add_message(&format!("{lost} food has gone bad where it lay."));
        }
    }

    // ---- the trader ----

    pub fn trader_name(&self) -> &'static str { TRADERS[self.title as usize / 7 % TRADERS.len()] }

    /// Once a day.
    pub(crate) fn road(&mut self) {
        if let Some(t) = &mut self.trader {
            t.days = t.days.saturating_sub(1);
            if t.days == 0 {
                let dealt = t.dealt;
                self.trader = None;
                let n = self.trader_name();
                self.add_message(&if dealt { format!("{n} the trader has left, back before the snow.") } else { format!("{n} the trader has left without a deal.") });
            }
            return;
        }
        if self.season != Season::Autumn || self.day != 8 {
            return;
        }
        let mut stock = vec![
            (Good::Food, 20 + self.below(20) as u16),
            (Good::Cloth, 6 + self.below(5) as u16),
            (Good::Wood, 10 + self.below(15) as u16),
            (Good::Drinks, 8 + self.below(8) as u16),
            (Good::Metal, 2 + self.below(5) as u16),
        ];
        let n = self.trader_name();
        self.visits = self.visits.saturating_add(1);
        let first = self.visits == 1;
        self.add_message(&if first { format!("{n} the trader is at the gate. Press X.") } else { format!("{n} is back, before the snow. Press X.") });
        if let Some(g) = self.wish.take() {
            let more = match worth(g) {
                0..=2 => 50,
                3..=6 => 14,
                _ => 3,
            };
            match stock.iter_mut().find(|s| s.0 == g) {
                Some(s) => s.1 += more,
                None => stock.push((g, more)),
            }
            self.add_message(&format!("{n} has brought the {} you asked for.", g.name()));
        }
        self.trader = Some(Trader { days: 12, stock, dealt: false });
    }

    /// What the trader would still want for `get`, on top of `give`. They have to live too, so a
    /// fifth of what you give is theirs.
    pub fn short_by(give: &[(Good, u32)], get: &[(Good, u32)]) -> u32 {
        let sum = |l: &[(Good, u32)]| l.iter().map(|(g, n)| worth(*g) * n).sum::<u32>();
        (sum(get) * 5).div_ceil(4).saturating_sub(sum(give))
    }

    /// Swap things with the trader. Either all of it happens or nothing.
    pub fn deal(&mut self, give: &[(Good, u32)], get: &[(Good, u32)]) -> Result<String, NoDeal> {
        let give: Vec<_> = give.iter().copied().filter(|x| x.1 > 0).collect();
        let get: Vec<_> = get.iter().copied().filter(|x| x.1 > 0).collect();
        let Some(t) = &self.trader else { return Err(NoDeal::Nobody) };
        if get.is_empty() {
            return Err(NoDeal::Nothing);
        }
        for (g, n) in &get {
            if t.stock.iter().find(|s| s.0 == *g).map_or(0, |s| s.1 as u32) < *n {
                return Err(NoDeal::NotThere(*g));
            }
        }
        if let Some((g, _)) = give.iter().find(|(g, n)| self.resources.get(*g) < *n) {
            return Err(NoDeal::NotThere(*g));
        }
        let short = World::short_by(&give, &get);
        if short > 0 {
            return Err(NoDeal::TooLittle(short));
        }
        for (g, n) in &give {
            spend(self.resources.slot(*g), *n);
            if *g == Good::Picks {
                self.makers.drain(..(*n as usize).min(self.makers.len()));
            }
            if *g == Good::Spears {
                self.smiths.drain(..(*n as usize).min(self.smiths.len()));
            }
            if *g == Good::Coats {
                self.tailors.drain(..(*n as usize).min(self.tailors.len()));
            }
        }
        for (g, n) in &get {
            gain(self.resources.slot(*g), *n);
        }
        let first = !self.trader.as_ref().is_some_and(|t| t.dealt);
        if let Some(t) = &mut self.trader {
            t.dealt = true;
            for (g, n) in &get {
                t.stock.iter_mut().filter(|s| s.0 == *g).for_each(|s| s.1 -= *n as u16);
            }
            t.stock.retain(|s| s.1 > 0);
        }
        self.traded = true;
        self.sold(Good::Spears);
        self.sold(Good::Picks);
        let name = self.trader_name();
        let line = if give.is_empty() { format!("{name} left {}.", list(&get)) } else { format!("{name} took {} and left {}.", list(&give), list(&get)) };
        self.add_message(&line);
        if first {
            let days = DAYS_PER_SEASON + 1 - self.day;
            self.write_down(format!("{days} days before the snow {line}"));
        }
        self.look_again();
        Ok(line)
    }

    /// What the trader should bring next year. The same again takes it back.
    pub fn wish_for(&mut self, g: Good) -> bool {
        self.wish = if self.wish == Some(g) { None } else { Some(g) };
        self.wish.is_some()
    }

    // ---- evenings ----

    /// Once a day in winter: if enough of them sit by the fire, somebody tells what happened here
    /// once. It is always a line of the chronicle, word for word.
    pub(crate) fn tell_by_the_fire(&mut self) {
        self.quiet_fire = self.quiet_fire.saturating_sub(1);
        if !self.fire_burns() || self.quiet_fire > 0 {
            return;
        }
        let fires = self.hearths();
        let near = |w: &World, i: usize| {
            let d = &w.dwarves[i];
            d.activity != Activity::Sleeping && fires.iter().any(|f| apart(*f, d.at()).is_some_and(|n| n <= 5))
        };
        let there: Vec<usize> = (0..self.dwarves.len()).filter(|&i| near(self, i)).collect();
        // Nothing from this very season: everybody knows that.
        let old: Vec<usize> = (0..self.chapters().len()).filter(|&k| (self.chapters()[k].year, self.chapters()[k].season) != (self.year, self.season)).collect();
        if there.len() < 3 || old.is_empty() {
            return;
        }
        if self.sing(&there) {
            self.quiet_fire = 7;
            return;
        }
        let teller = there[self.below(there.len() as u32) as usize];
        let k = old[self.below(old.len() as u32) as usize];
        let c = &self.chapters()[k];
        let (year, text) = (c.year, c.text.clone());
        self.quiet_fire = 7;
        let who = self.dwarves[teller].name;
        self.add_message(&format!("By the fire {} told of year {year}: {text}", name_of(who)));
        for i in there {
            let d = &mut self.dwarves[i];
            d.happiness = d.happiness.saturating_add(8).min(STAT_MAX);
            if i != teller {
                let other = d.name;
                self.remember(i, What::Told, who, year.min(255) as u8);
                self.warm(who, other, 6, crate::mind::Why::Evenings, 0);
            }
        }
    }

    /// Whether somebody carrying nothing should fetch a coat now.
    pub(crate) fn wants_coat(&self, i: usize) -> bool {
        let coming = self.dwarves.iter().filter(|d| d.errand == Errand::Bring && d.load.is_none()).count() as u32;
        self.dwarves[i].coat.is_none() && self.resources.coats > coming && matches!(self.season, Season::Autumn | Season::Winter)
    }

    /// What makes no sense in a save about these things is put right.
    pub(crate) fn mend_winter(&mut self) {
        if let Some(t) = &mut self.trader {
            t.days = t.days.clamp(1, 30);
            t.stock.truncate(Good::ALL.len());
            t.stock.iter_mut().for_each(|s| s.1 = s.1.min(9_999));
        }
        let n = self.all_of(Good::Coats).min(RES_CAP) as usize;
        self.tailors.truncate(n);
    }

    /// The hearth of a new fortress: at the end of the hall, away from the doors.
    pub(crate) fn first_hearth(&mut self) {
        let i = crate::cell(26, 7, 0);
        if self.tile(i) == Tile::Floor {
            self.put(i, Tile::Hearth);
        }
    }

    /// Whether snow makes this step take twice as long.
    pub(crate) fn deep_snow(&self, i: usize) -> bool {
        self.season == Season::Winter && self.tile(self.dwarves[i].at()) == Tile::Grass && self.tick % 2 == 0
    }
}
