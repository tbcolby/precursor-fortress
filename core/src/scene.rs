//! The big pictures on the page about art, put together from the small ones on the map: light on
//! dark, like something cut into a wall. Who is in them is whoever was there.

use crate::art;
use crate::canvas::{Canvas, Sprite};
use crate::lore::{Piece, Thing, NOBODY};
use crate::mind::What;
use crate::work::Good;
use crate::world::looks_of;

pub const W: i32 = 104;
pub const H: i32 = 62;
/// What everybody stands on.
const GROUND: i32 = 53;

/// `k` times its size, with light around it so that it stands out. One that is only an outline is
/// drawn in light lines.
fn big(c: &mut Canvas, s: &Sprite, x: i32, y: i32, k: i32) {
    let bit = |r: &[u16; 16], u: i32, v: i32| (0..16).contains(&u) && (0..16).contains(&v) && r[v as usize] >> u & 1 == 1;
    let bright: u32 = (0..16).map(|v| (s.mask[v] & !s.ink[v]).count_ones()).sum();
    let lines = bright < 24;
    for v in 0..16 {
        for u in 0..16 {
            let (px, py) = (x + u * k, y + v * k);
            if bit(&s.mask, u, v) {
                c.fill((px, py, px + k - 1, py + k - 1), !lines && bit(&s.ink, u, v));
                if !lines {
                    let near = |du, dv| bit(&s.mask, u + du, v + dv);
                    for (du, dv, r) in [(-1, 0, (px - 1, py, px - 1, py + k - 1)), (1, 0, (px + k, py, px + k, py + k - 1)), (0, -1, (px, py - 1, px + k - 1, py - 1)), (0, 1, (px, py + k, px + k - 1, py + k))] {
                        if !near(du, dv) {
                            c.fill(r, false);
                        }
                    }
                }
            }
        }
    }
}

/// A light line, as thick as `r` says.
fn stroke(c: &mut Canvas, a: (i32, i32), b: (i32, i32), r: i32) {
    let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
    for k in 0..=n {
        disc(c, (a.0 + (b.0 - a.0) * k / n, a.1 + (b.1 - a.1) * k / n), r, false);
    }
}

fn person(c: &mut Canvas, name: u8, x: i32, k: i32) { big(c, &art::person(looks_of(name)), x, GROUND - 16 * k, k); }

fn stands(c: &mut Canvas, s: &Sprite, x: i32, k: i32) { big(c, s, x, GROUND - 16 * k, k); }

/// On its side.
fn lying(s: &Sprite) -> Sprite {
    let mut t = Sprite { ink: [0; 16], mask: [0; 16] };
    for y in 0..16 {
        for x in 0..16 {
            t.ink[x] |= (s.ink[y] >> x & 1) << (15 - y);
            t.mask[x] |= (s.mask[y] >> x & 1) << (15 - y);
        }
    }
    t
}

fn light(c: &mut Canvas, x: i32, y: i32, x1: i32, y1: i32) { c.fill((x, y, x1, y1), false); }

fn rays(c: &mut Canvas, (x, y): (i32, i32), from: i32, to: i32) {
    for (dx, dy) in [(0, -10), (7, -7), (10, 0), (7, 7), (-7, 7), (-10, 0), (-7, -7), (4, -9), (-4, -9), (9, -4), (-9, -4)] {
        for r in from..to {
            let (u, v) = (x + dx * r / 10, y + dy * r / 10);
            light(c, u, v, u, v);
        }
    }
}

fn disc(c: &mut Canvas, (x, y): (i32, i32), r: i32, dark: bool) {
    for v in -r..=r {
        let mut u = r;
        while u * u + v * v > r * r + r / 2 {
            u -= 1;
        }
        c.fill((x - u, y + v, x + u, y + v), dark);
    }
}

fn snow(c: &mut Canvas) {
    for k in 0..34 {
        let (x, y) = (k * 37 % W, k * 23 % (GROUND - 4));
        light(c, x, y, x + k % 2, y);
    }
}

fn begin(c: &mut Canvas) {
    c.fill((0, 0, W - 1, H - 1), true);
    light(c, 0, GROUND, W - 1, GROUND);
    for k in 0..9 {
        light(c, k * 13 % W + 3, GROUND + 3 + k % 3 * 2, k * 13 % W + 8 + k % 4, GROUND + 3 + k % 3 * 2);
    }
}

/// A carving, or what is seen when a song is sung.
pub fn piece(c: &mut Canvas, p: &Piece) {
    begin(c);
    let (me, who, m) = (p.by, p.of.who, &p.of);
    if p.is_song() {
        stands(c, &art::FIRE, 40, 1);
        person(c, me, 8, 2);
        // Two notes.
        for (x, y) in [(24, 12), (36, 7)] {
            disc(c, (x, y + 8), 2, false);
            light(c, x + 2, y, x + 2, y + 8);
            light(c, x + 2, y, x + 5, y + 1);
        }
        // Smoke, and whom it is about.
        for (x, y, r) in [(50, 35, 1), (54, 31, 2), (61, 28, 3)] {
            disc(c, (x, y), r, false);
        }
        disc(c, (82, 22), 20, false);
        big(c, &art::person(looks_of(who)), 66, 5, 2);
        return;
    }
    match m.what {
        What::Came => {
            for x in 30..W {
                let y = GROUND - ((x - 30) * (134 - x) / 70).min(36);
                light(c, x, y, x, y + 1);
                if x % 7 < 4 {
                    light(c, x, y + 7, x, y + 7);
                }
            }
            disc(c, (24, 11), 6, false);
            rays(c, (24, 11), 9, 12);
            person(c, who, 4, 2);
            big(c, &art::DOOR, 74, 33, 1);
        }
        What::FirstDown => {
            for k in 0..7 {
                light(c, k * 9, 4 + k * 7, k * 9 + 9, 5 + k * 7);
                light(c, k * 9 + 9, 4 + k * 7, k * 9 + 10, 11 + k * 7);
            }
            person(c, me, 68, 2);
            for k in 0..4 {
                light(c, 62 + k * 11, 4 + k % 2 * 4, 68 + k * 11, 4 + k % 2 * 4);
            }
        }
        What::Bitten => {
            person(c, me, 8, 2);
            stands(c, &art::HOOKJAW, 52, 3);
        }
        What::SawBite => {
            person(c, me, 2, 1);
            person(c, who, 22, 2);
            stands(c, &art::HOOKJAW, 54, 3);
        }
        What::Flood => {
            person(c, me, 36, 2);
            for (k, y) in [36, 41, 46, 51, 56].into_iter().enumerate() {
                c.fill((0, y, W - 1, y + 2), true);
                for x in 0..W {
                    let up = [0, 1, 2, 2, 1, 0, 0, 0][(x as usize + k * 3) % 8];
                    light(c, x, y + 2 - up, x, y + 2 - up);
                }
            }
        }
        What::Cave => {
            for x in 0..W {
                let top = 6 + (x - 52) * (x - 52) / 90 + x * 7 % 5;
                light(c, x, top, x, GROUND - 1);
            }
            for x in [22, 38, 61, 76] {
                let top = 6 + (x - 52) * (x - 52) / 90;
                c.fill((x, top, x + 2, top + 9), true);
                c.fill((x + 1, top, x + 1, top + 13), true);
            }
            person(c, me, 16, 2);
            big(c, &art::FUNGUS, 66, GROUND - 32, 2);
        }
        What::Ruin => {
            // Pillars, and a light among them.
            for x in [4, 34, 64, 92] {
                light(c, x, 8, x + 9, 10);
                light(c, x + 2, 11, x + 2, GROUND);
                light(c, x + 7, 11, x + 7, GROUND);
                for y in (14..GROUND).step_by(7) {
                    light(c, x + 4 + y % 2, y, x + 4 + y % 2, y + 3);
                }
            }
            light(c, 0, 4, W - 1, 5);
            person(c, me, 44, 1);
            rays(c, (52, 32), 6, 9);
        }
        What::Gem => {
            person(c, me, 12, 2);
            rays(c, (75, 28), 17, 23);
            stands(c, &art::GEM, 59, 2);
        }
        What::Friends | What::Mended => {
            person(c, me, 20, 2);
            person(c, who, 52, 2);
            if m.what == What::Mended {
                disc(c, (52, 12), 5, false);
                rays(c, (52, 12), 8, 11);
            } else {
                light(c, 47, 40, 56, 41);
            }
        }
        What::Fallout => {
            person(c, me, 2, 2);
            person(c, who, 70, 2);
            for y in 4..GROUND {
                let x = 51 + [0, 1, 2, 3, 2, 1][(y / 2) as usize % 6];
                light(c, x, y, x + 1, y);
            }
        }
        What::Bedside => {
            stands(c, &art::ASLEEP, 52, 3);
            person(c, me, 10, 2);
        }
        What::Cared => {
            stands(c, &art::ASLEEP, 52, 3);
            person(c, who, 10, 2);
        }
        What::Lost => {
            person(c, me, 12, 2);
            stands(c, &art::GRAVE, 52, 3);
            disc(c, (48, 10), 5, false);
            disc(c, (45, 8), 5, true);
        }
        What::NewFear => {
            for x in [38, 66] {
                disc(c, (x, 18), 9, false);
                disc(c, (x, 21), 4, true);
            }
            person(c, me, 44, 1);
        }
        What::Froze => {
            snow(c);
            person(c, me, 36, 2);
            big(c, &art::SHIVER, 36, GROUND - 32, 2);
        }
        What::Hungry => {
            person(c, me, 12, 2);
            // A bowl with nothing in it.
            light(c, 60, 38, 90, 39);
            for k in 0..9 {
                light(c, 61 + k, 40 + k, 62 + k, 40 + k);
                light(c, 88 - k, 40 + k, 89 - k, 40 + k);
            }
            light(c, 69, 49, 81, 50);
        }
        What::Feast => {
            person(c, me, 4, 2);
            stands(c, &art::TABLE, 38, 2);
            stands(c, &art::BARREL, 72, 2);
            big(c, &art::MEAL, 46, 10, 1);
        }
        What::Fought if m.n == 0 => {
            person(c, me, 6, 2);
            stands(c, &art::CHIEF, 50, 2);
            stands(c, &art::GLEANER, 82, 1);
        }
        What::Fought => {
            person(c, me, 6, 2);
            stands(c, &art::SLAGBACK, 48, 3);
        }
        What::Killed => {
            person(c, me, 10, 2);
            stands(c, &lying(&art::GLEANER), 56, 2);
        }
        // Got over something, and whatever else there may be.
        _ => {
            rays(c, (52, 34), 24, 34);
            person(c, me, 36, 2);
        }
    }
}

/// A pick or a spear, and whoever has it.
pub fn thing(c: &mut Canvas, t: &Thing) {
    begin(c);
    if t.good == Good::Spears {
        stroke(c, (46, 47), (84, 14), 1);
        for k in 0..9 {
            // The head, narrower towards the point.
            stroke(c, (80 + k, 17 - k), (80 + k, 17 - k), (9 - k) / 2 + 1);
        }
        stroke(c, (76, 17), (82, 23), 1);
    } else {
        stroke(c, (52, 47), (80, 19), 1);
        for k in -20i32..=20 {
            // Bent around the end of the handle.
            let bend = k * k / 40;
            let thick = (3 - k.abs() / 8).max(1);
            stroke(c, (80 + k * 7 / 10 - bend * 7 / 10, 17 + k * 7 / 10 + bend * 7 / 10), (80 + k * 7 / 10 - bend * 7 / 10, 17 + k * 7 / 10 + bend * 7 / 10), thick);
        }
    }
    if t.holder != NOBODY {
        person(c, t.holder, 6, 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::Memory;

    #[test]
    fn no_two_pictures_are_the_same() {
        let mut seen: Vec<Canvas> = Vec::new();
        for w in 0..31u16 {
            let of = Memory::from([w, 3, 1, 2, 1, 40]);
            if !crate::lore::can_be_carved(of.what) {
                continue;
            }
            let mut c = Canvas::new(W, H);
            piece(&mut c, &Piece { at: 1, by: 2, year: 2, season: crate::Season::Autumn, of, old: false });
            assert!(!seen.contains(&c), "{:?}", of.what);
            seen.push(c);
        }
        assert!(seen.len() > 15);
    }
}
