//! Input, saving and drawing for the fortress sim. All rules live in
//! `fortress-core`.

use fortress_core::history::{Book, RUIN};
use fortress_core::lore::MAX_CARVINGS;
use fortress_core::mind::PETS;
use fortress_core::tale::{Tale, QUIRKS};
use fortress_core::trouble::{Aim, Kin};
use fortress_core::winter::GATE;
use fortress_core::world::Legend;
use fortress_core::art;
use fortress_core::canvas::{Canvas, Rect, Sprite};
use fortress_core::deep::stone;
use fortress_core::draw::{self, View};
use fortress_core::{build_cost, cell, Designation, Job, Season, Tile, World, GOALS, LEVELS, MAP_H, MAP_W, MAX_DWARVES};
use fortress_core::work::{Good, RECIPES};
use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use precursor_appkit::keys::Key;
use precursor_appkit::layout::ListState;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;

// By path, so that a build that takes in this file alone finds it too.
#[path = "app/plan.rs"]
mod plan;
#[path = "app/trade.rs"]
mod trade;
#[path = "app/gate.rs"]
mod gate;
#[path = "app/gallery.rs"]
mod gallery;
#[path = "app/book.rs"]
mod book;
#[path = "app/lesson.rs"]
mod lesson;

const STATE_KEY: &str = "fortress";
/// The fortresses that fell or were abandoned.
const LEGENDS_KEY: &str = "legends";
const MAX_LEGENDS: usize = 20;
/// Also save every this many ticks while playing: at most ten minutes are ever lost.
const AUTOSAVE_TICKS: u32 = 600;

const BUILD_OPTIONS: [Tile; 15] = [
    Tile::Bed,
    Tile::Table,
    Tile::Chair,
    Tile::Door,
    Tile::Wall,
    Tile::Store,
    Tile::Barrel,
    Tile::Still,
    Tile::Furnace,
    Tile::Anvil,
    Tile::Bench,
    Tile::Hearth,
    Tile::Gate,
    Tile::Trap,
    Tile::Carving,
];

/// What F steps through: the name, milliseconds between two beats, turns of the world in a beat.
const SPEEDS: [(&str, usize, u32); 3] = [("", 1000, 1), ("x4", 250, 1), ("x12", 250, 3)];

/// The map moves to another level or half a window on at most this often, held key or not: nothing
/// large may go from dark to light and back more than three times a second. This makes it two.
const MOVE_MS: u64 = 260;

/// Rows of the map that are drawn at a time.
const STRIP: i32 = 4 * draw::TILE;

/// How long a line about your last key stays before the news comes back.
const STATUS_MS: usize = 5000;

const JOB_KEYS: &str = "1 rest 2 mine 3 farm 4 wood 5 make 6 carry 7 any 8 guard";

/// The third page of the help.
const ADVICE: [(&str, &str); 6] = [
    ("Work", "You say what is to be dug and built. People see to the rest by themselves. With a job of their own (D) they do that first. O says what comes first for everybody else."),
    ("Things", "What is dug lies there until somebody carries it to a store. Only what is in the stores can be used. Food that lies about goes bad."),
    ("Winter", "Nothing grows, everybody eats half as much again, and each hearth burns a log a day. In autumn the map says what it will take. Without a fire people freeze. From level 3 down it is never cold."),
    ("The trader", "Comes on the eighth day of every autumn and stays for twelve. Trinkets and picks are worth the most."),
    ("Trouble", "From year 2 on, hungry people come to the gate and slagbacks come out of open caves. From year 3 on they come in numbers, and some winters are hard. You are told days before. Guards (D, then 8), spears, traps and strong doors help."),
    ("People", "Spare beds bring newcomers. D and Enter show who somebody is, and what is on their mind."),
];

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
    /// The book, this fortress's or an old one's.
    Log,
    /// Where the old books are.
    Shelf,
    /// Every message, the way the map shows them.
    News,
    Tale,
    Help,
    /// What comes first, and what should always be there.
    Orders,
    Stores,
    Trade,
    Gate,
    /// Carvings, songs and things with a name.
    Art,
    /// Who is coming, or what winter.
    Warning,
}

pub struct App {
    screen: Screen,
    store: Store,
    trng: Trng,
    world: World,
    page: Page,
    cx: usize,
    cy: usize,
    /// The level you look at.
    cz: usize,
    /// One corner of a block to dig, while the other is being chosen.
    corner: Option<(usize, usize)>,
    /// The map as it is on the screen, while `map_up`.
    canvas: Canvas,
    /// The next one is made in strips, so that there is never a second whole picture in memory.
    strip: Canvas,
    /// The screen shows the map page, so only what has changed needs drawing.
    map_up: bool,
    /// The level that is on it.
    map_z: usize,
    tt: ticktimer_server::Ticktimer,
    moved_at: u64,
    help_page: usize,
    origin: (usize, usize),
    dwarf: usize,
    build: ListState,
    /// The row picked on the pages about work, and what came of the last key there.
    row: usize,
    said: String,
    /// For each kind of thing, how much you take from the trader, or give if it is below 0.
    swap: [i32; Good::ALL.len()],
    log_scroll: usize,
    paused: bool,
    /// Index into [`SPEEDS`].
    speed: usize,
    /// N was pressed once; a second N starts over.
    restart_asked: bool,
    status: String,
    /// How long the status line has been up.
    status_ms: usize,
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
    /// The book from the shelf that is open, and the page of the open book.
    old_book: Option<Book>,
    leaf: usize,
    shelf: ListState,
    /// The page about somebody was opened from the map.
    from_map: bool,
    /// How many beds there were before the lesson about them.
    beds: usize,
    /// Which dangers have been shown: somebody on the way, a hard winter.
    told: (bool, bool),
    /// A key has been pressed: a first fortress waits for that.
    begun: bool,
    /// When the last lesson was over.
    taught: u32,
    /// Backspace has been pressed once in a lesson.
    leaving: bool,
    /// Where the cursor was left on somebody.
    met: (usize, usize, usize),
    /// The warning that is open is about the winter.
    of_winter: bool,
    /// A warning that came while another page was open: of the winter, or of somebody.
    untold: Option<bool>,
    /// You want to answer the story later.
    put_off: bool,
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
        let world = World::nowhere(fresh_seed(&mut trng));
        let mut app = Self {
            screen,
            store,
            trng,
            world,
            page: Page::Map,
            cx: MAP_W / 2,
            cy: 8,
            cz: 0,
            corner: None,
            canvas: Canvas::new(1, 1),
            strip: Canvas::new(1, 1),
            map_up: false,
            map_z: 0,
            tt: ticktimer_server::Ticktimer::new().expect("couldn't connect to ticktimer"),
            moved_at: 0,
            help_page: 0,
            origin: (0, 0),
            dwarf: 0,
            build: ListState::default(),
            row: 0,
            said: String::new(),
            swap: [0; Good::ALL.len()],
            log_scroll: 0,
            paused: false,
            speed: 0,
            restart_asked: false,
            status: String::new(),
            status_ms: 0,
            dirty: false,
            last_save_tick: 0,
            read_only: false,
            legends: None,
            in_legends: false,
            choice: 0,
            old_book: None,
            leaf: 0,
            shelf: ListState::default(),
            from_map: false,
            beds: 0,
            told: (false, false),
            begun: false,
            taught: 0,
            leaving: false,
            met: (0, 0, 0),
            of_winter: false,
            untold: None,
            put_off: false,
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
        match self.store.read_bytes(STATE_KEY) {
            Ok(Some(b)) => {
                // Two fortresses at once would take too much memory.
                self.world = World::nowhere(0);
                match World::from_bytes(b) {
                Ok(w) => {
                    self.last_save_tick = w.tick;
                    self.in_legends = w.is_over();
                    self.world = w;
                    self.told = self.dangers();
                    self.page = Page::Map;
                    self.dwarf = 0;
                    self.cz = 0;
                    self.corner = None;
                    self.status.clear();
                }
                Err(e) => {
                    log::warn!("fortress: save unusable: {:?}", e);
                    self.read_only = true;
                    self.status = "Saved fortress unreadable; playing without saving".into();
                }
                }
            }
            Ok(None) => {}
            Err(e) => {
                log::error!("fortress: couldn't load: {:?}", e.kind());
                self.read_only = true;
                self.status = "Couldn't read saved fortress; playing without saving".into();
            }
        }
        if self.world.is_nowhere() {
            self.world = World::new(fresh_seed(&mut self.trng));
            self.page = Page::Map;
            if self.legends.as_ref().is_none_or(|l| l.is_empty()) {
                self.first_lesson();
            }
        }
        self.draw();
    }

    fn save_if_dirty(&mut self) {
        if !self.dirty || self.read_only {
            return;
        }
        let bytes = self.world.to_bytes().map_err(|e| std::io::Error::other(e.to_string()));
        match bytes.and_then(|b| self.store.write_bytes(STATE_KEY, &b)) {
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

    /// How often [`on_tick`](Self::on_tick) wants to be called. Ask again after every key.
    pub fn interval_ms(&self) -> usize { SPEEDS[self.speed].1 }

    pub fn on_tick(&mut self) {
        // Reading the help or an unstarted game costs no time.
        if self.paused || self.world.is_over() || matches!(self.page, Page::Help | Page::Tale | Page::Trade | Page::Gate | Page::Warning) || (self.world.lesson == 1 && !self.begun) {
            return;
        }
        self.status_ms = self.status_ms.saturating_add(self.interval_ms());
        if self.status_ms > STATUS_MS && self.corner.is_none() {
            self.status.clear();
        }
        for _ in 0..SPEEDS[self.speed].2 {
            let gate = self.world.trader.is_some();
            let (asked, alarm) = (self.world.at_the_gate().is_some(), self.world.alarm());
            self.world.step();
            if !alarm && self.world.alarm() {
                self.sound_alarm();
                break;
            }
            self.follow_lesson();
            let now = self.dangers();
            let news = (now.0 && !self.told.0, now.1 && !self.told.1);
            self.told = now;
            if news.0 || news.1 {
                if self.page == Page::Map {
                    self.open_warning(news.1);
                    break;
                }
                self.untold = Some(news.1);
            }
            if self.page == Page::Map {
                if let Some(winter) = self.untold.take() {
                    // It came while another page was open.
                    self.open_warning(winter);
                    break;
                }
            }
            if !asked && self.world.at_the_gate().is_some() && self.page == Page::Map {
                self.open_gate();
                break;
            }
            if !gate && self.world.trader.is_some() && self.page == Page::Map {
                // Nobody should miss that.
                self.open_trade();
                break;
            }
            self.put_off &= self.world.tale().is_some();
            if self.world.tale().is_some() && !self.put_off && self.world.lesson == 0 && self.page == Page::Map {
                // Something is happening, and it waits for you.
                self.choice = 0;
                self.page = Page::Tale;
                break;
            }
        }
        self.stay_with_them();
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

    fn open_gate(&mut self) {
        self.row = 0;
        self.short = false;
        self.said.clear();
        self.page = Page::Gate;
    }

    /// Nobody should miss a fight: time runs at its own pace again, and the map shows where.
    fn sound_alarm(&mut self) {
        self.speed = 0;
        if self.page == Page::Map && self.corner.is_none() {
            self.look_at_trouble();
        }
    }

    /// From one of them to the next.
    fn look_at_trouble(&mut self) {
        let foes = &self.world.foes;
        let next = foes.iter().position(|f| f.at as usize == self.here()).map_or(0, |k| (k + 1) % foes.len());
        if let Some(f) = foes.get(next) {
            (self.cx, self.cy, self.cz) = fortress_core::xyz(f.at as usize);
            self.corner = None;
        }
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        self.map_up = false;
        self.draw();
    }

    pub fn on_background(&mut self) { self.save_if_dirty(); }

    pub fn on_key(&mut self, key: Key) -> Action {
        self.begun = true;
        self.status.clear();
        self.status_ms = 0;
        let asked = std::mem::take(&mut self.restart_asked);
        if self.world.is_over() {
            // Its book can still be read.
            match self.page {
                Page::Log => self.key_book(key),
                Page::News => self.key_log(key),
                Page::Shelf => self.key_shelf(key),
                _ => return self.key_ended(key),
            }
            return Action::Stay;
        }
        match self.page {
            Page::Map => {
                let a = self.key_map(key, asked);
                self.follow_lesson();
                return a;
            }
            Page::Dwarves => self.key_dwarves(key),
            Page::Detail => self.key_detail(key),
            Page::Build => self.key_build(key),
            Page::Log => self.key_book(key),
            Page::Shelf => self.key_shelf(key),
            Page::News => self.key_log(key),
            Page::Tale => self.key_tale(key),
            Page::Orders => self.key_orders(key),
            Page::Stores => self.key_stores(key),
            Page::Trade => self.key_trade(key),
            Page::Gate => self.key_gate(key),
            Page::Art => self.key_art(key),
            Page::Warning => self.page = Page::Map,
            Page::Help => {
                match key {
                    Key::Right | Key::Down => self.help_page = (self.help_page + 1).min(2),
                    Key::Left | Key::Up => self.help_page = self.help_page.saturating_sub(1),
                    k if k.is_back() || matches!(k, Key::Enter | Key::Char(' ')) => self.page = Page::Map,
                    _ => {}
                }
            }
        }
        self.follow_lesson();
        Action::Stay
    }

    /// Found another fortress. The best score so far is carried over.
    fn new_fortress(&mut self) {
        self.remember_it();
        self.in_legends = false;
        self.put_off = false;
        self.untold = None;
        self.told = (false, false);
        let best = self.world.best;
        self.world = World::nowhere(0);
        let old = self.old_place();
        self.world = World::over(fresh_seed(&mut self.trng), old);
        self.world.best = best;
        self.dirty = true;
        self.last_save_tick = 0;
        self.save_if_dirty();
        self.page = Page::Map;
        self.dwarf = 0;
        self.paused = false;
        self.corner = None;
        self.help_page = 0;
        self.speed = 0;
        (self.cx, self.cy, self.cz) = (MAP_W / 2, 8, 0);
    }

    /// Its book can still be read.
    fn key_ended(&mut self, key: Key) -> Action {
        if key.is_back() {
            self.save_if_dirty();
            return Action::Leave;
        }
        match key {
            Key::Enter => self.new_fortress(),
            Key::Char('l' | 'L') => self.open_book(),
            _ => {}
        }
        Action::Stay
    }

    fn key_map(&mut self, key: Key, restart_asked: bool) -> Action {
        let leaving = std::mem::take(&mut self.leaving);
        match key {
            k if k.is_back() && self.corner.is_some() => {
                self.corner = None;
                self.status = "Never mind.".into();
            }
            k if k.is_back() && self.world.lesson > 0 && !leaving => {
                self.leaving = true;
                self.status = "Backspace once more saves and leaves.".into();
            }
            k if k.is_back() => {
                self.save_if_dirty();
                return Action::Leave;
            }
            // Pressed twice: nobody wants to call off their first order.
            Key::Enter if self.world.lesson == 2 && self.world.who(self.here()).is_none() => self.go_to_dwarf(),
            Key::Up => self.cy = self.cy.saturating_sub(1),
            Key::Down => self.cy = (self.cy + 1).min(MAP_H - 1),
            Key::Left => self.cx = self.cx.saturating_sub(1),
            Key::Right => self.cx = (self.cx + 1).min(MAP_W - 1),
            Key::F(1) => self.open_help(),
            Key::F(2) => self.look(-1),
            Key::F(3) => self.look(1),
            Key::Enter if self.corner.is_none() && self.world.who(self.here()).is_some() => {
                self.dwarf = self.world.who(self.here()).unwrap_or(0);
                self.from_map = true;
                self.page = Page::Detail;
            }
            Key::Enter => self.mark(),
            Key::Char(c) => match c.to_ascii_lowercase() {
                'm' => self.mark(),
                ',' | '<' => self.look(-1),
                '.' | '>' => self.look(1),
                'g' => self.mark_stairs(),
                'r' => {
                    if self.corner.is_some() {
                        self.mark();
                    } else {
                        self.corner = Some((self.cx, self.cy));
                        self.status = "Go to the other corner, then press Enter.".into();
                    }
                }
                'c' => self.go_to_dwarf(),
                'b' => {
                    self.build = ListState::default();
                    if self.world.looks_like(self.here()) == Tile::Wall {
                        // Nothing else can go there.
                        self.build.selected = BUILD_OPTIONS.iter().position(|t| *t == Tile::Carving).unwrap_or(0);
                    }
                    self.page = Page::Build;
                }
                'd' => self.page = Page::Dwarves,
                't' if self.world.at_the_gate().is_some() => self.open_gate(),
                't' => {
                    if self.world.tale().is_some() {
                        self.choice = 0;
                        self.page = Page::Tale;
                    } else if self.world.menace().is_some() || self.world.warning_of_winter().is_some() {
                        self.open_warning(self.world.menace().is_none());
                    } else {
                        self.status = "Nobody is waiting for an answer.".into();
                    }
                }
                'l' => self.open_book(),
                's' => self.status = self.ask(0),
                'w' => self.status = self.ask(1),
                'o' => {
                    self.row = 0;
                    self.page = Page::Orders;
                }
                'i' => self.open_stores(),
                'x' => self.open_trade(),
                'a' => self.open_art(),
                ' ' => {
                    self.paused = !self.paused;
                    self.status = if self.paused { "Time stands still. Space goes on.".into() } else { "Time goes on.".into() };
                }
                'f' => {
                    self.speed = (self.speed + 1) % SPEEDS.len();
                    self.paused = false;
                    self.status = ["Time runs at its own pace.", "Four times as fast.", "Twelve times as fast."][self.speed].into();
                }
                'n' => {
                    if restart_asked {
                        self.new_fortress();
                    } else {
                        self.restart_asked = true;
                        self.status = "Abandon this fortress for a new one? N again.".into();
                    }
                }
                '?' => self.open_help(),
                _ => {}
            },
            _ => {}
        }
        Action::Stay
    }

    fn open_help(&mut self) {
        self.help_page = 0;
        self.speed = 0;
        self.page = Page::Help;
    }

    fn here(&self) -> usize { cell(self.cx, self.cy, self.cz) }

    /// Look at the level above or below.
    fn look(&mut self, by: isize) {
        let to = self.cz.saturating_add_signed(by);
        if by > 0 && to > self.world.deepest() {
            self.status =
                if to < LEVELS { "Nobody has been deeper. Press G to cut stairs down." } else { "There is nothing below this." }.into();
            return;
        }
        if to == self.cz {
            self.status = "This is the top.".into();
            return;
        }
        if self.too_soon() {
            return;
        }
        self.cz = to;
        self.corner = None;
        self.status = match self.world.ruin().filter(|r| r.found && to == RUIN) {
            Some(r) => format!("Level {to}: {}, and the hall of {}.", stone(to), r.name),
            None if to == 0 => "The hill.".into(),
            None => format!("Level {to}: {}.", stone(to)),
        };
    }

    /// The picture has just moved. The device waits when it draws (see [`draw_map`](Self::draw_map)),
    /// but a page can't wait, so there a key that comes too soon doesn't count.
    fn too_soon(&self) -> bool {
        cfg!(target_family = "wasm") && self.tt.elapsed_ms().saturating_sub(self.moved_at) < MOVE_MS
    }

    /// From one dwarf to the next, wherever they are.
    fn go_to_dwarf(&mut self) {
        if self.world.alarm() {
            // First where the trouble is.
            if !self.too_soon() {
                self.look_at_trouble();
            }
            return;
        }
        let w = &self.world;
        let n = w.dwarves.len();
        let i = w.who(self.here()).map_or(self.dwarf, |i| i + 1) % n.max(1);
        let i = self.digger().filter(|_| (1..=3).contains(&w.lesson)).unwrap_or(i);
        let Some(d) = w.dwarves.get(i) else { return };
        if self.too_soon() {
            return;
        }
        self.dwarf = i;
        (self.cx, self.cy, self.cz) = (d.x as usize, d.y as usize, d.z as usize);
        self.corner = None;
        self.status = format!("{}: {}.", d.name(), lower(&w.doing(i)));
    }

    /// What to say about an order just given.
    fn ordered(&self, what: String) -> String {
        if !self.world.dwarves.iter().any(|d| d.job != Job::Idle) {
            "Marked, but nobody has any work. Press D.".into()
        } else if self.corner.is_none() && !self.world.in_touch(self.here()) {
            "Marked. Somebody has to dig a way there first.".into()
        } else {
            what
        }
    }

    fn mark_stairs(&mut self) {
        self.dirty = true;
        self.status = match self.world.order_stairs(self.here()) {
            Designation::Marked => self.ordered(format!("A miner will cut stairs down to level {}.", self.cz + 1)),
            Designation::Unmarked => "Order called off.".into(),
            Designation::Invalid => "Stairs need rock, a bare floor or other stairs.".into(),
            Designation::NoDeeper if self.cz + 1 >= LEVELS => "There is nothing below this.".into(),
            Designation::NoDeeper => "Something is in the way on the level below.".into(),
            Designation::Already => "Stairs go down here already. Look with the full stop key.".into(),
        };
    }

    fn mark(&mut self) {
        if let Some(corner) = self.corner.take() {
            self.dirty = true;
            self.status = match self.world.order_block(corner, (self.cx, self.cy), self.cz) {
                (0, _) => "There is nothing to dig in there.".into(),
                (1, true) => self.ordered("One cell marked for digging.".into()),
                (n, true) => self.ordered(format!("{n} cells marked for digging.")),
                (_, false) => "Orders called off.".into(),
            };
            return;
        }
        match self.world.order_dig(self.here()) {
            Designation::Marked => {
                self.dirty = true;
                self.status = self.ordered("Marked for digging.".into());
            }
            Designation::Unmarked => {
                self.dirty = true;
                self.status = "Order called off.".into();
            }
            _ => self.status = "Nothing to dig here. B builds, G cuts stairs down.".into(),
        }
    }

    fn key_dwarves(&mut self, key: Key) {
        let n = self.world.dwarves.len();
        match key {
            k if k.is_back() => self.page = Page::Map,
            Key::Up => self.dwarf = self.dwarf.saturating_sub(1),
            Key::Down => self.dwarf = (self.dwarf + 1).min(n.saturating_sub(1)),
            Key::Enter if n > 0 => {
                self.from_map = false;
                self.page = Page::Detail;
            }
            Key::Char(c @ '1'..='8') => self.give_job(c),
            Key::Char('c' | 'C') => self.show_dwarf(),
            _ => {}
        }
    }

    /// To the map, with the cursor on the dwarf picked in the list.
    fn show_dwarf(&mut self) {
        if let Some(d) = self.world.dwarves.get(self.dwarf) {
            (self.cx, self.cy, self.cz) = (d.x as usize, d.y as usize, d.z as usize);
            self.page = Page::Map;
        }
    }

    fn key_detail(&mut self, key: Key) {
        match key {
            k if self.from_map && (k.is_back() || k == Key::Enter) => {
                self.page = Page::Map;
                if self.world.lesson > 0 {
                    self.go_to_bed_floor();
                }
            }
            k if k.is_back() => self.page = Page::Dwarves,
            Key::Up => self.dwarf = self.dwarf.saturating_sub(1),
            Key::Down => self.dwarf = (self.dwarf + 1).min(self.world.dwarves.len().saturating_sub(1)),
            Key::Char(c @ '1'..='8') => self.give_job(c),
            Key::Char('c' | 'C') => self.show_dwarf(),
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
                    self.status = if self.world.dismantle_at(self.here()) {
                        self.dirty = true;
                        "Taken down.".into()
                    } else {
                        "Nothing built there.".into()
                    };
                    return;
                };
                if tile == Tile::Carving {
                    self.dirty = true;
                    let was = self.world.is_carve_order(self.here());
                    self.status = match self.world.order_carving(self.here()) {
                        true if was => "Order called off.",
                        true => "Somebody will carve it in their own time.",
                        false if !matches!(self.world.looks_like(self.here()), Tile::Wall | Tile::Rock) => "Needs a wall, or rock beside a floor.",
                        false if self.world.carvings() >= MAX_CARVINGS => "There are enough carvings. Take one down first.",
                        false => "Nobody can stand beside it.",
                    }
                    .into();
                    return;
                }
                match self.world.build_at(self.here(), tile) {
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
                self.put_off = true;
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
                self.open_book();
            }
            Key::Up => self.log_scroll = (self.log_scroll + 1).min(self.world.messages().len().saturating_sub(1)),
            Key::Down => self.log_scroll = self.log_scroll.saturating_sub(1),
            _ => {}
        }
    }

    // ---- drawing ----

    pub fn draw(&mut self) {
        let map = self.page == Page::Map && !self.world.is_over();
        // A web page may have wiped the picture itself.
        self.map_up &= map && !cfg!(target_family = "wasm");
        if !map {
            self.screen.clear();
        }
        if self.world.is_over() && !matches!(self.page, Page::Log | Page::News | Page::Shelf) {
            self.draw_fallen();
        } else {
            match self.page {
                Page::Map => self.draw_map(),
                Page::Dwarves => self.draw_dwarves(),
                Page::Detail => self.draw_detail(),
                Page::Build => self.draw_build(),
                Page::Log => self.draw_book(),
                Page::Shelf => self.draw_shelf(),
                Page::News => self.draw_log(),
                Page::Tale => self.draw_tale(),
                Page::Help => self.draw_help(),
                Page::Orders => self.draw_orders(),
                Page::Stores => self.draw_stores(),
                Page::Trade => self.draw_trade(),
                Page::Gate => self.draw_gate(),
                Page::Art => self.draw_art(),
                Page::Warning => self.draw_warning(),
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
        let ground = top + 92;
        self.draw_hill(ground, 4);
        let mut y = ground + 10;
        y = s.para(y, bottom, GlyphStyle::Regular, &format!("The last dwarf is gone. {lasted}")) + 4;
        // The last thing worth telling, other than the end itself.
        let told = w.chapters().iter().rev().map(|c| c.text.as_str()).find(|t| !t.contains("starved") && !t.contains("froze to death") && !t.contains("died fighting") && !t.contains("was killed by") && !t.contains("stands empty"));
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

    fn draw_map(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let lh = s.line_height(GlyphStyle::Small) - 3;
        let ((_, top), (_, bottom)) = s.content_area();
        let teach = if self.world.lesson > 0 { lesson::BOX } else { 0 };
        let (y, bottom) = (top as isize + 3 * lh, bottom as isize + 2 - teach);

        // The picture first: it is many small pieces, and text costs each of them a little.
        let (width, height) = (s.size().x as i32, (bottom - y) as i32);
        let height = height - height % draw::TILE;
        let (cols, rows) = draw::fits(width, height);
        let origin = (draw::follow(self.cx, self.origin.0, cols, MAP_W), draw::follow(self.cy, self.origin.1, rows, MAP_H));
        let view = View { z: self.cz, origin, cursor: (self.cx, self.cy), corner: self.corner };
        if (self.canvas.w, self.canvas.h) != (width, height) {
            // Once, and then they stay.
            self.canvas = Canvas::new(width, height);
            self.strip = Canvas::strip(width, height, STRIP);
            self.map_up = false;
        }
        let same = self.map_up;
        let still = same && (self.origin, self.map_z) == (origin, self.cz);
        if same && !still {
            // Nothing large may flash.
            let since = self.tt.elapsed_ms().saturating_sub(self.moved_at);
            if since < MOVE_MS && !cfg!(target_family = "wasm") {
                self.tt.sleep_ms((MOVE_MS - since) as usize).ok();
            }
            self.moved_at = self.tt.elapsed_ms();
        }
        let fill = |(x0, y0, x1, y1): Rect, dark| {
            let color = if dark { PixelColor::Dark } else { PixelColor::Light };
            s.fill(Point::new(x0 as isize, y + y0 as isize), Point::new(x1 as isize, y + y1 as isize), color)
        };
        if !still {
            s.clear();
        }
        let mut row = 0;
        while self.strip.slide(row) {
            draw::map(&mut self.strip, w, &view);
            if still {
                self.strip.since(&self.canvas, fill);
            } else {
                self.strip.dark(|r| fill(r, true));
            }
            self.canvas.take(&self.strip);
            row += STRIP;
        }
        (self.origin, self.map_z, self.map_up) = (origin, self.cz, true);

        let run = match (self.paused, SPEEDS[self.speed].0) {
            (true, _) => " · paused".to_string(),
            (_, "") => String::new(),
            (_, n) => format!(" · {n}"),
        };
        let mut y = s.header(&format!("{} · {} {}, year {}{}", w.name(), w.season.name(), w.day, w.year, run)) - 2;
        let level = if self.cz == 0 { "The hill".to_string() } else { format!("Level {}", self.cz) };
        s.text_right(Point::new(s.size().x - 5, 4), 60, GlyphStyle::Regular, &level);
        s.footer(&self.hint());
        if teach > 0 {
            self.draw_lesson(bottom + 2);
        }

        // The stores, each with its sign.
        let r = &w.resources;
        let each = s.size().x / 7;
        for (k, (n, sign)) in [r.stone, r.wood, r.food, r.drinks, r.ore, r.metal, r.gems].into_iter().zip(&art::STORES).enumerate() {
            let x = 4 + k as isize * each;
            let mut c = Canvas::new(11, 11);
            c.put(sign, 0, 0);
            c.dark(|(x0, y0, x1, y1)| {
                s.fill(Point::new(x + x0 as isize, y + 1 + y0 as isize), Point::new(x + x1 as isize, y + 1 + y1 as isize), PixelColor::Dark)
            });
            s.text_in(Point::new(x + 14, y), Point::new(x + each - 1, y + lh), GlyphStyle::Small, &short(n));
        }
        y += lh;
        let mut line = |text: &str| {
            s.text_in(Point::new(4, y), Point::new(s.size().x - 2, y + lh), GlyphStyle::Small, text);
            y += lh;
        };
        // In autumn and winter nothing matters more than whether it will do.
        line(&match (w.forecast(), w.goal()) {
            (Some(f), _) => {
                let when = match (w.season, f.days) {
                    (Season::Autumn, 1) => "Snow tomorrow".into(),
                    (Season::Autumn, n) => format!("Snow in {n} days"),
                    (_, 1) => "Last day of winter".to_string(),
                    (_, n) => format!("{n} more days of winter"),
                };
                format!("{when}: food {} of {}, wood {} of {}", f.food.0, f.food.1, f.wood.0, f.wood.1)
            }
            (None, None) => format!("Score {} · every goal met", w.fortress_score()),
            (None, Some(g)) => format!("Score {} · {}", w.fortress_score(), g.text),
        });
        // Whoever is on the way matters more than the news.
        let coming = w.menace_line().filter(|_| self.status.is_empty());
        line(match &coming {
            Some(l) => l,
            None if self.status.is_empty() => w.messages().back().map_or("", |m| m.as_str()),
            None => &self.status,
        });
    }

    /// What is under the cursor, and what can be done about it.
    fn hint(&self) -> String {
        let w = &self.world;
        let i = self.here();
        if self.corner.is_some() {
            return "Arrows: other corner · ⏎ dig all of it · Backspace no".into();
        }
        if let Some(d) = w.who(i) {
            return format!("{}, {}: {} · ⏎ meet them", d_name(w, d), w.dwarves[d].mood(), lower(&w.doing(d)));
        }
        if let Some(f) = w.foe_at(i) {
            let who = match (f.kin, f.chief) {
                (Kin::Gleaner, true) => format!("{}, who leads the gleaners", w.chief()),
                (Kin::Gleaner, false) => "One of the gleaners".into(),
                _ => "A slagback. It eats metal and bites whoever is close".into(),
            };
            return match f.aim {
                Aim::Wait => format!("{who} · T talk"),
                Aim::In => format!("{who}, coming in"),
                Aim::Out => format!("{who}, leaving"),
            };
        }
        if let Some(c) = w.creature_at(i).filter(|_| w.is_known(i)) {
            return match c.pet.checked_sub(1) {
                Some(p) => format!("{}, a {}. {}", PETS[p as usize % PETS.len()], c.kind.name(), c.kind.about()),
                None => format!("A {}. {}", c.kind.name(), c.kind.about()),
            };
        }
        if let Some(g) = w.grave_at(i) {
            let of = w.ruin().filter(|r| r.graves.iter().any(|o| o.name == g.name)).map_or(String::new(), |r| format!(" of {}", r.name));
            return format!("Here lies {}{of}. {}", g.name(), g.line);
        }
        if i == GATE && w.trader.is_some() {
            return format!("{} the trader · X talk", w.trader_name());
        }
        if t_is_hearth(w, i) {
            return if w.fire_burns() { "Hearth: burning, a log a day" } else { "Hearth: lit from the first snow, if there is wood" }.into();
        }
        if let Some(h) = w.heap_at(i) {
            let more = w.heaps.iter().filter(|o| o.at == h.at).count() > 1;
            return format!("{}{} lying here, to be carried to a store", h.good.amount(h.n as u32), if more { " and more" } else { "" });
        }
        if let Some(p) = w.carving_at(i).map(|p| &w.pieces()[p]) {
            return format!("{} carved {} · A look", w.piece_by(p), w.piece_text(p));
        }
        if w.is_carve_order(i) {
            return "Somebody will carve something here · B call it off".into();
        }
        let t = w.looks_like(i);
        if let Some(r) = RECIPES.iter().position(|r| r.at == t) {
            return format!("{}: {} · I stores", t.name(), plan::recipe_text(r));
        }
        let name = if w.is_order(i) { "To dig" } else { t.name() };
        let what = match t {
            _ if w.is_order(i) => "M call it off",
            Tile::Rock | Tile::Ore | Tile::Gem => "M dig · R block · G stairs",
            Tile::Wall => "B carving or take down",
            Tile::Floor | Tile::Cave => "B build · G stairs down",
            Tile::Stairs => ", up · . down · G deeper",
            _ => "B build · D dwarves",
        };
        format!("{name}: {what} · ? help")
    }

    fn draw_dwarves(&mut self) {
        let s = &self.screen;
        let top = s.header(&format!("Dwarves ({} of {})", self.world.dwarves.len(), MAX_DWARVES));
        let bottom = s.footer(JOB_KEYS);
        let w = &self.world;
        let n = w.dwarves.len();
        if n == 0 {
            return;
        }
        // All twelve fit, with a picture each.
        let each = ((bottom - top) / MAX_DWARVES as isize).clamp(34, 40);
        let rows = ((bottom - top) / each).max(1) as usize;
        let mut state = ListState { selected: self.dwarf.min(n - 1), top: 0 };
        state.clamp(n, rows);
        let right = s.size().x - 6;
        for (k, d) in w.dwarves.iter().enumerate().skip(state.top).take(rows) {
            let y = top + (k - state.top) as isize * each;
            if k == state.selected {
                s.frame(Point::new(2, y), Point::new(s.size().x - 3, y + each - 1), 2);
            }
            self.sprite(&art::person(d.looks()), 6, y + (each - 32) / 2, 2);
            let line = |y: isize, style, text: &str| s.text_in(Point::new(46, y), Point::new(right, y + 16), style, text);
            line(y + 3, GlyphStyle::Bold, &format!("{}, {}", d.name(), d.mood()));
            line(y + 18, GlyphStyle::Small, &w.doing(k));
        }
    }

    /// One dwarf: what they look like, how they are and why, who matters to them, and what they
    /// remember.
    fn draw_detail(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let Some(d) = w.dwarves.get(self.dwarf) else { return };
        let top = s.header(&format!("{}, {}", d.name(), d.mood()));
        let bottom = s.footer(if self.world.lesson > 0 { "Backspace: back to the map" } else { JOB_KEYS });
        let right = s.size().x - 6;
        let small = s.line_height(GlyphStyle::Small);
        s.frame(Point::new(6, top + 4), Point::new(61, top + 59), 2);
        self.sprite(&art::person(d.looks()), 10, top + 8, 3);
        s.text_in(Point::new(70, top + 4), Point::new(right, top + 20), GlyphStyle::Bold, &w.doing(self.dwarf));
        s.text_in(Point::new(70, top + 21), Point::new(right, top + 53), GlyphStyle::Regular, &w.because(self.dwarf));
        let mut y = top + 66;
        let half = s.size().x / 2;
        for (k, (name, value)) in [("Health", d.health), ("Happy", d.happiness), ("Rested", d.energy), ("Hungry", d.hunger)].into_iter().enumerate() {
            let (x, y) = (6 + k as isize % 2 * half, y + k as isize / 2 * small);
            s.text_in(Point::new(x, y), Point::new(x + 44, y + small), GlyphStyle::Small, name);
            let (x0, full) = (x + 46, half - 64);
            s.frame(Point::new(x0, y + 2), Point::new(x0 + full, y + 9), 1);
            if value > 0 {
                s.fill(Point::new(x0, y + 2), Point::new(x0 + full * value as isize / 100, y + 9), PixelColor::Dark);
            }
        }
        y += 2 * small + 1;
        let mut skills = format!(
            "Skill of 20: mining {}, farming {}, wood {}, making {}, fighting {}.",
            d.skill_mining, d.skill_farming, d.skill_cutting, d.skill_making, d.skill_fighting
        );
        let named = |g: Good| w.named_thing(d.name, g).map(|t| t.name());
        if let Some(maker) = w.pick_from(self.dwarf) {
            skills.push_str(&named(Good::Picks).map_or(format!(" Digs with a good pick{maker}."), |n| format!(" Digs with {n}, a pick{maker}.")));
        }
        if let Some(maker) = w.coat_from(self.dwarf) {
            skills.push_str(&format!(" Wears a coat{maker}."));
        }
        if let Some(maker) = w.spear_from(self.dwarf) {
            skills.push_str(&named(Good::Spears).map_or(format!(" Has a spear{maker}."), |n| format!(" Has {n}, a spear{maker}.")));
        }
        y = s.para(y, bottom, GlyphStyle::Small, &skills) + 3;
        let m = &d.mind;
        let fear = m.fear.map_or(String::new(), |f| format!(" Afraid of {}.", f.text()));
        y = s.para(y, bottom, GlyphStyle::Regular, &format!("Likes {} and {}.{fear}", m.likes[0].text(), m.likes[1].text()));
        for b in w.close_to(d.name, true).chain(w.close_to(d.name, false)) {
            y = s.para(y, bottom, GlyphStyle::Regular, &w.bond_text(d.name, b));
        }
        if !m.memories.is_empty() {
            y = s.para(y + 4, bottom, GlyphStyle::Bold, "Remembers");
            for m in m.memories.iter().rev() {
                y = s.para(y, bottom, GlyphStyle::Small, &format!("{} {}: {}", m.season.name(), m.year, w.memory_text(m)));
            }
        }
        let story = d.story();
        if !story.is_empty() {
            y = s.para(y + 4, bottom, GlyphStyle::Small, &story);
        }
        let quirk = QUIRKS[(d.looks() as usize * 5 + w.name().len()) % QUIRKS.len()];
        s.para(y + 3, bottom, GlyphStyle::Small, quirk);
    }

    fn draw_build(&mut self) {
        let s = &self.screen;
        let w = &self.world;
        let top = s.header(&format!("Build here: {}", w.looks_like(self.here()).name().to_lowercase()));
        let bottom = s.footer(if w.lesson == 4 { "⏎ build the bed · Backspace back" } else { "↑↓ pick · ⏎ build · Backspace back" });
        let items: Vec<String> = BUILD_OPTIONS
            .iter()
            .map(|t| match build_cost(*t) {
                None => format!("{} (on a wall or rock)", t.name()),
                Some((_, 0)) => format!("{} (free)", t.name()),
                Some((res, n)) => format!("{} ({} {})", t.name(), n, res),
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
            Some(Tile::Store) => "People carry what lies about to the nearest store.",
            Some(Tile::Barrel) => "Things are put down beside it, as in a store.",
            Some(Tile::Still) => "Food is brewed into drinks here.",
            Some(Tile::Furnace) => "Ore is smelted into metal here. You find ore in the rock.",
            Some(Tile::Anvil) => "Picks and spears are made here. A miner with a good pick digs faster.",
            Some(Tile::Bench) => "Trinkets and coats are made here.",
            Some(Tile::Gate) => "Goes on bare floor or in place of a door. Your people have the key. Others have to break it.",
            Some(Tile::Trap) => "Closes on whoever comes in, once. Somebody sets it again. Your people know where it is.",
            Some(Tile::Carving) => "Somebody carves what they remember best there, when they have time. A shows it.",
            Some(Tile::Hearth) => "Keeps everybody within eight steps warm in winter. It burns a log a day, two in a hard winter.",
            _ => "Leaves bare floor. You get nothing back.",
        };
        s.para(y + 2, bottom, GlyphStyle::Regular, about);
    }

    fn draw_log(&mut self) {
        let s = &self.screen;
        let top = s.header("Daily news");
        let bottom = s.footer("↑ older  ↓ newer  L the book  Backspace back");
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

    /// What the pictures on the map are.
    fn draw_legend(&self) {
        let s = &self.screen;
        let top = s.header("What is what");
        let bottom = s.footer("← keys · → how to last · ⏎ to the map");
        let mut y = top + 6;
        let half = s.size().x / 2;
        for (k, (name, sprite)) in draw::LEGEND.iter().enumerate() {
            let x = 8 + (k as isize % 2) * half;
            self.sprite(sprite, x, y, 1);
            s.text_in(Point::new(x + 24, y + 1), Point::new(x + half - 10, y + 17), GlyphStyle::Regular, name);
            if k % 2 == 1 {
                y += 19;
            }
        }
        y = s.para(
            y + 6,
            bottom,
            GlyphStyle::Regular,
            "Brick is wall. Black with light on it is water: dig beside it and it comes in. Deeper rock is darker and takes longer.",
        );
        y = s.para(
            y + 4,
            bottom,
            GlyphStyle::Regular,
            "The strip at the right is the hill from the side, with a box for each level. The thick box is the one you see. A dash is a dwarf, a cross is work to do.",
        );
        s.para(y + 4, bottom, GlyphStyle::Regular, "Rock can hide a cave. You only know when somebody breaks in.");
    }

    /// One picture, `big` times its size.
    fn sprite(&self, sprite: &Sprite, x: isize, y: isize, big: isize) {
        let mut c = Canvas::new(16, 16);
        c.put(sprite, 0, 0);
        c.dark(|(x0, y0, x1, y1)| {
            let at = |v: i32| v as isize * big;
            self.screen.fill(Point::new(x + at(x0), y + at(y0)), Point::new(x + at(x1 + 1) - 1, y + at(y1 + 1) - 1), PixelColor::Dark)
        });
    }

    /// What everybody should have been told.
    fn draw_advice(&self) {
        let s = &self.screen;
        let top = s.header("How to last");
        let bottom = s.footer("← what is what · ⏎ to the map");
        let mut y = top;
        for (title, text) in ADVICE {
            y = s.para(y + 2, bottom, GlyphStyle::Bold, title);
            y = s.para(y, bottom, GlyphStyle::Regular, text) + 3;
        }
    }

    fn draw_help(&mut self) {
        match self.help_page {
            0 => {}
            1 => return self.draw_legend(),
            _ => return self.draw_advice(),
        }
        let s = &self.screen;
        let top = s.header(&self.world.name());
        let bottom = s.footer(if self.world.tick == 0 { "⏎ start · → more help" } else { "⏎ back to the map · → more help" });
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
            (", and .", "look one level up or down"),
            ("M or Enter", "mark rock to dig, or unmark it"),
            ("R", "mark a block: go to the other corner"),
            ("G", "cut stairs down from here"),
            ("D", "dwarves: see them, give them jobs"),
            ("C", "the next dwarf on the map, or trouble"),
            ("B", "build, or take something down"),
            ("O", "orders: what comes first, what to have"),
            ("I", "the stores, and what can be made"),
            ("S and W", "smelt or brew once more"),
            ("X", "trade, when somebody is at the gate"),
            ("L", "the book so far, news, old fortresses"),
            ("A", "art: carvings, songs, things with a name"),
            ("T", "answer whoever waits, see dangers"),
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
        s.para(y + 6, bottom, GlyphStyle::Regular, "Time runs only while this app is in front.");
    }
}

/// For the middle of a sentence. Names keep their capitals.
fn lower(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect())
}

fn t_is_hearth(w: &World, i: usize) -> bool { w.looks_like(i) == Tile::Hearth }

fn d_name(w: &World, i: usize) -> &'static str { w.dwarves[i].name() }

/// A stock small enough for the top line: 950, 12k.
fn short(n: u32) -> String {
    if n < 10_000 {
        n.to_string()
    } else {
        format!("{}k", n / 1000)
    }
}
