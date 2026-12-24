//! What people have carved, sung and given a name: one to a page.

use fortress_core::canvas::Canvas;
use fortress_core::scene;
use fortress_core::world::Season;
use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use precursor_appkit::keys::Key;

use super::{App, Page};

impl App {
    /// From the map: the carving under the cursor, or else the newest there is.
    pub(super) fn open_art(&mut self) {
        let n = self.world.pieces().len() + self.world.things().len();
        self.row = self.world.carving_at(self.here()).unwrap_or(n.saturating_sub(1));
        self.page = Page::Art;
    }

    pub(super) fn key_art(&mut self, key: Key) {
        let n = self.world.pieces().len() + self.world.things().len();
        match key {
            Key::Up | Key::Left => self.row = self.row.saturating_sub(1),
            Key::Down | Key::Right => self.row = (self.row + 1).min(n.saturating_sub(1)),
            // To the wall it is on.
            Key::Char('c' | 'C') => {
                if let Some(p) = self.world.pieces().get(self.row).filter(|p| !p.is_song()) {
                    (self.cx, self.cy, self.cz) = fortress_core::xyz(p.at as usize);
                    self.corner = None;
                    self.page = Page::Map;
                }
            }
            k if k.is_back() || matches!(k, Key::Enter | Key::Char('a' | 'A')) => self.page = Page::Map,
            _ => {}
        }
    }

    pub(super) fn draw_art(&self) {
        let s = &self.screen;
        let w = &self.world;
        let n = w.pieces().len() + w.things().len();
        let left = s.size().x;
        if n == 0 {
            let top = s.header("Art and legends");
            let bottom = s.footer("Backspace back");
            let y = s.para(top + 4, bottom, GlyphStyle::Bold, "There is nothing here yet.");
            let y = s.para(y + 4, bottom, GlyphStyle::Regular, "Put the cursor on a wall, or on rock beside a floor, press B and choose Carving. Somebody carves what they remember best. Some do it without being asked.");
            let y = s.para(y + 6, bottom, GlyphStyle::Regular, "Whoever loses a friend may make a song about them, for the evenings by the fire. And picks and spears get a name when something was done with them.");
            s.para(y + 6, bottom, GlyphStyle::Regular, "All of it is about what happened here.");
            return;
        }
        let k = self.row.min(n - 1);
        let mut c = Canvas::new(scene::W, scene::H);
        let piece = w.pieces().get(k);
        let title = match piece {
            Some(p) if p.is_song() => upper(&w.piece_text(p)),
            Some(_) => "A carving".to_string(),
            None => w.things()[k - w.pieces().len()].name().to_string(),
        };
        let top = s.header(&title);
        s.text_right(Point::new(left - 5, 4), 70, GlyphStyle::Regular, &format!("{} of {n}", k + 1));
        let on_map = piece.is_some_and(|p| !p.is_song());
        let bottom = s.footer(if on_map { "↑↓ the others · C where it is · Backspace back" } else { "↑↓ the others · Backspace back" });
        match piece {
            Some(p) => scene::piece(&mut c, p),
            None => scene::thing(&mut c, &w.things()[k - w.pieces().len()]),
        }
        const BIG: isize = 3;
        let (x0, y0) = ((left - scene::W as isize * BIG) / 2, top + 8);
        s.frame(Point::new(x0 - 5, y0 - 5), Point::new(x0 + scene::W as isize * BIG + 4, y0 + scene::H as isize * BIG + 4), 2);
        c.dark(|(a, b, x, y)| {
            let at = |u: i32, v: i32, less: isize| Point::new(x0 + u as isize * BIG - less, y0 + v as isize * BIG - less);
            s.fill(at(a, b, 0), at(x + 1, y + 1, 1), PixelColor::Dark)
        });
        let mut y = y0 + scene::H as isize * BIG + 14;
        let when = |season: Season, year: u16| format!("{} of year {year}", season.name().to_lowercase());
        match piece {
            Some(p) if p.is_song() => {
                for (i, line) in w.verses(p).iter().enumerate() {
                    y = s.para(y, bottom, GlyphStyle::Regular, line) + if i % 2 == 1 { 6 } else { 0 };
                }
                s.para(y + 2, bottom, GlyphStyle::Small, &format!("Made by {} in the {}.", w.piece_by(p), when(p.season, p.year)));
            }
            Some(p) => {
                y = s.para(y, bottom, GlyphStyle::Bold, &format!("{}.", upper(&w.piece_text(p)))) + 2;
                let was = w.piece_when(p);
                if !was.is_empty() {
                    y = s.para(y, bottom, GlyphStyle::Regular, &format!("That was in the {}.", when(p.of.season, p.of.year)));
                }
                s.para(y + 4, bottom, GlyphStyle::Regular, &format!("{} carved it in the {}.", w.piece_by(p), when(p.season, p.year)));
            }
            None => {
                for line in w.thing_text(&w.things()[k - w.pieces().len()]) {
                    y = s.para(y, bottom, GlyphStyle::Regular, &line) + 2;
                }
            }
        }
    }
}

fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
