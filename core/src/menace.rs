//! What threatens a fortress from the third year on. It is always announced, with the days that are
//! left, and there is always something to be done about it.

use crate::mind::{Memory, What};
use crate::trouble::{Kin, ENOUGH};
use crate::winter::Forecast;
use crate::{MAX_DWARVES, Job, Season, Tile, World};
use crate::lore::{Piece, NOBODY};
use serde::{Deserialize, Serialize};

/// Before that year nothing worse than hunger and a visit happens.
pub const FROM_YEAR: u16 = 3;
/// Days from the first shaking to the day they are here.
const SHAKES: u8 = 14;
/// Days the gleaners take to fetch the others.
const FETCHES: u8 = 9;
/// So many mornings they look for a way up, and then they give up.
const LOOKS: u8 = 5;

/// Who is coming, how many, and in how many days.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Menace {
    pub kin: Kin,
    pub n: u8,
    pub days: u8,
    /// Mornings they have looked for a way in vain.
    #[serde(default)]
    pub looked: u8,
}

/// What there is to meet them with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ready {
    pub guards: usize,
    /// Guards with a spear, or one waiting for them in the stores.
    pub spears: usize,
    pub doors: usize,
    pub traps: usize,
}

/// Something you are told once, with what helps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub title: &'static str,
    pub text: String,
    pub helps: Vec<String>,
    pub picture: Piece,
}

impl World {
    pub fn hard_winter(&self) -> bool { self.hard_winter }

    pub fn menace(&self) -> Option<&Menace> { self.menace.as_ref() }

    pub fn ready_for(&self) -> Ready {
        let guards: Vec<_> = self.dwarves.iter().filter(|d| d.job == Job::Guarding && d.health >= ENOUGH).collect();
        let held = guards.iter().filter(|d| d.spear.is_some()).count();
        Ready { guards: guards.len(), spears: (held + self.resources.spears as usize).min(guards.len()), doors: self.how_many(Tile::Gate), traps: self.how_many(Tile::Trap) }
    }

    /// The line on the map: `3 slagbacks in 8 days: 1 guard, 0 spears, 2 traps`
    pub fn menace_line(&self) -> Option<String> {
        let m = self.menace?;
        let r = self.ready_for();
        let s = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let who = if m.kin == Kin::Gleaner { "gleaner" } else { "slagback" };
        let when = if m.days <= 1 { "tomorrow".to_string() } else { format!("in {} days", m.days) };
        Some(format!("{} {when}: {}, {}, {}", s(m.n as usize, who), s(r.guards, "guard"), s(r.spears, "spear"), s(r.traps, "trap")))
    }

    /// Guards that would do.
    pub fn guards_wanted(&self) -> usize { self.menace.map_or(0, |m| (m.n as usize * if m.kin == Kin::Gleaner { 2 } else { 5 }).div_ceil(3) + 1).min(MAX_DWARVES * 2 / 3) }

    /// This year and the last.
    pub(crate) fn lately_died(&self) -> u32 { self.years().iter().filter(|y| y.year + 1 >= self.year).map(|y| y.died as u32).sum() }

    /// How many slagbacks come this time.
    pub(crate) fn how_many_come(&self) -> u8 { (2 + self.menaces / 2).min((self.year.saturating_sub(1) / 2 + 1).min(4) as u8) }

    pub(crate) fn threaten(&mut self, kin: Kin, n: u8) {
        self.menaces = self.menaces.saturating_add(1);
        let days = if kin == Kin::Gleaner { FETCHES } else { SHAKES };
        self.menace = Some(Menace { kin, n, days, looked: 0 });
        let line = match kin {
            Kin::Slagback => format!("The ground began to shake. {}", self.coming(n)),
            Kin::Gleaner => format!("{} went to fetch the others.", self.chief()),
        };
        self.add_message(&format!("{line} In {days} days they are here."));
        self.write_small(line);
    }

    fn coming(&self, n: u8) -> String { if n == 1 { "A slagback is on its way up.".into() } else { format!("{} slagbacks are on their way up.", crate::lore::capital(&crate::lore::words(n as u32))) } }

    /// Every morning while somebody is on the way. False if nobody is.
    pub(crate) fn they_draw_near(&mut self) -> bool {
        let Some(mut m) = self.menace else { return false };
        m.days = m.days.saturating_sub(1);
        self.menace = Some(m);
        if m.days > 0 {
            return true;
        }
        if !self.foes.is_empty() || self.fray.is_some() {
            // One after the other.
            m.days = 1;
            self.menace = Some(m);
            return true;
        }
        let here = match m.kin {
            Kin::Gleaner => self.gleaners_break_in(m.n),
            Kin::Slagback => self.slagbacks(m.n),
        };
        if here {
            self.menace = None;
        } else if m.looked + 1 >= LOOKS {
            self.menace = None;
            self.add_message("They found no way up. The ground is quiet.");
            self.write_down("Something scratched at the rock from below for days and found no way up. Then the ground was quiet.".into());
        } else {
            self.menace = Some(Menace { days: 1, looked: m.looked + 1, ..m });
        }
        true
    }

    /// On the first day of autumn: what kind of winter it will be.
    pub(crate) fn look_at_the_geese(&mut self) {
        self.hard_winter = self.year >= FROM_YEAR && self.below(4) < 3;
        if self.hard_winter {
            self.add_message("The geese left early. It will be a hard winter.");
            self.write_down(format!("The geese left early in year {}. The winter was going to be a hard one.", self.year));
        }
    }

    /// What there is to be told about whoever is coming.
    pub fn warning_of_menace(&self) -> Option<Warning> {
        let m = self.menace?;
        let r = self.ready_for();
        let of = |n: u8| Memory { what: What::Fought, who: 0, n, year: self.year, season: self.season, fresh: 0 };
        let by = self.dwarves.iter().find(|d| d.job == Job::Guarding).or(self.dwarves.first()).map_or(NOBODY, |d| d.name);
        let picture = Piece { at: 0, by, year: self.year, season: self.season, of: of(m.kin as u8), old: false };
        let mut helps = vec![
            format!("Guards: {} now. {} would be good. Press D, pick somebody, press 8.", r.guards, self.guards_wanted()),
            format!("Spears: {} now. They are made at an anvil.", r.spears),
            format!("Traps: {} now, strong doors: {}. Build them with B where they must pass.", r.traps, r.doors),
        ];
        let (title, text) = match m.kin {
            Kin::Slagback => {
                helps.push("Or a wall across every way out of the caves. Then they find no way up.".into());
                ("The ground shakes", format!("{} In {} days they are here. They come for metal and ore. When that is gone, or there is none, they go for people.", self.coming(m.n), m.days))
            }
            Kin::Gleaner => {
                helps.push("Whoever gives them something next time gets another chance.".into());
                ("They will be back", format!("{} is tired of asking. In {} days {} gleaners come, and they will take what food they can carry.", self.chief(), m.days, crate::lore::words(m.n as u32)))
            }
        };
        Some(Warning { title, text, helps, picture })
    }

    pub fn warning_of_winter(&self) -> Option<Warning> {
        let Forecast { food, wood, .. } = self.forecast().filter(|_| self.hard_winter && self.season == Season::Autumn)?;
        let by = self.dwarves.first().map_or(NOBODY, |d| d.name);
        let of = Memory { what: What::Froze, who: 0, n: 0, year: self.year, season: self.season, fresh: 0 };
        let short = |(have, need): (u32, u32)| if have < need { format!("{} are missing", need - have) } else { "enough".into() };
        let helps = vec![
            format!("Food: {} of {}, {}{}", food.0, food.1, short(food), if food.0 < food.1 { ". Press D and send more people to the farm with 3." } else { "." }),
            format!("Wood: {} of {}, {}{}", wood.0, wood.1, short(wood), if wood.0 < wood.1 { ". Press D and send somebody for wood with 4." } else { "." }),
            "The trader comes on day 8 and sells food. Press X.".into(),
            "From level 3 down it is never cold.".into(),
        ];
        let text = "The geese left early. In this winter a meal takes five food, each hearth burns two logs a day, and the cold gets into the house twice as fast.".into();
        Some(Warning { title: "A hard winter is coming", text, helps, picture: Piece { at: 0, by, year: self.year, season: self.season, of, old: false } })
    }

    pub(crate) fn mend_menace(&mut self) {
        self.menace = self.menace.filter(|m| (1..=8).contains(&m.n) && m.days <= 30);
    }
}
