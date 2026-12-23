//! Input, saving and drawing for the fortress sim. All rules live in
//! `fortress-core`.

use fortress_core::tale::{Tale, QUIRKS};
use fortress_core::world::{Legend, Saved};
use fortress_core::draw::{map_rects, CELL_H, CELL_W};
use fortress_core::{build_cost, scroll_origin, Designation, Job, Tile, World, GOALS, MAP_H, MAP_W, MAX_DWARVES};
use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;

const STATE_KEY: &str = "fortress";
/// The fortresses that fell or were abandoned.
const LEGENDS_KEY: &str = "legends";
const MAX_LEGENDS: usize = 20;
/// Also save every this many ticks while playing (20 minutes at 2 s per tick).
const AUTOSAVE_TICKS: u32 = 600;

const BUILD_OPTIONS: [Tile; 7] =
    [Tile::Bed, Tile::Table, Tile::Chair, Tile::Door, Tile::Wall, Tile::Barrel, Tile::Anvil];

/// Ticks per pump beat that F steps through.
const SPEEDS: [u32; 3] = [1, 4, 12];

/// The build menu's last row.
const TAKE_DOWN: &str = "Take down what is here";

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
    /// The chronicle.
    Log,
    /// Every message, the way the map shows them.
    News,
    Tale,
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
    /// Index into [`SPEEDS`].
    speed: usize,
    /// N was pressed once; a second N starts over.
    restart_asked: bool,
    status: String,
    /// Beats the status line has been up; it gives way to the news after a few.
    status_beats: u8,
    dirty: bool,
    last_save_tick: u32,
    /// Stored data couldn't be used; never overwrite it.
    read_only: bool,
    /// Newest last. `None` if the stored ones couldn't be read, and then none are written.
    legends: Option<Vec<Legend>>,
    /// This fortress is already among them.
    in_legends: bool,
    /// The answer highlighted on a story, and what came of the one just given.
    choice: usize,
    /// The chronicle goes back further than the page shows.
    more_above: bool,
    /// The stores can't pay for the answer just tried.
    short: bool,
    came_of_it: Option<(&'static Tale, String)>,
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
            speed: 0,
            restart_asked: false,
            status: String::new(),
            status_beats: 0,
            dirty: false,
            last_save_tick: 0,
            read_only: false,
            legends: None,
            in_legends: false,
            choice: 0,
            more_above: false,
            short: false,
            came_of_it: None,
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
        self.legends = match self.store.load::<Vec<Legend>>(LEGENDS_KEY) {
            Ok(l) => Some(l.unwrap_or_default()),
            Err(e) => {
                log::warn!("fortress: legends unusable: {:?}", e.kind());
                None
            }
        };
        match self.store.load::<Saved>(STATE_KEY) {
            Ok(Some(s)) => match World::from_saved(&s) {
                Ok(w) => {
                    self.last_save_tick = w.tick;
                    self.in_legends = w.is_over();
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

    /// The fortress is over, one way or another.
    fn remember_it(&mut self) {
        if std::mem::replace(&mut self.in_legends, true) || self.world.tick == 0 {
            return;
        }
        let l = self.world.legend();
        let Some(all) = self.legends.as_mut() else { return };
        all.push(l);
        let extra = all.len().saturating_sub(MAX_LEGENDS);
        all.drain(..extra);
        if let Err(e) = self.store.save(LEGENDS_KEY, all) {
            log::error!("fortress: legends not saved: {:?}", e.kind());
        }
    }

    pub fn on_tick(&mut self) {
        // Reading the help or an unstarted game costs no time.
        if self.paused || self.world.is_over() || matches!(self.page, Page::Help | Page::Tale) {
            return;
        }
        self.status_beats = self.status_beats.saturating_add(1);
        if self.status_beats > 2 {
            self.status.clear();
        }
        for _ in 0..SPEEDS[self.speed] {
            self.world.step();
            if self.world.tale().is_some() && self.page == Page::Map {
                // Something is happening, and it waits for you.
                self.choice = 0;
                self.page = Page::Tale;
                break;
            }
        }
        self.dirty = true;
        if self.world.tick.saturating_sub(self.last_save_tick) >= AUTOSAVE_TICKS {
            self.save_if_dirty();
        }
        if self.world.is_over() {
            self.remember_it();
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
        self.status_beats = 0;
        let asked = std::mem::take(&mut self.restart_asked);
        if self.world.is_over() {
            // Its book can still be read.
            if matches!(self.page, Page::Log | Page::News) {
                self.key_log(key);
                return Action::Stay;
            }
            if matches!(key, Key::Char('l' | 'L')) {
                self.log_scroll = 0;
                self.page = Page::Log;
                return Action::Stay;
            }
            return self.key_fallen(key);
        }
        match self.page {
            Page::Map => return self.key_map(key, asked),
            Page::Dwarves => self.key_dwarves(key),
            Page::Detail => self.key_detail(key),
            Page::Build => self.key_build(key),
            Page::Log | Page::News => self.key_log(key),
            Page::Tale => self.key_tale(key),
            Page::Help => {
                if key.is_back() || matches!(key, Key::Enter | Key::Char(' ')) {
                    self.page = Page::Map;
                }
            }
        }
        Action::Stay
    }

    /// Found another fortress. The best score so far is carried over.
    fn new_fortress(&mut self) {
        self.remember_it();
        self.in_legends = false;
        let best = self.world.best;
        self.world = World::new(fresh_seed(&mut self.trng));
        self.world.best = best;
        self.dirty = true;
        self.last_save_tick = 0;
        self.save_if_dirty();
        self.page = Page::Help;
        self.dwarf = 0;
        self.paused = false;
        (self.cx, self.cy) = (MAP_W / 2, 8);
    }

    fn key_fallen(&mut self, key: Key) -> Action {
        if key.is_back() {
            self.save_if_dirty();
            return Action::Leave;
        }
        if key == Key::Enter {
            self.new_fortress();
        }
        Action::Stay
    }

    fn key_map(&mut self, key: Key, restart_asked: bool) -> Action {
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
                't' => {
                    if self.world.tale().is_some() {
                        self.choice = 0;
                        self.page = Page::Tale;
                    } else {
                        self.status = "Nobody is waiting for an answer.".into();
                    }
                }
                'l' => {
                    self.log_scroll = 0;
                    self.page = Page::Log;
                }
                's' => {
                    if self.world.smelt_ore() {
                        self.dirty = true;
                    } else {
                        self.status = "Smelting needs 3 ore. Dig for the diamonds.".into();
                    }
                }
                'w' => {
                    if self.world.brew_drinks() {
                        self.dirty = true;
                    } else {
                        self.status = "Brewing needs 5 food.".into();
                    }
                }
                ' ' => {
                    self.paused = !self.paused;
                    self.status = if self.paused { "Time stands still. Space goes on.".into() } else { "Time goes on.".into() };
                }
                'f' => {
                    self.speed = (self.speed + 1) % SPEEDS.len();
                    self.paused = false;
                    self.status = format!("Speed x{}", SPEEDS[self.speed]);
                }
                'n' => {
                    if restart_asked {
                        self.new_fortress();
                    } else {
                        self.restart_asked = true;
                        self.status = "Abandon this fortress for a new one? N again.".into();
                    }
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
                self.status = if self.world.dwarves.iter().any(|d| d.job == Job::Mining) {
                    "Marked for digging.".into()
                } else {
                    "Marked, but nobody is a miner. Press D.".into()
                };
            }
            Designation::Unmarked => {
                self.dirty = true;
                self.status = "Dig order cancelled.".into();
            }
            Designation::Invalid => self.status = "Only rock and ore can be dug.".into(),
        }
    }

    fn key_dwarves(&mut self, key: Key) {
        let n = self.world.dwarves.len();
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.dwarf = self.dwarf.saturating_sub(1),
            Key::Down => self.dwarf = (self.dwarf + 1).min(n.saturating_sub(1)),
            Key::Enter if n > 0 => self.page = Page::Detail,
            Key::Char(c @ '1'..='4') => self.give_job(c),
            _ => {}
        }
    }

    fn key_detail(&mut self, key: Key) {
        match key {
            k if k.is_back() => self.page = Page::Dwarves,
            Key::Up => self.dwarf = self.dwarf.saturating_sub(1),
            Key::Down => self.dwarf = (self.dwarf + 1).min(self.world.dwarves.len().saturating_sub(1)),
            Key::Char(c @ '1'..='4') => self.give_job(c),
            _ => {}
        }
    }

    fn give_job(&mut self, c: char) {
        self.world.set_job(self.dwarf, Job::ALL[(c as u8 - b'1') as usize]);
        self.dirty = true;
    }

    fn key_build(&mut self, key: Key) {
        let rows = BUILD_OPTIONS.len() + 1;
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.build.step(-1, rows, rows),
            Key::Down => self.build.step(1, rows, rows),
            Key::Enter => {
                self.page = Page::Map;
                let Some(&tile) = BUILD_OPTIONS.get(self.build.selected) else {
                    self.status = if self.world.dismantle(self.cx, self.cy) {
                        self.dirty = true;
                        "Taken down.".into()
                    } else {
                        "Nothing built there.".into()
                    };
                    return;
                };
                match self.world.build(self.cx, self.cy, tile) {
                    Ok(()) => {
                        self.dirty = true;
                        self.status = format!("{} built.", tile.name());
                    }
                    Err(e) => self.status = e.text().into(),
                }
            }
            _ => {}
        }
    }

    fn key_tale(&mut self, key: Key) {
        if self.came_of_it.take().is_some() {
            self.page = Page::Map;
            return;
        }
        self.short = false;
        let choice = match key {
            Key::Up | Key::Left => {
                self.choice = 0;
                return;
            }
            Key::Down | Key::Right => {
                self.choice = 1;
                return;
            }
            Key::Char('1') => 0,
            Key::Char('2') => 1,
            Key::Enter | Key::Char(' ') => self.choice,
            // Not now: it waits, and time goes on.
            k if k.is_back() => {
                self.page = Page::Map;
                self.status = "It waits a while. T opens it again.".into();
                return;
            }
            _ => return,
        };
        self.choice = choice;
        if !self.world.can_answer(choice) {
            self.short = true;
            return;
        }
        let tale = self.world.tale().map(|t| t.0);
        self.came_of_it = tale.zip(self.world.answer(choice));
        self.dirty = true;
        if self.came_of_it.is_none() {
            self.page = Page::Map;
        }
    }

    fn key_log(&mut self, key: Key) {
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Char('l' | 'L') | Key::Enter => {
                self.page = if self.page == Page::Log { Page::News } else { Page::Log };
                self.log_scroll = 0;
            }
            Key::Up if self.page == Page::Log => {
                if self.more_above {
                    self.log_scroll += 1;
                }
            }
            Key::Up => self.log_scroll = (self.log_scroll + 1).min(self.world.messages().len().saturating_sub(1)),
            Key::Down => self.log_scroll = self.log_scroll.saturating_sub(1),
            _ => {}
        }
    }

    // ---- drawing ----

    pub fn draw(&mut self) {
        self.screen.clear();
        if self.world.is_over() && !matches!(self.page, Page::Log | Page::News) {
            self.draw_fallen();
        } else {
            match self.page {
                Page::Map => self.draw_map(),
                Page::Dwarves => self.draw_dwarves(),
                Page::Detail => self.draw_detail(),
                Page::Build => self.draw_build(),
                Page::Log => self.draw_chronicle(),
                Page::News => self.draw_log(),
                Page::Tale => self.draw_tale(),
                Page::Help => self.draw_help(),
            }
        }
        self.screen.flush();
    }

    fn draw_fallen(&self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header(&format!("{} has fallen", w.name()));
        let bottom = s.footer("⏎ new fortress  L its story  Backspace leave");
        let years = w.year - 1;
        let lasted = match years {
            0 => format!("It fell in the {} of its first year.", w.season.name().to_lowercase()),
            1 => "It stood for a year.".to_string(),
            n => format!("It stood for {n} years."),
        };
        // The hill in winter, with a stone for each of the last ones.
        let ground = top + 92;
        let mid = s.size().x / 2;
        let slope = |i: isize| (Point::new(mid - 40 - i * i / 6, ground - 60 + i * 2), Point::new(mid + 40 + i * i / 6, ground - 59 + i * 2));
        s.fill_rects((0..30).step_by(3).map(slope), PixelColor::Dark);
        s.fill(Point::new(mid - 14, ground - 28), Point::new(mid + 14, ground), PixelColor::Dark);
        s.line(Point::new(0, ground + 1), Point::new(s.size().x - 1, ground + 1));
        for (i, x) in [20isize, 48, mid * 2 - 60, mid * 2 - 32].into_iter().enumerate() {
            let h = 18 + (i as isize % 2) * 6;
            s.fill(Point::new(x, ground - h), Point::new(x + 11, ground), PixelColor::Light);
            s.frame(Point::new(x, ground - h), Point::new(x + 11, ground), 1);
            s.line(Point::new(x + 3, ground - h + 5), Point::new(x + 8, ground - h + 5));
            s.line(Point::new(x + 3, ground - h + 8), Point::new(x + 8, ground - h + 8));
        }
        let mut y = ground + 10;
        y = s.para(y, bottom, GlyphStyle::Regular, &format!("The stores ran out and the last dwarf is gone. {lasted}")) + 4;
        // The last thing worth telling, other than the end itself.
        let told = w.chapters().iter().rev().map(|c| c.text.as_str()).find(|t| !t.contains("starved") && !t.contains("stands empty"));
        if let Some(t) = told {
            y = s.para(y, bottom, GlyphStyle::Regular, &format!("People still tell of it: {t}")) + 4;
        }
        let score = format!("Final score {}, best ever {}. {} of {} goals.", w.fortress_score(), w.best, w.goals_met(), GOALS.len());
        y = s.para(y, bottom, GlyphStyle::Bold, &score) + 6;
        y = self.draw_legends(y, bottom - 52, 1);
        s.para(y + 6, bottom, GlyphStyle::Regular, "Next time: keep two or three dwarves farming, and store food before winter.");
    }

    /// Fortresses of old, newest first. `skip` leaves out the newest ones.
    fn draw_legends(&self, mut y: isize, bottom: isize, skip: usize) -> isize {
        let s = &self.screen;
        let all = self.legends.as_deref().unwrap_or_default();
        for (i, l) in all.iter().rev().skip(skip).enumerate() {
            if y + 34 > bottom {
                break;
            }
            if i == 0 {
                y = s.para(y, bottom, GlyphStyle::Bold, "Legends");
            }
            let years = match l.years {
                0 => "under a year".to_string(),
                1 => "1 year".to_string(),
                n => format!("{n} years"),
            };
            y = s.para(y, bottom, GlyphStyle::Regular, &format!("{}: {years}, score {}", l.name, l.score));
        }
        y
    }

    /// Something that asks for an answer, or what came of it.
    fn draw_tale(&mut self) {
        let s = &self.screen;
        let done = self.came_of_it.as_ref();
        let waiting = self.world.tale();
        let Some(tale) = done.map(|d| d.0).or(waiting.map(|t| t.0)) else { return };
        let top = s.header(tale.title);
        let bottom = s.footer(if done.is_some() { "any key: back to the map" } else { "↑↓ or 1 2  ⏎ choose  Backspace later" });
        // The picture, in a double frame.
        const CELL: isize = 9;
        let side = 16 * CELL;
        let (x0, y0) = ((s.size().x - side) / 2, top + 18);
        s.frame(Point::new(x0 - 14, y0 - 14), Point::new(x0 + side + 13, y0 + side + 13), 3);
        s.frame(Point::new(x0 - 9, y0 - 9), Point::new(x0 + side + 8, y0 + side + 8), 1);
        let mut rects = Vec::new();
        for (r, row) in tale.icon.iter().enumerate() {
            let on = |c: isize| c < 16 && row & (0x8000 >> c) != 0;
            let mut c = 0;
            while c < 16 {
                let from = c;
                while on(c) {
                    c += 1;
                }
                if c > from {
                    let y = y0 + r as isize * CELL;
                    rects.push((Point::new(x0 + from * CELL, y), Point::new(x0 + c * CELL - 1, y + CELL - 1)));
                }
                c += 1;
            }
        }
        s.fill_rects(rects, PixelColor::Dark);
        let mut y = y0 + side + 26;
        if let Some((_, said)) = done {
            s.para(y, bottom, GlyphStyle::Regular, said);
            return;
        }
        let Some((_, a, b)) = waiting else { return };
        y = s.para(y, bottom, GlyphStyle::Regular, &Tale::fill(tale.text, a, b)) + 12;
        let h = s.line_height(GlyphStyle::Bold) + 6;
        for (i, c) in tale.choices.iter().enumerate() {
            let line = format!("{}  {}", i + 1, Tale::fill(c, a, b));
            s.text_in(Point::new(14, y + 4), Point::new(s.size().x - 14, y + h), GlyphStyle::Bold, &line);
            if i == self.choice {
                s.frame(Point::new(6, y), Point::new(s.size().x - 7, y + h), 2);
            }
            y += h + 4;
        }
        if self.short {
            let r = &self.world.resources;
            let have = format!("There is not enough for that. You have {} stone, {} food and {} drinks.", r.stone, r.food, r.drinks);
            s.para(y + 6, bottom, GlyphStyle::Regular, &have);
        }
    }

    /// The history of the place, by year and season. Scrolls by whole lines of it.
    fn draw_chronicle(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header(&format!("The story of {}", w.name()));
        let bottom = s.footer("↑ older  ↓ newer  L daily news  Backspace back");
        let all = w.chapters();
        let columns = s.size().x - 12;
        // How many fit, counted back from the newest one shown. About 48 characters to a line.
        let lh = s.line_height(GlyphStyle::Regular);
        let lines = |t: &str| (t.len() as isize * 13 / 2 / columns + 1) * lh + 6;
        let heading = lh + 8;
        let end = all.len() - self.log_scroll.min(all.len().saturating_sub(1));
        let mut start = end;
        let mut room = bottom - top - heading;
        while start > 0 {
            let c = &all[start - 1];
            let new = start == end || all[start].season != c.season || all[start].year != c.year;
            let need = lines(&c.text) + if new { heading } else { 0 };
            if need > room {
                break;
            }
            room -= need;
            start -= 1;
        }
        let mut y = top;
        let mut last = None;
        for c in all.iter().skip(start.min(end.saturating_sub(1))).take(end - start.min(end.saturating_sub(1))) {
            if last != Some((c.year, c.season)) {
                last = Some((c.year, c.season));
                y = s.para(y + 4, bottom, GlyphStyle::Bold, &format!("{}, year {}", c.season.name(), c.year)) + 2;
            }
            y = s.para(y, bottom, GlyphStyle::Regular, &c.text) + 4;
        }
        if all.is_empty() {
            y = s.para(y, bottom, GlyphStyle::Regular, "Nothing has been written down yet.");
        }
        if self.log_scroll == 0 {
            self.draw_legends(y + 10, bottom, 0);
        }
        self.more_above = start > 0;
    }

    fn draw_map(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let run = match (self.paused, SPEEDS[self.speed]) {
            (true, _) => " · paused".to_string(),
            (_, 1) => String::new(),
            (_, n) => format!(" · x{n}"),
        };
        let mut y = s.header(&format!("{} · {} {}, year {}{}", w.name(), w.season.name(), w.day, w.year, run)) - 2;
        let mark = if w.is_marked(self.cx, self.cy) { " (to dig)" } else { "" };
        let here = match w.dwarf_at(self.cx, self.cy) {
            Some(i) => w.dwarves[i].name().to_string(),
            None => format!("{}{}", w.get(self.cx, self.cy).name(), mark),
        };
        let bottom = s.footer(&format!("{here}: M dig · B build · D dwarves · L log · ? help")) + 2;

        let lh = s.line_height(GlyphStyle::Small) - 3;
        let r = &w.resources;
        let mut line = |text: &str| {
            s.text_in(Point::new(4, y), Point::new(s.size().x - 2, y + lh), GlyphStyle::Small, text);
            y += lh;
        };
        line(&format!(
            "Stone {} · Wood {} · Food {} · Ore {} · Metal {} · Drink {}",
            short(r.stone), short(r.wood), short(r.food), short(r.ore), short(r.metal), short(r.drinks)
        ));
        line(&w.goal().map_or(format!("Score {} · every goal met", w.fortress_score()), |g| format!("Score {} · {}", w.fortress_score(), g.text)));
        line(if self.status.is_empty() { w.messages().back().map_or("", |m| m.as_str()) } else { &self.status });
        y += 2;

        // As much of the map as fits, following the cursor; on a Precursor that is all of it.
        let (width, height) = (s.size().x as i32, (bottom - y) as i32);
        let cw = (width / MAP_W as i32).max(CELL_W);
        let ch = (height / MAP_H as i32).clamp(CELL_H, 16);
        let cols = ((width / cw).max(1) as usize).min(MAP_W);
        let rows = ((height / ch).max(1) as usize).min(MAP_H);
        self.origin.0 = scroll_origin(self.cx, self.origin.0, cols, MAP_W);
        self.origin.1 = scroll_origin(self.cy, self.origin.1, rows, MAP_H);
        let ox = (s.size().x - cols as isize * cw as isize) / 2;
        let rect = |(x0, y0, x1, y1): (i32, i32, i32, i32)| {
            (Point::new(ox + x0 as isize, y + y0 as isize), Point::new(ox + x1 as isize, y + y1 as isize))
        };
        s.fill_rects(map_rects(w, self.origin, cols, rows, cw, ch).into_iter().map(rect), PixelColor::Dark);

        // The cursor: a dark frame around the cell with a light one inside, so it shows on wall and floor alike.
        let (x0, y0) = ((self.cx - self.origin.0) as i32 * cw, (self.cy - self.origin.1) as i32 * ch);
        let (a, b) = rect((x0, y0, x0 + cw - 1, y0 + ch - 1));
        let ring = |d: isize| {
            [
                (Point::new(a.x - d, a.y - d), Point::new(b.x + d, a.y - d)),
                (Point::new(a.x - d, b.y + d), Point::new(b.x + d, b.y + d)),
                (Point::new(a.x - d, a.y - d), Point::new(a.x - d, b.y + d)),
                (Point::new(b.x + d, a.y - d), Point::new(b.x + d, b.y + d)),
            ]
        };
        s.fill_rects(ring(1), PixelColor::Light);
        s.fill_rects([ring(2), ring(3)].concat(), PixelColor::Dark);
    }

    fn draw_dwarves(&mut self) {
        let s = &self.screen;
        let top = s.header(&format!("Dwarves ({} of {})", self.world.dwarves.len(), MAX_DWARVES));
        let bottom = s.footer("1 rest · 2 mine · 3 farm · 4 wood · ⏎ more · Backspace");
        let items: Vec<String> =
            self.world.dwarves.iter().map(|d| format!("{}: {}, {}", d.name(), d.doing().to_lowercase(), d.mood())).collect();
        let rows = precursor_appkit::layout::rows_that_fit(bottom - top, s.line_height(GlyphStyle::Regular) + 4);
        let mut state = ListState { selected: self.dwarf.min(items.len().saturating_sub(1)), top: 0 };
        state.clamp(items.len(), rows);
        s.list(top, bottom, &items, &state);
    }

    fn draw_detail(&mut self) {
        let s = &self.screen;
        let Some(d) = self.world.dwarves.get(self.dwarf) else { return };
        let top = s.header(&format!("{}, {}", d.name(), d.mood()));
        let bottom = s.footer("1 rest · 2 mine · 3 farm · 4 wood · ↑↓ next · Backspace");
        let mut y = s.para(top + 2, bottom, GlyphStyle::Bold, d.doing()) + 6;
        let label_w = 96;
        for (name, value, max) in [
            ("Health", d.health, 100),
            ("Happiness", d.happiness, 100),
            ("Energy", d.energy, 100),
            ("Hunger", d.hunger, 100),
            ("Mining", d.skill_mining, 20),
            ("Farming", d.skill_farming, 20),
            ("Woodcutting", d.skill_cutting, 20),
        ] {
            let h = s.line_height(GlyphStyle::Regular);
            s.text_in(Point::new(6, y), Point::new(6 + label_w, y + h), GlyphStyle::Regular, name);
            s.text_in(Point::new(10 + label_w, y), Point::new(42 + label_w, y + h), GlyphStyle::Regular, &value.to_string());
            let (x0, full) = (46 + label_w, s.size().x - 14 - (46 + label_w));
            s.frame(Point::new(x0, y + 2), Point::new(x0 + full, y + 13), 1);
            if value > 0 {
                s.fill(Point::new(x0, y + 2), Point::new(x0 + full * value as isize / max, y + 13), PixelColor::Dark);
            }
            y += h + 4;
        }
        let quirk = QUIRKS[(d.name as usize * 5 + self.world.name().len()) % QUIRKS.len()];
        y = s.para(y + 4, bottom, GlyphStyle::Regular, quirk);
        y = s.para(y, bottom, GlyphStyle::Regular, &d.story());
        s.para(y + 6, bottom, GlyphStyle::Small, "Skills run to 20 and grow with use. Dwarves eat and sleep by themselves, then go back to work.");
    }

    fn draw_build(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header(&format!("Build here: {}", w.get(self.cx, self.cy).name().to_lowercase()));
        let bottom = s.footer("↑↓ pick · ⏎ build · Backspace back");
        let items: Vec<String> = BUILD_OPTIONS
            .iter()
            .map(|t| match build_cost(*t) {
                Some((res, n)) => format!("{} ({} {})", t.name(), n, res),
                None => t.name().to_string(),
            })
            .chain([TAKE_DOWN.to_string()])
            .collect();
        let end = top + (s.line_height(GlyphStyle::Regular) + 4) * items.len() as isize + 2;
        s.list(top, end.min(bottom), &items, &self.build);
        let r = &w.resources;
        let y = s.para(end + 10, bottom, GlyphStyle::Bold, &format!("You have {} wood, {} stone, {} metal.", r.wood, r.stone, r.metal));
        let about = match BUILD_OPTIONS.get(self.build.selected) {
            Some(Tile::Bed) => "A spare bed brings migrants. A bed for everyone makes them happier.",
            Some(Tile::Table | Tile::Chair) => "Somewhere to sit makes everyone happier.",
            Some(Tile::Door) => "For looks: dwarves walk through it.",
            Some(Tile::Wall) => "Nobody can pass. Don't wall anyone in.",
            Some(Tile::Barrel) => "Adds to the score.",
            Some(Tile::Anvil) => "Adds to the score. Smelt ore to get metal.",
            _ => "Leaves bare floor. You get nothing back.",
        };
        s.para(y + 2, bottom, GlyphStyle::Regular, about);
    }

    fn draw_log(&mut self) {
        let s = &self.screen;
        let top = s.header("Daily news");
        let bottom = s.footer("↑ older  ↓ newer  L chronicle  Backspace back");
        let lh = s.line_height(GlyphStyle::Regular);
        let rows = (((bottom - top) / lh).max(1)) as usize;
        let msgs = self.world.messages();
        // Stop when the oldest line is at the top instead of scrolling into an empty page.
        self.log_scroll = self.log_scroll.min(msgs.len().saturating_sub(rows));
        let end = msgs.len() - self.log_scroll;
        let start = end.saturating_sub(rows);
        let mut y = top;
        for m in msgs.iter().skip(start).take(end - start) {
            y += s.text(y, GlyphStyle::Regular, m);
        }
    }

    fn draw_help(&mut self) {
        let s = &self.screen;
        let top = s.header(&self.world.name());
        let bottom = s.footer(if self.world.tick == 0 { "⏎ start" } else { "⏎ back to the map" });
        let mut y = top;
        if !self.status.is_empty() {
            y = s.para(y, bottom, GlyphStyle::Bold, &self.status);
        }
        y = s.para(y, bottom, GlyphStyle::Regular, "Seven dwarves, one hill. Dig in, feed them, and see how long you last.") + 2;
        if let Some(g) = self.world.goal() {
            y = s.para(y, bottom, GlyphStyle::Bold, &format!("Goal {} of {}: {}", self.world.goals_met() + 1, GOALS.len(), g.text));
            y = s.para(y, bottom, GlyphStyle::Regular, g.how) + 4;
        }
        for (key, what) in [
            ("Arrows", "move the cursor"),
            ("M or Enter", "mark rock to dig, or unmark it"),
            ("D", "dwarves: see them, give them jobs"),
            ("B", "build, or take something down"),
            ("S", "smelt 3 ore into 2 metal"),
            ("W", "brew 5 food into 8 drinks"),
            ("L", "the story so far, and the news"),
            ("T", "answer whoever is waiting"),
            ("Space", "stop time, or let it run"),
            ("F", "faster: x4, x12, back to x1"),
            ("N", "abandon this fortress, start another"),
            ("Backspace", "save and leave"),
        ] {
            let h = s.line_height(GlyphStyle::Regular) - 1;
            if y + h > bottom {
                break;
            }
            s.text_in(Point::new(6, y), Point::new(92, y + h), GlyphStyle::Bold, key);
            s.text_in(Point::new(94, y), Point::new(s.size().x - 4, y + h), GlyphStyle::Regular, what);
            y += h;
        }
        s.para(
            y + 6,
            bottom,
            GlyphStyle::Regular,
            "Black is wall, striped is rock, diamonds are ore. Miners dig what you mark, farmers grow food except in winter. \
             Spare beds bring migrants. With no food, dwarves starve. Time runs only while this app is in front.",
        );
    }
}

/// A stock small enough for the top line: 950, 12k.
fn short(n: u32) -> String {
    if n < 10_000 {
        n.to_string()
    } else {
        format!("{}k", n / 1000)
    }
}
