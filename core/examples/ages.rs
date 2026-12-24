//! Fortresses left to themselves, or to somebody who plays: `ages SEEDS YEARS [PLAYER]`. Checks
//! everything that must hold once a day, and counts the memory a fortress holds at the end of each year.
#[path = "../tests/common/mod.rs"]
mod common;
#[path = "../tests/common/players.rs"]
mod players;

use fortress_core::*;
use players::{play, Player};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static NOW: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        NOW.fetch_add(l.size(), Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |k: usize, d: u32| a.get(k).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (seeds, years) = (n(0, 20), n(1, 50));
    let who = match a.get(2).map(String::as_str) {
        Some("careless") => Some(Player::Careless),
        Some("average") => Some(Player::Average),
        Some("careful") => Some(Player::Careful),
        _ => None,
    };
    let (mut lived, mut fell, mut most, mut save) = (0u32, 0, (0, 0), 0);
    let mut by_ten: Vec<usize> = Vec::new();
    for seed in n(3, 0)..n(3, 0) + seeds {
        let before = NOW.load(Relaxed);
        let mut w = World::new(seed);
        while w.year as u32 <= years && !w.is_over() {
            if let Some(who) = who {
                play(&mut w, who);
            }
            let (day, year) = (w.day, w.year);
            w.step();
            if w.day != day && w.day % 10 == 0 {
                common::check(&w);
            }
            if w.year != year {
                let held = NOW.load(Relaxed) - before;
                most = most.max((held, year as usize));
                let k = (year as usize - 1) / 10;
                if by_ten.len() <= k {
                    by_ten.resize(k + 1, 0);
                }
                by_ten[k] = by_ten[k].max(held);
                let b = w.to_bytes().unwrap();
                save = save.max(b.len());
                let again = World::from_bytes(b).unwrap();
                if again != w {
                    let (a, b) = (serde_json::to_value(w.to_saved()).unwrap(), serde_json::to_value(again.to_saved()).unwrap());
                    for (k, v) in a.as_object().unwrap() {
                        if b[k] != *v {
                            println!("{k}: {v}\n  and then {}", b[k]);
                        }
                    }
                    panic!("seed {seed} year {year}: not the same after saving");
                }
            }
        }
        lived += w.year as u32 - 1;
        fell += w.is_over() as u32;
    }
    println!("{seeds} fortresses, {lived} years in all, {fell} fell. Most memory {} bytes in year {}, largest save {save} bytes.", most.0, most.1);
    println!("most by ten years: {by_ten:?}");
}
