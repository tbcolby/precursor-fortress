//! A fortress as it is stored: the same JSON as ever, made smaller. Names and numbers repeat all the
//! time in it, so it comes to about a quarter, and neither saving nor loading ever needs the whole
//! text in memory.
//!
//! The format: [`MAGIC`], the length of the text and a checksum of it (four bytes each, the lowest
//! first), then the text. A byte below 128 stands for itself. 128 to 254 says to repeat 4 to 130
//! bytes from a distance given by the next two. 255 comes before a byte that is not ASCII.

use std::io::{Read, Write};

pub const MAGIC: [u8; 4] = *b"FTZ1";
const HEAD: usize = 12;
/// How far back a piece can be repeated from.
const REACH: usize = 8192;
const MIN: usize = 4;
const MAX: usize = 130;
const ESCAPE: u8 = 255;
const SLOTS: usize = 2048;

/// FNV: enough to notice a damaged save.
fn sum(mut s: u32, bytes: &[u8]) -> u32 {
    for b in bytes {
        s = (s ^ *b as u32).wrapping_mul(0x0100_0193);
    }
    s
}
const SUM: u32 = 0x811C_9DC5;

/// Takes the text in pieces.
pub struct Packer {
    out: Vec<u8>,
    /// What can be repeated, and then what has not been looked at.
    text: Vec<u8>,
    done: usize,
    /// Where four such bytes were seen last, 1 more than the place in `text`.
    seen: Vec<u16>,
    len: u32,
    sum: u32,
}

impl Packer {
    pub fn new() -> Self {
        let mut out = Vec::with_capacity(12 * 1024);
        out.extend(MAGIC);
        out.resize(HEAD, 0);
        Self { out, text: Vec::with_capacity(2 * REACH), done: 0, seen: vec![0; SLOTS], len: 0, sum: SUM }
    }

    fn slot(&self, at: usize) -> usize {
        let t = &self.text[at..at + MIN];
        (u32::from_le_bytes([t[0], t[1], t[2], t[3]]).wrapping_mul(0x9E37_79B1) >> 21) as usize
    }

    /// Deal with everything up to `end`.
    fn work(&mut self, end: usize) {
        while self.done < end {
            let at = self.done;
            let mut n = 0;
            if at + MIN <= self.text.len() {
                let slot = self.slot(at);
                let from = self.seen[slot] as usize;
                self.seen[slot] = at as u16 + 1;
                if from > 0 && at + 1 - from <= REACH {
                    let most = MAX.min(self.text.len() - at);
                    n = self.text[from - 1..].iter().zip(&self.text[at..at + most]).take_while(|(a, b)| a == b).count();
                    if n >= MIN {
                        let back = (at + 1 - from) as u16;
                        self.out.push(128 + (n - MIN) as u8);
                        self.out.extend(back.to_le_bytes());
                    }
                }
            }
            if n >= MIN {
                // Every other place in it is enough to find it again.
                for k in (at + 2..at + n).step_by(2).take_while(|k| k + MIN <= self.text.len()) {
                    let slot = self.slot(k);
                    self.seen[slot] = k as u16 + 1;
                }
                self.done += n;
            } else {
                let b = self.text[at];
                if b >= 128 {
                    self.out.push(ESCAPE);
                }
                self.out.push(b);
                self.done += 1;
            }
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.work(self.text.len());
        self.out[4..8].copy_from_slice(&self.len.to_le_bytes());
        self.out[8..12].copy_from_slice(&self.sum.to_le_bytes());
        self.out
    }
}

impl Default for Packer {
    fn default() -> Self { Self::new() }
}

impl Write for Packer {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let b = &b[..b.len().min(REACH / 2)];
        if self.text.len() + b.len() > 2 * REACH {
            self.work(self.text.len() - MAX);
            let gone = self.done.saturating_sub(REACH);
            self.text.drain(..gone);
            self.done -= gone;
            self.seen.iter_mut().for_each(|s| *s = s.saturating_sub(gone as u16));
        }
        self.text.extend(b);
        self.len += b.len() as u32;
        self.sum = sum(self.sum, b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

/// Gives the text back in pieces.
pub struct Unpacker<'a> {
    from: &'a [u8],
    /// The last bytes of the text, going round.
    ring: Vec<u8>,
    at: usize,
    /// Still to be repeated: how many, from how far back.
    again: (usize, usize),
    left: usize,
    sum: (u32, u32),
}

impl<'a> Unpacker<'a> {
    /// `None` if it is not a packed text.
    pub fn new(b: &'a [u8]) -> Option<Self> {
        let four = |k: usize| Some(u32::from_le_bytes(b.get(k..k + 4)?.try_into().ok()?));
        (b.get(..4)? == MAGIC).then_some(())?;
        Some(Self { from: b.get(HEAD..)?, ring: vec![0; REACH], at: 0, again: (0, 0), left: four(4)? as usize, sum: (SUM, four(8)?) })
    }

    fn next(&mut self) -> Option<u8> {
        if self.again.0 == 0 {
            let (&b, rest) = self.from.split_first()?;
            match b {
                0..=127 => {
                    self.from = rest;
                    return Some(b);
                }
                ESCAPE => {
                    self.from = rest.get(1..)?;
                    return rest.first().copied();
                }
                _ => {
                    let back = u16::from_le_bytes([*rest.first()?, *rest.get(1)?]) as usize;
                    self.from = &rest[2..];
                    if back == 0 || back > REACH || back > self.at {
                        return None;
                    }
                    self.again = (b as usize - 128 + MIN, back);
                }
            }
        }
        self.again.0 -= 1;
        Some(self.ring[(self.at - self.again.1) % REACH])
    }
}

impl Read for Unpacker<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let n = out.len().min(self.left);
        for (k, o) in out[..n].iter_mut().enumerate() {
            let Some(b) = self.next() else { return Err(std::io::ErrorKind::InvalidData.into()) };
            debug_assert!(k < n);
            self.ring[self.at % REACH] = b;
            self.at += 1;
            *o = b;
        }
        self.left -= n;
        self.sum.0 = sum(self.sum.0, &out[..n]);
        if n > 0 && self.left == 0 && self.sum.0 != self.sum.1 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back(text: &[u8], piece: usize) -> usize {
        let mut p = Packer::new();
        text.chunks(piece).for_each(|c| p.write_all(c).unwrap());
        let b = p.finish();
        let mut back = Vec::new();
        Unpacker::new(&b).unwrap().read_to_end(&mut back).unwrap();
        assert!(back == text, "{} bytes in pieces of {piece}", text.len());
        b.len()
    }

    #[test]
    fn what_goes_in_comes_out() {
        let mut n = 5u32;
        let mut dice = |m: usize| {
            n ^= n << 13;
            n ^= n >> 17;
            n ^= n << 5;
            (n >> 4) as usize % m
        };
        for round in 0..300 {
            let len = dice(if round % 10 == 0 { 60_000 } else { 900 });
            let mut text: Vec<u8> = Vec::new();
            while text.len() < len {
                if text.len() > 8 && dice(3) == 0 {
                    let from = dice(text.len());
                    let n = 1 + dice(300);
                    let again: Vec<u8> = text.iter().skip(from).take(n).copied().collect();
                    text.extend(again);
                } else {
                    text.push(dice(if round % 3 == 0 { 256 } else { 4 }) as u8);
                }
            }
            there_and_back(&text, 1 + dice(5000));
        }
        there_and_back(b"", 1);
        assert!(there_and_back(&[b'a'; 50_000], 700) < 2_000);
    }

    #[test]
    fn a_damaged_one_is_noticed_and_never_panics() {
        let mut p = Packer::new();
        let text = "Runa was here, and Runa was there. ".repeat(40);
        p.write_all(text.as_bytes()).unwrap();
        let good = p.finish();
        for k in 0..good.len() {
            for to in [0, 1, 129, 254, 255, good[k] ^ 1] {
                let mut b = good.clone();
                b[k] = to;
                let mut back = Vec::new();
                let ok = Unpacker::new(&b).is_some_and(|mut u| u.read_to_end(&mut back).is_ok());
                assert!(!ok || back == text.as_bytes() || k < HEAD, "byte {k} to {to}");
            }
            let mut back = Vec::new();
            assert!(Unpacker::new(&good[..k]).is_none_or(|mut u| u.read_to_end(&mut back).is_err()));
        }
    }
}
