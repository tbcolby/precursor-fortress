//! Swapping things with whoever comes up the road in autumn.

use fortress_core::winter::{worth, NoDeal};
use fortress_core::work::Good;

use super::*;

/// How many change hands with one key.
fn step(g: Good) -> i32 { if worth(g) <= 2 { 5 } else { 1 } }

impl App {
    /// What can be swapped at all: whatever one of the two has, except stone.
    fn goods(&self) -> Vec<Good> {
        Good::ALL.into_iter().filter(|g| worth(*g) > 0 && (self.world.resources.get(*g) > 0 || self.theirs(*g) > 0)).collect()
    }

    fn theirs(&self, g: Good) -> i32 {
        self.world.trader.as_ref().and_then(|t| t.stock.iter().find(|s| s.0 == g)).map_or(0, |s| s.1 as i32)
    }

    pub(super) fn open_trade(&mut self) {
        if self.world.trader.is_none() {
            self.status = "Nobody is at the gate. Somebody comes every autumn.".into();
            return;
        }
        self.row = 0;
        self.said.clear();
        self.swap = [0; Good::ALL.len()];
        self.page = Page::Trade;
    }

    /// What you give and what you take, as it stands.
    fn sides(&self) -> [Vec<(Good, u32)>; 2] {
        let side = |sign: i32| Good::ALL.into_iter().zip(self.swap).filter(|x| x.1 * sign > 0).map(|(g, n)| (g, n.unsigned_abs())).collect();
        [side(-1), side(1)]
    }

    pub(super) fn key_trade(&mut self, key: Key) {
        let goods = self.goods();
        let Some(&g) = goods.get(self.row) else {
            self.page = Page::Map;
            return;
        };
        self.said.clear();
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.row = self.row.saturating_sub(1),
            Key::Down => self.row = (self.row + 1).min(goods.len() - 1),
            Key::Left | Key::Right => {
                let by = if key == Key::Right { step(g) } else { -step(g) };
                let mine = self.world.resources.get(g).min(9_999) as i32;
                let n = &mut self.swap[g as usize];
                *n += by;
                self.swap[g as usize] = self.swap[g as usize].clamp(-mine, self.theirs(g));
            }
            Key::Enter => {
                let [give, get] = self.sides();
                self.said = match self.world.deal(&give, &get) {
                    Ok(line) => {
                        self.dirty = true;
                        self.swap = [0; Good::ALL.len()];
                        self.row = self.row.min(self.goods().len().saturating_sub(1));
                        line
                    }
                    Err(NoDeal::TooLittle(n)) => format!("{} shakes their head. That is {n} too little.", self.world.trader_name()),
                    Err(NoDeal::Nothing) => "Take something first, with the right arrow.".into(),
                    Err(NoDeal::NotThere(g)) => format!("There is not that much {}.", g.name()),
                    Err(NoDeal::Nobody) => "Nobody is there any more.".into(),
                };
            }
            Key::Char('n' | 'N') => {
                self.dirty = true;
                let n = self.world.trader_name();
                self.said = if self.world.wish_for(g) { format!("{n} will bring more {} next autumn.", g.name()) } else { "Never mind next year.".into() };
            }
            _ => {}
        }
    }

    pub(super) fn draw_trade(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let Some(t) = &w.trader else { return };
        let name = w.trader_name();
        let top = s.header(&format!("{name} the trader"));
        let bottom = s.footer("← give · → take · ⏎ shake hands · N next year");
        let right = s.size().x - 6;
        self.sprite(&art::TRADER, 10, top + 6, 3);
        let days = if t.days == 1 { "Leaves tomorrow.".to_string() } else { format!("Leaves in {}.", say::days(t.days as u32)) };
        let hello = format!("{days} Time stands still while you talk. What you give counts for four fifths: the road is long.");
        s.text_in(Point::new(70, top + 4), Point::new(right, top + 66), GlyphStyle::Regular, &hello);
        let h = s.line_height(GlyphStyle::Regular) + 4;
        let mut y = top + 72;
        let columns = [(108isize, "you have"), (172, "the cart"), (236, "")];
        for (x, text) in columns {
            s.text_in(Point::new(x, y), Point::new(right, y + h), GlyphStyle::Small, text);
        }
        y += 14;
        for (k, g) in self.goods().into_iter().enumerate() {
            let n = self.swap[g as usize];
            let line = |x: isize, to: isize, style, text: &str| s.text_in(Point::new(x, y + 2), Point::new(to, y + h), style, text);
            line(12, 106, GlyphStyle::Bold, g.name());
            line(108, 170, GlyphStyle::Regular, &w.resources.get(g).to_string());
            line(172, 234, GlyphStyle::Regular, &self.theirs(g).to_string());
            if n != 0 {
                line(236, right - 2, GlyphStyle::Bold, &format!("{} {}", if n > 0 { "take" } else { "give" }, n.abs()));
            }
            if w.wish == Some(g) && n == 0 {
                line(236, right - 2, GlyphStyle::Small, "next year more");
            }
            if k == self.row {
                s.frame(Point::new(4, y - 1), Point::new(right, y + h - 1), 2);
            }
            y += h;
        }
        let [give, get] = self.sides();
        let text = if !self.said.is_empty() {
            self.said.clone()
        } else if get.is_empty() {
            "Pick something and press the right arrow to take it, the left one to give it.".into()
        } else {
            match World::short_by(&give, &get) {
                0 => format!("{name} nods. Press Enter."),
                n => format!("{name} wants {n} more for that."),
            }
        };
        s.para(y + 8, bottom, GlyphStyle::Bold, &text);
    }
}
