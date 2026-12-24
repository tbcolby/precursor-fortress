//! The two pages about work: what comes first and what should always be there, and the stores with
//! what can be made of them.

use fortress_core::work::{Asked, Good, KEEP, LABORS, RECIPES};
use fortress_core::{art, canvas::Canvas};

use super::*;

/// `3 ore make 2 metal`
pub(super) fn recipe_text(r: usize) -> String {
    let r = &RECIPES[r];
    let needs: Vec<String> = r.needs.iter().map(|(g, n)| amount(*g, *n)).collect();
    format!("{} make {}", needs.join(" and "), amount(r.makes.0, r.makes.1 as u32))
}

/// `1 trinket`, `3 ore`, `1 bright stone`
pub(super) fn amount(g: Good, n: u32) -> String {
    let name = g.name();
    let one = n == 1 && matches!(g, Good::Gems | Good::Picks | Good::Trinkets | Good::Drinks);
    format!("{n} {}", if one { name.trim_end_matches('s') } else { name })
}

impl App {
    pub(super) fn key_orders(&mut self, key: Key) {
        let first = LABORS.len();
        let k = self.row;
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.row = k.saturating_sub(1),
            Key::Down => self.row = (k + 1).min(first + KEEP.len() - 1),
            Key::Left | Key::Right => {
                self.dirty = true;
                if k < first {
                    self.row = self.world.plan.shift(k, key == Key::Left);
                } else {
                    self.world.plan.more(k - first, key == Key::Right);
                }
            }
            Key::Char('i' | 'I') => self.open_stores(),
            _ => {}
        }
    }

    pub(super) fn open_stores(&mut self) {
        self.row = 0;
        self.said.clear();
        self.page = Page::Stores;
    }

    pub(super) fn key_stores(&mut self, key: Key) {
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.row = self.row.saturating_sub(1),
            Key::Down => self.row = (self.row + 1).min(RECIPES.len() - 1),
            Key::Enter => self.said = self.ask(self.row),
            Key::Char('o' | 'O') => {
                self.row = 0;
                self.page = Page::Orders;
            }
            _ => {}
        }
    }

    /// Ask for one batch more, and say what came of it.
    pub(super) fn ask(&mut self, r: usize) -> String {
        let recipe = &RECIPES[r];
        match self.world.ask_for(r) {
            Asked::Yes => {
                self.dirty = true;
                let makes = amount(recipe.makes.0, recipe.makes.1 as u32);
                if self.world.dwarves.iter().any(|d| matches!(d.job, Job::Crafting | Job::Helping)) {
                    format!("Somebody will make {makes}.")
                } else {
                    format!("{makes} asked for, but nobody makes things. Press D.")
                }
            }
            Asked::Where(t) => format!("That takes a {}. Press B on bare floor.", t.name().to_lowercase()),
            Asked::OutOf(g) => format!("Not enough {} in the stores.", g.name()),
        }
    }

    pub(super) fn draw_orders(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header("What comes first");
        let bottom = s.footer("↑↓ pick · ←→ change · I stores · Backspace");
        let right = s.size().x - 6;
        let h = s.line_height(GlyphStyle::Regular) + 5;
        let mut y = s.para(top, bottom, GlyphStyle::Regular, "Whoever has nothing of their own to do takes the first of these that there is. ← moves one up, → down.") + 4;
        let mut row = |k: usize, y: isize, left: &str, x: isize, text: &str| {
            s.text_in(Point::new(12, y + 2), Point::new(x - 4, y + h), GlyphStyle::Bold, left);
            s.text_in(Point::new(x, y + 2), Point::new(right, y + h), GlyphStyle::Regular, text);
            if k == self.row {
                s.frame(Point::new(4, y - 1), Point::new(right, y + h - 2), 2);
            }
        };
        for (k, l) in w.plan.first.iter().enumerate() {
            row(k, y, &format!("{}", k + 1), 34, LABORS[*l as usize].text());
            y += h;
        }
        y = s.para(y + 8, bottom, GlyphStyle::Bold, "Always have") + 2;
        y = s.para(y, bottom, GlyphStyle::Regular, "Below this somebody makes more. ← less, → more.") + 4;
        for (k, (good, ..)) in KEEP.iter().enumerate() {
            let all = w.all_of(*good);
            let text = match w.trouble_with(k) {
                Some(t) => format!("have {all}, {t}"),
                None => format!("have {all}"),
            };
            row(LABORS.len() + k, y, &format!("{} {}", w.plan.keep[k], good.name()), 132, &text);
            y += h;
        }
    }

    pub(super) fn draw_stores(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header("The stores");
        let bottom = s.footer("↑↓ pick · ⏎ make one · O orders · Backspace");
        let right = s.size().x - 6;
        let h = s.line_height(GlyphStyle::Regular) + 3;
        let mut y = top + 4;
        for (g, sign) in Good::ALL.into_iter().zip(&art::STORES) {
            let mut c = Canvas::new(11, 11);
            c.put(sign, 0, 0);
            c.dark(|(x0, y0, x1, y1)| {
                s.fill(Point::new(8 + x0 as isize, y + 3 + y0 as isize), Point::new(8 + x1 as isize, y + 3 + y1 as isize), PixelColor::Dark)
            });
            s.text_in(Point::new(28, y + 1), Point::new(78, y + h), GlyphStyle::Bold, &w.resources.get(g).to_string());
            s.text_in(Point::new(80, y + 1), Point::new(190, y + h), GlyphStyle::Regular, g.name());
            let about = w.all_of(g) - w.resources.get(g);
            if about > 0 {
                s.text_in(Point::new(192, y + 1), Point::new(right, y + h), GlyphStyle::Regular, &format!("{about} still outside"));
            }
            y += h;
        }
        if !w.has_stores() {
            y = s.para(y + 2, bottom, GlyphStyle::Bold, "There is no place to put things. Press B on bare floor and choose Store.");
        }
        y = s.para(y + 6, bottom, GlyphStyle::Bold, "Made at a workshop") + 2;
        for r in 0..RECIPES.len() {
            let asked = w.plan.asked[r];
            s.text_in(Point::new(12, y + 2), Point::new(right - 74, y + h + 2), GlyphStyle::Regular, &recipe_text(r));
            let state = if w.how_many(RECIPES[r].at) == 0 {
                format!("no {}", RECIPES[r].at.name().to_lowercase())
            } else if asked > 0 {
                format!("{asked} to do")
            } else {
                String::new()
            };
            s.text_right(Point::new(right - 4, y + 2), 96, GlyphStyle::Small, &state);
            if r == self.row {
                s.frame(Point::new(4, y - 1), Point::new(right, y + h + 1), 2);
            }
            y += h + 3;
        }
        if !self.said.is_empty() {
            s.para(y + 6, bottom, GlyphStyle::Bold, &self.said);
        }
    }
}
