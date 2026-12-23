//! The map as dark rectangles, so the shell can batch it into a few GAM calls. Solid ground is drawn
//! solid (walls black, rock in strata) and dug space is left white, so tunnels read as tunnels.
//! Everything else is a 7x9 picture in the shape of its map letter.

use crate::world::Season;
use crate::{Tile, World, MAP_H, MAP_W};

/// `(x0, y0, x1, y1)` inclusive, relative to the map's top-left corner.
pub type Rect = (i32, i32, i32, i32);

/// Smallest cell the pictures fit.
pub const CELL_W: i32 = 8;
pub const CELL_H: i32 = 11;

type Picture = [&'static str; 9];

const DWARF: Picture = ["..###..", ".#####.", ".#.#.#.", ".#####.", "#######", ".#####.", ".##.##.", ".##.##.", "......."];
const CAT: Picture = [".......", ".......", "#.#....", "###...#", "###...#", ".#####.", "..####.", "..#..#.", "......."];
const MARK: Picture = [".......", "#.....#", ".#...#.", "..#.#..", "...#...", "..#.#..", ".#...#.", "#.....#", "......."];

fn picture(t: Tile) -> Option<Picture> {
    Some(match t {
        Tile::Tree => ["...#...", "..###..", ".#####.", "#######", ".#####.", "#######", "...#...", "...#...", "......."],
        Tile::Door => [".......", "#######", "#.....#", "#.....#", "#...#.#", "#.....#", "#.....#", "#######", "......."],
        Tile::Bed => [".......", "#......", "#.....#", "###...#", "#######", "#######", "#.....#", "#.....#", "......."],
        Tile::Table => [".......", ".......", "#######", "#######", ".#...#.", ".#...#.", ".#...#.", ".#...#.", "......."],
        Tile::Chair => [".#.....", ".#.....", ".#.....", ".#####.", ".#####.", ".#...#.", ".#...#.", ".#...#.", "......."],
        Tile::Anvil => [".......", ".......", "#######", ".######", "...##..", "...##..", "..####.", ".######", "......."],
        Tile::Barrel => [".......", ".#####.", "#.....#", "#######", "#.....#", "#######", "#.....#", ".#####.", "......."],
        Tile::Farm => [".......", ".......", "##..##.", "..##..#", ".......", ".......", "##..##.", "..##..#", "......."],
        Tile::Crop => ["..#.#..", "#..#..#", ".#.#.#.", "..###..", "...#...", "...#...", "##.#.#.", "..##..#", "......."],
        Tile::Water => [".......", ".##...#", "#..#.#.", "....#..", ".......", ".##...#", "#..#.#.", "....#..", "......."],
        Tile::Ore => ["...#...", "..###..", ".##.##.", "##...##", ".##.##.", "..###..", "...#...", ".......", "......."],
        Tile::Grass | Tile::Floor | Tile::Wall | Tile::Rock => return None,
    })
}

fn put(out: &mut Vec<Rect>, p: &Picture, x: i32, y: i32) {
    for (r, row) in p.iter().enumerate() {
        let b = row.as_bytes();
        let mut c = 0;
        while c < b.len() {
            let start = c;
            while c < b.len() && b[c] == b'#' {
                c += 1;
            }
            if c > start {
                out.push((x + start as i32, y + r as i32, x + c as i32 - 1, y + r as i32));
            }
            c += 1;
        }
    }
}

/// What grows on the surface: flowers in spring, leaves on the ground in autumn, snow in winter.
/// `n` is 0 to 11 and tells one tile from the next; `y` is the ground.
fn grass(out: &mut Vec<Rect>, season: Season, n: usize, x: i32, y: i32) {
    let blades = [(x + 2, y - 1, x + 2, y), (x + 4, y - 2, x + 4, y)];
    match (season, n) {
        (Season::Spring, 3) => out.extend([(x + 2, y - 5, x + 4, y - 3), (x + 3, y - 2, x + 3, y)]),
        (Season::Autumn, 1 | 5 | 9) => out.extend([(x + 1, y, x + 2, y), (x + 4, y - 1, x + 5, y - 1)]),
        (Season::Winter, 0 | 5) => out.push((x + 1, y - 3, x + 1, y - 3)),
        (Season::Winter, 2 | 7) => out.push((x + 4, y - 6, x + 4, y - 6)),
        (Season::Winter, 3 | 10) => out.push((x, y, x + 6, y)),
        (Season::Winter, _) => {}
        (_, 0 | 4 | 8) => out.extend(blades),
        _ => {}
    }
}

/// Dark rectangles for the `cols` x `rows` window of the map starting at `origin`, in `cw` x `ch` cells.
pub fn map_rects(w: &World, origin: (usize, usize), cols: usize, rows: usize, cw: i32, ch: i32) -> Vec<Rect> {
    let mut out = Vec::new();
    let (dx, dy) = ((cw - 7) / 2, (ch - 8) / 2);
    let (cols, rows) = (cols.min(MAP_W.saturating_sub(origin.0)), rows.min(MAP_H.saturating_sub(origin.1)));
    for r in 0..rows {
        let (my, y) = (origin.1 + r, r as i32 * ch);
        let mut c = 0;
        while c < cols {
            let mx = origin.0 + c;
            let t = w.get(mx, my);
            let x = c as i32 * cw;
            // Runs of wall and of rock become long rectangles.
            let plain = |mx: usize| w.get(mx, my) == t && !w.is_marked(mx, my);
            if matches!(t, Tile::Wall | Tile::Rock) && plain(mx) {
                let start = x;
                while c < cols && plain(origin.0 + c) {
                    c += 1;
                }
                let end = c as i32 * cw - 1;
                if t == Tile::Wall {
                    out.push((start, y, end, y + ch - 1));
                } else {
                    out.push((start, y + ch / 4, end, y + ch / 4));
                    out.push((start, y + ch * 3 / 4, end, y + ch * 3 / 4));
                }
                continue;
            }
            if w.dwarf_at(mx, my).is_some() {
                put(&mut out, &DWARF, x + dx, y + dy);
            } else if w.cat == Some((mx as u8, my as u8)) {
                put(&mut out, &CAT, x + dx, y + dy);
            } else if w.is_marked(mx, my) {
                put(&mut out, &MARK, x + dx, y + dy);
            } else if let Some(p) = picture(t) {
                put(&mut out, &p, x + dx, y + dy);
            } else if t == Tile::Grass {
                grass(&mut out, w.season, (mx * 7 + my * 5) % 12, x + dx, y + ch - 3);
            }
            c += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_seven_wide_distinct_and_cover_every_tile_that_is_not_plain() {
        let mut seen = vec![DWARF, MARK, CAT];
        for t in Tile::ALL {
            match picture(t) {
                Some(p) => {
                    assert!(p.iter().all(|r| r.len() == 7), "{t:?}");
                    assert!(!seen.contains(&p), "{t:?} looks like something else");
                    seen.push(p);
                }
                None => assert!(matches!(t, Tile::Grass | Tile::Floor | Tile::Wall | Tile::Rock), "{t:?}"),
            }
        }
    }

    #[test]
    fn rects_stay_inside_the_window_and_are_few() {
        let mut w = World::new(3);
        w.designate_mine(21, 20);
        for (origin, cols, rows) in [((0, 0), MAP_W, MAP_H), ((10, 12), 20, 15), ((30, 25), 40, 30)] {
            let v = map_rects(&w, origin, cols, rows, CELL_W, 13);
            let (cw, ch) = (cols as i32 * CELL_W, rows as i32 * 13);
            assert!(v.iter().all(|r| r.0 >= 0 && r.1 >= 0 && r.0 <= r.2 && r.1 <= r.3 && r.2 < cw && r.3 < ch));
            assert!(v.len() < 1600, "{} rects", v.len());
        }
    }

    #[test]
    fn floor_is_blank_and_a_dig_order_shows() {
        let mut w = World::new(3);
        assert_eq!(w.get(20, 20), Tile::Floor);
        let one = |w: &World, x, y| map_rects(w, (x, y), 1, 1, CELL_W, 13);
        assert!(w.dwarf_at(20, 20).is_some() || one(&w, 20, 20).is_empty());
        let before = one(&w, 21, 20);
        w.designate_mine(21, 20);
        assert_ne!(one(&w, 21, 20), before);
    }
}
