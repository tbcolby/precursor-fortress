//! Input, saving and drawing for the fortress sim. All rules live in
//! `fortress-core`.

use fortress_core::world::Saved;
use fortress_core::{
    build_cost, scroll_origin, Designation, Job, Tile, World, MAP_H, MAP_W, MAX_DWARVES, RES_CAP,
};
use gam::GlyphStyle;
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::{Screen, MARGIN};
use precursor_appkit::store::Store;

const STATE_KEY: &str = "fortress";
/// Also save every this many ticks while playing (20 minutes at 2 s per tick).
const AUTOSAVE_TICKS: u32 = 600;

const BUILD_OPTIONS: [Tile; 7] =
    [Tile::Bed, Tile::Table, Tile::Chair, Tile::Door, Tile::Wall, Tile::Barrel, Tile::Anvil];

#[derive(PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Map,
    Dwarves,
    Detail,
    Build,
    Log,
    Help,
}

pub struct App {
    screen: Screen,
    store: Store,
    trng: Trng,
    world: World,
    page: Page,
    cx: usize,
    cy: usize,
    origin: (usize, usize),
    dwarf: usize,
    build: ListState,
    log_scroll: usize,
    paused: bool,
    status: String,
    dirty: bool,
    last_save_tick: u32,
    /// Stored data couldn't be used; never overwrite it.
    read_only: bool,
}

fn fresh_seed(trng: &mut Trng) -> u32 {
    let mut b = [0u8; 4];
    trng.fill_bytes(&mut b);
    u32::from_le_bytes(b)
}

impl App {
    pub fn new(screen: Screen, store: Store, mut trng: Trng) -> Self {
        let world = World::new(fresh_seed(&mut trng));
        let mut app = Self {
            screen,
            store,
            trng,
            world,
            page: Page::Help,
            cx: MAP_W / 2,
            cy: 8,
            origin: (0, 0),
            dwarf: 0,
            build: ListState::default(),
            log_scroll: 0,
            paused: false,
            status: String::new(),
            dirty: false,
            last_save_tick: 0,
            read_only: false,
        };
        app.reload();
        app
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// Load the saved fortress at start-up and when the open bases change. A
    /// fortress with unsaved progress is kept in that case.
    pub fn reload(&mut self) {
        if self.dirty {
            return;
        }
        self.read_only = false;
        match self.store.load::<Saved>(STATE_KEY) {
            Ok(Some(s)) => match World::from_saved(&s) {
                Ok(w) => {
                    self.last_save_tick = w.tick;
                    self.world = w;
                    self.page = Page::Map;
                    self.dwarf = 0;
                    self.status.clear();
                }
                Err(e) => {
                    log::warn!("fortress: save unusable: {:?}", e);
                    self.read_only = true;
                    self.status = "Saved fortress unreadable; playing without saving".into();
                }
            },
            Ok(None) => {}
            Err(e) => {
                log::error!("fortress: couldn't load: {:?}", e.kind());
                self.read_only = true;
                self.status = "Couldn't read saved fortress; playing without saving".into();
            }
        }
        self.draw();
    }

    fn save_if_dirty(&mut self) {
        if !self.dirty || self.read_only {
            return;
        }
        match self.store.save(STATE_KEY, &self.world.to_saved()) {
            Ok(()) => {
                self.dirty = false;
                self.last_save_tick = self.world.tick;
            }
            Err(e) => {
                log::error!("fortress: save failed: {:?}", e.kind());
                self.status = "Save failed".into();
            }
        }
    }

    pub fn on_tick(&mut self) {
        if self.paused || self.world.is_over() {
            return;
        }
        self.world.step();
        self.dirty = true;
        if self.world.tick.saturating_sub(self.last_save_tick) >= AUTOSAVE_TICKS {
            self.save_if_dirty();
        }
        if self.world.is_over() {
            self.save_if_dirty();
            self.page = Page::Map;
        }
        if self.dwarf >= self.world.dwarves.len() {
            self.dwarf = self.world.dwarves.len().saturating_sub(1);
            if self.page == Page::Detail {
                self.page = Page::Dwarves;
            }
        }
        self.draw();
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        self.draw();
    }

    pub fn on_background(&mut self) { self.save_if_dirty(); }

    pub fn on_key(&mut self, key: Key) -> Action {
        self.status.clear();
        if self.world.is_over() {
            return self.key_fallen(key);
        }
        match self.page {
            Page::Map => return self.key_map(key),
            Page::Dwarves => self.key_dwarves(key),
            Page::Detail => self.key_detail(key),
            Page::Build => self.key_build(key),
            Page::Log => self.key_log(key),
            Page::Help => {
                if key.is_back() || matches!(key, Key::Enter | Key::Char(' ')) {
                    self.page = Page::Map;
                }
            }
        }
        Action::Stay
    }

    fn key_fallen(&mut self, key: Key) -> Action {
        if key.is_back() {
            self.save_if_dirty();
            return Action::Leave;
        }
        if key == Key::Enter {
            self.world = World::new(fresh_seed(&mut self.trng));
            self.dirty = true;
            self.read_only = false;
            self.save_if_dirty();
            self.page = Page::Help;
            self.dwarf = 0;
            self.last_save_tick = 0;
        }
        Action::Stay
    }

    fn key_map(&mut self, key: Key) -> Action {
        match key {
            k if k.is_back() => {
                self.save_if_dirty();
                return Action::Leave;
            }
            Key::Up => self.cy = self.cy.saturating_sub(1),
            Key::Down => self.cy = (self.cy + 1).min(MAP_H - 1),
            Key::Left => self.cx = self.cx.saturating_sub(1),
            Key::Right => self.cx = (self.cx + 1).min(MAP_W - 1),
            Key::F(1) => self.page = Page::Help,
            Key::Enter => self.mark(),
            Key::Char(c) => match c.to_ascii_lowercase() {
                'm' => self.mark(),
                'b' => {
                    self.build = ListState::default();
                    self.page = Page::Build;
                }
                'd' => self.page = Page::Dwarves,
                'l' => {
                    self.log_scroll = 0;
                    self.page = Page::Log;
                }
                's' => {
                    if self.world.smelt_ore() {
                        self.dirty = true;
                    } else {
                        self.status = "Smelting needs 3 ore".into();
                    }
                }
                'w' => {
                    if self.world.brew_drinks() {
                        self.dirty = true;
                    } else {
                        self.status = "Brewing needs 5 food".into();
                    }
                }
                ' ' => {
                    self.paused = !self.paused;
                    self.status = if self.paused { "Paused".into() } else { "Running".into() };
                }
                '?' => self.page = Page::Help,
                _ => {}
            },
            _ => {}
        }
        Action::Stay
    }

    fn mark(&mut self) {
        match self.world.designate_mine(self.cx, self.cy) {
            Designation::Marked => {
                self.dirty = true;
                self.status = "Marked for digging (assign a miner)".into();
            }
            Designation::Unmarked => {
                self.dirty = true;
                self.status = "Dig order cancelled".into();
            }
            Designation::Invalid => self.status = "Only rock and ore can be dug".into(),
        }
    }

    fn key_dwarves(&mut self, key: Key) {
        let n = self.world.dwarves.len();
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.dwarf = self.dwarf.saturating_sub(1),
            Key::Down => self.dwarf = (self.dwarf + 1).min(n.saturating_sub(1)),
            Key::Enter if n > 0 => self.page = Page::Detail,
            _ => {}
        }
    }

    fn key_detail(&mut self, key: Key) {
        match key {
            k if k.is_back() => self.page = Page::Dwarves,
            Key::Char(c @ '1'..='4') => {
                let job = Job::ALL[(c as u8 - b'1') as usize];
                self.world.set_job(self.dwarf, job);
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn key_build(&mut self, key: Key) {
        let rows = BUILD_OPTIONS.len();
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.build.step(-1, rows, rows),
            Key::Down => self.build.step(1, rows, rows),
            Key::Enter => {
                let tile = BUILD_OPTIONS[self.build.selected];
                match self.world.build(self.cx, self.cy, tile) {
                    Ok(()) => {
                        self.dirty = true;
                        self.status = format!("{} built", tile.name());
                    }
                    Err(e) => self.status = e.text().into(),
                }
                self.page = Page::Map;
            }
            _ => {}
        }
    }

    fn key_log(&mut self, key: Key) {
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.log_scroll = (self.log_scroll + 1).min(self.world.messages().len().saturating_sub(1)),
            Key::Down => self.log_scroll = self.log_scroll.saturating_sub(1),
            _ => {}
        }
    }

    // ---- drawing ----

    pub fn draw(&mut self) {
        self.screen.clear();
        if self.world.is_over() {
            self.draw_fallen();
        } else {
            match self.page {
                Page::Map => self.draw_map(),
                Page::Dwarves => self.draw_dwarves(),
                Page::Detail => self.draw_detail(),
                Page::Build => self.draw_build(),
                Page::Log => self.draw_log(),
                Page::Help => self.draw_help(),
            }
        }
        self.screen.flush();
    }

    fn draw_fallen(&self) {
        let s = &self.screen;
        let top = s.header("Fortress fallen");
        s.footer("⏎ new fortress  ⌫ leave");
        let w = &self.world;
        let mut y = top + 8;
        y = s.para(y, 9999, GlyphStyle::Regular, "Every dwarf has died. The fortress is lost.");
        y = s.para(y, 9999, GlyphStyle::Regular, &format!("It lasted until year {}, {}.", w.year, w.season.name()));
        s.para(y, 9999, GlyphStyle::Regular, &format!("Score {}", w.fortress_score()));
    }

    fn draw_map(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let run = if self.paused { "PAUSED" } else { "" };
        let top = s.header(&format!("Y{} {} D{} {} {}", w.year, w.season.name(), w.day, run, w.fortress_score()));
        let tile = w.get(self.cx, self.cy);
        let mark = if w.is_marked(self.cx, self.cy) { " (marked)" } else { "" };
        let bottom = s.footer(&format!("({},{}) {}{}  m mark b build d dwarves l log ?", self.cx, self.cy, tile.name(), mark));
        let r = &w.resources;
        let mut y = top;
        y += s.text(
            y,
            GlyphStyle::Small,
            &format!("Stn {} Wd {} Fd {} Or {} Mt {} Dk {}  Dw {}", r.stone, r.wood, r.food, r.ore, r.metal, r.drinks, w.dwarves.len()),
        );
        let info = if self.status.is_empty() { w.messages().back().map(|m| m.as_str()).unwrap_or("") } else { &self.status };
        y += s.text(y, GlyphStyle::Small, info);

        let lh = s.line_height(GlyphStyle::Monospace);
        let view_rows = (((bottom - y) / lh).max(1) as usize).min(MAP_H);
        // Monospace glyphs are 8px wide for layout purposes.
        let view_cols = (((s.size().x - 2 * MARGIN) / 8).max(8) as usize).min(MAP_W);
        self.origin.0 = scroll_origin(self.cx, self.origin.0, view_cols, MAP_W);
        self.origin.1 = scroll_origin(self.cy, self.origin.1, view_rows, MAP_H);
        for row in 0..view_rows {
            let my = self.origin.1 + row;
            let mut line = String::with_capacity(view_cols);
            for col in 0..view_cols {
                let mx = self.origin.0 + col;
                line.push(if mx == self.cx && my == self.cy {
                    'X'
                } else if w.dwarf_at(mx, my).is_some() {
                    '@'
                } else if w.is_marked(mx, my) {
                    ':'
                } else {
                    w.get(mx, my).glyph()
                });
            }
            s.text_in(
                gam::menu::Point::new(MARGIN, y),
                gam::menu::Point::new(s.size().x - 2, y + lh),
                GlyphStyle::Monospace,
                &line,
            );
            y += lh;
        }
    }

    fn draw_dwarves(&mut self) {
        let s = &self.screen;
        let top = s.header(&format!("Dwarves ({}/{})", self.world.dwarves.len(), MAX_DWARVES));
        let bottom = s.footer("↑↓ pick  ⏎ detail  ⌫ back");
        let items: Vec<String> = self
            .world
            .dwarves
            .iter()
            .map(|d| format!("{} {} H{} F{}", d.name(), d.doing(), d.happiness, d.hunger))
            .collect();
        let rows = precursor_appkit::layout::rows_that_fit(bottom - top, s.line_height(GlyphStyle::Regular) + 4);
        let mut state = ListState { selected: self.dwarf.min(items.len().saturating_sub(1)), top: 0 };
        state.clamp(items.len(), rows);
        s.list(top, bottom, &items, &state);
    }

    fn draw_detail(&mut self) {
        let s = &self.screen;
        let Some(d) = self.world.dwarves.get(self.dwarf) else { return };
        let top = s.header(&format!("{} - {}", d.name(), d.doing()));
        s.footer("1 idle 2 mine 3 farm 4 wood  ⌫ back");
        let mut y = top;
        for line in [
            format!("Job: {}", d.job.name()),
            format!("At ({}, {})", d.x, d.y),
            format!("Health {}  Happy {}", d.health, d.happiness),
            format!("Hunger {}  Energy {}", d.hunger, d.energy),
            format!("Mining {}  Farming {}", d.skill_mining, d.skill_farming),
            format!("Woodcutting {}", d.skill_cutting),
        ] {
            y += s.text(y, GlyphStyle::Regular, &line);
        }
    }

    fn draw_build(&mut self) {
        let s = &self.screen;
        let top = s.header(&format!("Build at ({},{})", self.cx, self.cy));
        let bottom = s.footer("↑↓ pick  ⏎ build  ⌫ back");
        let items: Vec<String> = BUILD_OPTIONS
            .iter()
            .map(|t| match build_cost(*t) {
                Some((res, n)) => format!("{} ({} {})", t.name(), n, res),
                None => t.name().to_string(),
            })
            .collect();
        s.list(top, bottom, &items, &self.build);
    }

    fn draw_log(&mut self) {
        let s = &self.screen;
        let top = s.header("Log");
        let bottom = s.footer("↑ older  ↓ newer  ⌫ back");
        let lh = s.line_height(GlyphStyle::Small);
        let rows = (((bottom - top) / lh).max(1)) as usize;
        let msgs = self.world.messages();
        let end = msgs.len().saturating_sub(self.log_scroll);
        let start = end.saturating_sub(rows);
        let mut y = top;
        for m in msgs.iter().skip(start).take(end - start) {
            y += s.text(y, GlyphStyle::Small, m);
        }
    }

    fn draw_help(&mut self) {
        let s = &self.screen;
        let top = s.header("Fortress");
        let bottom = s.footer("⏎ start  ⌫ start");
        let mut y = top;
        for line in [
            "Arrows move the cursor. X = cursor, @ = dwarf, : = dig order.",
            "m or Enter: mark rock/ore to dig (then give a dwarf the Mining job).",
            "d: dwarves (1-4 sets a job). b: build at the cursor. s: smelt, w: brew.",
            "Space pauses. The sim only runs while this app is in front.",
            "Beds attract migrants. Dwarves starve without food.",
            &format!("Resources cap at {RES_CAP}."),
        ] {
            y = s.para(y, bottom, GlyphStyle::Small, line);
        }
    }
}
