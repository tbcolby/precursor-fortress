//! UI rendering for Dwarf Fortress ASCII.

extern crate alloc;
use alloc::format;
use alloc::string::String;

use gam::{Gam, Point, Line, TextView, TextBounds, GlyphStyle};
use crate::app::{FortApp, AppState, BUILD_OPTIONS, JOB_OPTIONS};
use crate::world::{MAP_W, MAP_H};

const SCREEN_W: i16 = 336;
const HEADER_H: i16 = 30;
const FOOTER_Y: i16 = 490;

fn draw_header(gam: &Gam, title: &str) {
    gam.draw_rectangle(Point::new(0, 0), Point::new(SCREEN_W, HEADER_H)).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 2), Point::new(SCREEN_W - 8, HEADER_H)));
    tv.style = GlyphStyle::Bold; tv.invert = true;
    tv.text = String::from(title);
    gam.post_textview(&mut tv).ok();
}

fn draw_footer(gam: &Gam, text: &str) {
    gam.draw_line(Line::new(Point::new(0, FOOTER_Y), Point::new(SCREEN_W, FOOTER_Y))).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, FOOTER_Y + 4), Point::new(SCREEN_W - 8, FOOTER_Y + 40)));
    tv.style = GlyphStyle::Small;
    tv.text = String::from(text);
    gam.post_textview(&mut tv).ok();
}

fn text_at(gam: &Gam, x: i16, y: i16, h: i16, s: &str, style: GlyphStyle) {
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(x, y), Point::new(SCREEN_W - 4, y + h)));
    tv.style = style; tv.text = String::from(s);
    gam.post_textview(&mut tv).ok();
}

pub fn draw(gam: &Gam, app: &FortApp) {
    gam.clear().ok();
    match app.state {
        AppState::Map => draw_map(gam, app),
        AppState::DwarfList => draw_dwarf_list(gam, app),
        AppState::DwarfDetail => draw_dwarf_detail(gam, app),
        AppState::BuildMenu => draw_build(gam, app),
        AppState::JobAssign => draw_job_assign(gam, app),
        AppState::Messages => draw_messages(gam, app),
        AppState::Help => draw_help(gam, app),
    }
    gam.redraw().ok();
}

fn draw_map(gam: &Gam, app: &FortApp) {
    let status = if app.paused { "PAUSED" } else { "RUNNING" };
    let w = &app.world;
    draw_header(gam, &format!("Yr{} {} D{} | {} | Score:{}",
        w.year, w.season.name(), w.day, status, w.fortress_score()));

    // Resource bar
    let mut y: i16 = 34;
    text_at(gam, 4, y, 14, &format!(
        "Stn:{} Wd:{} Fd:{} Or:{} Mt:{} Dk:{}",
        w.resources.stone, w.resources.wood, w.resources.food,
        w.resources.ore, w.resources.metal, w.resources.drinks
    ), GlyphStyle::Small);
    y += 16;
    gam.draw_line(Line::new(Point::new(0, y), Point::new(SCREEN_W, y))).ok();
    y += 2;

    // Map rendering — each tile is 8x16 pixels (monospace char-sized)
    let tile_w: i16 = 8;
    let tile_h: i16 = 16;

    for my in 0..MAP_H {
        if y + tile_h > FOOTER_Y - 20 { break; }
        let mut row = String::new();
        for mx in 0..MAP_W {
            // Check for dwarf at this position
            let has_dwarf = w.dwarves.iter().any(|d| d.x == mx && d.y == my);
            if mx == w.cursor_x && my == w.cursor_y {
                row.push('X');
            } else if has_dwarf {
                row.push('@');
            } else {
                row.push(w.get(mx, my).glyph());
            }
        }
        text_at(gam, 2, y, tile_h, &row, GlyphStyle::Small);
        y += tile_h;
    }

    // Cursor info
    let tile = w.get(w.cursor_x, w.cursor_y);
    draw_footer(gam, &format!(
        "({},{}) {} | D:dwarves B:build M:mine L:log ?:help",
        w.cursor_x, w.cursor_y, tile.name()
    ));
}

fn draw_dwarf_list(gam: &Gam, app: &FortApp) {
    draw_header(gam, &format!("Dwarves ({})", app.world.dwarves.len()));

    let mut y: i16 = 36;
    for (i, d) in app.world.dwarves.iter().enumerate() {
        if y > FOOTER_Y - 40 { break; }
        let selected = i == app.dwarf_cursor;

        if selected {
            gam.draw_rectangle(Point::new(4, y - 2), Point::new(SCREEN_W - 4, y + 50)).ok();
        }

        let mut tv = TextView::new(TextBounds::BoundingBox(
            Point::new(12, y), Point::new(SCREEN_W - 12, y + 18)
        ));
        tv.style = GlyphStyle::Regular;
        if selected { tv.invert = true; }
        tv.text = format!("@ {} — {}", d.name, d.job.name());
        gam.post_textview(&mut tv).ok();

        let mut tv2 = TextView::new(TextBounds::BoundingBox(
            Point::new(16, y + 20), Point::new(SCREEN_W - 12, y + 50)
        ));
        tv2.style = GlyphStyle::Small;
        if selected { tv2.invert = true; }
        tv2.text = format!("Hap:{} Hun:{} Eng:{} Pos:({},{})",
            d.happiness, d.hunger, d.energy, d.x, d.y);
        gam.post_textview(&mut tv2).ok();

        y += 56;
    }

    draw_footer(gam, "Up/Down: browse  Enter: detail  Menu: map");
}

fn draw_dwarf_detail(gam: &Gam, app: &FortApp) {
    let d = &app.world.dwarves[app.dwarf_cursor];
    draw_header(gam, &format!("@ {} — {}", d.name, d.job.name()));

    let mut y: i16 = 40;
    text_at(gam, 12, y, 20, &format!("Position: ({}, {})", d.x, d.y), GlyphStyle::Regular);
    y += 26;

    text_at(gam, 12, y, 18, "Stats:", GlyphStyle::Bold);
    y += 22;
    text_at(gam, 16, y, 16, &format!("Happiness: {}/100", d.happiness), GlyphStyle::Small);
    y += 18;
    text_at(gam, 16, y, 16, &format!("Hunger:    {}/100", d.hunger), GlyphStyle::Small);
    y += 18;
    text_at(gam, 16, y, 16, &format!("Energy:    {}/100", d.energy), GlyphStyle::Small);
    y += 26;

    text_at(gam, 12, y, 18, "Skills:", GlyphStyle::Bold);
    y += 22;
    text_at(gam, 16, y, 16, &format!("Mining:    {}/10", d.skill_mining), GlyphStyle::Small);
    y += 18;
    text_at(gam, 16, y, 16, &format!("Farming:   {}/10", d.skill_farming), GlyphStyle::Small);
    y += 18;
    text_at(gam, 16, y, 16, &format!("Building:  {}/10", d.skill_building), GlyphStyle::Small);

    draw_footer(gam, "J: assign job  Menu: back");
}

fn draw_build(gam: &Gam, app: &FortApp) {
    draw_header(gam, &format!("Build at ({},{})", app.world.cursor_x, app.world.cursor_y));

    let mut y: i16 = 40;
    let tile = app.world.get(app.world.cursor_x, app.world.cursor_y);
    text_at(gam, 12, y, 16, &format!("Current tile: {}", tile.name()), GlyphStyle::Small);
    y += 22;

    if !tile.buildable() {
        text_at(gam, 12, y, 20, "Cannot build here!", GlyphStyle::Bold);
        y += 26;
        text_at(gam, 12, y, 16, "Must be an empty floor tile.", GlyphStyle::Small);
    } else {
        text_at(gam, 12, y, 18, "Select furniture:", GlyphStyle::Bold);
        y += 24;

        for (i, (key, name, tile)) in BUILD_OPTIONS.iter().enumerate() {
            if y > FOOTER_Y - 30 { break; }
            let selected = i == app.build_cursor;
            let cost = match tile {
                crate::world::Tile::Bed | crate::world::Tile::Table | crate::world::Tile::Chair => "3 wood",
                crate::world::Tile::Anvil => "5 metal",
                crate::world::Tile::Barrel | crate::world::Tile::Door => "2 wood",
                crate::world::Tile::Wall => "3 stone",
                _ => "",
            };

            if selected {
                gam.draw_rectangle(Point::new(8, y - 2), Point::new(SCREEN_W - 8, y + 18)).ok();
            }

            let mut tv = TextView::new(TextBounds::BoundingBox(
                Point::new(16, y), Point::new(SCREEN_W - 12, y + 18)
            ));
            tv.style = GlyphStyle::Regular;
            if selected { tv.invert = true; }
            tv.text = format!("[{}] {} ({}) — {}", key, tile.glyph(), name, cost);
            gam.post_textview(&mut tv).ok();
            y += 24;
        }
    }

    let r = &app.world.resources;
    draw_footer(gam, &format!("Stn:{} Wd:{} Mt:{} | Enter:build Menu:cancel",
        r.stone, r.wood, r.metal));
}

fn draw_job_assign(gam: &Gam, app: &FortApp) {
    let d = &app.world.dwarves[app.dwarf_cursor];
    draw_header(gam, &format!("Assign Job — {}", d.name));

    let mut y: i16 = 40;
    text_at(gam, 12, y, 18, &format!("Current: {}", d.job.name()), GlyphStyle::Regular);
    y += 28;

    text_at(gam, 12, y, 18, "Press number to assign:", GlyphStyle::Bold);
    y += 24;

    for (i, job) in JOB_OPTIONS.iter().enumerate() {
        let mut tv = TextView::new(TextBounds::BoundingBox(
            Point::new(16, y), Point::new(SCREEN_W - 12, y + 20)
        ));
        tv.style = GlyphStyle::Regular;
        tv.text = format!("[{}] {}", i + 1, job.name());
        gam.post_textview(&mut tv).ok();
        y += 24;
    }

    draw_footer(gam, "1-5: assign  Menu: cancel");
}

fn draw_messages(gam: &Gam, app: &FortApp) {
    draw_header(gam, &format!("Fortress Log ({} msgs)", app.world.messages.len()));

    let mut y: i16 = 36;
    let start = app.msg_scroll.saturating_sub(20);
    let end = (start + 25).min(app.world.messages.len());

    for i in start..end {
        if y > FOOTER_Y - 16 { break; }
        let style = if i == app.msg_scroll { GlyphStyle::Bold } else { GlyphStyle::Small };
        text_at(gam, 8, y, 16, &app.world.messages[i], style);
        y += 17;
    }

    draw_footer(gam, "Up/Down: scroll  Menu: map");
}

fn draw_help(gam: &Gam, _app: &FortApp) {
    draw_header(gam, "Dwarf Fortress — Help");

    let mut y: i16 = 40;
    let lines = [
        ("MAP VIEW", true),
        ("Arrows: move cursor", false),
        ("D: dwarf list", false),
        ("B: build at cursor", false),
        ("M: mine at cursor", false),
        ("L: message log", false),
        ("S: smelt ore -> metal", false),
        ("W: brew food -> drinks", false),
        ("Space: pause/resume", false),
        ("Menu: quit", false),
        ("", false),
        ("DWARVES", true),
        ("Enter: view detail", false),
        ("J: assign job", false),
        ("", false),
        ("SYMBOLS", true),
        ("@ Dwarf  # Wall  . Floor", false),
        ("+ Door   B Bed   T Table", false),
        ("h Chair  A Anvil o Barrel", false),
        ("~ Farm   \" Crop  Y Tree", false),
        ("^ Rock   * Ore   = Water", false),
        ("< Stairs X Cursor", false),
    ];

    for (text, bold) in lines {
        if y > FOOTER_Y - 16 { break; }
        let style = if bold { GlyphStyle::Bold } else { GlyphStyle::Small };
        text_at(gam, 12, y, 16, text, style);
        y += if bold { 20 } else { 17 };
    }

    draw_footer(gam, "Press Enter or Space to start");
}
