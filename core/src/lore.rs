//! Carvings, songs and things that have a name. None of it is made up: a carving shows a memory
//! somebody has, a song says what is known about somebody who died, and a thing gets its name from
//! what was done with it.

use crate::mind::{Grave, Memory, Want, What, FRIENDS};
use crate::path::step;
use crate::trouble::{Kin, Fray};
use crate::winter::Harm;
use crate::work::Good;
use crate::world::{name_of, Season, CELLS, LEVEL};
use crate::{Errand, Tile, World};
use serde::{Deserialize, Serialize};

/// Somebody unknown, or nobody.
pub const NOBODY: u8 = u8::MAX;
/// Not on the map.
const NOWHERE: u16 = u16::MAX;
/// How many of each the fortress keeps.
pub const MAX_CARVINGS: usize = 24;
pub const MAX_SONGS: usize = 10;
pub const MAX_THINGS: usize = 8;
/// More is not told about one thing.
const MAX_DEEDS: usize = 6;
/// Turns it takes to carve a wall.
const CARVING: u8 = 40;
/// Days between two carvings nobody asked for.
const QUIET: u8 = 50;

/// A carving or a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece {
    /// The cell of a carving, or 65535 for a song.
    pub at: u16,
    /// Who made it, by name.
    pub by: u8,
    pub year: u16,
    pub season: Season,
    /// What it shows, from the memory of whoever made it. A song is about `of.who`.
    pub of: Memory,
    /// It was there before the fortress: from an old one.
    #[serde(default)]
    pub old: bool,
}

impl Piece {
    pub fn is_song(&self) -> bool { self.at == NOWHERE }
}

/// What was done with a thing. In a save it is four small numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[u16; 4]", into = "[u16; 4]")]
pub struct Deed {
    pub what: Did,
    /// Who had it then.
    pub who: u8,
    pub n: u8,
    pub year: u16,
}

/// The numbers are in the saves, so new ones go to the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Did {
    /// Stood up to somebody: `n` says to whom.
    Stood = 0,
    /// Broke into a cave on level `n`.
    Cave,
    /// Was taken up by `who` after somebody else, `n`.
    Taken,
    /// Was given away on the road.
    Sold,
}
const DIDS: [Did; 4] = [Did::Stood, Did::Cave, Did::Taken, Did::Sold];

impl From<[u16; 4]> for Deed {
    fn from(v: [u16; 4]) -> Self { Deed { what: DIDS[(v[0] as usize).min(3)], who: v[1] as u8, n: v[2] as u8, year: v[3] } }
}

impl From<Deed> for [u16; 4] {
    fn from(d: Deed) -> Self { [d.what as u16, d.who as u16, d.n as u16, d.year] }
}

/// A pick or a spear with a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    pub good: Good,
    /// Which of the names for such things.
    pub name: u8,
    pub maker: u8,
    /// Who has it. Nobody: it lies somewhere until somebody takes it from the stores.
    pub holder: u8,
    pub gone: bool,
    /// The old fortress it comes from, and how many of its deeds were done there.
    #[serde(default)]
    pub home: String,
    #[serde(default)]
    pub old: u8,
    pub deeds: Vec<Deed>,
}

/// Six for whatever fought the slagback, six for whatever fought the gleaners, and twelve for picks.
const THINGS: [&str; 24] = [
    "Long Answer", "Ash Needle", "Not Today", "Cinder Tooth", "Night Cook", "Warm Welcome", "Cold Supper", "Thin Winter", "No Further", "Hard Bread",
    "Last Door", "Bad Bargain", "Good Morning", "First Echo", "Old Patience", "Hollow Finder", "Second Thought", "Daylight", "Little Thunder",
    "Kind Word", "Long Way Down", "Sunday", "Quiet Uncle", "Far Enough",
];

impl Thing {
    pub fn name(&self) -> &'static str { THINGS[self.name as usize % THINGS.len()] }
    pub fn kind(&self) -> &'static str { if self.good == Good::Spears { "spear" } else { "pick" } }

    /// The first deed and the latest stay.
    fn forget_one(&mut self) {
        self.deeds.remove(1);
        if self.old > 1 {
            self.old -= 1;
        }
    }
}

/// What is known about somebody who died, for the songs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Life {
    pub year: u16,
    pub season: Season,
    pub harm: Harm,
    pub dug: u16,
    pub felled: u16,
    pub made: u16,
    pub deepest: u8,
    /// Was in the fight, not only near it.
    pub fought: bool,
    /// The closest friend.
    pub friend: Option<u8>,
    /// Would not leave this one.
    pub stayed: Option<u8>,
    /// The spear they had, if it had a name.
    #[serde(default)]
    pub spear: Option<u8>,
}

/// `Two hundred and fourteen`
pub fn words(n: u32) -> String {
    const SMALL: [&str; 20] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
        "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let join = |head: String, rest: u32, and: &str| if rest == 0 { head } else { format!("{head}{and}{}", words(rest)) };
    match n {
        0..=19 => SMALL[n as usize].into(),
        20..=99 => join(TENS[n as usize / 10].into(), n % 10, "-"),
        100..=999 => join(format!("{} hundred", words(n / 100)), n % 100, " and "),
        _ => join(format!("{} thousand", words(n / 1000)), n % 1000, if n % 1000 < 100 { " and " } else { " " }),
    }
}

pub(crate) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// Worth cutting into stone, and possible to show.
pub fn can_be_carved(w: What) -> bool {
    !matches!(w, What::Evening | What::Told | What::Sang | What::Carved | What::NamedAnimal | What::Quarrel | What::Chair | What::BrokeTable | What::Frightened | What::Made)
}

/// Two lines that belong together, five times at the most.
const COUPLETS: usize = 5;

/// The song about somebody, line by line. Every line is about something in `life`. What there is to
/// say about the end comes last, and always.
pub fn song(name: &str, l: &Life) -> Vec<String> {
    let mut end: Vec<[String; 2]> = Vec::new();
    end.push(match l.harm {
        Harm::Slagback if l.fought => ["The slagback came up after metal.".into(), format!("{name} went and stood before it.")],
        Harm::Slagback => ["The slagback came up after metal.".into(), format!("{name} was standing in its way.")],
        Harm::Gleaners => ["They were hungry, and we had food.".into(), format!("{name} was between the two.")],
        Harm::Hunger => [format!("In the {} of year {}", l.season.name().to_lowercase(), words(l.year as u32)), format!("there was no bread for {name}.")],
        Harm::Cold => [format!("In the winter of year {}", words(l.year as u32)), format!("{name} was too long from the fire.")],
    });
    if let Some(t) = l.spear {
        end.push([format!("The spear had a name, {}.", THINGS[t as usize % THINGS.len()]), format!("It fell when {name} fell.")]);
    }
    if let Some(f) = l.stayed {
        end.push([format!("{name} was hurt, and could have gone."), format!("But {} was still there.", name_of(f))]);
    }
    let mut all: Vec<[String; 2]> = Vec::new();
    if l.dug >= 10 {
        all.push([format!("{} times the rock gave way,", capital(&words(l.dug as u32))), format!("and every time the pick was {name}'s.")]);
    }
    if l.felled >= 5 {
        all.push([format!("{} trees came down for us,", capital(&words(l.felled as u32))), format!("and it was {name} who felled them.")]);
    }
    if l.made >= 5 {
        all.push([format!("{} times there was work at the bench,", capital(&words(l.made as u32))), format!("and {name} went in and did it.")]);
    }
    if l.deepest >= 3 {
        all.push([format!("Level {} has never seen the sun.", words(l.deepest as u32)), format!("It has seen {name}.")]);
    }
    if let Some(f) = l.friend {
        end.insert(0, [format!("{name} had a friend, and that was {}.", name_of(f)), "Of all there is to tell, tell that.".into()]);
    }
    all.truncate(COUPLETS.saturating_sub(end.len()));
    all.into_iter().chain(end).flatten().collect()
}

impl World {
    // ---- names ----

    /// The name of the `k`th who comes. Every fortress has its own order; one from before 0.8 keeps
    /// the one there was.
    pub(crate) fn name_at(&self, k: u8) -> u8 {
        let n = crate::world::NAMES.len() as u8;
        if self.order == 0 {
            return k % n;
        }
        let mut all: Vec<u8> = (0..n).collect();
        let mix = |c: &u8| (*c as u32 + 1).wrapping_mul(self.order as u32 * 2 + 1).wrapping_mul(0x9E37_79B1).rotate_left(13).wrapping_mul(0x85EB_CA6B);
        all.sort_by_key(|c| (mix(c), *c));
        all[(k % n) as usize]
    }

    // ---- carvings ----

    pub fn pieces(&self) -> &[Piece] { &self.pieces }

    pub fn things(&self) -> &[Thing] { &self.things }

    pub fn carvings(&self) -> usize { self.pieces.iter().filter(|p| !p.is_song() && !p.old).count() }

    pub fn carving_at(&self, i: usize) -> Option<usize> { self.pieces.iter().position(|p| p.at as usize == i) }

    pub fn is_carve_order(&self, i: usize) -> bool { self.to_carve.contains(&(i as u16)) }

    fn can_carve(&self, i: usize) -> bool { i < CELLS && self.is_known(i) && matches!(self.tile(i), Tile::Wall | Tile::Rock) }

    /// Ask for a carving on a wall or on bare rock, or call it off. False if it can't be there, or
    /// if there are enough of them.
    pub fn order_carving(&mut self, i: usize) -> bool {
        if self.is_carve_order(i) {
            self.to_carve.retain(|c| *c as usize != i);
            return true;
        }
        let side = World::around(i).any(|c| c != i && self.is_known(c) && self.tile(c).walkable());
        if !self.can_carve(i) || !side || self.is_order(i) || self.carvings() + self.to_carve.len() >= MAX_CARVINGS {
            return false;
        }
        self.to_carve.push(i as u16);
        true
    }

    /// What this one would carve: what went deepest and is not on a wall yet, and rather something
    /// new than what others have carved already. Whoever has nothing like that carves the day they
    /// came.
    fn motif(&self, i: usize) -> Memory {
        let d = &self.dwarves[i];
        let same = |m: &Memory, p: &Piece| (p.of.what, p.of.n) == (m.what, m.n) && (p.of.who == m.who || !m.what.about_two());
        let walls = || self.pieces.iter().filter(|p| !p.is_song() && !p.old);
        let there = |m: &Memory| walls().any(|p| same(m, p) && (p.by == d.name || !m.what.about_two()));
        let often = |m: &Memory| walls().filter(|p| p.of.what == m.what).count() as i32;
        let best = d.mind.memories.iter().filter(|m| can_be_carved(m.what) && !there(m)).max_by_key(|m| (m.what.weight().abs() - 2 * often(m), m.year));
        best.copied().unwrap_or(Memory { what: What::Came, who: d.name, n: 0, year: 0, season: self.season, fresh: 0 })
    }

    /// Go and carve, if there is a wall for it. Asked for, or because they can't keep it to themselves.
    pub(crate) fn look_for_a_wall(&mut self, i: usize) -> bool {
        let taken = |w: &World, c: u16| w.dwarves.iter().any(|d| matches!(d.errand, Errand::Free { want: Want::Carve(p), .. } if p == c));
        let mut fits = std::mem::take(&mut self.to_carve);
        fits.retain(|c| self.can_carve(*c as usize) && !self.is_order(*c as usize));
        self.to_carve = fits;
        let mut walls: Vec<u16> = self.to_carve.iter().copied().filter(|c| !taken(self, *c)).collect();
        if walls.is_empty() {
            let m = self.motif(i);
            let own = self.quiet_art == 0 && self.to_carve.is_empty() && self.carvings() < MAX_CARVINGS / 2 && m.what.weight().abs() >= 7 && self.below(3) == 0;
            if !own {
                return false;
            }
            // The walls of the hall and the rooms on the hill, as long as nobody lives behind them.
            walls = (0..LEVEL).filter(|&c| self.tile(c) == Tile::Wall && b"wens".iter().any(|w| step(c, *w).is_some_and(|s| self.tile(s) == Tile::Floor))).map(|c| c as u16).collect();
        }
        if walls.is_empty() || !self.set_out_for(i, &walls) {
            return false;
        }
        let end = self.end_of_route(i);
        let Some(c) = World::around(end).find(|c| *c != end && walls.contains(&(*c as u16))) else {
            self.dwarves[i].route.clear();
            return false;
        };
        self.dwarves[i].errand = Errand::Free { want: Want::Carve(c as u16), left: CARVING };
        true
    }

    /// The last stroke.
    pub(crate) fn carve(&mut self, i: usize, c: usize) {
        if !self.can_carve(c) || self.is_order(c) || self.carvings() >= MAX_CARVINGS {
            return;
        }
        let of = self.motif(i);
        let asked = self.is_carve_order(c);
        self.to_carve.retain(|o| *o as usize != c);
        self.put(c, Tile::Carving);
        let (by, n) = (self.dwarves[i].name, self.dwarves[i].name());
        self.pieces.push(Piece { at: c as u16, by, year: self.year, season: self.season, of, old: false });
        if !asked {
            self.quiet_art = QUIET;
        }
        self.remember(i, What::Carved, 0, 0);
        let what = self.piece_text(&self.pieces[self.pieces.len() - 1]);
        self.add_message(&format!("{n} has carved a picture: {what}."));
        if asked {
            return;
        }
        // It took them that long.
        let days = words(CARVING as u32 / crate::TICKS_PER_DAY);
        match of.what {
            What::Lost | What::Killed => self.write_down(format!("For {days} days {n} stood at a wall with a chisel. Now there is a picture: {what}.")),
            _ => self.write_small(format!("{n} carved a picture nobody had asked for: {what}.")),
        }
    }

    /// What a carving shows, or whom a song is about, for the middle of a sentence.
    pub fn piece_text(&self, p: &Piece) -> String {
        let (by, who, n) = (name_of(p.by), name_of(p.of.who), p.of.n);
        if p.is_song() {
            return format!("the song of {who}");
        }
        match p.of.what {
            What::Came => format!("the day {who} first came up the hill"),
            What::FirstDown => format!("{by} standing on level {n} for the first time"),
            What::Bitten => format!("{by} and the hookjaw on level {n}"),
            What::SawBite => format!("{who} and the hookjaw, as {by} saw it"),
            What::Flood => format!("the water coming in on level {n}"),
            What::Cave => format!("the cave on level {n}, as {by} first saw it"),
            What::Friends => format!("two friends, {by} and {who}"),
            What::Fallout => format!("{by} and {who}, back to back"),
            What::Mended => format!("{by} and {who}, speaking again"),
            What::Bedside => format!("{who} hurt in bed, and {by} beside the bed"),
            What::Cared => format!("{by} hurt in bed, and {who} beside the bed"),
            What::Gem => format!("the bright stone {by} found on level {n}"),
            What::Overcame => format!("{by}, not afraid of {} any more", crate::mind::Fear::ALL[n as usize % 4].text()),
            What::Hungry => "an empty bowl".into(),
            What::Ruin => format!("the old hall, as {by} first saw it"),
            What::Froze => format!("{by} freezing, and no fire near"),
            What::NewFear => format!("the fear {by} learned on level {n}"),
            What::Fought => format!("{by} {}", self.memory_text(&p.of)),
            _ => self.memory_text(&p.of),
        }
    }

    /// When that was, if it is known.
    pub fn piece_when(&self, p: &Piece) -> String {
        if p.of.year == 0 { String::new() } else { format!("{}, year {}", p.of.season.name(), p.of.year) }
    }

    pub fn piece_by(&self, p: &Piece) -> &'static str { name_of(p.by) }

    // ---- songs ----

    /// The lines of a song.
    pub fn verses(&self, p: &Piece) -> Vec<String> {
        let g: Option<&Grave> = self.graves.iter().find(|g| g.name == p.of.who);
        g.and_then(|g| Some(song(g.name(), g.life.as_ref()?))).unwrap_or_default()
    }

    /// An evening by the fire: somebody makes a song about a friend who died, or they sing one there
    /// is. False if there is nothing to sing.
    pub(crate) fn sing(&mut self, there: &[usize]) -> bool {
        let sung = |w: &World, who: u8| w.pieces.iter().any(|p| p.is_song() && p.of.who == who);
        let misses = |w: &World, i: usize| {
            let lost = |m: &&Memory| m.what == What::Lost && !sung(w, m.who) && w.graves.iter().any(|g| g.name == m.who && g.life.is_some());
            w.dwarves[i].mind.memories.iter().find(lost).copied()
        };
        let new = there.iter().find_map(|&i| Some((i, misses(self, i)?)));
        let (singer, who, by) = if let Some((i, of)) = new {
            let songs = self.pieces.iter().filter(|p| p.is_song()).count();
            if songs >= MAX_SONGS {
                // The oldest one is forgotten.
                let k = self.pieces.iter().position(Piece::is_song).unwrap_or(0);
                self.pieces.remove(k);
            }
            let by = self.dwarves[i].name;
            self.pieces.push(Piece { at: NOWHERE, by, year: self.year, season: self.season, of, old: false });
            (i, of.who, by)
        } else {
            let songs: Vec<(u8, u8)> = self.pieces.iter().filter(|p| p.is_song()).map(|p| (p.of.who, p.by)).collect();
            if songs.is_empty() || self.below(2) == 0 {
                return false;
            }
            let (who, by) = songs[self.below(songs.len() as u32) as usize];
            (there[self.below(there.len() as u32) as usize], who, by)
        };
        let (n, me) = (self.dwarves[singer].name(), self.dwarves[singer].name);
        let about = name_of(who);
        if new.is_some() {
            self.add_message(&format!("{n} has made a song about {about}. They sang it by the fire."));
            self.write_down(format!("{n} had made a song about {about}, and sang it by the fire. After a while the others sang too."));
        } else if by == me {
            self.add_message(&format!("By the fire {n} sang the song of {about} again."));
        } else {
            self.add_message(&format!("By the fire {n} sang the song of {about} that {} made.", name_of(by)));
        }
        for &i in there {
            let d = &mut self.dwarves[i];
            d.happiness = d.happiness.saturating_add(8).min(crate::world::STAT_MAX);
            // It doesn't go away, but it gets lighter.
            d.mind.memories.iter_mut().filter(|m| m.what == What::Lost && m.who == who).for_each(|m| m.fresh /= 2);
            let other = d.name;
            self.remember(i, What::Sang, who, 0);
            if other != me {
                self.warm(me, other, 6, crate::mind::Why::Evenings, 0);
            }
        }
        true
    }

    // ---- things with a name ----

    /// What this one has in hand, of this kind, if it has a name.
    pub fn named_thing(&self, who: u8, good: Good) -> Option<&Thing> { self.things.iter().find(|t| t.holder == who && t.good == good && !t.gone) }

    /// Something was done that a pick or a spear is remembered for.
    pub(crate) fn deed(&mut self, i: usize, good: Good, what: Did, n: u8) {
        let d = &self.dwarves[i];
        let (who, year) = (d.name, self.year);
        let Some(maker) = (if good == Good::Spears { d.spear } else { d.pick }) else { return };
        let deed = Deed { what, who, n, year };
        if let Some(t) = self.things.iter_mut().find(|t| t.holder == who && t.good == good && !t.gone) {
            if !t.deeds.contains(&deed) {
                // The first and the latest stay.
                if t.deeds.len() >= MAX_DEEDS {
                    t.forget_one();
                }
                t.deeds.push(deed);
            }
            return;
        }
        if self.things.len() >= MAX_THINGS {
            // One that has gone away makes room.
            let Some(k) = self.things.iter().position(|t| t.gone) else { return };
            self.things.remove(k);
        }
        let (from, many) = match (good, n) {
            (Good::Picks, _) => (12, 12),
            (_, 0) => (6, 6),
            _ => (0, 6),
        };
        let first = self.below(many) as u8;
        let Some(name) = (0..many as u8).map(|k| from + (first + k) % many as u8).find(|k| !self.things.iter().any(|t| t.name == *k)) else { return };
        let t = Thing { good, name, maker, holder: who, gone: false, home: String::new(), old: 0, deeds: vec![deed] };
        let (called, kind) = (t.name(), t.kind());
        self.things.push(t);
        let n = name_of(who);
        let from = if maker == who { " of their own making".to_string() } else if maker == NOBODY { String::new() } else { format!(", which {} made", name_of(maker)) };
        self.add_message(&format!("{n}'s {kind} has a name now: {called}."));
        self.write_small(format!("Since that day {n}'s {kind}{from}{} has a name. They call it {called}.", if from.starts_with(',') { "," } else { "" }));
    }

    /// Somebody died: what they had lies there now.
    pub(crate) fn let_go(&mut self, who: u8) { self.things.iter_mut().filter(|t| t.holder == who).for_each(|t| t.holder = NOBODY); }

    /// Somebody takes a pick or a spear from the stores. If one with a name lies there, it is that
    /// one. Returns who made it.
    pub(crate) fn take_up(&mut self, i: usize, good: Good) -> u8 {
        let who = self.dwarves[i].name;
        let list = if good == Good::Spears { &mut self.smiths } else { &mut self.makers };
        let lies = self.things.iter_mut().find(|t| t.good == good && t.holder == NOBODY && !t.gone);
        let Some(t) = lies else { return if list.is_empty() { NOBODY } else { list.remove(0) } };
        if let Some(k) = list.iter().position(|m| *m == t.maker) {
            list.remove(k);
        }
        t.holder = who;
        // Whoever had it last, that is.
        let before = t.deeds.last().map_or(NOBODY, |d| d.who);
        if t.deeds.len() >= MAX_DEEDS {
            t.forget_one();
        }
        t.deeds.push(Deed { what: Did::Taken, who, n: before, year: self.year });
        let (maker, called, kind) = (t.maker, t.name(), t.kind());
        if before != who && before != NOBODY {
            let (n, old) = (name_of(who), name_of(before));
            self.add_message(&format!("{n} has taken up {called}, {old}'s {kind}."));
            // Whose it was, all of them, as far as anybody knows.
            let mut whose: Vec<&str> = Vec::new();
            for d in &self.things.iter().find(|t| t.holder == who && t.good == good).map_or(Vec::new(), |t| t.deeds.clone()) {
                if d.who != who && d.who != NOBODY && !whose.contains(&name_of(d.who)) {
                    whose.push(name_of(d.who));
                }
            }
            let last = whose.pop().unwrap_or(old);
            let first = if whose.is_empty() { String::new() } else { format!("{}'s and then ", whose.join("'s, ")) };
            let place = self.things.iter().find(|t| t.holder == who && t.good == good && t.deeds.len() == t.old as usize + 1).map_or(String::new(), |t| format!(" in {}", t.home));
            self.write_down(format!("{n} took {called} from the stores, the {kind} that had been {first}{last}'s{place}, and kept it."));
        }
        maker
    }

    /// More picks or spears were given away than there are without a name.
    pub(crate) fn sold(&mut self, good: Good) {
        let left = self.all_of(good) as usize;
        let year = self.year;
        let lying = self.things.iter().filter(|t| t.good == good && t.holder == NOBODY && !t.gone).count();
        for _ in left..lying.max(left) {
            if let Some(t) = self.things.iter_mut().find(|t| t.good == good && t.holder == NOBODY && !t.gone) {
                t.gone = true;
                t.deeds.push(Deed { what: Did::Sold, who: NOBODY, n: 0, year });
                let line = format!("{} went away with the trader.", t.name());
                self.add_message(&line);
                self.write_down(line);
            }
        }
    }

    /// What is told about a thing, a line for each deed.
    pub fn thing_text(&self, t: &Thing) -> Vec<String> {
        let made = match t.maker {
            NOBODY => format!("A {}. Nobody knows who made it.", t.kind()),
            m => format!("A {}, made by {}.", t.kind(), name_of(m)),
        };
        let deeds = t.deeds.iter().enumerate().map(|(k, d)| {
            let who = name_of(d.who);
            let what = match d.what {
                Did::Stood => format!("{who} stood up to {} with it.", if d.n == 0 { "the gleaners" } else { "the slagback" }),
                Did::Cave => format!("{who} broke into the cave on level {} with it.", d.n),
                Did::Taken if d.n == d.who || d.n == NOBODY => format!("{who} took it up again."),
                Did::Taken => format!("{who} took it up after {}.", name_of(d.n)),
                Did::Sold => format!("It went away with {}.", self.trader_name()),
            };
            let place = if k < t.old as usize { format!("{}, year", t.home) } else { "Year".into() };
            format!("{place} {}: {what}", d.year)
        });
        let now = match (t.gone, t.holder) {
            (true, _) => None,
            (_, NOBODY) => Some("It is waiting for somebody to take it up.".to_string()),
            (_, h) => Some(format!("{} has it now.", name_of(h))),
        };
        [made].into_iter().chain(deeds).chain(now).collect()
    }

    /// Whether they carry something that was a friend's.
    pub(crate) fn heirloom(&self, i: usize) -> Option<(u8, u8)> {
        let me = self.dwarves[i].name;
        let taken = |t: &&Thing| t.holder == me && !t.gone;
        self.things.iter().filter(taken).find_map(|t| t.deeds.iter().rev().find(|d| d.what == Did::Taken && d.who == me && d.n != me && d.n != NOBODY).map(|d| (d.n, t.name)))
    }

    /// What a fight does for the spear of whoever struck the most blows.
    pub(crate) fn fight_is_remembered(&mut self, f: &Fray, first: Option<u8>) {
        if f.ran + f.died == 0 {
            return;
        }
        if let Some(i) = first.and_then(|n| self.dwarves.iter().position(|d| d.name == n)) {
            self.deed(i, Good::Spears, Did::Stood, (f.kin == Kin::Slagback) as u8);
        }
    }

    /// What the songs need to know about somebody. Before the bonds are gone.
    pub(crate) fn life_of(&self, dead: &crate::Dwarf, stayed: Option<u8>) -> Life {
        let mut friends: Vec<(i8, u8)> = self.dwarves.iter().map(|d| (self.warmth(d.name, dead.name), d.name)).filter(|f| f.0 >= FRIENDS).collect();
        friends.sort_unstable();
        Life {
            year: self.year,
            season: self.season,
            harm: dead.harm,
            dug: dead.dug,
            felled: dead.felled,
            made: dead.made,
            deepest: dead.deepest,
            fought: self.fray.as_ref().is_some_and(|f| f.blows.iter().any(|b| b.0 == dead.name)),
            friend: friends.last().map(|f| f.1),
            stayed,
            spear: self.named_thing(dead.name, Good::Spears).map(|t| t.name),
        }
    }

    /// What makes no sense in a save about these things is left out.
    pub(crate) fn mend_lore(&mut self) {
        let mut pieces = std::mem::take(&mut self.pieces);
        pieces.retain(|p| if p.is_song() { self.graves.iter().any(|g| g.name == p.of.who && g.life.is_some()) } else { self.tile(p.at as usize) == Tile::Carving });
        pieces.truncate(MAX_CARVINGS + MAX_SONGS);
        self.pieces = pieces;
        self.to_carve.retain(|c| (*c as usize) < CELLS);
        self.to_carve.truncate(MAX_CARVINGS);
        self.things.truncate(MAX_THINGS);
        let has = |t: &Thing, d: &crate::Dwarf| d.name == t.holder && if t.good == Good::Spears { d.spear.is_some() } else { d.pick.is_some() };
        let dwarves = &self.dwarves;
        self.things.retain(|t| matches!(t.good, Good::Spears | Good::Picks) && t.deeds.len() <= MAX_DEEDS + 1 && (t.holder == NOBODY || dwarves.iter().any(|d| has(t, d))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_words() {
        for (n, t) in [(1, "one"), (12, "twelve"), (20, "twenty"), (41, "forty-one"), (100, "one hundred"), (214, "two hundred and fourteen"), (1007, "one thousand and seven"), (2345, "two thousand three hundred and forty-five")] {
            assert_eq!(words(n), t);
        }
    }

    #[test]
    fn a_song_says_only_what_was() {
        let l = Life { year: 4, season: Season::Winter, harm: Harm::Cold, dug: 0, felled: 0, made: 0, deepest: 0, fought: false, friend: None, stayed: None, spear: None };
        assert_eq!(song("Runa", &l), ["In the winter of year four", "Runa was too long from the fire."]);
        let l = Life { dug: 214, harm: Harm::Slagback, fought: true, stayed: Some(3), friend: Some(3), deepest: 6, ..l };
        let all = song("Runa", &l).join("\n");
        assert!(all.contains("Two hundred and fourteen times") && all.contains("went and stood before it") && all.contains("But Karv was still there."), "{all}");
        assert!(!all.contains("trees") && !all.contains("bench"));
    }
}
