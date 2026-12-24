//! Hungry people at the gate, and an answer for them.

use super::*;

impl App {
    fn gate_choices(want: u32) -> [String; 3] {
        [format!("Give them {want} food"), format!("Give them {}", want.div_ceil(2)), "Send them away".into()]
    }

    pub(super) fn key_gate(&mut self, key: Key) {
        if !self.said.is_empty() {
            self.said.clear();
            self.page = Page::Map;
            if self.world.alarm() {
                self.sound_alarm();
            }
            return;
        }
        self.short = false;
        let choice = match key {
            Key::Up | Key::Left => {
                self.row = self.row.saturating_sub(1);
                return;
            }
            Key::Down | Key::Right => {
                self.row = (self.row + 1).min(2);
                return;
            }
            Key::Char(c @ '1'..='3') => c as usize - '1' as usize,
            Key::Enter | Key::Char(' ') => self.row,
            k if k.is_back() => {
                self.page = Page::Map;
                self.status = "They will wait three days at most. T talks to them.".into();
                return;
            }
            _ => return,
        };
        self.row = choice;
        match self.world.answer_gate(choice) {
            Some(line) => {
                self.said = line;
                self.dirty = true;
            }
            None if self.world.at_the_gate().is_some() => self.short = true,
            None => self.page = Page::Map,
        }
    }

    pub(super) fn draw_gate(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header("At the gate");
        let bottom = s.footer(if self.said.is_empty() { "↑↓ or 1 2 3 · ⏎ choose · Backspace later" } else { "any key: back to the map" });
        // As many as there are.
        let n = w.foes.len().clamp(1, 5) as isize;
        let left = (s.size().x - n * 58) / 2;
        for (k, f) in w.foes.iter().take(5).enumerate() {
            self.sprite(draw::foe(f), left + k as isize * 58 + 5, top + 16, 3);
        }
        s.fill(Point::new(20, top + 66), Point::new(s.size().x - 21, top + 67), PixelColor::Dark);
        let mut y = top + 78;
        if !self.said.is_empty() {
            s.para(y, bottom, GlyphStyle::Regular, &self.said);
            return;
        }
        let Some((who, others, want)) = w.at_the_gate() else { return };
        let with = if others == 1 { "one other".to_string() } else { format!("{others} others") };
        let past = match (w.band.visits, w.band.temper) {
            (0 | 1, _) => "Nobody here has seen them before.",
            (_, 30..) => "They remember what they were given here.",
            (_, ..=-25) => "They have not forgotten how they were sent away.",
            _ => "They have been here before.",
        };
        y = s.para(y, bottom, GlyphStyle::Regular, &format!("{who} stands there with {with}. They have no home and nothing to eat, and they ask for {want} food. {past}")) + 4;
        y = s.para(y, bottom, GlyphStyle::Regular, &format!("There is {} food in the stores.", w.resources.food)) + 10;
        let h = s.line_height(GlyphStyle::Bold) + 6;
        for (i, c) in App::gate_choices(want).iter().enumerate() {
            s.text_in(Point::new(14, y + 4), Point::new(s.size().x - 14, y + h), GlyphStyle::Bold, &format!("{}  {c}", i + 1));
            if i == self.row {
                s.frame(Point::new(6, y), Point::new(s.size().x - 7, y + h), 2);
            }
            y += h + 4;
        }
        let note = if self.short { "There is not enough food in the stores for that." } else { "Whoever is sent away hungry may come in and take it. A guard makes them think twice." };
        s.para(y + 6, bottom, GlyphStyle::Regular, note);
    }
}
