//! A one-bit picture in memory, and small pictures to put on it.

/// `(x0, y0, x1, y1)`, both corners included.
pub type Rect = (i32, i32, i32, i32);

/// 16 by 16: where it is dark, and where it covers what is behind it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sprite {
    pub ink: [u16; 16],
    pub mask: [u16; 16],
}

impl Sprite {
    /// `#` is dark, `o` light, anything else lets through what is behind.
    pub const fn new(rows: [&str; 16]) -> Sprite {
        let mut s = Sprite { ink: [0; 16], mask: [0; 16] };
        let mut y = 0;
        while y < 16 {
            let r = rows[y].as_bytes();
            assert!(r.len() == 16, "a row of a sprite is 16 wide");
            let mut x = 0;
            while x < 16 {
                if r[x] == b'#' {
                    s.ink[y] |= 1 << x;
                    s.mask[y] |= 1 << x;
                } else if r[x] == b'o' {
                    s.mask[y] |= 1 << x;
                }
                x += 1;
            }
            y += 1;
        }
        s
    }

    /// This one with `top` laid over it.
    pub const fn under(self, top: Sprite) -> Sprite {
        let mut s = self;
        let mut y = 0;
        while y < 16 {
            s.ink[y] = (s.ink[y] & !top.mask[y]) | top.ink[y];
            s.mask[y] |= top.mask[y];
            y += 1;
        }
        s
    }

    /// Seen in a mirror.
    pub fn flipped(self) -> Sprite { Sprite { ink: self.ink.map(u16::reverse_bits), mask: self.mask.map(u16::reverse_bits) } }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    stride: usize,
    bits: Vec<u32>,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        let stride = (w.max(1) as usize).div_ceil(32);
        Self { w, h, stride, bits: vec![0; stride * h.max(0) as usize] }
    }

    pub fn clear(&mut self) { self.bits.fill(0); }

    pub fn get(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && self.bits[y as usize * self.stride + x as usize / 32] >> (x % 32) & 1 == 1
    }

    pub fn fill(&mut self, (x0, y0, x1, y1): Rect, dark: bool) {
        let (x0, x1) = (x0.max(0), x1.min(self.w - 1));
        if x0 > x1 {
            return;
        }
        for y in y0.max(0)..=y1.min(self.h - 1) {
            let row = y as usize * self.stride;
            for i in x0 as usize / 32..=x1 as usize / 32 {
                let mut m = !0u32;
                if i == x0 as usize / 32 {
                    m &= !0 << (x0 % 32);
                }
                if i == x1 as usize / 32 {
                    m &= !0 >> (31 - x1 % 32);
                }
                if dark {
                    self.bits[row + i] |= m;
                } else {
                    self.bits[row + i] &= !m;
                }
            }
        }
    }

    pub fn frame(&mut self, (x0, y0, x1, y1): Rect, n: i32, dark: bool) {
        self.fill((x0, y0, x1, y0 + n - 1), dark);
        self.fill((x0, y1 - n + 1, x1, y1), dark);
        self.fill((x0, y0, x0 + n - 1, y1), dark);
        self.fill((x1 - n + 1, y0, x1, y1), dark);
    }

    pub fn put(&mut self, s: &Sprite, x: i32, y: i32) {
        for r in 0..16 {
            self.row(x, y + r, s.ink[r as usize], s.mask[r as usize]);
        }
    }

    /// Sixteen pixels of one row, `ink` where `mask` is set.
    pub fn row(&mut self, x: i32, y: i32, ink: u16, mask: u16) {
        if y < 0 || y >= self.h || mask == 0 || x <= -16 || x >= self.w {
            return;
        }
        let row = y as usize * self.stride;
        // Nothing to the right of the picture, or to the left.
        let mask = if x + 16 > self.w { mask & (0xFFFF >> (x + 16 - self.w)) } else { mask };
        if x < 0 {
            return self.word(row, (ink >> -x) as u32, (mask >> -x) as u32);
        }
        let (i, n) = (row + x as usize / 32, x % 32);
        self.word(i, (ink as u32) << n, (mask as u32) << n);
        if n > 16 && x as usize / 32 + 1 < self.stride {
            self.word(i + 1, ink as u32 >> (32 - n), mask as u32 >> (32 - n));
        }
    }

    fn word(&mut self, i: usize, ink: u32, mask: u32) { self.bits[i] = (self.bits[i] & !mask) | (ink & mask); }

    /// The dark parts as rectangles, equal rows stacked. They are handed over one at a time, so no
    /// list of them has to fit into memory.
    pub fn dark(&self, out: impl FnMut(Rect)) { self.runs(|i| self.bits[i], out); }

    /// What has to be painted to turn the picture `old`, of the same size, into this one: first
    /// what gets light, then what gets dark.
    pub fn since(&self, old: &Canvas, mut out: impl FnMut(Rect, bool)) {
        debug_assert_eq!((self.w, self.h), (old.w, old.h));
        self.runs(|i| old.bits[i] & !self.bits[i], |r| out(r, false));
        self.runs(|i| self.bits[i] & !old.bits[i], |r| out(r, true));
    }

    /// Every pixel that is set in the words `look` gives, as rectangles.
    fn runs(&self, look: impl Fn(usize) -> u32, mut out: impl FnMut(Rect)) {
        // Runs that may go on in the next row, by their left edge.
        let mut open: Vec<Rect> = Vec::with_capacity(64);
        let mut next: Vec<Rect> = Vec::with_capacity(64);
        for y in 0..self.h {
            let row = y as usize * self.stride;
            let seek = |x: i32, flip: u32| {
                let mut i = x as usize / 32;
                if x >= self.w {
                    return self.w;
                }
                let mut v = (look(row + i) ^ flip) & (!0 << (x % 32));
                while v == 0 {
                    i += 1;
                    if i >= self.stride {
                        return self.w;
                    }
                    v = look(row + i) ^ flip;
                }
                (i as i32 * 32 + v.trailing_zeros() as i32).min(self.w)
            };
            let mut x = seek(0, 0);
            let mut o = 0;
            while x < self.w {
                let end = seek(x, !0);
                while o < open.len() && open[o].0 < x {
                    out(open[o]);
                    o += 1;
                }
                if o < open.len() && open[o].0 == x && open[o].2 == end - 1 {
                    next.push((x, open[o].1, end - 1, y));
                    o += 1;
                } else {
                    next.push((x, y, end - 1, y));
                }
                x = seek(end, 0);
            }
            open.drain(o..).for_each(&mut out);
            open.clear();
            core::mem::swap(&mut open, &mut next);
        }
        open.drain(..).for_each(out);
    }

    /// As a PBM file, to look at.
    pub fn pbm(&self) -> Vec<u8> {
        let mut out = format!("P4\n{} {}\n", self.w, self.h).into_bytes();
        for y in 0..self.h {
            for b in 0..(self.w + 7) / 8 {
                out.push((0..8).fold(0, |v, k| v << 1 | self.get(b * 8 + k, y) as u8));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rectangles_are_the_picture_exactly() {
        let mut n = 7u32;
        let mut dice = |m: i32| {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (n >> 8) as i32 % m
        };
        for _ in 0..200 {
            let mut a = Canvas::new(1 + dice(90), 1 + dice(40));
            for _ in 0..dice(40) {
                let (x, y) = (dice(110) - 18, dice(60) - 18);
                match dice(3) {
                    0 => a.fill((x, y, x + dice(40), y + dice(20)), dice(3) > 0),
                    1 => a.row(x, y, dice(65536) as u16, dice(65536) as u16),
                    _ => a.frame((x, y, x + 5 + dice(30), y + 5 + dice(20)), 2, true),
                }
            }
            let mut b = Canvas::new(a.w, a.h);
            let mut area = 0;
            a.dark(|r| {
                assert!(r.0 >= 0 && r.1 >= 0 && r.0 <= r.2 && r.1 <= r.3 && r.2 < a.w && r.3 < a.h, "{r:?}");
                area += (r.2 - r.0 + 1) * (r.3 - r.1 + 1);
                b.fill(r, true);
            });
            assert!(a == b);
            let dark = (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))).filter(|p| a.get(p.0, p.1)).count();
            assert_eq!(area as usize, dark, "no pixel twice");
            // From any other picture to this one.
            let mut c = Canvas::new(a.w, a.h);
            for _ in 0..dice(30) {
                let (x, y) = (dice(110) - 18, dice(60) - 18);
                c.fill((x, y, x + dice(40), y + dice(20)), dice(3) > 0);
            }
            let old = c.clone();
            a.since(&old, |r, dark| c.fill(r, dark));
            assert!(a == c);
            a.since(&c, |r, _| panic!("{r:?} for nothing"));
        }
    }

    #[test]
    fn rows_are_clipped_at_every_edge() {
        for x in -20..60 {
            let mut c = Canvas::new(40, 3);
            c.row(x, 1, 0xFFFF, 0xFFFF);
            for px in 0..40 {
                assert_eq!(c.get(px, 1), px >= x && px < x + 16, "{x} {px}");
            }
        }
    }
}
