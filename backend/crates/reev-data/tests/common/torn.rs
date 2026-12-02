//! Helpers that simulate a crash by damaging a copy of a live SQLite database: cut the write-ahead log at
//! arbitrary byte offsets (torn write), append garbage after it, or flip bytes in the main file.
#![allow(dead_code)]
use std::path::{Path, PathBuf};

/// Small deterministic generator (xorshift64*), so failures replay from the seed.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

pub fn wal_path(db: &Path) -> PathBuf {
    let mut s = db.as_os_str().to_owned();
    s.push("-wal");
    PathBuf::from(s)
}

/// Copy the main file and its WAL (never the -shm: SQLite rebuilds it) while the source connection is still open,
/// which is the on-disk state a killed process leaves behind.
pub fn copy_db(src: &Path, dst: &Path) {
    std::fs::copy(src, dst).unwrap();
    let w = wal_path(src);
    if w.exists() {
        std::fs::copy(&w, wal_path(dst)).unwrap();
    }
}

pub fn wal_len(db: &Path) -> u64 {
    std::fs::metadata(wal_path(db)).map(|m| m.len()).unwrap_or(0)
}

/// Cut points: header edges, frame edges (page size 4096: frame = 24 + 4096), odd offsets and eighths of the file.
pub fn cuts(len: u64) -> Vec<u64> {
    let mut v = vec![0, 1, 16, 31, 32, 33, 32 + 23, 32 + 24, 32 + 24 + 100, 32 + 4120 - 1, 32 + 4120, 32 + 4120 + 1];
    for k in 1..8 {
        v.push(len * k / 8);
    }
    v.push(len.saturating_sub(1));
    v.push(len.saturating_sub(17));
    v.push(len);
    v.retain(|c| *c <= len);
    v.sort();
    v.dedup();
    v
}

pub fn truncate_wal(db: &Path, len: u64) {
    let f = std::fs::OpenOptions::new().write(true).open(wal_path(db)).unwrap();
    f.set_len(len).unwrap();
}

/// Append `n` pseudo-random bytes after the WAL (a pre-allocated or torn tail).
pub fn append_garbage(db: &Path, seed: u64, n: usize) {
    use std::io::Write;
    let mut r = Rng(seed | 1);
    let bytes: Vec<u8> = (0..n).map(|_| r.next() as u8).collect();
    let mut f = std::fs::OpenOptions::new().append(true).open(wal_path(db)).unwrap();
    f.write_all(&bytes).unwrap();
}

/// Flip `count` random bytes of the main file, never in the first 100 bytes (the header) unless `header` is set.
pub fn flip_bytes(db: &Path, seed: u64, count: usize, header: bool) {
    let mut b = std::fs::read(db).unwrap();
    if b.is_empty() {
        return;
    }
    let mut r = Rng(seed | 1);
    let lo = if header { 0 } else { 100.min(b.len() as u64 - 1) };
    for _ in 0..count {
        let i = lo + r.below(b.len() as u64 - lo);
        b[i as usize] ^= 1 << (r.below(8) as u8);
    }
    std::fs::write(db, b).unwrap();
}

/// Random text that stresses storage and search: Arabic letters with and without harakat, Arabic-Indic digits,
/// Persian letters, Latin with accents, emoji (astral plane), ZWJ/bidi controls, tabs and newlines.
pub fn random_text(r: &mut Rng, min_chars: usize, max_chars: usize) -> String {
    const ALPHABET: &[&str] = &[
        "ا", "أ", "إ", "آ", "ب", "ت", "ة", "ث", "ج", "ح", "خ", "د", "ر", "س", "ش", "ص", "ع", "غ", "ف", "ق", "ك", "ل", "م", "ن", "ه", "و", "ي", "ى", "ئ", "ؤ", "ء", "پ", "گ", "ک", "ی", "َ", "ُ", "ِ", "ّ", "ْ", "ً", "ـ", "٠", "١", "٢", "٣", "۴", "۵", " ", " ", " ", " ", "a", "B", "é", "ß", "1", "2", "-", ".", "\n", "\t", "😀", "👨‍👩‍👧", "\u{200D}", "\u{200F}", "\u{202B}", "ﷲ", "ﻻ",
    ];
    let n = min_chars + r.below((max_chars - min_chars + 1) as u64) as usize;
    let mut s = String::with_capacity(n * 2);
    for _ in 0..n {
        s.push_str(ALPHABET[r.below(ALPHABET.len() as u64) as usize]);
    }
    s
}

/// Random bytes (binary content, including NULs and invalid UTF-8).
pub fn random_bytes(r: &mut Rng, n: usize) -> Vec<u8> {
    (0..n).map(|_| r.next() as u8).collect()
}
