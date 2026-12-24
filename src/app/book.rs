//! The book of the fortress, a year to a page or more, and the shelf with the books of those before it.

use fortress_core::canvas::Canvas;
use fortress_core::history::{self, Book, Year};
use fortress_core::scene;
use fortress_core::world::{Chapter, Legend};
use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;

use super::{App, Page, LEGENDS_KEY, MAX_LEGENDS};

/// How large a pixel of the year's picture is.
const BIG: isize = 2;

fn key_of(book: u32) -> String { format!("book{book}") }

/// `8 years`
fn stood(years: u32) -> String {
    match years {
        0 => "under a year".to_string(),
        1 => "1 year".to_string(),
        n => format!("{n} years"),
    }
}

impl App {
    /// The fortress is over, one way or another: its book goes on the shelf.
    pub(super) fn remember_it(&mut self) {
        if std::mem::replace(&mut self.in_legends, true) || self.world.tick == 0 {
            return;
        }
        let mut l = self.world.legend();
        let Some(all) = self.legends.as_mut() else { return };
        let id = all.iter().map(|l| l.book).max().unwrap_or(0) + 1;
        let bytes = self.world.book().to_bytes().map_err(|e| std::io::Error::other(e.to_string()));
        match bytes.and_then(|b| self.store.write_bytes(&key_of(id), &b)) {
            Ok(()) => l.book = id,
            Err(e) => log::error!("fortress: book not saved: {:?}", e.kind()),
        }
        all.push(l);
        let extra = all.len().saturating_sub(MAX_LEGENDS);
        for old in all.drain(..extra) {
            if old.book > 0 && self.store.delete(&key_of(old.book)).is_err() {
                log::error!("fortress: an old book could not be put away");
            }
        }
        if let Err(e) = self.store.save(LEGENDS_KEY, all) {
            log::error!("fortress: legends not saved: {:?}", e.kind());
        }
    }

    fn read_book(&self, book: u32) -> Option<Book> {
        let b = self.store.read_bytes(&key_of(book)).ok()??;
        Book::from_bytes(&b)
    }

    /// The latest fortress that left enough behind to be found.
    pub(super) fn old_place(&self) -> Option<history::Ruin> {
        let all = self.legends.as_ref()?;
        all.iter().rev().filter(|l| l.book > 0).take(5).find_map(|l| self.read_book(l.book)?.ruin())
    }

    /// The book of this fortress, open where it is being written.
    pub(super) fn open_book(&mut self) {
        self.old_book = None;
        self.leaf = usize::MAX;
        self.page = Page::Log;
    }

    pub(super) fn open_shelf(&mut self) {
        self.old_book = None;
        self.shelf = ListState::default();
        self.said.clear();
        self.page = Page::Shelf;
    }

    pub(super) fn key_book(&mut self, key: Key) {
        match key {
            k if k.is_back() => match self.old_book.take() {
                Some(_) => self.page = Page::Shelf,
                None => self.page = Page::Map,
            },
            Key::Left | Key::Up => self.leaf = self.leaf.saturating_sub(1),
            // Drawing keeps it inside the book.
            Key::Right | Key::Down | Key::Enter | Key::Char(' ') => self.leaf = self.leaf.saturating_add(1),
            Key::Char('l' | 'L') if self.old_book.is_none() => {
                self.log_scroll = 0;
                self.page = Page::News;
            }
            Key::Char('o' | 'O') => self.open_shelf(),
            _ => {}
        }
    }

    pub(super) fn key_shelf(&mut self, key: Key) {
        let all = self.legends.as_deref().unwrap_or_default();
        let n = all.len();
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.shelf.selected = self.shelf.selected.saturating_sub(1),
            Key::Down => self.shelf.selected = (self.shelf.selected + 1).min(n.saturating_sub(1)),
            Key::Char('l' | 'L') => self.open_book(),
            Key::Enter if n > 0 => {
                let l = &all[n - 1 - self.shelf.selected.min(n - 1)];
                match (l.book > 0).then(|| self.read_book(l.book)).flatten() {
                    Some(b) => {
                        self.old_book = Some(b);
                        self.leaf = 0;
                        self.page = Page::Log;
                    }
                    None if l.book == 0 => self.said = format!("Nobody kept a book in {}.", l.name),
                    None => self.said = format!("The book of {} can't be read.", l.name),
                }
            }
            _ => {}
        }
    }

    pub(super) fn draw_shelf(&self) {
        let s = &self.screen;
        let top = s.header("Fortresses of old");
        let all = self.legends.as_deref().unwrap_or_default();
        if all.is_empty() {
            let bottom = s.footer("L this one's book · Backspace back");
            let y = s.para(top + 4, bottom, GlyphStyle::Bold, "The shelf is empty.");
            s.para(y + 4, bottom, GlyphStyle::Regular, "When a fortress falls, or you leave it for another, its book is kept here. And what is left of it lies somewhere under the next one.");
            return;
        }
        let bottom = s.footer("↑↓ pick · ⏎ read · L this one's book · Backspace back");
        let line = |l: &Legend| format!("{}: {}, score {}", l.name, stood(l.years), l.score);
        let items: Vec<String> = all.iter().rev().map(line).collect();
        s.list(top, bottom - 40, &items, &self.shelf);
        if !self.said.is_empty() {
            s.para(bottom - 36, bottom, GlyphStyle::Regular, &self.said);
        }
    }

    /// The hill in winter, and a stone for some of those who died there.
    pub(super) fn draw_hill(&self, ground: isize, stones: usize) {
        let s = &self.screen;
        let mid = s.size().x / 2;
        let slope = |i: isize| (Point::new(mid - 40 - i * i / 6, ground - 60 + i * 2), Point::new(mid + 40 + i * i / 6, ground - 59 + i * 2));
        s.fill_rects((0..30).step_by(3).map(slope), PixelColor::Dark);
        s.fill(Point::new(mid - 14, ground - 28), Point::new(mid + 14, ground), PixelColor::Dark);
        s.line(Point::new(0, ground + 1), Point::new(s.size().x - 1, ground + 1));
        for (i, x) in [20isize, mid * 2 - 32, 48, mid * 2 - 60].into_iter().enumerate().take(stones) {
            let h = 18 + (i as isize / 2) * 6;
            s.fill(Point::new(x, ground - h), Point::new(x + 11, ground), PixelColor::Light);
            s.frame(Point::new(x, ground - h), Point::new(x + 11, ground), 1);
            s.line(Point::new(x + 3, ground - h + 5), Point::new(x + 8, ground - h + 5));
            s.line(Point::new(x + 3, ground - h + 8), Point::new(x + 8, ground - h + 8));
        }
    }

    pub(super) fn draw_book(&mut self) {
        let now;
        let (name, years, chapters): (String, &[Year], Vec<&Chapter>) = match &self.old_book {
            Some(b) => (b.name.clone(), &b.years, b.chapters.iter().collect()),
            None => {
                now = self.world.years_so_far();
                (self.world.name(), &now, self.world.chapters().iter().collect())
            }
        };
        let s = &self.screen;
        let running = |y: &Year| self.old_book.is_none() && !self.world.is_over() && y.year == self.world.year;
        let ((_, top), (_, bottom)) = s.content_area();
        let lh = s.line_height(GlyphStyle::Regular);
        let columns = s.size().x - 12;
        // About 48 characters to a line.
        let lines = |t: &str| (t.len() as isize * 13 / 2 / columns + 1) * lh;
        let high = |c: &Chapter, new: bool| lines(&c.text) + 4 + if new { lh + 6 } else { 0 };
        let full = bottom as isize - top as isize - 6;
        let picture = scene::H as isize * BIG + 20;
        let room = |y: Option<&Year>| match y {
            None => full,
            Some(y) => full - lines(&y.text(running(y))) - 8 - if y.picture().is_some() { picture + 2 * lh } else { 0 },
        };
        let all = history::pages(&chapters, years, high, room);
        self.leaf = self.leaf.min(all.len() - 1);
        let page = all[self.leaf];
        let title = if page.year == 0 { "The book of the hill".to_string() } else { format!("{name} · Year {}", page.year) };
        let top = s.header(&title);
        s.text_right(Point::new(s.size().x - 5, 4), 70, GlyphStyle::Regular, &format!("{} of {}", self.leaf + 1, all.len()));
        let bottom = s.footer(if self.old_book.is_some() { "←→ turn the page · Backspace the shelf" } else { "←→ turn · L daily news · O old fortresses · Backspace" });
        let mut y = top + 2;
        if page.year == 0 {
            let died: usize = years.iter().map(|y| y.died as usize).sum();
            let ground = top + 110;
            self.draw_hill(ground, died.min(4));
            y = ground + 20;
            s.text_centered(Point::new(0, y), Point::new(s.size().x, y + 24), GlyphStyle::Bold, &name);
            y += 34;
            let last = years.last().map_or(1, |y| y.year);
            let told = match (&self.old_book, last) {
                (Some(_), n) => format!("Seven dwarves came to a hill. Their fortress stood for {}.", stood(n as u32 - 1)),
                (None, 1) => "Seven dwarves came to a hill. This is their first year.".to_string(),
                (None, n) => format!("Seven dwarves came to a hill. This is their year {n}."),
            };
            y = s.para(y, bottom, GlyphStyle::Regular, &told) + 6;
            if last > 1 {
                y = s.para(y, bottom, GlyphStyle::Regular, "A page for each year, with a picture of what somebody will never forget.") + 6;
            }
            if self.old_book.is_none() {
                s.para(y, bottom, GlyphStyle::Regular, "The end has not been written yet.");
            }
            return;
        }
        if let Some(own) = years.iter().find(|y| page.opens && y.year == page.year) {
            if let Some(p) = own.picture() {
                let mut c = Canvas::new(scene::W, scene::H);
                scene::piece(&mut c, &p);
                self.draw_scene(&c, y + 6, BIG);
                y += picture;
                let mut t = self.world.piece_text(&p);
                t.get_mut(..1).map(str::make_ascii_uppercase);
                y = s.para(y, bottom, GlyphStyle::Bold, &format!("{t}.")) + 2;
            }
            y = s.para(y, bottom, GlyphStyle::Regular, &own.text(running(own))) + 6;
        }
        let mut season = None;
        for c in &chapters[page.first..page.first + page.lines] {
            if season != Some(c.season) {
                season = Some(c.season);
                y = s.para(y + 2, bottom, GlyphStyle::Bold, c.season.name()) + 2;
            }
            y = s.para(y, bottom, GlyphStyle::Regular, &c.text) + 4;
        }
    }

    /// One of the big pictures in its frame, in the middle.
    pub(super) fn draw_scene(&self, c: &Canvas, y0: isize, big: isize) {
        let s = &self.screen;
        let x0 = (s.size().x - scene::W as isize * big) / 2;
        s.frame(Point::new(x0 - 5, y0 - 5), Point::new(x0 + scene::W as isize * big + 4, y0 + scene::H as isize * big + 4), 2);
        c.dark(|(a, b, x, y)| {
            let at = |u: i32, v: i32, less: isize| Point::new(x0 + u as isize * big - less, y0 + v as isize * big - less);
            s.fill(at(a, b, 0), at(x + 1, y + 1, 1), PixelColor::Dark)
        });
    }
}
