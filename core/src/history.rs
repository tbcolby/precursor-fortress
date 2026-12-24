//! The book of a fortress: a page or more for each year, with a picture of what went deepest in it.
//! It outlasts the fortress, and what is left of the place lies under a later one.

use crate::lore::{can_be_carved, Piece, Thing, MAX_THINGS, NOBODY};
use crate::mind::{Grave, Memory, What};
use crate::pack::{Packer, Unpacker};
use crate::world::{Chapter, MAX_CHAPTERS};
use crate::{cell, xyz, Season, Tile, World, CELLS, LEVEL, MAP_W};
use serde::{Deserialize, Serialize};

/// Years the book counts. Of a fortress that stands longer only the last ones.
pub const MAX_YEARS: usize = 120;
/// The level an old fortress lies on.
pub const RUIN: usize = 3;
/// How many carvings and graves are left of it.
const LEFT: usize = 4;

/// One year in numbers, and what went deepest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "[u16; 12]", into = "[u16; 12]")]
pub struct Year {
    pub year: u16,
    pub people: u8,
    pub came: u8,
    pub died: u8,
    pub deepest: u8,
    /// Whose memory that is, or nobody's.
    pub who: u8,
    pub top: Memory,
}

impl From<[u16; 12]> for Year {
    fn from(v: [u16; 12]) -> Self {
        let n = |k: usize| v[k].min(255) as u8;
        Year { year: v[0], people: n(1), came: n(2), died: n(3), deepest: n(4), who: n(5), top: Memory::from([v[6], v[7], v[8], v[9], v[10], v[11]]) }
    }
}

impl From<Year> for [u16; 12] {
    fn from(y: Year) -> Self {
        let m: [u16; 6] = y.top.into();
        [y.year, y.people as u16, y.came as u16, y.died as u16, y.deepest as u16, y.who as u16, m[0], m[1], m[2], m[3], m[4], m[5]]
    }
}

impl Year {
    pub(crate) fn new(year: u16) -> Year {
        Year { year, people: 0, came: 0, died: 0, deepest: 0, who: NOBODY, top: Memory { what: What::Came, who: 0, n: 0, year: 0, season: Season::Spring, fresh: 0 } }
    }

    /// The numbers, in words.
    pub fn text(&self, running: bool) -> String {
        let mut t = match self.people {
            0 => "Nobody was left at the end of it.".to_string(),
            1 if running => "One lives here.".to_string(),
            n if running => format!("{n} people live here."),
            1 => "One was left at the end of it.".to_string(),
            n => format!("{n} people lived here."),
        };
        if self.came > 0 {
            t.push_str(&format!(" {} came to stay.", crate::lore::capital(&crate::lore::words(self.came as u32))));
        }
        if self.died > 0 {
            t.push_str(&format!(" {} died.", crate::lore::capital(&crate::lore::words(self.died as u32))));
        }
        if self.deepest > 0 {
            t.push_str(&format!(" The stairs {} down to level {}.", if running { "go" } else { "went" }, self.deepest));
        }
        t
    }

    /// The picture of the year, if anything was worth one.
    pub fn picture(&self) -> Option<Piece> {
        (self.who != NOBODY).then_some(Piece { at: 0, by: self.who, year: self.top.year, season: self.top.season, of: self.top, old: false })
    }
}

/// All that is kept of a fortress that is no more.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Book {
    pub name: String,
    pub years: Vec<Year>,
    pub chapters: Vec<Chapter>,
    pub pieces: Vec<Piece>,
    pub graves: Vec<Grave>,
    pub things: Vec<Thing>,
}

/// What lies under a fortress because another one stood there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ruin {
    pub name: String,
    /// Whole years it stood.
    pub years: u32,
    pub found: bool,
    /// The last thing anybody wrote there.
    pub last: String,
    /// The corner of its hall.
    pub at: u16,
    // Until somebody finds them.
    pub pieces: Vec<Piece>,
    pub graves: Vec<Grave>,
    pub thing: Option<Thing>,
}

/// A page of the book: which year, which lines of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// 0 for the title.
    pub year: u16,
    pub first: usize,
    pub lines: usize,
    /// The first of this year: it has the picture.
    pub opens: bool,
}

/// Divide a book into pages. `high` is how much room a line takes, with its season over it or without, `room` how much there is on a page
/// that opens a year and on one that goes on with it.
pub fn pages(chapters: &[&Chapter], years: &[Year], high: impl Fn(&Chapter, bool) -> isize, room: impl Fn(Option<&Year>) -> isize) -> Vec<Page> {
    let mut all = vec![Page { year: 0, first: 0, lines: 0, opens: true }];
    let mut which: Vec<u16> = chapters.iter().map(|c| c.year).chain(years.iter().map(|y| y.year)).collect();
    which.sort_unstable();
    which.dedup();
    for year in which {
        let own = years.iter().find(|y| y.year == year);
        let from = chapters.iter().position(|c| c.year == year).unwrap_or(0);
        let n = chapters.iter().filter(|c| c.year == year).count();
        let mut page = Page { year, first: from, lines: 0, opens: true };
        let mut left = room(own);
        for (k, c) in chapters.iter().enumerate().skip(from).take(n) {
            let new = page.lines == 0 || chapters[k - 1].season != c.season;
            let mut need = high(c, new);
            if need > left && page.lines + page.opens as usize > 0 {
                all.push(page);
                page = Page { year, first: k, lines: 0, opens: false };
                left = room(None);
                need = high(c, true);
            }
            page.lines += 1;
            left -= need;
        }
        all.push(page);
    }
    all
}

impl Book {
    pub fn to_bytes(&self) -> serde_json::Result<Vec<u8>> {
        let mut p = Packer::new();
        serde_json::to_writer(&mut p, self)?;
        Ok(p.finish())
    }

    /// `None` if it can't be read.
    pub fn from_bytes(b: &[u8]) -> Option<Book> {
        let mut b: Book = serde_json::from_reader(Unpacker::new(b)?).ok()?;
        b.years.truncate(MAX_YEARS);
        b.chapters.truncate(MAX_CHAPTERS);
        Some(b)
    }

    /// What a later fortress finds, if it is worth finding.
    pub fn ruin(&self) -> Option<Ruin> {
        let years = self.years.iter().map(|y| y.year).max().unwrap_or(1) as u32 - 1;
        if years == 0 && self.chapters.len() < 6 {
            return None;
        }
        let short = |c: &&Chapter| c.text.len() < 170 && !c.text.contains("stands empty");
        let last = self.chapters.iter().rev().find(short).map_or(String::new(), |c| c.text.clone());
        // The latest carvings and graves, and what has been through the most hands.
        let end = |n: usize| n.saturating_sub(LEFT);
        let pieces: Vec<Piece> = self.pieces.clone();
        let mut pieces = pieces[end(pieces.len())..].to_vec();
        pieces.iter_mut().for_each(|p| p.old = true);
        let thing = self.things.iter().filter(|t| !t.gone && t.home.is_empty()).max_by_key(|t| t.deeds.len()).map(|t| Thing { holder: NOBODY, home: self.name.clone(), old: t.deeds.len() as u8, ..t.clone() });
        Some(Ruin { name: self.name.clone(), years, found: false, last, at: 0, pieces, graves: self.graves[end(self.graves.len())..].to_vec(), thing })
    }
}

impl Ruin {
    /// Everybody it tells of. Nobody else gets one of these names.
    pub(crate) fn tells_of(&self, name: u8) -> bool {
        self.pieces.iter().any(|p| p.by == name || p.of.who == name)
            || self.graves.iter().any(|g| g.name == name)
            || self.thing.as_ref().is_some_and(|t| t.maker == name || t.deeds.iter().any(|d| d.who == name))
    }

    /// `8 years`
    pub fn stood(&self) -> String {
        match self.years {
            0 => "less than a year".into(),
            1 => "a year".into(),
            n => format!("{n} years"),
        }
    }
}

const WIDE: usize = 13;
const HIGH: usize = 7;

impl World {
    pub fn years(&self) -> &[Year] { &self.annals }

    pub fn ruin(&self) -> Option<&Ruin> { self.ruin.as_ref() }

    /// The year that is running, with today's numbers.
    pub fn this_year(&self) -> Year {
        let y = self.annals.last().copied().filter(|y| y.year == self.year).unwrap_or(Year::new(self.year));
        Year { people: self.dwarves.len() as u8, deepest: self.deepest() as u8, ..y }
    }

    pub(crate) fn count_year(&mut self, f: impl FnOnce(&mut Year)) {
        let mut y = self.this_year();
        f(&mut y);
        match self.annals.last_mut().filter(|l| l.year == y.year) {
            Some(l) => *l = y,
            None => {
                if self.annals.len() >= MAX_YEARS {
                    self.annals.remove(0);
                }
                self.annals.push(y);
            }
        }
    }

    /// Something was remembered: perhaps it is what this year will be remembered for.
    pub(crate) fn note_for_the_book(&mut self, who: u8, m: Memory) {
        let y = self.this_year();
        let more = y.who == NOBODY || m.what.weight().abs() > y.top.what.weight().abs();
        if more && can_be_carved(m.what) && m.what.weight() != 0 {
            self.count_year(|y| (y.who, y.top) = (who, m));
        }
    }

    /// With the one that is running.
    pub fn years_so_far(&self) -> Vec<Year> {
        let mut years = self.annals.clone();
        let now = self.this_year();
        match years.last_mut().filter(|y| y.year == now.year) {
            Some(y) => *y = now,
            None => years.push(now),
        }
        years
    }

    /// All that is worth keeping.
    pub fn book(&self) -> Book {
        Book {
            name: self.name(),
            years: self.years_so_far(),
            chapters: self.chapters().iter().cloned().collect(),
            pieces: self.pieces.iter().filter(|p| !p.old && !p.is_song()).copied().collect(),
            graves: self.graves.iter().filter(|g| self.ruin.as_ref().is_none_or(|r| !r.graves.iter().any(|o| o.name == g.name))).cloned().collect(),
            things: self.things.clone(),
        }
    }

    /// Put what is left of an old fortress into the rock, where nobody has been yet.
    pub(crate) fn bury(&mut self, mut r: Ruin) {
        let h = (self.title as usize).wrapping_mul(40_503) >> 3;
        let (x0, y0) = (6 + h % 9, 11 + h / 16 % 7);
        r.at = cell(x0, y0, RUIN) as u16;
        for y in 0..HIGH {
            for x in 0..WIDE {
                let i = cell(x0 + x, y0 + y, RUIN);
                let edge = x == 0 || y == 0 || x == WIDE - 1 || y == HIGH - 1;
                let pillar = (y == 2 || y == 4) && matches!(x, 3 | 6 | 9);
                // The corners have come down.
                let fallen = (x == 1 || x == WIDE - 2) && (y == 1 || y == HIGH - 2) && (h >> (x % 2 + y % 2 * 2)) & 1 == 1;
                let t = if edge || pillar || fallen { Tile::Rock } else if y == 3 { Tile::Road } else { Tile::Cave };
                self.put(i, t);
            }
        }
        for (k, p) in r.pieces.iter_mut().enumerate().take(LEFT) {
            p.at = cell(x0 + 2 + 3 * k, y0, RUIN) as u16;
            self.put(p.at as usize, Tile::Carving);
        }
        r.graves.truncate(LEFT);
        for (k, g) in r.graves.iter_mut().enumerate() {
            g.at = cell(x0 + 2 + 3 * k, y0 + HIGH - 2, RUIN) as u16;
            self.put(g.at as usize, Tile::Grave);
        }
        self.write_down(format!("{} stood on this hill once, for {}. What is left of it is somewhere below.", r.name, r.stood()));
        self.add_message(&format!("{} stood here once. Something of it is left below.", r.name));
        self.ruin = Some(r);
    }

    /// Where the old hall lies from here, for whoever knocks on the rock.
    pub(crate) fn hollow(&self, at: usize) -> Option<&'static str> {
        let r = self.ruin.as_ref().filter(|r| !r.found)?;
        let ((x, y, z), (u, v, _)) = (xyz(at), xyz(r.at as usize));
        let (dx, dy) = ((u + WIDE / 2) as isize - x as isize, (v + HIGH / 2) as isize - y as isize);
        (z == RUIN).then_some(match (dx, dy) {
            _ if dx.abs() > dy.abs() && dx > 0 => "to the right",
            _ if dx.abs() > dy.abs() => "to the left",
            _ if dy > 0 => "further down on the map",
            _ => "further up on the map",
        })
    }

    /// A miner has come upon an old carving from behind, or a grave from below. Nobody breaks those:
    /// they look through the gap, and it stays where it is.
    pub(crate) fn finds_old_work(&mut self, i: usize, p: usize) {
        if p / LEVEL != RUIN || self.ruin.as_ref().is_none_or(|r| r.found) {
            return;
        }
        let made = |c: &usize| matches!(self.tile(*c), Tile::Carving | Tile::Grave);
        let r = self.ruin.as_ref();
        let theirs = |c: &usize| r.is_some_and(|r| r.pieces.iter().map(|p| p.at).chain(r.graves.iter().map(|g| g.at)).any(|a| a as usize == *c));
        let near = [p - MAP_W - 1, p - MAP_W, p - MAP_W + 1, p - 1, p + 1, p + MAP_W - 1, p + MAP_W, p + MAP_W + 1];
        if !near.iter().any(|c| made(c) && theirs(c)) {
            return;
        }
        self.see_caves(vec![r.map_or(0, |r| r.at as usize) + 3 * MAP_W + 1]);
        self.enters_ruin(Some(i));
        let n = self.dwarves[i].name();
        self.add_message(&format!("{n} stopped: somebody made this. The way in is beside it."));
    }

    /// Light has fallen into the old hall. True the first time.
    pub(crate) fn enters_ruin(&mut self, i: Option<usize>) -> bool {
        let Some(r) = self.ruin.as_mut().filter(|r| !r.found) else { return false };
        let mid = r.at as usize + 3 * MAP_W + 1;
        if !self.is_known(mid) {
            return false;
        }
        let Some(r) = self.ruin.as_mut() else { return false };
        r.found = true;
        let (name, stood, last) = (r.name.clone(), r.stood(), r.last.clone());
        let (pieces, thing) = (std::mem::take(&mut r.pieces), r.thing.take());
        let graves = r.graves.clone();
        let who = i.map_or("Somebody".to_string(), |i| self.dwarves[i].name().to_string());
        self.add_message(&format!("{who} has found the hall of {name}!"));
        self.write_down(format!("On level {RUIN} {who} broke through into an old hall. The name over the door is {name}. It stood for {stood}."));
        if !last.is_empty() {
            self.write_down(format!("The last thing anybody wrote there: \u{201c}{last}\u{201d}"));
        }
        self.pieces.extend(pieces);
        self.graves.extend(graves);
        if let Some(t) = thing.filter(|_| self.things.len() < MAX_THINGS) {
            // It lies on the old road, beside the last pillar.
            let at = mid + 7;
            let line = format!("{} was still lying there, the {} {}.", t.name(), t.kind(), whose(&t));
            self.leave(at, t.good, 1);
            let maker = t.maker;
            if t.good == crate::work::Good::Spears { self.smiths.push(maker) } else { self.makers.push(maker) }
            self.things.push(t);
            self.look_again();
            self.write_down(line);
        }
        if let Some(i) = i {
            self.remember(i, What::Ruin, 0, RUIN as u8);
        }
        true
    }

    /// What makes no sense in a save about these things is left out.
    pub(crate) fn mend_history(&mut self) {
        let extra = self.annals.len().saturating_sub(MAX_YEARS);
        self.annals.drain(..extra);
        if self.ruin.as_ref().is_some_and(|r| r.at as usize + LEVEL > CELLS || r.pieces.len() > LEFT || r.graves.len() > LEFT) {
            self.ruin = None;
        }
    }
}

/// Whose it was, for a sentence: `Embla had, and then Nora`.
fn whose(t: &Thing) -> String {
    let who = t.deeds.last().map_or(NOBODY, |d| d.who);
    if who == NOBODY { "nobody came back for".into() } else { format!("{} had last", crate::world::name_of(who)) }
}
