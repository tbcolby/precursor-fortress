//! The fortress simulation. Time advances only through [`World::step`], one
//! tick at a time, so a stopped pump means a stopped game.
//!
//! Numbers: resources are `u32`, change only through [`gain`] / [`spend`]
//! (saturating, capped at [`RES_CAP`]); every dwarf stat is a `u8` changed with
//! saturating or clamped arithmetic. Randomness is a small xorshift generator
//! seeded from the hardware TRNG by the shell and stored in the save, so
//! tests and replays are deterministic.

use crate::deep;
use crate::history::{Ruin, Year};
use crate::menace::{Menace, FROM_YEAR};
use crate::lore::{Did, Piece, Thing};
use crate::life::{Creature, Kind, Wet, MAX_WET};
use crate::mind::{self, Bond, Fear, Grave, Mind, Want, What};
use crate::pack::{Packer, Unpacker};
use crate::path::{step, Finder, Vain};
use crate::tale::{self, Pending, TALES};
use crate::tile::Tile;
use crate::trouble::{Band, Foe, Fray};
use crate::winter::{Harm, Trader};
use crate::work::{Good, Heap, Load, Plan, CARRY, RECIPES};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const MAP_W: usize = 40;
pub const MAP_H: usize = 30;
/// Level 0 is the hill itself, the last one is the bottom.
pub const LEVELS: usize = 12;
/// Cells on one level, and in the whole world.
pub const LEVEL: usize = MAP_W * MAP_H;
pub const CELLS: usize = LEVEL * LEVELS;
/// No resource ever exceeds this.
pub const RES_CAP: u32 = 99_999;
pub const MAX_DWARVES: usize = 12;
pub const TICKS_PER_DAY: u32 = 10;
pub const DAYS_PER_SEASON: u8 = 30;
pub const MAX_MESSAGES: usize = 50;
/// 1: a single level (before 0.3).
/// 2: levels (0.3). 3: people with a mind of their own (0.4).
/// 4: goods that lie about, workshops, a plan (0.5).
/// 5: cold, coats and a trader (0.6). 6: trouble, and what helps against it (0.7).
/// 7: carvings, songs, things with a name (0.8). 8: years, and an old fortress below (0.9).
/// 9: what threatens a fortress from year 3 on (0.10).
pub const SAVE_VERSION: u32 = 9;
/// Highest value of any dwarf stat or skill.
pub const STAT_MAX: u8 = 100;
pub const SKILL_MAX: u8 = 20;
/// Below this a dwarf is miserable and may throw a tantrum.
pub const UNHAPPY: u8 = 35;

/// Something to aim for: what to do, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Goal {
    pub text: &'static str,
    pub how: &'static str,
}

/// Where a goal stands in this list is its number in the save, so new ones go to the end.
/// They are met in the order of [`ORDER`]; the last ones take years.
pub const GOALS: [Goal; 20] = [
    Goal { text: "Dig into the rock", how: "Put the cursor on rock beside a tunnel and press M." },
    Goal { text: "Dig out 5 tiles of rock", how: "R marks a whole block. Somebody comes and digs it." },
    Goal { text: "Have 8 beds", how: "Press B on bare floor. Somebody fetches the wood." },
    Goal { text: "Smelt some metal", how: "Build a furnace with B, and dig ore (the diamonds)." },
    Goal { text: "Welcome an eighth dwarf", how: "Migrants come when there is a spare bed." },
    Goal { text: "See the first winter through", how: "Nothing grows then, and the fire needs a log a day." },
    Goal { text: "Make everyone happy", how: "Enough beds, tables, chairs, food and drink." },
    Goal { text: "Reach a score of 3,000", how: "Dig, build, smelt and brew." },
    Goal { text: "Fill the fortress: 12 dwarves", how: "It takes 12 beds." },
    Goal { text: "Reach a score of 6,000", how: "Metal is worth the most." },
    Goal { text: "Dig down to level 2", how: "Press G on a floor or on stairs. A miner cuts the way down." },
    Goal { text: "Find out what is on level 4", how: "Go down to level 4, then dig sideways until it gets dark." },
    Goal { text: "Reach the bottom, level 11", how: "Down and down. Look out for hooked jaws." },
    Goal { text: "Make a trinket", how: "It takes a bench, metal and a bright stone from below." },
    Goal { text: "Trade before the snow", how: "Somebody comes up the road every autumn. Press X then." },
    Goal { text: "A coat for everybody", how: "The trader has cloth, mushrooms give some. A bench makes coats." },
    Goal { text: "Put up a strong door", how: "3 metal, with B, on the doors to the hill. Others have to break it." },
    Goal { text: "Have a guard with a spear", how: "An anvil makes spears. Then press D and 8 for somebody." },
    Goal { text: "A carving on a wall", how: "Put the cursor on a wall, press B and choose Carving. Then A shows it." },
    Goal { text: "Fill a wall: 6 carvings", how: "Everybody carves what they remember best, in their own time." },
];
const ORDER: [u8; GOALS.len()] = [0, 1, 10, 3, 2, 11, 4, 14, 5, 6, 18, 16, 17, 13, 15, 7, 8, 19, 9, 12];

/// Things that happen once and are then known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    Bitten = 0,
    Flood,
    CaveHigh,
    CaveLow,
    Sea,
    Road,
    Gem,
    Bottom,
}

pub const NAMES: [&str; 72] = [
    "Odda", "Brum", "Tilde", "Karv", "Wenna", "Orsk", "Pell", "Runa", "Gorm", "Hesk", "Marl", "Ysolde", // The first twelve since 0.1.
    "Birk", "Asta", "Tove", "Fenn", "Linnet", "Hob", "Sunni", "Ragna", "Dott", "Ulf", "Maren", "Kettil", "Vigga", "Bram", "Selka", "Joss",
    "Embla", "Stig", "Nessa", "Torv", "Alma", "Grist", "Pia", "Halvor", "Merle", "Skeld", "Ingrith", "Dunn", "Rosk", "Lotta", "Corbin", "Thyra",
    "Wick", "Frida", "Osk", "Belda", "Jorun", "Knut", "Hilde", "Morrow", "Sten", "Varda", "Eddo", "Kaia", "Rolf", "Signe", "Tamsin", "Gant",
    "Nora", "Ebbe", "Yrsa", "Holm", "Petra", "Lund", "Greta", "Ansel", "Mirre", "Bodil", "Oskar", "Vesla",
];

/// Before 0.4 the thirteenth dwarf was called like the first. Whoever came with such a number keeps
/// the name they went by, from this number on.
const OLD_NAMES: u8 = 200;

pub(crate) fn name_of(i: u8) -> &'static str {
    match i.checked_sub(OLD_NAMES) {
        Some(k) => NAMES[k as usize % 12],
        None => NAMES[i as usize % NAMES.len()],
    }
}

/// The number that decides what they look like, which was their number before 0.4.
pub(crate) fn looks_of(i: u8) -> u8 { if i >= OLD_NAMES { i - OLD_NAMES + 12 } else { i } }

/// The new number for a dwarf from before 0.4.
fn renamed(i: u8) -> u8 { if i < 12 { i } else { OLD_NAMES + (i - 12) % 48 } }

/// A fortress that is no more.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Legend {
    pub name: String,
    /// Whole years it stood.
    pub years: u32,
    pub score: u32,
    /// Which book on the shelf is its own. 0 if there is none: it is from before 0.9.
    #[serde(default)]
    pub book: u32,
}

/// Lines the chronicle keeps.
pub const MAX_CHAPTERS: usize = 100;
/// Longest line it takes from a save.
const CHAPTER_LEN: usize = 240;

/// One line of the fortress's history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chapter {
    pub year: u16,
    pub season: Season,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Job {
    Idle,
    Mining,
    Farming,
    Woodcutting,
    // Since 0.5.
    Crafting,
    Hauling,
    /// Whatever comes first for the fortress.
    Helping,
    /// Since 0.7.
    Guarding,
}

impl Job {
    pub const ALL: [Job; 8] = [Job::Idle, Job::Mining, Job::Farming, Job::Woodcutting, Job::Crafting, Job::Hauling, Job::Helping, Job::Guarding];

    pub fn name(self) -> &'static str {
        match self {
            Job::Idle => "Idle",
            Job::Mining => "Mining",
            Job::Farming => "Farming",
            Job::Woodcutting => "Woodcutting",
            Job::Crafting => "Making things",
            Job::Hauling => "Carrying",
            Job::Helping => "Anything",
            Job::Guarding => "Guarding",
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

impl Job {
    /// Farmers always have a farm to walk to; the others may have nothing to do yet.
    fn first_progress(self) -> Progress { if self == Job::Farming { Progress::Walking } else { Progress::Waiting } }
}

/// What a dwarf has set out to do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    #[default]
    None,
    /// Dig out this cell, or cut stairs there. Nobody else sets out for the same one.
    Dig(u16),
    Farm(u16),
    Cut(u16),
    /// Away from something with teeth, for so many turns.
    Flee(u8),
    /// Their own time, for so many turns once they are there.
    Free { want: Want, left: u8 },
    /// Pick up what lies there.
    Fetch(u16),
    /// To the stores, with a load or for a tool.
    Bring,
    /// Work at a workshop: which one, and the number of the recipe.
    Make { at: u16, what: u8 },
    /// Since 0.7: stand up to whoever has come in.
    Fight,
    /// Set a trap again.
    Set(u16),
}

/// How the current job is going.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Progress {
    #[default]
    Waiting,
    Walking,
    Busy,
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
    #[serde(default)]
    pub progress: Progress,
    // What they have done. Missing in saves from before 0.2.
    #[serde(default)]
    pub dug: u16,
    #[serde(default)]
    pub felled: u16,
    /// What people say about them.
    #[serde(default)]
    pub known_for: String,
    // Since 0.3.
    /// The level they are on.
    #[serde(default)]
    pub z: u8,
    #[serde(default)]
    pub errand: Errand,
    /// The way there, a letter a step, the next one last.
    #[serde(default)]
    pub route: String,
    /// Turns before looking for work again.
    #[serde(default)]
    pub rest: u8,
    /// Work done on the cell in hand. Deep rock takes more of it.
    #[serde(default)]
    pub effort: u8,
    /// The deepest level they have stood on.
    #[serde(default)]
    pub deepest: u8,
    /// Since 0.4.
    #[serde(default)]
    pub mind: Mind,
    // Since 0.5.
    #[serde(default)]
    pub skill_making: u8,
    /// Things made at a workshop.
    #[serde(default)]
    pub made: u16,
    #[serde(default)]
    pub load: Option<Load>,
    /// A good pick, and by whom (a name, or 255 if nobody knows).
    #[serde(default)]
    pub pick: Option<u8>,
    // Since 0.6.
    /// How cold they are.
    #[serde(default)]
    pub chill: u8,
    /// A coat, and by whom, as with the pick.
    #[serde(default)]
    pub coat: Option<u8>,
    #[serde(default)]
    pub harm: Harm,
    /// Kinds of work already looked at since the last rest.
    #[serde(default)]
    pub tried: u8,
    // Since 0.7.
    #[serde(default)]
    pub skill_fighting: u8,
    /// A spear, and by whom, as with the pick.
    #[serde(default)]
    pub spear: Option<u8>,
}

impl Dwarf {
    pub fn name(&self) -> &'static str { name_of(self.name) }

    /// The cell they stand on.
    pub fn at(&self) -> usize { cell(self.x as usize, self.y as usize, self.z as usize) }

    /// Lies there hurt, and could do with company.
    pub fn lies_hurt(&self) -> bool { self.route.is_empty() && matches!(self.errand, Errand::Free { want: Want::Rest, .. }) }

    /// Picks the picture and the habits.
    pub fn looks(&self) -> u8 { looks_of(self.name) }

    pub fn doing(&self) -> String {
        if let Errand::Flee(_) = self.errand {
            return "Running away".into();
        }
        if let (Errand::Free { want, .. }, Activity::Working) = (self.errand, self.activity) {
            return want.text(self.route.is_empty());
        }
        match self.activity {
            Activity::Eating(_) => "Eating",
            Activity::Sleeping => "Sleeping",
            Activity::Working => match (self.at_work(), self.progress) {
                (Job::Idle, _) => "Wandering",
                (Job::Mining, Progress::Busy) => "Digging",
                (Job::Mining, Progress::Walking) => "Walking to the dig",
                (Job::Mining, Progress::Waiting) => "Waiting for dig orders",
                (Job::Farming, Progress::Busy) => "Farming",
                (Job::Farming, Progress::Walking) => "Walking to the farm",
                (Job::Farming, Progress::Waiting) => "Waiting for spring",
                (Job::Woodcutting, Progress::Busy) => "Cutting wood",
                (Job::Woodcutting, Progress::Walking) => "Walking to the trees",
                (Job::Woodcutting, Progress::Waiting) => "Looking for trees",
                (Job::Crafting, _) => "Nothing to make just now",
                (Job::Hauling, _) => "Nothing to carry just now",
                (Job::Helping, _) => "Looking for something to do",
                (Job::Guarding, _) => "Keeping an eye on things",
            },
        }
        .into()
    }

    /// The kind of work in hand, or their own if there is none.
    fn at_work(&self) -> Job {
        match self.errand {
            Errand::Dig(_) => Job::Mining,
            Errand::Farm(_) => Job::Farming,
            Errand::Cut(_) => Job::Woodcutting,
            _ => self.job,
        }
    }

    /// What there is to tell about them, for the page about them and for their grave.
    pub fn story(&self) -> String {
        let mut parts = Vec::new();
        if self.dug > 0 {
            parts.push(format!("dug {} tile{}", self.dug, if self.dug == 1 { "" } else { "s" }));
        }
        if self.felled > 0 {
            parts.push(format!("felled {} tree{}", self.felled, if self.felled == 1 { "" } else { "s" }));
        }
        if self.made > 0 {
parts.push(match self.made {
                1 => "made something at a workshop".into(),
                n => format!("made things at a workshop {n} times"),
            });
        }
        if self.deepest > 0 {
            parts.push(format!("been down to level {}", self.deepest));
        }
        let parts = match parts.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
            _ => parts.concat(),
        };
        match (parts.is_empty(), self.known_for.is_empty()) {
            (true, true) => String::new(),
            (false, true) => format!("Has {parts}."),
            (true, false) => format!("Known for {}.", self.known_for),
            (false, false) => format!("Has {parts}. Known for {}.", self.known_for),
        }
    }

    /// One word for how they are, worst news first.
    pub fn mood(&self) -> &'static str {
        if self.health < 50 && self.hunger > 80 {
            "starving"
        } else if self.chill >= crate::winter::FREEZING {
            "freezing"
        } else if self.health < 70 && self.hunger <= 80 {
            "hurt"
        } else if self.hunger > 80 {
            "hungry"
        } else if self.energy < 20 {
            "tired"
        } else if self.happiness < UNHAPPY {
            "miserable"
        } else if self.happiness >= 70 {
            "happy"
        } else {
            "content"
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
    /// Bright stones. None before 0.3.
    #[serde(default)]
    pub gems: u32,
    // None before 0.5.
    #[serde(default)]
    pub picks: u32,
    #[serde(default)]
    pub trinkets: u32,
    // None before 0.6.
    #[serde(default)]
    pub cloth: u32,
    #[serde(default)]
    pub coats: u32,
    // None before 0.7.
    #[serde(default)]
    pub spears: u32,
}

impl Resources {
    pub fn new() -> Self { Self { stone: 30, wood: 20, food: 50, ore: 0, metal: 0, drinks: 20, gems: 0, picks: 0, trinkets: 0, cloth: 0, coats: 0, spears: 0 } }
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
        Tile::Store => ("wood", 0),
        Tile::Furnace => ("stone", 8),
        Tile::Hearth => ("stone", 6),
        Tile::Still => ("wood", 5),
        Tile::Bench => ("wood", 4),
        Tile::Gate => ("metal", 3),
        Tile::Trap => ("metal", 2),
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
            BuildError::Occupied => "Somebody is in the way",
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
    /// There is nothing below the bottom, or something there that must not be cut through.
    NoDeeper,
    /// Stairs already go down here.
    Already,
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
    /// Goals met, tiles dug and the best score of any fortress here. Missing in older saves.
    #[serde(default)]
    pub goals_met: u8,
    #[serde(default)]
    pub dug: u32,
    #[serde(default)]
    pub best: u32,
    // The story. Missing in saves from before 0.2.
    #[serde(default)]
    pub title: u16,
    #[serde(default)]
    pub chapters: Vec<Chapter>,
    #[serde(default)]
    pub tale: Option<Pending>,
    #[serde(default)]
    pub told: u16,
    #[serde(default)]
    pub quiet_days: u8,
    #[serde(default)]
    pub cat: Option<(u8, u8)>,
    // What is under the hill. Missing in saves from before 0.3, which had only the hill.
    /// Levels 1 and down, packed (see [`pack`]).
    #[serde(default)]
    pub deep: String,
    /// Which cells anybody has seen, packed.
    #[serde(default)]
    pub known: String,
    /// Orders for stairs.
    #[serde(default)]
    pub stairs: Vec<u16>,
    #[serde(default)]
    pub creatures: Vec<Creature>,
    #[serde(default)]
    pub wet: Vec<Wet>,
    #[serde(default)]
    pub flood: u8,
    /// Things found, one bit each.
    #[serde(default)]
    pub found: u32,
    /// Goals met, one bit each. Replaces `goals_met`.
    #[serde(default)]
    pub goals: u32,
    // The people. Missing in saves from before 0.4.
    #[serde(default)]
    pub bonds: Vec<Bond>,
    #[serde(default)]
    pub graves: Vec<Grave>,
    #[serde(default)]
    pub small_talk: u8,
    // Work. Missing in saves from before 0.5.
    #[serde(default)]
    pub heaps: Vec<Heap>,
    #[serde(default)]
    pub plan: Plan,
    #[serde(default)]
    pub makers: Vec<u8>,
    // Winter. Missing in saves from before 0.6.
    #[serde(default)]
    pub fire: bool,
    #[serde(default)]
    pub trader: Option<Trader>,
    #[serde(default)]
    pub wish: Option<Good>,
    #[serde(default)]
    pub visits: u8,
    #[serde(default)]
    pub traded: bool,
    #[serde(default)]
    pub quiet_fire: u8,
    #[serde(default)]
    pub tailors: Vec<u8>,
    // Trouble. Missing in saves from before 0.7.
    #[serde(default)]
    pub foes: Vec<Foe>,
    #[serde(default)]
    pub band: Band,
    #[serde(default)]
    pub fray: Option<Fray>,
    #[serde(default)]
    pub smiths: Vec<u8>,
    // Art. Missing in saves from before 0.8.
    #[serde(default)]
    pub order: u16,
    #[serde(default)]
    pub pieces: Vec<Piece>,
    #[serde(default)]
    pub things: Vec<Thing>,
    #[serde(default)]
    pub to_carve: Vec<u16>,
    #[serde(default)]
    pub quiet_art: u8,
    // History. Missing in saves from before 0.9.
    #[serde(default)]
    pub annals: Vec<Year>,
    #[serde(default)]
    pub ruin: Option<Ruin>,
    // Danger. Missing in saves from before 0.10.
    #[serde(default)]
    pub menace: Option<Menace>,
    #[serde(default)]
    pub menaces: u8,
    #[serde(default)]
    pub hard_winter: bool,
    #[serde(default)]
    pub lesson: u8,
}

#[derive(Clone, PartialEq, Eq)]
pub struct World {
    map: Vec<Tile>,
    /// DIG, STAIRS, KNOWN and TARGET for each cell.
    flags: Vec<u8>,
    /// How many of each tile, by its place in [`Tile::ALL`].
    counts: [u16; Tile::ALL.len()],
    /// Cells with an order, in order.
    orders: Vec<u16>,
    pub creatures: Vec<Creature>,
    pub(crate) wet: Vec<Wet>,
    /// Cells the water still wants to reach.
    pub(crate) flood: u8,
    found: u32,
    pub(crate) finder: Finder,
    seen_down_to: usize,
    /// Searches for a way that are left in this turn.
    pub(crate) searches: u8,
    pub dwarves: Vec<Dwarf>,
    pub resources: Resources,
    pub year: u16,
    pub season: Season,
    pub day: u8,
    pub tick: u32,
    messages: VecDeque<String>,
    rng: u32,
    /// Dwarves that have ever lived here; picks the next name.
    pub(crate) arrivals: u8,
    goals: u32,
    pub(crate) dug: u32,
    /// Highest score this fortress, or an earlier one on this device, has had.
    pub best: u32,
    /// Picks the fortress's name.
    pub(crate) title: u16,
    chapters: VecDeque<Chapter>,
    /// A story waiting for an answer.
    tale: Option<Pending>,
    /// Stories told so far, one bit each.
    told: u16,
    /// Days until the next one.
    quiet_days: u8,
    /// Where the cat is, if there is one.
    pub cat: Option<(u8, u8)>,
    /// Between two of them each. Whoever never met has none.
    pub(crate) bonds: Vec<Bond>,
    pub graves: Vec<Grave>,
    /// Days until the chronicle takes another small thing.
    pub(crate) small_talk: u8,
    /// What lies about.
    pub heaps: Vec<Heap>,
    pub plan: Plan,
    /// Who made the good picks nobody has taken yet, by name.
    pub(crate) makers: Vec<u8>,
    /// The fires were fed today.
    pub(crate) fire: bool,
    pub trader: Option<Trader>,
    /// What the trader should bring next year.
    pub wish: Option<Good>,
    pub(crate) visits: u8,
    /// There has been a deal, ever.
    pub(crate) traded: bool,
    /// Days until somebody tells a story by the fire again.
    pub(crate) quiet_fire: u8,
    /// Who sewed the coats nobody has taken yet, by name.
    pub(crate) tailors: Vec<u8>,
    pub foes: Vec<Foe>,
    pub band: Band,
    /// What has happened since somebody came in.
    pub fray: Option<Fray>,
    /// Who forged the spears nobody has taken yet, by name.
    pub(crate) smiths: Vec<u8>,
    /// Picks who comes, one after another. 0 before 0.8: always the same.
    pub(crate) order: u16,
    /// Carvings and songs.
    pub(crate) pieces: Vec<Piece>,
    /// Picks and spears with a name.
    pub(crate) things: Vec<Thing>,
    /// Where somebody is to carve something.
    pub(crate) to_carve: Vec<u16>,
    /// Days until somebody carves a wall unasked again.
    pub(crate) quiet_art: u8,
    /// The years so far, in numbers.
    pub(crate) annals: Vec<Year>,
    /// What lies below because another fortress stood here.
    pub(crate) ruin: Option<Ruin>,
    /// Who has been announced, and when they are here.
    pub(crate) menace: Option<Menace>,
    /// How often that has happened.
    pub(crate) menaces: u8,
    /// This year's winter is a hard one.
    pub(crate) hard_winter: bool,
    /// Which of the first lessons is open. 0: none. The simulation never looks at it.
    pub lesson: u8,
}

impl std::fmt::Debug for World {
    /// The whole of it would be fourteen thousand cells.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "World({}, tick {}, {} dwarves, {:?})", self.name(), self.tick, self.dwarves.len(), self.resources)
    }
}

/// The first story comes on this day.
const FIRST_TALE: u8 = 4;

/// Orders and what is known, a bit each in `flags`.
const DIG: u8 = 1;
const STAIRS: u8 = 2;
const KNOWN: u8 = 4;
/// Set only while a search runs.
const TARGET: u8 = 8;
/// A search may look at the whole world, so a turn has only so many.
const SEARCHES: u8 = 2;

pub(crate) const fn idx(x: usize, y: usize) -> usize { y * MAP_W + x }

/// The number of a cell. They run row by row and level by level.
pub const fn cell(x: usize, y: usize, z: usize) -> usize { z * LEVEL + y * MAP_W + x }

/// Column, row and level of a cell.
pub const fn xyz(i: usize) -> (usize, usize, usize) { (i % MAP_W, i % LEVEL / MAP_W, i / LEVEL) }

/// `rock rock rock ore` becomes `^3*`: a count follows the sign unless it is 1.
fn pack(signs: impl Iterator<Item = char>) -> String {
    let mut out = String::new();
    let mut last: Option<(char, u32)> = None;
    let mut put = |c: char, n: u32| {
        out.push(c);
        if n > 1 {
            out.push_str(&n.to_string());
        }
    };
    for c in signs {
        last = match last {
            Some((l, n)) if l == c => Some((l, n + 1)),
            Some((l, n)) => {
                put(l, n);
                Some((c, 1))
            }
            None => Some((c, 1)),
        };
    }
    if let Some((l, n)) = last {
        put(l, n);
    }
    out
}

/// The signs again, or `None` if there are not exactly `len`.
fn unpack(s: &str, len: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    let mut it = s.bytes().peekable();
    while let Some(c) = it.next() {
        let mut n = 0usize;
        while let Some(d) = it.peek().filter(|d| d.is_ascii_digit()).map(|d| d - b'0') {
            n = n * 10 + d as usize;
            it.next();
            if n > len {
                return None;
            }
        }
        if c.is_ascii_digit() || out.len() + n.max(1) > len {
            return None;
        }
        out.resize(out.len() + n.max(1), c);
    }
    (out.len() == len).then_some(out)
}

impl World {
    /// No fortress at all, only the place for one: it holds next to no memory while another is
    /// being loaded. Nobody lives there and nothing happens.
    pub fn nowhere(seed: u32) -> Self {
        let s = seed ^ 0x9E37_79B9;
        World {
            map: Vec::new(),
            flags: Vec::new(),
            counts: [0; Tile::ALL.len()],
            orders: Vec::new(),
            creatures: Vec::new(),
            wet: Vec::new(),
            flood: 0,
            found: 0,
            finder: Finder::default(),
            searches: SEARCHES,
            seen_down_to: 0,
            dwarves: Vec::new(),
            resources: Resources::new(),
            year: 1,
            season: Season::Spring,
            day: 1,
            tick: 0,
            messages: VecDeque::new(),
            rng: if s == 0 { 1 } else { s },
            arrivals: 0,
            goals: 0,
            dug: 0,
            best: 0,
            title: (s ^ s >> 16) as u16,
            chapters: VecDeque::new(),
            tale: None,
            told: 0,
            quiet_days: FIRST_TALE,
            cat: None,
            bonds: Vec::new(),
            graves: Vec::new(),
            small_talk: 0,
            heaps: Vec::new(),
            plan: Plan::default(),
            makers: Vec::new(),
            fire: false,
            trader: None,
            wish: None,
            visits: 0,
            traded: false,
            quiet_fire: 0,
            tailors: Vec::new(),
            foes: Vec::new(),
            band: Band::default(),
            fray: None,
            smiths: Vec::new(),
            order: 0,
            pieces: Vec::new(),
            things: Vec::new(),
            to_carve: Vec::new(),
            quiet_art: 0,
            annals: Vec::new(),
            ruin: None,
            menace: None,
            menaces: 0,
            hard_winter: false,
            lesson: 0,
        }
    }

    pub fn is_nowhere(&self) -> bool { self.map.is_empty() }

    /// A new fortress. `seed` should come from the TRNG.
    pub fn new(seed: u32) -> Self { World::over(seed, None) }

    /// A new fortress where an old one stood.
    pub fn over(seed: u32, ruin: Option<Ruin>) -> Self {
        let mut w = World::nowhere(seed);
        w.order = (w.title as u32).wrapping_mul(40_503) as u16 | 1;
        w.map = vec![Tile::Rock; CELLS];
        w.flags = vec![0; CELLS];
        for _ in 0..8 {
            w.rand();
        }
        w.count();
        w.generate_map();
        w.first_stores();
        w.first_hearth();
        let seed = w.deep_seed();
        w.creatures = deep::make(&mut w.map, seed);
        w.count();
        w.flags[..LEVEL].fill(KNOWN);
        w.ruin = ruin;
        w.spawn_dwarves();
        w.old_acquaintances();
        w.add_message("The fortress is founded!");
        w.write_down(format!("Seven dwarves came to the hill and called it {}.", w.name()));
        if let Some(r) = w.ruin.take() {
            w.bury(r);
        }
        w.count_year(|_| {});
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
    pub(crate) fn below(&mut self, n: u32) -> u32 { ((self.rand() as u64 * n as u64) >> 32) as u32 }

    // ---- map access ----

    /// What is at `(x, y)` on the hill, level 0. Outside the map everything is wall.
    pub fn get(&self, x: usize, y: usize) -> Tile {
        if x < MAP_W && y < MAP_H {
            self.map[idx(x, y)]
        } else {
            Tile::Wall
        }
    }

    /// What is in a cell, on any level.
    pub fn tile(&self, i: usize) -> Tile { self.map.get(i).copied().unwrap_or(Tile::Wall) }

    pub(crate) fn cells(&self) -> &[Tile] { &self.map }

    pub fn is_marked(&self, x: usize, y: usize) -> bool { x < MAP_W && y < MAP_H && self.is_order(idx(x, y)) }

    /// Somebody is to dig here, or to cut stairs.
    pub fn is_order(&self, i: usize) -> bool { self.flags.get(i).is_some_and(|f| f & (DIG | STAIRS) != 0) }

    pub fn is_stairs_order(&self, i: usize) -> bool { self.flags.get(i).is_some_and(|f| f & STAIRS != 0) }

    /// Seen by anybody yet. The rest is drawn as rock, whatever it is.
    pub fn is_known(&self, i: usize) -> bool { self.flags.get(i).is_some_and(|f| f & KNOWN != 0) }

    pub fn dwarf_at(&self, x: usize, y: usize) -> Option<usize> { self.who(idx(x, y)).filter(|_| x < MAP_W && y < MAP_H) }

    /// The dwarf in a cell.
    pub fn who(&self, i: usize) -> Option<usize> { self.dwarves.iter().position(|d| d.at() == i) }

    /// The deepest level anybody has seen.
    pub fn deepest(&self) -> usize { self.seen_down_to }

    fn deep_seed(&self) -> u32 { (self.title as u32).wrapping_mul(0x9E37_79B1) ^ 0x00DE_E700 }

    /// Remember that something was found. True the first time.
    pub(crate) fn first(&mut self, what: Found) -> bool {
        let new = !self.has_found(what);
        self.found |= 1 << what as u32;
        new
    }

    pub fn has_found(&self, what: Found) -> bool { self.found >> what as u32 & 1 == 1 }

    pub fn has_found_any_cave(&self) -> bool { [Found::CaveHigh, Found::CaveLow, Found::Sea, Found::Road].into_iter().any(|f| self.has_found(f)) }

    fn set(&mut self, x: usize, y: usize, t: Tile) {
        if x < MAP_W && y < MAP_H {
            self.put(idx(x, y), t);
        }
    }

    pub(crate) fn put(&mut self, i: usize, t: Tile) {
        self.counts[self.map[i] as usize] = self.counts[self.map[i] as usize].saturating_sub(1);
        self.counts[t as usize] += 1;
        self.map[i] = t;
        self.finder.changes = self.finder.changes.wrapping_add(1);
        if !t.walkable() {
            self.clear_away(i);
        }
        if self.cat.is_some_and(|(x, y)| idx(x as usize, y as usize) == i) && !t.walkable() {
            // It steps aside, and if it can't, it goes to somebody.
            let aside = World::around(i).find(|&c| c < LEVEL && self.tile(c).walkable()).map(xyz);
            let to = aside.or_else(|| self.dwarves.iter().find(|d| d.z == 0).map(|d| (d.x as usize, d.y as usize, 0)));
            self.cat = to.map(|(x, y, _)| (x as u8, y as u8));
        }
    }

    fn count(&mut self) {
        self.counts = [0; Tile::ALL.len()];
        for t in &self.map {
            self.counts[*t as usize] += 1;
        }
    }

    /// How many of a tile there are, on all levels.
    pub fn how_many(&self, t: Tile) -> usize { self.counts[t as usize] as usize }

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
        let jobs = [Job::Helping, Job::Helping, Job::Helping, Job::Helping, Job::Helping, Job::Helping, Job::Farming];
        for (i, (x, y)) in spots.into_iter().enumerate() {
            let d = self.new_dwarf(x, y, jobs[i]);
            self.dwarves.push(d);
        }
    }

    pub(crate) fn new_dwarf(&mut self, x: usize, y: usize, job: Job) -> Dwarf {
        let name = self.next_name();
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
            progress: job.first_progress(),
            dug: 0,
            felled: 0,
            known_for: String::new(),
            z: 0,
            errand: Errand::None,
            route: String::new(),
            rest: 0,
            effort: 0,
            deepest: 0,
            mind: Mind::of(self.title, name),
            skill_making: 1 + (name ^ self.title as u8) % 6,
            made: 0,
            load: None,
            pick: None,
            tried: 0,
            chill: 0,
            coat: None,
            harm: Harm::Hunger,
            skill_fighting: 0,
            spear: None,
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

    // ---- the story ----

    /// What the fortress is called.
    pub fn name(&self) -> String {
        const FIRST: [&str; 16] = [
            "Copper", "Ash", "Lantern", "Old", "Raven", "Salt", "Winter", "Bramble", "Iron", "Hollow", "Moss", "Thunder", "Candle", "Otter",
            "Slate", "Honey",
        ];
        const LAST: [&str; 16] = [
            "gate", "deep", "hearth", "stair", "hold", "delve", "hall", "door", "forge", "rest", "mouth", "well", "cairn", "vault", "burrow",
            "hill",
        ];
        format!("{}{}", FIRST[self.title as usize % 16], LAST[self.title as usize / 16 % 16])
    }

    /// What is left when it is over.
    pub fn legend(&self) -> Legend {
        Legend { name: self.name(), years: (self.year as u32).saturating_sub(1), score: self.fortress_score(), book: 0 }
    }

    /// Put something in the chronicle, for ever.
    pub(crate) fn write_down(&mut self, text: String) {
        self.chapters.push_back(Chapter { year: self.year, season: self.season, text });
        if self.chapters.len() > MAX_CHAPTERS {
            let k = self.least_line();
            self.chapters.remove(k);
        }
    }

    /// The line the book can best do without: the first that is written again later, word for word, or
    /// else the first of the year that has the most. The founding stays, and so does whatever tells
    /// of a death.
    fn least_line(&self) -> usize {
        let all = &self.chapters;
        let dead = |t: &str| self.graves.iter().any(|g| t.starts_with(g.name()));
        let again = (1..all.len()).find(|&k| all.iter().skip(k + 1).any(|c| c.text == all[k].text));
        let of = |year: u16| all.iter().filter(|c| c.year == year).count();
        again.unwrap_or_else(|| (1..all.len()).max_by_key(|&k| (!dead(&all[k].text), of(all[k].year), usize::MAX - k)).unwrap_or(0))
    }

    pub fn chapters(&self) -> &VecDeque<Chapter> { &self.chapters }

    /// The story waiting for an answer, with its dwarves.
    pub fn tale(&self) -> Option<(&'static tale::Tale, &'static str, &'static str)> {
        let p = self.tale?;
        Some((&TALES[p.id as usize % tale::COUNT], name_of(p.who), name_of(p.other)))
    }

    /// Whether the stores can pay for answer 0 or 1.
    pub fn can_answer(&self, choice: usize) -> bool { self.tale.is_some_and(|p| tale::affordable(self, p.id, choice)) }

    /// Answer it with 0 or 1. Returns what came of it.
    pub fn answer(&mut self, choice: usize) -> Option<String> {
        let p = self.tale.take()?;
        let (text, known_for) = tale::answer(self, p, choice);
        if !known_for.is_empty() {
            for d in self.dwarves.iter_mut().filter(|d| d.name == p.who) {
                d.known_for = known_for.to_string();
            }
        }
        // The news has one line for it, the chronicle all of them.
        self.add_message(&match text.split_once(". ") {
            Some((first, _)) => format!("{first}."),
            None => text.clone(),
        });
        self.write_down(text.clone());
        Some(text)
    }

    fn maybe_tale(&mut self) {
        self.quiet_days = self.quiet_days.saturating_sub(1);
        if self.quiet_days > 0 || self.dwarves.len() < 2 {
            return;
        }
        if self.tale.is_some() {
            // Nobody answered. The second choice is what happens by itself.
            self.answer(1);
        }
        const ALL: u16 = (1 << tale::COUNT) - 1;
        if self.told & ALL == ALL {
            self.told = 0;
        }
        self.quiet_days = 12 + self.below(12) as u8;
        // Only what fits what is going on, and with the people it fits.
        let open: Vec<u8> = (0..tale::COUNT as u8).filter(|i| self.told >> i & 1 == 0 && tale::fits(self, *i)).collect();
        if open.is_empty() {
            if self.told.count_ones() > 6 {
                // What is left may never fit. Begin again.
                self.told = 0;
            }
            return;
        }
        let id = open[self.below(open.len() as u32) as usize];
        self.told |= 1 << id;
        let (who, other) = tale::cast(self, id);
        self.tale = Some(Pending { id, who, other });
    }

    /// Whose grave is in this cell.
    pub fn grave_at(&self, i: usize) -> Option<&Grave> { self.graves.iter().find(|g| g.at as usize == i) }

    /// Something from the past worth cutting in stone.
    pub(crate) fn carving_subject(&self) -> String {
        let cat = self.cat.is_some();
        match self.chapters.iter().rev().find(|c| c.text.starts_with("A star") || c.text.contains("knocked") || c.text.contains("feast")) {
            Some(c) if c.text.starts_with("A star") => "the night the star fell".into(),
            Some(c) if c.text.contains("knocked") => "a hand knocking on a wall".into(),
            Some(_) => "everybody at one table".into(),
            None if cat => "a cat, asleep".into(),
            None => "seven dwarves looking up at a hill".into(),
        }
    }

    pub(crate) fn adopt_cat(&mut self, who: u8) {
        // With whoever let it in, or in the hall if they are down below.
        let friend = self.dwarves.iter().find(|d| d.name == who && d.z == 0).map(|d| (d.x, d.y));
        let hall = || (idx(0, 7)..LEVEL).chain(0..LEVEL).find(|&i| self.map[i].walkable()).map(|i| ((i % MAP_W) as u8, (i / MAP_W) as u8));
        self.cat = friend.or_else(hall);
    }

    /// The cat goes where it likes, mostly nowhere.
    fn move_cat(&mut self) {
        let Some((x, y)) = self.cat else { return };
        if self.below(3) > 0 {
            return;
        }
        let (nx, ny) = [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))][self.below(4) as usize];
        if self.get(nx as usize, ny as usize).walkable() {
            self.cat = Some((nx, ny));
        }
    }

    // ---- the tick ----

    pub fn step(&mut self) {
        if self.is_over() {
            return;
        }
        self.tick = self.tick.saturating_add(1);
        if self.tick % TICKS_PER_DAY == 0 {
            self.advance_day();
            self.maybe_tale();
        }
        // Another one begins each turn, so that everybody gets to look for a way.
        let fires = if self.season == Season::Winter && self.tick % 5 == 0 { self.hearths() } else { Vec::new() };
        let n = self.dwarves.len();
        for i in 0..if self.tick % 5 == 0 { n } else { 0 } {
            self.feel_the_cold(i, &fires);
        }
        for k in 0..n {
            self.tick_dwarf((k + self.tick as usize) % n);
        }
        self.move_foes();
        self.searches = SEARCHES;
        if self.tick % 3 == 0 {
            self.move_cat();
        }
        self.move_creatures();
        self.move_water();
        self.live_together();
        // Remove the dead.
        let mut k = 0;
        while k < self.dwarves.len() {
            if self.dwarves[k].health == 0 {
                let d = self.dwarves.remove(k);
                self.count_year(|y| y.died = y.died.saturating_add(1));
                self.add_message(&format!("{} {}.", d.name(), d.harm.died()));
                let mut stayed = None;
                if matches!(d.harm, Harm::Gleaners | Harm::Slagback) {
                    self.tell_beginning();
                    stayed = self.tell_why_they_stayed(d.name);
                }
                self.write_down(format!("{} {}. {}", d.name(), d.harm.died(), d.story()).trim_end().to_string());
                // Nobody asks about somebody who is gone.
                self.tale = self.tale.filter(|p| p.who != d.name && p.other != d.name);
                if let Some(l) = d.load {
                    self.leave(d.at(), l.good, l.n as u32);
                }
                if let Some(maker) = d.pick {
                    self.leave(d.at(), Good::Picks, 1);
                    self.makers.push(maker);
                }
                if let Some(maker) = d.coat {
                    self.leave(d.at(), Good::Coats, 1);
                    self.tailors.push(maker);
                }
                if let Some(maker) = d.spear {
                    self.leave(d.at(), Good::Spears, 1);
                    self.smiths.push(maker);
                }
                self.mourn(&d, stayed);
                self.let_go(d.name);
            } else {
                k += 1;
            }
        }
        if self.tick % 5 == 0 {
            self.best = self.best.max(self.fortress_score());
        }
        if self.is_over() {
            self.add_message("The last dwarf is dead. The fortress has fallen.");
            self.write_down(format!("{} stands empty.", self.name()));
            return;
        }
        if self.tick % 30 == 0 {
            if self.resources.drinks == 1 {
                self.last_drink();
            }
            self.resources.drinks = self.resources.drinks.saturating_sub(1);
        }
        if self.tick % 50 == 0 {
            self.random_event();
        }
        if self.goal().is_some() && self.goal_reached() {
            const DEEDS: [&str; GOALS.len()] = [
                "The first pickaxe was lifted.",
                "The first tunnel was dug.",
                "There were eight beds, and nobody slept on the floor.",
                "The first metal ran from the forge.",
                "An eighth dwarf came to stay.",
                "The first winter was behind them.",
                "For once, everybody was happy at the same time.",
                "People in the valley began to talk of the place.",
                "The hill was full: twelve dwarves.",
                "Its name was known as far as the sea.",
                "The stairs went down two levels, and there was more below.",
                "",
                "They had come to the bottom of the world.",
                "Now they made things nobody needed, only because they were beautiful.",
                "",
                "Everybody had a coat.",
                "Now there was a door that had to be broken to come in.",
                "",
                "",
                "Whoever walked through the fortress now could read what had happened in it.",
            ];
            let id = self.next_goal().unwrap_or(0);
            if !DEEDS[id].is_empty() {
                self.write_down(DEEDS[id].to_string());
            }
            self.goals |= 1 << id;
            // What was done long ago is no news: it counts, and the book says nothing.
            while self.goal_reached() {
                self.goals |= 1 << self.next_goal().unwrap_or(0);
            }
            for d in &mut self.dwarves {
                d.happiness = d.happiness.saturating_add(10).min(STAT_MAX);
            }
            let next = self.goal().map_or("That was the last goal. Long may you rule!".to_string(), |g| format!("Next: {}.", g.text));
            self.add_message(&format!("Goal met! {next}"));
        }
    }

    // ---- goals ----

    fn next_goal(&self) -> Option<usize> { ORDER.iter().map(|g| *g as usize).find(|g| self.goals >> g & 1 == 0) }

    /// What to aim for now, or `None` when every goal is met.
    pub fn goal(&self) -> Option<&'static Goal> { self.next_goal().map(|g| &GOALS[g]) }

    pub fn goals_met(&self) -> usize { self.goals.count_ones() as usize }

    fn goal_reached(&self) -> bool {
        match self.next_goal() {
            Some(0) => self.dug > 0,
            Some(1) => self.dug >= 5,
            Some(2) => self.bed_count() >= 8,
            Some(3) => self.resources.metal > 0,
            Some(4) => self.dwarves.len() >= 8,
            Some(5) => self.year >= 2,
            Some(6) => self.dwarves.iter().all(|d| d.happiness >= 70),
            Some(7) => self.fortress_score() >= 3000,
            Some(8) => self.dwarves.len() >= MAX_DWARVES,
            Some(9) => self.fortress_score() >= 6000,
            Some(10) => self.deepest() >= 2,
            Some(11) => self.has_found(Found::CaveHigh),
            Some(12) => self.has_found(Found::Bottom),
            Some(13) => self.all_of(Good::Trinkets) > 0,
            Some(14) => self.traded,
            Some(18) => self.carvings() > 0,
            Some(19) => self.carvings() >= 6,
            Some(16) => self.how_many(Tile::Gate) > 0,
            Some(17) => self.dwarves.iter().any(|d| d.job == Job::Guarding && d.spear.is_some()),
            Some(15) => self.dwarves.iter().all(|d| d.coat.is_some()),
            _ => false,
        }
    }

    fn advance_day(&mut self) {
        self.day += 1;
        self.small_talk = self.small_talk.saturating_sub(1);
        self.quiet_art = self.quiet_art.saturating_sub(1);
        self.another_day();
        self.who_comes();
        self.spoil();
        if self.day <= DAYS_PER_SEASON {
            self.road();
            self.feed_the_fire();
            self.tell_by_the_fire();
            if self.season == Season::Autumn && self.day == 20 {
                self.warn_of_winter();
            }
            return;
        }
        self.day = 1;
        self.season = self.season.next();
        if self.season == Season::Spring {
            self.count_year(|_| {});
            self.year = self.year.saturating_add(1);
            self.count_year(|_| {});
            self.add_message(&format!("Year {} begins!", self.year));
        }
        self.add_message(&format!("{} has arrived.", self.season.name()));
        self.feed_the_fire();
        match self.season {
            Season::Autumn => {
                let mut n = 0u32;
                for i in 0..LEVEL {
                    if self.map[i] == Tile::Crop {
                        self.put(i, Tile::Farm);
                        self.leave(i, Good::Food, 5);
                        n += 1;
                    }
                }
                if n > 0 {
                    self.look_again();
                    self.add_message(&format!("Harvest! {} food lies in the fields.", n * 5));
                }
                self.look_at_the_geese();
                self.warn_of_winter();
            }
            Season::Spring => {
                self.hard_winter = false;
                let farmers = self.dwarves.iter().filter(|d| matches!(d.job, Job::Farming | Job::Helping)).count().min(3);
                let capacity = 6 + 2 * farmers;
                let mut planted = 0;
                for i in 0..LEVEL {
                    if self.map[i] == Tile::Farm && planted < capacity {
                        self.put(i, Tile::Crop);
                        planted += 1;
                    }
                }
                if planted > 0 {
                    self.add_message(&format!("{planted} crops planted."));
                }
                self.grow_trees();
                self.grow_fungus();
            }
            _ => {}
        }
    }

    /// New trees on the surface each spring, so wood never runs out for good. A tree only grows
    /// where no other stands next to it, and not by the pond or the way in, so trees can't fence
    /// anybody off.
    fn grow_trees(&mut self) {
        let mut grown = 0;
        for y in 0..5usize {
            for x in 0..MAP_W {
                let by_pond = x <= 6 && y >= 2;
                if by_pond || (18..=21).contains(&x) || self.get(x, y) != Tile::Grass || self.dwarf_at(x, y).is_some() {
                    continue;
                }
                let crowded = (x.saturating_sub(1)..=x + 1)
                    .any(|nx| (y.saturating_sub(1)..=y + 1).any(|ny| ny < 5 && nx < MAP_W && self.get(nx, ny) == Tile::Tree));
                if !crowded && self.below(4) == 0 {
                    self.set(x, y, Tile::Tree);
                    grown += 1;
                }
            }
        }
        if grown > 0 {
            self.add_message(&format!("{grown} young trees on the surface."));
        }
    }

    fn tick_dwarf(&mut self, i: usize) {
        let food = self.food_left();
        let tick = self.tick;
        // Needs, every 5 ticks.
        if tick % 5 == 0 {
            let d = &mut self.dwarves[i];
            d.hunger = d.hunger.saturating_add(3).min(STAT_MAX);
            d.energy = d.energy.saturating_sub(2);
            if d.hunger >= STAT_MAX && food == 0 {
                d.health = d.health.saturating_sub(2);
                d.harm = Harm::Hunger;
                if !d.mind.memories.iter().any(|m| m.what == What::Hungry && m.fresh > 30) {
                    self.remember(i, What::Hungry, 0, 0);
                }
            }
            self.heal(i);
            self.wakes_up(i);
            let cold = self.too_cold(i);
            let d = &mut self.dwarves[i];
            if d.activity == Activity::Working {
                if d.hunger > 80 && food > 0 {
                    d.hunger = d.hunger.saturating_sub(40);
                    d.activity = Activity::Eating(2);
                    self.eat();
                } else if d.energy < 20 && !cold {
                    d.activity = Activity::Sleeping;
                }
            }
        }
        // Happiness drifts towards what their life deserves.
        if tick % 5 == 0 {
            let goal = self.contentment(i);
            let h = &mut self.dwarves[i].happiness;
            *h = if *h < goal { (*h + 2).min(goal) } else { h.saturating_sub(1).max(goal) };
        }
        if self.dwarves[i].activity == Activity::Working {
            if !matches!(self.dwarves[i].errand, Errand::Flee(_)) {
                self.takes_fright(i);
            }
            self.work(i);
            return;
        }
        // Eating and sleeping go on every 3 ticks.
        if tick % 3 != 0 {
            return;
        }
        let d = &mut self.dwarves[i];
        match d.activity {
            Activity::Eating(n) => {
                d.hunger = d.hunger.saturating_sub(10);
                d.activity = if n <= 1 { Activity::Working } else { Activity::Eating(n - 1) };
                if n <= 1 {
                    // After a meal an hour is their own.
                    d.mind.leisure = 3;
                }
            }
            Activity::Sleeping => {
                d.energy = d.energy.saturating_add(10).min(STAT_MAX);
                if d.energy > 80 {
                    d.activity = Activity::Working;
                }
            }
            Activity::Working => {}
        }
    }

    /// One turn of a working day: a step on the way, or a stroke of work every 3 ticks.
    fn work(&mut self, i: usize) {
        if let Errand::Flee(left) = self.dwarves[i].errand {
            self.dwarves[i].errand = if left > 1 { Errand::Flee(left - 1) } else { Errand::None };
            if self.dwarves[i].route.is_empty() && left > 1 {
                self.look_for_safety(i);
            }
            self.walk(i);
            return;
        }
        if self.meets_trouble(i) {
            return;
        }
        self.think(i);
        if self.dwarves[i].errand == Errand::None && self.dwarves[i].job != Job::Idle {
            self.look_for_work(i);
        }
        if !self.dwarves[i].route.is_empty() {
            self.dwarves[i].progress = Progress::Walking;
            self.walk(i);
            return;
        }
        if let Errand::Free { want, left } = self.dwarves[i].errand {
            self.pass_time(i, want, left);
            return;
        }
        match self.dwarves[i].errand {
            Errand::Fetch(p) => return self.pick_up(i, p as usize),
            Errand::Bring => return self.put_away(i),
            _ => {}
        }
        // A good pick strikes every other turn instead of every third.
        let beat = if matches!((self.dwarves[i].errand, self.dwarves[i].pick), (Errand::Dig(_), Some(_))) { 2 } else { 3 };
        if self.tick % beat != 0 {
            return;
        }
        match self.dwarves[i].errand {
            Errand::Dig(p) => self.work_mining(i, p as usize),
            Errand::Cut(p) => self.work_cutting(i, p as usize),
            Errand::Farm(p) => self.work_farming(i, p as usize),
            Errand::Set(p) => self.work_trap(i, p as usize),
            Errand::Make { at, what } => self.work_making(i, at as usize, what as usize),
            _ => {
                self.dwarves[i].progress = Progress::Waiting;
                self.wander(i);
            }
        }
    }

    /// Whether to do something of their own now: when hurt, when a friend is, after a meal, and
    /// often when they have no job.
    fn think(&mut self, i: usize) {
        let d = &self.dwarves[i];
        let hurt = d.health < mind::HURT && d.hunger < 90;
        let free = matches!(d.errand, Errand::Free { .. });
        if d.job != Job::Idle && !free && !hurt && self.tick % 10 == i as u32 % 10 && self.friend_in_need(i).is_some() {
            // Whatever it was can wait.
            let d = &mut self.dwarves[i];
            d.errand = Errand::None;
            d.route.clear();
            d.mind.leisure = 1;
        }
        let resting = matches!(self.dwarves[i].errand, Errand::Free { want: Want::Rest, .. });
        if hurt && !resting {
            let d = &mut self.dwarves[i];
            d.errand = Errand::None;
            d.route.clear();
        }
        // Too cold to go on with anything.
        let warm_there = matches!(self.dwarves[i].errand, Errand::Free { want: Want::Fire, .. });
        if self.too_cold(i) && !warm_there && self.tick % 4 == i as u32 % 4 {
            let (was, route) = (self.dwarves[i].errand, std::mem::take(&mut self.dwarves[i].route));
            if !self.look_for_warmth(i) {
                self.dwarves[i].errand = was;
                self.dwarves[i].route = route;
            }
        }
        if self.dwarves[i].errand != Errand::None {
            return;
        }
        let d = &mut self.dwarves[i];
        let own = d.mind.leisure > 0;
        // Nothing to do is time of their own as well.
        let at_leisure = d.job == Job::Idle || (matches!(d.job, Job::Helping | Job::Hauling | Job::Crafting) && d.rest > 1);
        d.mind.leisure = d.mind.leisure.saturating_sub(1);
        if hurt || own || (at_leisure && self.below(12) == 0) {
            self.look_for_pastime(i);
            if self.dwarves[i].errand != Errand::None {
                self.dwarves[i].mind.leisure = 0;
            }
        }
    }

    /// Move one cell along the route. If the way is no longer open, think again.
    pub(crate) fn walk(&mut self, i: usize) {
        if self.deep_snow(i) {
            return;
        }
        let at = self.dwarves[i].at();
        let Some(way) = self.dwarves[i].route.pop() else { return };
        let open = |to: &usize| {
            let level = !matches!(way, 'u' | 'd');
            self.tile(*to).walkable() && (level || (self.tile(at) == Tile::Stairs && self.tile(*to) == Tile::Stairs))
        };
        match step(at, way as u8).filter(open) {
            Some(to) => self.stand(i, to),
            None => {
                self.dwarves[i].route.clear();
                if !matches!(self.dwarves[i].errand, Errand::Flee(_)) {
                    self.dwarves[i].errand = Errand::None;
                }
            }
        }
    }

    fn stand(&mut self, i: usize, to: usize) {
        let (x, y, z) = xyz(to);
        let d = &mut self.dwarves[i];
        (d.x, d.y, d.z) = (x as u8, y as u8, z as u8);
        let deeper = z as u8 > d.deepest;
        d.deepest = d.deepest.max(z as u8);
        if deeper {
            self.remember(i, What::FirstDown, 0, z as u8);
            if let Some(way) = self.hollow(to) {
                let n = self.dwarves[i].name();
                self.add_message(&format!("{n} knocks on the rock. It sounds hollow {way}."));
            }
        }
        if self.is_wet(to) && self.tick % 4 == 0 {
            let d = &mut self.dwarves[i];
            d.happiness = d.happiness.saturating_sub(1);
        }
        if z == deep::BOTTOM && self.first(Found::Bottom) {
            let n = self.dwarves[i].name();
            self.add_message(&format!("{n} stands at the bottom, on level {z}."));
        }
    }

    fn wander(&mut self, i: usize) {
        let way = b"wens"[self.below(4) as usize];
        if let Some(to) = step(self.dwarves[i].at(), way).filter(|&to| self.tile(to).walkable()) {
            self.stand(i, to);
        }
    }

    /// Set out for the nearest cell for which `goal` holds. False if there is none, or no time
    /// left to look this turn.
    pub(crate) fn set_out(&mut self, i: usize, goal: impl Fn(&World, usize) -> bool) -> bool {
        if self.searches == 0 {
            return false;
        }
        self.searches -= 1;
        let mut finder = std::mem::take(&mut self.finder);
        let route = finder.route(&self.map, self.dwarves[i].at(), |c| goal(self, c));
        self.finder = finder;
        if self.finder.was_long() {
            self.searches = 0;
        }
        match route {
            Some(r) => {
                self.dwarves[i].route = r;
                true
            }
            None => false,
        }
    }

    /// Where the route ends.
    pub(crate) fn end_of_route(&self, i: usize) -> usize {
        let d = &self.dwarves[i];
        d.route.bytes().rev().fold(d.at(), |at, way| step(at, way).unwrap_or(at))
    }

    fn look_for_safety(&mut self, i: usize) {
        let at = self.dwarves[i].at();
        let shy = self.dwarves[i].mind.fear == Some(Fear::Animals);
        self.set_out(i, |w, c| {
            let all_far = !shy || w.creatures.iter().all(|k| crate::life::apart(k.at as usize, c).is_none_or(|n| n > 4));
            let far = all_far && !w.is_wet(c) && w.creatures.iter().filter(|k| k.kind == Kind::Hookjaw).all(|k| crate::life::apart(k.at as usize, c).is_none_or(|n| n > 9));
            let safe = w.foes.iter().all(|f| crate::life::apart(f.at as usize, c).is_none_or(|n| n > 7));
            far && safe && c != at
        });
    }

    /// ` made by Karv`, or nothing if nobody knows, for whoever has a good pick.
    pub fn pick_from(&self, i: usize) -> Option<String> { self.maker(i, self.dwarves.get(i)?.pick?) }

    /// The same for a coat.
    pub fn coat_from(&self, i: usize) -> Option<String> { self.maker(i, self.dwarves.get(i)?.coat?) }

    /// And for a spear.
    pub fn spear_from(&self, i: usize) -> Option<String> { self.maker(i, self.dwarves.get(i)?.spear?) }

    fn maker(&self, i: usize, by: u8) -> Option<String> {
        Some(match by {
            u8::MAX => String::new(),
            m if m == self.dwarves[i].name => " of their own making".into(),
            m => format!(" made by {}", name_of(m)),
        })
    }

    /// What a dwarf is doing, seen with everything that is going on.
    pub fn doing(&self, i: usize) -> String {
        if let Some(text) = self.busy_text(i) {
            return text;
        }
        let d = &self.dwarves[i];
        let waits = d.activity == Activity::Working && d.job == Job::Mining && d.progress == Progress::Waiting && d.errand == Errand::None;
        let claimed = |p: u16| self.dwarves.iter().any(|d| d.errand == Errand::Dig(p));
        if waits && d.rest > 0 && self.orders.iter().any(|p| !claimed(*p)) {
            return "No way to the marked rock".into();
        }
        d.doing()
    }

    /// Cells from which an order can be carried out: beside it, or on it if that can be stood on.
    pub(crate) fn around(p: usize) -> impl Iterator<Item = usize> { b"wens".iter().filter_map(move |w| step(p, *w)).chain([p]) }

    pub(crate) fn look_for_digging(&mut self, i: usize, again: bool) -> bool {
        let taken: Vec<u16> = self.dwarves.iter().filter_map(|d| if let Errand::Dig(p) = d.errand { Some(p) } else { None }).collect();
        let free: Vec<u16> = self.orders.iter().copied().filter(|p| !taken.contains(p)).collect();
        if free.is_empty() {
            return false;
        }
        // Whoever is afraid of the deep first looks for something higher up. If there is nothing,
        // they think about it for a while, and go.
        let high = free.iter().filter(|p| (**p as usize) < mind::DEEP * LEVEL).count();
        let picky = !again && self.dwarves[i].mind.fear == Some(Fear::Deep) && high > 0 && high < free.len();
        // Nothing has changed since this one last looked in vain: it would be in vain again. Only
        // saves the work, so it is not in the save.
        let vain = Vain { who: self.dwarves[i].name, changes: self.finder.changes, taken: taken.clone(), picky };
        if let Some((_, long)) = self.finder.vain.iter().find(|v| v.0 == vain).filter(|_| self.searches > 0) {
            self.searches = if *long { 0 } else { self.searches - 1 };
            return false;
        }
        let fair = self.searches > 0;
        let ok = self.set_out_for(i, if picky { &free[..high] } else { &free });
        if !ok && fair {
            self.finder.vain.retain(|v| v.0.who != vain.who);
            self.finder.vain.push((vain, self.finder.was_long()));
        }
        if ok {
            let end = self.end_of_route(i);
            let p = World::around(end).find(|c| self.is_order(*c) && !taken.contains(&(*c as u16)));
            self.dwarves[i].errand = p.map_or(Errand::None, |p| Errand::Dig(p as u16));
            self.dwarves[i].effort = 0;
        }
        ok
    }

    /// Set out for the nearest cell from which one of these orders can be carried out.
    pub(crate) fn set_out_for(&mut self, i: usize, orders: &[u16]) -> bool {
        let cells: Vec<u16> = orders.iter().flat_map(|p| World::around(*p as usize)).map(|c| c as u16).collect();
        self.set_out_at(i, &cells)
    }

    pub(crate) fn mark(&mut self, cells: &[u16], on: bool) {
        for c in cells {
            let f = &mut self.flags[*c as usize];
            *f = if on { *f | TARGET } else { *f & !TARGET };
        }
    }

    pub(crate) fn is_target(&self, i: usize) -> bool { self.flags[i] & TARGET != 0 }

    /// Strokes it takes to cut one cell: more the deeper it is, fewer with skill.
    pub fn hardness(z: usize, skill: u8) -> u8 { (1 + z as u8 / 3).saturating_sub(skill / 10).max(1) }

    fn work_mining(&mut self, i: usize, p: usize) {
        if !self.is_order(p) {
            self.dwarves[i].errand = Errand::None;
            return;
        }
        let d = &mut self.dwarves[i];
        d.progress = Progress::Busy;
        d.effort += 1;
        if d.effort >= World::hardness(p / LEVEL, d.skill_mining) {
            d.effort = 0;
            d.errand = Errand::None;
            self.dig(i, p);
            self.works_in_fear(i);
        }
    }

    fn forget_order(&mut self, p: usize) {
        self.finder.changes = self.finder.changes.wrapping_add(1);
        self.flags[p] &= !(DIG | STAIRS);
        self.orders.retain(|o| *o as usize != p);
    }

    fn dig(&mut self, i: usize, p: usize) {
        let down = self.is_stairs_order(p);
        self.forget_order(p);
        self.open_up(i, p, if down { Tile::Stairs } else { Tile::Floor });
        if down {
            let below = p + LEVEL;
            if below < CELLS && World::can_become_stairs(self.tile(below)) {
                self.forget_order(below);
                self.open_up(i, below, Tile::Stairs);
                let n = self.dwarves[i].name();
                self.add_message(&format!("{n} has cut stairs down to level {}.", below / LEVEL));
            } else {
                self.add_message("The stairs could not go any further.");
            }
        }
    }

    fn can_become_stairs(t: Tile) -> bool {
        t.diggable() || matches!(t, Tile::Floor | Tile::Cave | Tile::Stairs | Tile::Water | Tile::Fungus | Tile::Road | Tile::Grass)
    }

    /// Turn a cell into floor or stairs, take what was in it, and see what is behind it.
    fn open_up(&mut self, i: usize, p: usize, into: Tile) {
        let t = self.tile(p);
        let z = p / LEVEL;
        self.put(p, into);
        if t.diggable() {
            self.dug = self.dug.saturating_add(1);
            self.dwarves[i].dug = self.dwarves[i].dug.saturating_add(1);
            // It lies there until somebody comes for it.
            self.leave(p, Good::Stone, 2);
            self.look_again();
            // Ore turns up in ordinary rock now and then.
            let skill = self.dwarves[i].skill_mining;
            match t {
                Tile::Ore => self.leave(p, Good::Ore, 3 + z as u32 / 3),
                Tile::Gem => {
                    self.leave(p, Good::Gems, 1 + z as u32 / 4);
                    self.remember(i, What::Gem, 0, z as u8);
                    let n = self.dwarves[i].name();
                    if self.first(Found::Gem) {
                        self.add_message(&format!("{n} holds up a bright stone."));
                        self.write_down(format!("{n} cut the first bright stone out of level {z}, and everybody had to hold it once."));
                    }
                }
                _ if self.below(10) < 2 => self.leave(p, Good::Ore, 1),
                _ => {}
            }
            if self.below(10) == 0 {
                self.dwarves[i].skill_mining = skill.saturating_add(1).min(SKILL_MAX);
            }
        }
        // Light falls on what is around, and into whatever is open.
        let new_cave = t.open_cave() && !self.is_known(p);
        self.see_around(p);
        let around = || b"wens".iter().filter_map(|w| step(p, *w));
        let mut caves: Vec<usize> = around().filter(|&c| self.tile(c).open_cave() && !self.is_known(c)).collect();
        if new_cave {
            caves.push(p);
        }
        if let Some(&c) = caves.first() {
            let seen = self.see_caves(caves);
            if !self.enters_ruin(Some(i)) {
                self.tell_of_cave(i, c / LEVEL, seen);
            }
        }
        self.finds_old_work(i, p);
        if around().any(|c| self.tile(c) == Tile::Water) && z > 0 && !t.open_cave() {
            self.let_water_in(p);
            let n = self.dwarves[i].name();
            self.add_message(&format!("Water! {n} has dug into a lake on level {z}."));
            if self.first(Found::Flood) {
                self.write_down(format!("{n} struck through the last of the rock on level {z}, and the lake came to meet them. It ran into the tunnels before it lay still."));
            }
        }
    }
    /// A cell and the rock around it are known from now on. What is open behind it is not: that is
    /// a cave, and is seen as a whole by [`see_caves`](Self::see_caves).
    fn see_around(&mut self, p: usize) {
        self.flags[p] |= KNOWN;
        self.think_again(p);
        let (x, y, z) = xyz(p);
        self.seen_down_to = self.seen_down_to.max(z);
        for v in y.saturating_sub(1)..=(y + 1).min(MAP_H - 1) {
            for u in x.saturating_sub(1)..=(x + 1).min(MAP_W - 1) {
                let c = cell(u, v, z);
                if !self.map[c].open_cave() {
                    self.flags[c] |= KNOWN;
                    self.think_again(c);
                }
            }
        }
    }

    /// An order was given for rock nobody had seen. If it is no rock after all, there is nothing to dig.
    fn think_again(&mut self, p: usize) {
        if self.is_order(p) && !World::order_fits(self.tile(p), self.is_stairs_order(p)) {
            self.forget_order(p);
        }
    }

    fn order_fits(t: Tile, stairs: bool) -> bool {
        t.diggable() || (stairs && matches!(t, Tile::Floor | Tile::Cave | Tile::Stairs | Tile::Road))
    }

    /// Taking down a wall may open a cave as well.
    fn see_behind(&mut self, p: usize) {
        self.see_around(p);
        let caves: Vec<usize> = b"wens".iter().filter_map(|w| step(p, *w)).filter(|&c| self.tile(c).open_cave() && !self.is_known(c)).collect();
        if !caves.is_empty() {
            self.see_caves(caves);
            self.enters_ruin(None);
        }
    }

    /// Everything open that hangs together with these cells, also down a slope. Returns how many
    /// cells of cave that is, and of water.
    pub(crate) fn see_caves(&mut self, mut todo: Vec<usize>) -> (usize, usize) {
        let (mut open, mut water) = (0, 0);
        while let Some(c) = todo.pop() {
            // A cut through old stairs may lead to a cell twice.
            let first = !self.is_known(c) || (open == 0 && water == 0);
            if !first {
                continue;
            }
            self.see_around(c);
            if self.map[c] == Tile::Water {
                water += 1;
            } else {
                open += 1;
            }
            let ways = if self.map[c] == Tile::Stairs { 6 } else { 4 };
            for (n, way) in crate::path::WAYS.iter().enumerate().take(ways) {
                let Some(to) = step(c, *way) else { continue };
                let on = if n < 4 { self.map[to].open_cave() } else { self.map[to] == Tile::Stairs };
                if on && !self.is_known(to) {
                    todo.push(to);
                }
            }
        }
        (open, water)
    }

    fn tell_of_cave(&mut self, i: usize, z: usize, (open, water): (usize, usize)) {
        if open + water < 4 {
            return;
        }
        self.remember(i, What::Cave, 0, z as u8);
        self.deed(i, Good::Picks, Did::Cave, z as u8);
        let n = self.dwarves[i].name();
        self.add_message(&match (z, water) {
            (deep::BOTTOM, _) => format!("{n} has found a road on level {z}."),
            (_, 0) => format!("{n} has broken into a cave on level {z}!"),
            _ => format!("{n} has broken into a cave with water on level {z}!"),
        });
        let (what, text) = match z {
            deep::BOTTOM => (
                Found::Road,
                format!("On level {z} {n} came out on a road. It is paved, and it goes on both ways. Nobody in the fortress built it."),
            ),
            deep::SEA => (Found::Sea, format!("{n} opened a wall on level {z} and there was a sea behind it, in the dark, with a shore.")),
            0..=7 => (Found::CaveHigh, format!("{n} put a pick through a wall on level {z}, and cold air came out. Behind it is a cave, {}.", size(open + water))),
            _ => (Found::CaveLow, format!("There is another cave on level {z}, {}. {n} was the first to stand in it.", size(open + water))),
        };
        if self.first(what) {
            self.write_down(text);
        }
    }

    fn work_farming(&mut self, i: usize, p: usize) {
        if !matches!(self.tile(p), Tile::Farm | Tile::Crop) {
            self.dwarves[i].errand = Errand::None;
            return;
        }
        if self.season == Season::Winter {
            self.dwarves[i].progress = Progress::Waiting; // the fields lie fallow
            return;
        }
        self.dwarves[i].progress = Progress::Busy;
        if self.below(2) == 0 {
            let skill = self.dwarves[i].skill_farming;
            self.take(i, Good::Food, 1 + skill / 5);
            if self.below(10) == 0 {
                self.dwarves[i].skill_farming = skill.saturating_add(1).min(SKILL_MAX);
            }
            // A full back goes to the stores, a lighter one if they are nearly empty.
            let enough = if self.resources.food < 20 { 4 } else { CARRY };
            if self.dwarves[i].load.is_some_and(|l| l.n >= enough) {
                self.dwarves[i].errand = Errand::None;
            }
        }
    }

    fn work_cutting(&mut self, i: usize, p: usize) {
        self.dwarves[i].errand = Errand::None;
        let t = self.tile(p);
        if !t.fellable() {
            return;
        }
        self.dwarves[i].progress = Progress::Busy;
        let skill = self.dwarves[i].skill_cutting;
        if t == Tile::Tree {
            self.put(p, Tile::Grass);
            self.take(i, Good::Wood, 3 + skill / 5);
        } else {
            // Woody enough to build with, and the cap can be eaten.
            self.put(p, Tile::Cave);
            self.take(i, Good::Wood, 2 + skill / 5);
            self.leave(p, Good::Food, 2);
            self.leave(p, Good::Cloth, 1);
        }
        self.dwarves[i].felled = self.dwarves[i].felled.saturating_add(1);
        if self.below(10) == 0 {
            self.dwarves[i].skill_cutting = skill.saturating_add(1).min(SKILL_MAX);
        }
        self.another_tree(i);
    }

    fn random_event(&mut self) {
        match self.below(10) {
            1 => {
                // Only the miserable make a scene.
                let saddest = (0..self.dwarves.len()).min_by_key(|&i| self.dwarves[i].happiness);
                if let Some(i) = saddest.filter(|&i| self.dwarves[i].happiness < UNHAPPY) {
                    let d = &mut self.dwarves[i];
                    d.happiness = d.happiness.saturating_sub(20);
                    let n = d.name();
                    self.add_message(&format!("{n} has thrown a tantrum!"));
                }
            }
            3 => self.migrant(),
            4 | 5 if self.dwarves.len() < MAX_DWARVES && self.bed_count() > self.dwarves.len() => self.migrant(),
            _ => {}
        }
    }

    pub fn bed_count(&self) -> usize { self.how_many(Tile::Bed) }

    fn migrant(&mut self) {
        if self.year >= FROM_YEAR && self.lately_died() >= 2 {
            self.add_message("Nobody comes. People have heard how many died here.");
            return;
        }
        if self.dwarves.len() >= MAX_DWARVES || self.bed_count() <= self.dwarves.len() {
            self.add_message("A migrant looked in, but there is no spare bed.");
            return;
        }
        // First free walkable floor tile in the hall.
        let spot = (11..=28usize)
            .flat_map(|x| (7..=9usize).map(move |y| (x, y)))
            .find(|&(x, y)| self.get(x, y) == Tile::Floor && self.dwarf_at(x, y).is_none());
        if let Some((x, y)) = spot {
            let d = self.new_dwarf(x, y, Job::Helping);
            let n = d.name();
            self.dwarves.push(d);
            self.count_year(|y| y.came = y.came.saturating_add(1));
            self.add_message(&format!("{n} has joined the fortress."));
            self.write_down(format!("{n} came up the hill and stayed."));
        }
    }

    // ---- player actions ----

    /// Mark (or unmark) rock or ore on the hill for digging.
    pub fn designate_mine(&mut self, x: usize, y: usize) -> Designation {
        if x >= MAP_W || y >= MAP_H {
            return Designation::Invalid;
        }
        self.order_dig(idx(x, y))
    }

    /// Mark (or unmark) a cell for digging. Rock nobody has seen can be marked too: what looks
    /// like rock is only opened when somebody gets there.
    pub fn order_dig(&mut self, i: usize) -> Designation {
        if self.is_order(i) {
            self.forget_order(i);
            return Designation::Unmarked;
        }
        if i >= CELLS || !self.looks_like(i).diggable() {
            return Designation::Invalid;
        }
        self.add_order(i, DIG);
        Designation::Marked
    }

    /// What people think is in a cell: rock, until somebody has seen it.
    pub fn looks_like(&self, i: usize) -> Tile { if self.is_known(i) { self.tile(i) } else { Tile::Rock } }

    /// Order (or call off) stairs from here to the level below.
    pub fn order_stairs(&mut self, i: usize) -> Designation {
        if self.is_order(i) {
            self.forget_order(i);
            return Designation::Unmarked;
        }
        let here = self.looks_like(i);
        if i >= CELLS || !(here.diggable() || matches!(here, Tile::Floor | Tile::Cave | Tile::Stairs | Tile::Road)) {
            return Designation::Invalid;
        }
        let below = i + LEVEL;
        if below >= CELLS || !World::can_become_stairs(self.looks_like(below)) {
            return Designation::NoDeeper;
        }
        if here == Tile::Stairs && self.is_known(below) && self.tile(below) == Tile::Stairs {
            return Designation::Already;
        }
        self.add_order(i, STAIRS);
        Designation::Marked
    }

    /// Mark everything in a block that can be dug; if all of it is marked already, call it off.
    /// Returns how many cells changed, and whether they are marked now.
    pub fn order_block(&mut self, a: (usize, usize), b: (usize, usize), z: usize) -> (usize, bool) {
        let cells = |w: &World| -> Vec<usize> {
            let rows = a.1.min(b.1)..=a.1.max(b.1).min(MAP_H - 1);
            let all = rows.flat_map(|y| (a.0.min(b.0)..=a.0.max(b.0).min(MAP_W - 1)).map(move |x| cell(x, y, z)));
            all.filter(|&i| w.looks_like(i).diggable()).collect()
        };
        let all = cells(self);
        let fresh: Vec<usize> = all.iter().copied().filter(|&i| !self.is_order(i)).collect();
        if fresh.is_empty() {
            all.iter().for_each(|&i| self.forget_order(i));
            return (all.len(), false);
        }
        fresh.iter().for_each(|&i| self.add_order(i, DIG));
        (fresh.len(), true)
    }

    fn add_order(&mut self, i: usize, what: u8) {
        self.finder.changes = self.finder.changes.wrapping_add(1);
        self.flags[i] |= what;
        if let Err(k) = self.orders.binary_search(&(i as u16)) {
            self.orders.insert(k, i as u16);
        }
        for d in self.dwarves.iter_mut().filter(|d| matches!(d.job, Job::Mining | Job::Helping)) {
            d.rest = 0;
        }
    }

    /// Whether somebody could stand beside this order today, or will once the orders next to it are
    /// carried out.
    pub fn in_touch(&self, i: usize) -> bool {
        let known = |c: usize| self.is_known(c) && self.tile(c).walkable();
        World::around(i).any(known) || b"wens".iter().filter_map(|w| step(i, *w)).any(|c| self.is_order(c))
    }

    pub fn marked_count(&self) -> usize { self.orders.len() }

    /// Orders on each level.
    pub fn orders(&self) -> &[u16] { &self.orders }

    pub fn build(&mut self, x: usize, y: usize, tile: Tile) -> Result<(), BuildError> {
        if x >= MAP_W || y >= MAP_H {
            return Err(BuildError::OutOfMap);
        }
        self.build_at(idx(x, y), tile)
    }

    pub fn build_at(&mut self, i: usize, tile: Tile) -> Result<(), BuildError> {
        if i >= CELLS {
            return Err(BuildError::OutOfMap);
        }
        let Some((res, n)) = build_cost(tile) else { return Err(BuildError::Unsupported) };
        // A strong door goes where a door is.
        let old_door = tile == Tile::Gate && self.looks_like(i) == Tile::Door;
        if !self.looks_like(i).buildable() && !old_door {
            return Err(BuildError::NotBuildable);
        }
        if (!tile.walkable() || (tile == Tile::Gate && self.foe_at(i).is_some())) && (self.who(i).is_some() || self.creature_at(i).is_some() || self.foe_at(i).is_some()) {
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
        self.forget_order(i);
        self.put(i, tile);
        self.look_again();
        self.add_message(&format!("{} built.", tile.name()));
        Ok(())
    }

    /// Take down furniture, a door or a wall, leaving bare floor. Nothing is given back.
    pub fn dismantle(&mut self, x: usize, y: usize) -> bool {
        x < MAP_W && y < MAP_H && self.dismantle_at(idx(x, y))
    }

    pub fn dismantle_at(&mut self, i: usize) -> bool {
        let t = self.looks_like(i);
        let built = matches!(t, Tile::Bed | Tile::Table | Tile::Chair | Tile::Door | Tile::Barrel | Tile::Anvil | Tile::Wall | Tile::Store | Tile::Furnace | Tile::Still | Tile::Bench | Tile::Hearth | Tile::Gate | Tile::Trap | Tile::Sprung | Tile::Carving);
        if !built || i >= CELLS {
            return false;
        }
        self.put(i, Tile::Floor);
        self.pieces.retain(|p| p.at as usize != i);
        self.see_behind(i);
        self.add_message(&format!("{} taken down.", t.name()));
        true
    }

    pub fn set_job(&mut self, dwarf: usize, job: Job) {
        if let Some(d) = self.dwarves.get_mut(dwarf) {
            if d.job == job {
                return;
            }
            d.job = job;
            d.progress = job.first_progress();
            if !matches!(d.errand, Errand::Flee(_)) {
                d.errand = Errand::None;
                d.route.clear();
            }
            d.rest = 0;
            d.tried = 0;
            let n = d.name();
            self.add_message(&match job {
                Job::Idle => format!("{n} takes a rest from work."),
                Job::Mining => format!("{n} picks up a pickaxe."),
                Job::Farming => format!("{n} goes to work the farm."),
                Job::Woodcutting => format!("{n} goes to cut wood."),
                Job::Crafting => format!("{n} rolls up their sleeves."),
                Job::Hauling => format!("{n} carries things from now on."),
                Job::Helping => format!("{n} helps wherever it is needed."),
                Job::Guarding => format!("{n} keeps guard."),
            });
        }
    }

    pub fn fortress_score(&self) -> u32 {
        let rooms = (self.how_many(Tile::Floor) + self.how_many(Tile::Store)) as u64;
        let furniture: usize = [Tile::Bed, Tile::Table, Tile::Chair, Tile::Anvil, Tile::Barrel, Tile::Furnace, Tile::Still, Tile::Bench, Tile::Hearth, Tile::Gate, Tile::Trap].iter().map(|t| self.how_many(*t)).sum::<usize>() + self.carvings();
        let furniture = furniture as u64;
        let r = &self.resources;
        let wealth = r.stone as u64 + r.wood as u64 * 2 + r.ore as u64 + r.metal as u64 * 5 + r.food as u64 + r.drinks as u64 + r.gems as u64 * 8 + r.picks as u64 * 15 + r.trinkets as u64 * 25 + r.cloth as u64 * 4 + r.coats as u64 * 12 + r.spears as u64 * 10;
        let happiness: u64 = self.dwarves.iter().map(|d| d.happiness as u64).sum();
        (rooms * 2 + furniture * 10 + wealth + happiness).min(u32::MAX as u64) as u32
    }

    // ---- save / restore ----

    /// The whole fortress as it is stored (see [`pack`](crate::pack)). It is written straight from the
    /// world: a copy of it all would not fit beside it.
    pub fn to_bytes(&self) -> serde_json::Result<Vec<u8>> {
        let mut p = Packer::new();
        serde_json::to_writer(&mut p, &Stored(self))?;
        Ok(p.finish())
    }

    /// The same, taken apart.
    pub fn to_saved(&self) -> Saved { serde_json::to_vec(&Stored(self)).and_then(|b| serde_json::from_slice(&b)).expect("what was just written can be read") }

    /// Whatever any release has stored: before 0.8 it was the plain text.
    pub fn from_bytes(b: Vec<u8>) -> Result<World, LoadError> {
        let s = match Unpacker::new(&b) {
            Some(u) => serde_json::from_reader(u),
            None => serde_json::from_slice(&b),
        };
        // Not both at once.
        drop(b);
        World::from_saved(s.map_err(|_| LoadError::Corrupt)?)
    }

    /// Validate and load. Anything out of range is `Corrupt`; nothing is clamped
    /// silently except messages beyond the cap.
    pub fn from_saved(mut s: Saved) -> Result<World, LoadError> {
        if s.version > SAVE_VERSION {
            return Err(LoadError::NewerVersion(s.version));
        }
        let bad = LoadError::Corrupt;
        if s.map.chars().count() != MAP_W * MAP_H || s.rng == 0 || s.day == 0 || s.day > DAYS_PER_SEASON {
            return Err(bad);
        }
        let map: Option<Vec<Tile>> = s.map.chars().map(Tile::from_glyph).collect();
        let mut map = map.ok_or(LoadError::Corrupt)?;
        let old = s.version < 2;
        let mut flags = vec![0; CELLS];
        if old {
            flags[..LEVEL].fill(KNOWN);
            map.resize(CELLS, Tile::Rock);
        } else {
            let deep = unpack(&s.deep, CELLS - LEVEL).ok_or(LoadError::Corrupt)?;
            for c in deep {
                map.push(Tile::from_glyph(c as char).ok_or(LoadError::Corrupt)?);
            }
            for (f, c) in flags.iter_mut().zip(unpack(&s.known, CELLS).ok_or(LoadError::Corrupt)?) {
                *f = if c == b'y' { KNOWN } else { 0 };
            }
        }
        let mut orders = Vec::with_capacity(s.marks.len() + s.stairs.len());
        for (&m, what) in s.marks.iter().map(|m| (m, DIG)).chain(s.stairs.iter().map(|m| (m, STAIRS))) {
            let i = m as usize;
            let here = |i: usize| if flags[i] & KNOWN != 0 { map[i] } else { Tile::Rock };
            let fits = |i: usize| World::order_fits(here(i), what == STAIRS);
            if i >= CELLS || !fits(i) || flags[i] & (DIG | STAIRS) != 0 {
                return Err(bad);
            }
            flags[i] |= what;
            orders.push(m);
        }
        orders.sort_unstable();
        let r = &s.resources;
        if [r.stone, r.wood, r.food, r.ore, r.metal, r.drinks, r.gems, r.picks, r.trinkets, r.cloth, r.coats, r.spears].iter().any(|v| *v > RES_CAP) {
            return Err(bad);
        }
        if s.dwarves.len() > MAX_DWARVES {
            return Err(bad);
        }
        let nobody = |n: u8| s.dwarves.iter().all(|d| d.name != n);
        if s.version >= 3 && s.bonds.iter().any(|b| b.a >= b.b || nobody(b.a) || nobody(b.b)) {
            return Err(bad);
        }
        for d in &s.dwarves {
            let stats = [d.happiness, d.hunger, d.energy, d.health, d.chill];
            let skills = [d.skill_mining, d.skill_farming, d.skill_cutting, d.skill_making, d.skill_fighting];
            let x = d.x as usize;
            let y = d.y as usize;
            if x >= MAP_W
                || y >= MAP_H
                || d.z as usize >= LEVELS
                || !map[cell(x, y, d.z as usize)].walkable()
                || d.route.len() > CELLS
                || matches!(d.errand, Errand::Dig(p) | Errand::Cut(p) | Errand::Farm(p) | Errand::Fetch(p) | Errand::Set(p) if p as usize >= CELLS)
                || matches!(d.errand, Errand::Make { at, what } if at as usize >= CELLS || what as usize >= RECIPES.len())
                || d.load.is_some_and(|l| l.n == 0 || l.n > CARRY + 10)
                || stats.iter().any(|v| *v > STAT_MAX)
                || skills.iter().any(|v| *v > SKILL_MAX)
                || d.health == 0
            {
                return Err(bad);
            }
        }
        let cat = s.cat.filter(|c| (c.0 as usize) < MAP_W && (c.1 as usize) < MAP_H && map[idx(c.0 as usize, c.1 as usize)].walkable());
        let extra = s.chapters.len().saturating_sub(MAX_CHAPTERS);
        let mut chapters: VecDeque<Chapter> = s.chapters.drain(..).skip(extra).collect();
        chapters.retain(|c| c.text.len() <= CHAPTER_LEN);
        if chapters.is_empty() {
            chapters.push_back(Chapter { year: s.year, season: s.season, text: "Nobody had time to write before. This is where the book begins.".into() });
        }
        let mut creatures: Vec<Creature> = s.creatures.iter().copied().filter(|c| (c.at as usize) < CELLS).take(60).collect();
        let wet: Vec<Wet> = s.wet.iter().copied().filter(|w| (w.at as usize) < CELLS).take(MAX_WET).collect();
        let mut goals = s.goals;
        if old {
            // The first ten, one after another, was all there was.
            goals = (1 << s.goals_met.min(10)) - 1;
            creatures.clear();
        }
        let mut dwarves = std::mem::take(&mut s.dwarves);
        let mut tale = s.tale.filter(|p| (p.id as usize) < tale::COUNT);
        if s.version < 3 {
            for d in &mut dwarves {
                d.name = renamed(d.name);
                d.mind = Mind::of(s.title, d.name);
            }
            if let Some(p) = &mut tale {
                (p.who, p.other) = (renamed(p.who), renamed(p.other));
            }
        }
        let mut graves = std::mem::take(&mut s.graves);
        graves.retain(|g| map.get(g.at as usize) == Some(&Tile::Grave));
        let extra = s.messages.len().saturating_sub(MAX_MESSAGES);
        let messages = s.messages.drain(..).skip(extra).collect();
        let mut w = World {
            map,
            flags,
            counts: [0; Tile::ALL.len()],
            orders,
            creatures,
            wet,
            flood: s.flood.min(MAX_WET as u8),
            found: s.found,
            finder: Finder::default(),
            searches: SEARCHES,
            seen_down_to: 0,
            dwarves,
            resources: s.resources,
            year: s.year,
            season: s.season,
            day: s.day,
            tick: s.tick,
            messages,
            rng: s.rng,
            arrivals: s.arrivals,
            goals,
            dug: s.dug,
            best: s.best,
            title: s.title,
            chapters,
            // The rest of the story is not worth losing a fortress over: what makes no sense is left out.
            tale,
            told: s.told,
            quiet_days: if s.quiet_days == 0 && s.version < 2 { FIRST_TALE } else { s.quiet_days },
            cat,
            bonds: s.bonds,
            graves,
            small_talk: s.small_talk,
            heaps: s.heaps,
            plan: s.plan,
            makers: s.makers,
            fire: s.fire,
            trader: s.trader,
            wish: s.wish,
            visits: s.visits,
            traded: s.traded,
            quiet_fire: s.quiet_fire,
            tailors: s.tailors,
            foes: s.foes,
            band: s.band,
            fray: s.fray,
            smiths: s.smiths,
            order: s.order,
            pieces: s.pieces,
            things: s.things,
            to_carve: s.to_carve,
            quiet_art: s.quiet_art,
            annals: s.annals,
            ruin: s.ruin,
            menace: s.menace,
            menaces: s.menaces,
            hard_winter: s.hard_winter,
            lesson: s.lesson.min(5),
        };
        if old {
            // The hill stands as it was. What is below it has been there all along.
            let seed = w.deep_seed();
            w.creatures = deep::make(&mut w.map, seed);
        }
        if s.version < 3 {
            w.old_acquaintances();
        }
        w.mend_work();
        w.mend_winter();
        w.mend_trouble();
        w.mend_lore();
        w.mend_history();
        w.mend_menace();
        w.count();
        w.seen_down_to = w.flags.iter().rposition(|f| f & KNOWN != 0).map_or(0, |i| i / LEVEL);
        Ok(w)
    }
}

/// The world on its way into the store. The names are those of [`Saved`].
struct Stored<'a>(&'a World);

/// Written one after another as a list.
struct Each<F>(F);

impl<I: Iterator<Item: Serialize>, F: Fn() -> I> Serialize for Each<F> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.collect_seq((self.0)()) }
}

impl Serialize for Stored<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let w = self.0;
        let orders = |stairs: bool| Each(move || w.orders.iter().filter(move |i| w.is_stairs_order(**i as usize) == stairs));
        let mut o = s.serialize_struct("Saved", 57)?;
        o.serialize_field("version", &SAVE_VERSION)?;
        o.serialize_field("map", &w.map[..LEVEL].iter().map(|t| t.glyph()).collect::<String>())?;
        o.serialize_field("marks", &orders(false))?;
        o.serialize_field("stairs", &orders(true))?;
        o.serialize_field("deep", &pack(w.map[LEVEL..].iter().map(|t| t.glyph())))?;
        o.serialize_field("known", &pack(w.flags.iter().map(|f| if f & KNOWN != 0 { 'y' } else { 'n' })))?;
        o.serialize_field("creatures", &w.creatures)?;
        o.serialize_field("wet", &w.wet)?;
        o.serialize_field("flood", &w.flood)?;
        o.serialize_field("found", &w.found)?;
        o.serialize_field("goals", &w.goals)?;
        o.serialize_field("dwarves", &w.dwarves)?;
        o.serialize_field("resources", &w.resources)?;
        o.serialize_field("year", &w.year)?;
        o.serialize_field("season", &w.season)?;
        o.serialize_field("day", &w.day)?;
        o.serialize_field("tick", &w.tick)?;
        o.serialize_field("messages", &w.messages)?;
        o.serialize_field("rng", &w.rng)?;
        o.serialize_field("arrivals", &w.arrivals)?;
        o.serialize_field("goals_met", &0)?;
        o.serialize_field("dug", &w.dug)?;
        o.serialize_field("best", &w.best)?;
        o.serialize_field("title", &w.title)?;
        o.serialize_field("chapters", &w.chapters)?;
        o.serialize_field("tale", &w.tale)?;
        o.serialize_field("told", &w.told)?;
        o.serialize_field("quiet_days", &w.quiet_days)?;
        o.serialize_field("cat", &w.cat)?;
        o.serialize_field("bonds", &w.bonds)?;
        o.serialize_field("graves", &w.graves)?;
        o.serialize_field("small_talk", &w.small_talk)?;
        o.serialize_field("heaps", &w.heaps)?;
        o.serialize_field("plan", &w.plan)?;
        o.serialize_field("makers", &w.makers)?;
        o.serialize_field("fire", &w.fire)?;
        o.serialize_field("trader", &w.trader)?;
        o.serialize_field("wish", &w.wish)?;
        o.serialize_field("visits", &w.visits)?;
        o.serialize_field("traded", &w.traded)?;
        o.serialize_field("quiet_fire", &w.quiet_fire)?;
        o.serialize_field("tailors", &w.tailors)?;
        o.serialize_field("foes", &w.foes)?;
        o.serialize_field("band", &w.band)?;
        o.serialize_field("fray", &w.fray)?;
        o.serialize_field("smiths", &w.smiths)?;
        o.serialize_field("order", &w.order)?;
        o.serialize_field("pieces", &w.pieces)?;
        o.serialize_field("things", &w.things)?;
        o.serialize_field("to_carve", &w.to_carve)?;
        o.serialize_field("quiet_art", &w.quiet_art)?;
        o.serialize_field("annals", &w.annals)?;
        o.serialize_field("ruin", &w.ruin)?;
        o.serialize_field("menace", &w.menace)?;
        o.serialize_field("menaces", &w.menaces)?;
        o.serialize_field("hard_winter", &w.hard_winter)?;
        o.serialize_field("lesson", &w.lesson)?;
        o.end()
    }
}

/// A size in words.
fn size(cells: usize) -> &'static str {
    match cells {
        0..=79 => "a small one",
        80..=199 => "a big one",
        _ => "so big that the light does not reach the other side",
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
