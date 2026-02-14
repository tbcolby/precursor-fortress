//! State machine for Dwarf Fortress ASCII.
//! States: Map, Dwarf list, Dwarf detail, Build menu, Messages, Help

extern crate alloc;
use alloc::vec::Vec;
use crate::world::{World, Tile, DwarfJob};

const KEY_UP: char = '\u{F700}';
const KEY_DOWN: char = '\u{F701}';
const KEY_LEFT: char = '\u{F702}';
const KEY_RIGHT: char = '\u{F703}';
const KEY_ENTER: char = '\u{000D}';
const KEY_MENU: char = '\u{2234}';

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppState {
    Map,
    DwarfList,
    DwarfDetail,
    BuildMenu,
    JobAssign,
    Messages,
    Help,
}

pub struct FortApp {
    pub state: AppState,
    pub needs_redraw: bool,
    pub world: World,
    pub dwarf_cursor: usize,
    pub build_cursor: usize,
    pub msg_scroll: usize,
    pub paused: bool,
}

pub const BUILD_OPTIONS: &[(char, &str, Tile)] = &[
    ('b', "Bed", Tile::Bed),
    ('t', "Table", Tile::Table),
    ('c', "Chair", Tile::Chair),
    ('d', "Door", Tile::Door),
    ('w', "Wall", Tile::Wall),
    ('o', "Barrel", Tile::Barrel),
];

pub const JOB_OPTIONS: &[DwarfJob] = &[
    DwarfJob::Idle,
    DwarfJob::Mining,
    DwarfJob::Farming,
    DwarfJob::Building,
    DwarfJob::Hauling,
];

impl FortApp {
    pub fn new() -> Self {
        Self {
            state: AppState::Help,
            needs_redraw: true,
            world: World::new(),
            dwarf_cursor: 0,
            build_cursor: 0,
            msg_scroll: 0,
            paused: false,
        }
    }

    pub fn handle_key(&mut self, key: char) -> bool {
        self.needs_redraw = true;
        match self.state {
            AppState::Map => self.key_map(key),
            AppState::DwarfList => self.key_dwarf_list(key),
            AppState::DwarfDetail => self.key_dwarf_detail(key),
            AppState::BuildMenu => self.key_build(key),
            AppState::JobAssign => self.key_job_assign(key),
            AppState::Messages => self.key_messages(key),
            AppState::Help => self.key_help(key),
        }
    }

    fn key_map(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => return false,
            KEY_UP => { if self.world.cursor_y > 0 { self.world.cursor_y -= 1; } }
            KEY_DOWN => { if self.world.cursor_y < crate::world::MAP_H - 1 { self.world.cursor_y += 1; } }
            KEY_LEFT => { if self.world.cursor_x > 0 { self.world.cursor_x -= 1; } }
            KEY_RIGHT => { if self.world.cursor_x < crate::world::MAP_W - 1 { self.world.cursor_x += 1; } }
            'd' | 'D' => { self.state = AppState::DwarfList; }
            'b' | 'B' => { self.state = AppState::BuildMenu; self.build_cursor = 0; }
            'm' | 'M' => {
                // Mine at cursor
                self.world.designate_mine(self.world.cursor_x, self.world.cursor_y);
            }
            'l' | 'L' => {
                self.msg_scroll = self.world.messages.len().saturating_sub(1);
                self.state = AppState::Messages;
            }
            's' | 'S' => { self.world.smelt_ore(); }
            'w' | 'W' => { self.world.brew_drinks(); }
            ' ' => { self.paused = !self.paused; }
            '?' => { self.state = AppState::Help; }
            _ => {}
        }
        true
    }

    fn key_dwarf_list(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::Map; }
            KEY_UP => { if self.dwarf_cursor > 0 { self.dwarf_cursor -= 1; } }
            KEY_DOWN => {
                if self.dwarf_cursor < self.world.dwarves.len().saturating_sub(1) {
                    self.dwarf_cursor += 1;
                }
            }
            KEY_ENTER => { self.state = AppState::DwarfDetail; }
            _ => {}
        }
        true
    }

    fn key_dwarf_detail(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::DwarfList; }
            'j' | 'J' => { self.state = AppState::JobAssign; }
            _ => {}
        }
        true
    }

    fn key_build(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::Map; }
            KEY_UP => { if self.build_cursor > 0 { self.build_cursor -= 1; } }
            KEY_DOWN => {
                if self.build_cursor < BUILD_OPTIONS.len().saturating_sub(1) {
                    self.build_cursor += 1;
                }
            }
            KEY_ENTER => {
                let (_, _, tile) = BUILD_OPTIONS[self.build_cursor];
                self.world.build_furniture(self.world.cursor_x, self.world.cursor_y, tile);
                self.state = AppState::Map;
            }
            _ => {}
        }
        true
    }

    fn key_job_assign(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::DwarfDetail; }
            '1' => { self.world.assign_job(self.dwarf_cursor, JOB_OPTIONS[0]); self.state = AppState::DwarfDetail; }
            '2' => { self.world.assign_job(self.dwarf_cursor, JOB_OPTIONS[1]); self.state = AppState::DwarfDetail; }
            '3' => { self.world.assign_job(self.dwarf_cursor, JOB_OPTIONS[2]); self.state = AppState::DwarfDetail; }
            '4' => { self.world.assign_job(self.dwarf_cursor, JOB_OPTIONS[3]); self.state = AppState::DwarfDetail; }
            '5' => { self.world.assign_job(self.dwarf_cursor, JOB_OPTIONS[4]); self.state = AppState::DwarfDetail; }
            _ => {}
        }
        true
    }

    fn key_messages(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::Map; }
            KEY_UP => { if self.msg_scroll > 0 { self.msg_scroll -= 1; } }
            KEY_DOWN => {
                if self.msg_scroll < self.world.messages.len().saturating_sub(1) {
                    self.msg_scroll += 1;
                }
            }
            _ => {}
        }
        true
    }

    fn key_help(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_ENTER | ' ' => { self.state = AppState::Map; }
            _ => {}
        }
        true
    }
}
