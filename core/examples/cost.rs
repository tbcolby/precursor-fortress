//! Memory: how much the fortress holds and how much saving, loading, drawing and making one take at their worst.
use fortress_core::canvas::Canvas;
use fortress_core::draw::{map, View};
use fortress_core::{cell, Job, Saved, World, LEVELS};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
struct Count;
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let n = NOW.fetch_add(l.size(), Relaxed) + l.size();
        PEAK.fetch_max(n, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static HEAP: Count = Count;

fn peak<R>(what: &str, f: impl FnOnce() -> R) -> R {
    let before = NOW.load(Relaxed);
    PEAK.store(before, Relaxed);
    let r = f();
    println!("{what}: {} KB more at the most, {} KB in use after", (PEAK.load(Relaxed) - before) / 1024, NOW.load(Relaxed) / 1024);
    r
}

fn main() {
    let mut w = peak("a new fortress", || World::new(11));
    for i in 0..7 {
        w.set_job(i, if i == 6 { Job::Farming } else { Job::Mining });
    }
    peak("years of play", || {
        for t in 0..40_000 {
            if t % 40 == 0 && w.marked_count() < 40 {
                let z = (t / 40) % LEVELS;
                w.order_stairs(cell(20, 26, z));
                w.order_block((4 + t / 97 % 30, 6 + t / 31 % 20), (8 + t / 97 % 30, 8 + t / 31 % 20), z);
            }
            w.resources.food = 500;
            if t % 500 == 0 {
                w.answer(t / 500 % 2);
            }
            w.step();
        }
    });
    let mut c = peak("a canvas", || Canvas::new(336, 416));
    let mut n = 0;
    peak("a picture", || {
        map(&mut c, &w, &View { z: 4, origin: (10, 2), cursor: (20, 20), corner: None });
        c.dark(|_| n += 1);
    });
    println!("{n} rectangles, {} levels seen, {} dwarves", w.deepest() + 1, w.dwarves.len());
    let text = peak("saving", || serde_json::to_vec(&w.to_saved()).unwrap());
    println!("the save is {} bytes", text.len());
    peak("loading", || World::from_saved(&serde_json::from_slice::<Saved>(&text).unwrap()).unwrap());
}
