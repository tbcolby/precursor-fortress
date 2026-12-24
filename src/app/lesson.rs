//! The first minutes, one key at a time, and the page that tells of danger while there is time.

use fortress_core::canvas::Canvas;
use fortress_core::menace::Warning;
use fortress_core::{cell, scene, Errand, Tile, LEVEL, MAP_H, MAP_W};
use gam::menu::Point;
use gam::GlyphStyle;

use super::{App, Page};

/// How much of the map the box with the next key takes.
pub(super) const BOX: isize = 52;

const DIG: u8 = 1;
const FIND: u8 = 2;
const MEET: u8 = 3;
const BED: u8 = 4;
const REST: u8 = 5;

impl App {
    /// The first fortress of all: the cursor waits on rock that can be dug, beside a tunnel.
    pub(super) fn first_lesson(&mut self) {
        self.world.lesson = DIG;
        self.beds = self.world.bed_count();
        let w = &self.world;
        let good = |x: usize, y: usize| w.get(x, y) == Tile::Rock && w.get(x + 1, y) == Tile::Floor && w.get(x - 1, y) == Tile::Rock;
        let spot = (14..MAP_H - 1).flat_map(|y| (10..MAP_W - 1).map(move |x| (x, y))).find(|&(x, y)| good(x, y));
        if let Some((x, y)) = spot {
            (self.cx, self.cy, self.cz) = (x, y, 0);
        }
    }

    /// What has been done so far decides what comes next. Whoever does something else is not held up.
    pub(super) fn follow_lesson(&mut self) {
        let w = &self.world;
        let next = match w.lesson {
            DIG if w.marked_count() > 0 => FIND,
            FIND if self.page == Page::Map && w.who(self.here()).is_some() => {
                self.dwarf = w.who(self.here()).unwrap_or(0);
                self.met = (self.cx, self.cy, self.cz);
                MEET
            }
            FIND | MEET if self.page == Page::Detail => {
                self.beds = w.bed_count();
                BED
            }
            BED if w.bed_count() > self.beds => {
                self.taught = w.tick;
                REST
            }
            // It has been there long enough.
            REST if self.page != Page::Map || w.tick > self.taught.saturating_add(90) => 0,
            same => same,
        };
        if next == 0 && w.lesson != 0 {
            self.map_up = false;
        }
        self.world.lesson = next;
    }

    /// After the visit: to a floor where a bed can stand.
    pub(super) fn go_to_bed_floor(&mut self) {
        let w = &self.world;
        let bare = |i: usize| w.tile(i) == Tile::Floor && w.who(i).is_none() && w.heap_at(i).is_none();
        let beside = |i: usize| i > 0 && (w.tile(i - 1) == Tile::Bed || w.tile(i + 1) == Tile::Bed);
        let spot = (0..LEVEL).find(|&i| bare(i) && beside(i)).or_else(|| (cell(11, 7, 0)..LEVEL).find(|&i| bare(i)));
        if let Some(i) = spot {
            (self.cx, self.cy, self.cz) = fortress_core::xyz(i);
        }
    }

    /// While you are to meet somebody, the cursor stays with them.
    pub(super) fn stay_with_them(&mut self) {
        if self.world.lesson != MEET || self.page != Page::Map || (self.cx, self.cy, self.cz) != self.met {
            return;
        }
        if let Some(d) = self.world.dwarves.get(self.dwarf) {
            (self.cx, self.cy, self.cz) = (d.x as usize, d.y as usize, d.z as usize);
            self.met = (self.cx, self.cy, self.cz);
        }
    }

    /// Whoever is on the way to dig, for the first C.
    pub(super) fn digger(&self) -> Option<usize> {
        let dwarves = &self.world.dwarves;
        dwarves.iter().position(|d| matches!(d.errand, Errand::Dig(_)))
    }

    pub(super) fn draw_lesson(&self, y: isize) {
        let s = &self.screen;
        let w = &self.world;
        let here = w.who(self.here()).map_or("", |i| w.dwarves[i].name());
        let bed = self.page == Page::Map && w.looks_like(self.here()) == Tile::Floor;
        let (key, text) = match w.lesson {
            DIG if !w.looks_like(self.here()).diggable() => ("Go to rock beside a tunnel, then ⏎", "The arrows move the cursor. Rock is what has lines in it.".to_string()),
            DIG => ("Press ⏎ to dig here", "Everything in your fortress begins with a hole in the rock.".to_string()),
            FIND => match self.digger() {
                Some(i) => ("Press C", format!("{} has heard you and is coming. C shows where.", w.dwarves[i].name())),
                None => ("Press C", "C goes from one of your people to the next.".to_string()),
            },
            MEET if here.is_empty() => ("Press C, then ⏎", "People don't stand still. C finds them again.".to_string()),
            MEET => ("Press ⏎ to meet them", format!("This is {here}. Find out who that is.")),
            BED => (if bed { "Press B, then ⏎" } else { "Go to white floor, press B, then ⏎" }, format!("{} beds for {} people. Build another one here.", w.bed_count(), w.dwarves.len())),
            _ => ("That is all you need", "The line at the top says what to do next. Press ? for all the keys.".to_string()),
        };
        s.frame(Point::new(2, y), Point::new(s.size().x - 3, y + BOX - 5), 2);
        let (left, right) = (8, s.size().x - 8);
        let lh = s.line_height(GlyphStyle::Bold);
        s.text_in(Point::new(left, y + 5), Point::new(right, y + 5 + lh), GlyphStyle::Bold, key);
        s.text_in(Point::new(left, y + 5 + lh), Point::new(right, y + BOX - 7), GlyphStyle::Small, &text);
        s.text_right(Point::new(right, y + 5), 40, GlyphStyle::Small, &format!("{} of 4", w.lesson.min(4)));
    }

    // ---- danger ----

    pub(super) fn dangers(&self) -> (bool, bool) { (self.world.menace().is_some(), self.world.hard_winter()) }

    fn warning(&self) -> Option<Warning> { self.world.warning_of_menace().filter(|_| !self.of_winter).or_else(|| self.world.warning_of_winter()) }

    pub(super) fn open_warning(&mut self, of_winter: bool) {
        self.of_winter = of_winter;
        self.speed = 0;
        self.page = Page::Warning;
    }

    pub(super) fn draw_warning(&self) {
        let s = &self.screen;
        let Some(w) = self.warning() else {
            let top = s.header("It is quiet");
            let bottom = s.footer("any key: back to the map");
            s.para(top + 4, bottom, GlyphStyle::Regular, "Nobody is on the way.");
            return;
        };
        let top = s.header(w.title);
        let bottom = s.footer("any key: back to the map · T shows this again");
        let mut c = Canvas::new(scene::W, scene::H);
        scene::piece(&mut c, &w.picture);
        self.draw_scene(&c, top + 8, 2);
        let mut y = top + 8 + scene::H as isize * 2 + 12;
        y = s.para(y, bottom, GlyphStyle::Regular, &w.text) + 8;
        y = s.para(y, bottom, GlyphStyle::Bold, "What helps") + 2;
        for h in &w.helps {
            y = s.para(y, bottom, GlyphStyle::Regular, h) + 5;
        }
    }
}
