//! Offset ring buffer for the `terminal` channel (terminal-gaps item 1) and the
//! platform-aware shell candidate list (item 6).
//!
//! The ring stores raw PTY bytes with monotonic byte offsets: every byte ever
//! written has an offset that never moves, so clients can `subscribe
//! {id, fromOffset}` and resume after a disconnect without gaps or duplicates.
//! The buffer is bounded; when it overflows, the oldest bytes are dropped and
//! `base` advances. Reads are non-destructive.

use std::collections::VecDeque;

/// Byte-offset ring buffer. Offsets are monotonic across the lifetime of a
/// terminal: `base()` is the offset of the oldest retained byte,
/// `next_offset()` is the offset the next appended byte will get.
pub struct Ring {
    buf: VecDeque<u8>,
    base: u64,
    cap: usize,
}

impl Ring {
    pub fn new(cap: usize) -> Self {
        Self {
            buf: VecDeque::new(),
            base: 0,
            cap: cap.max(1),
        }
    }

    /// Offset of the oldest retained byte.
    pub fn base(&self) -> u64 {
        self.base
    }

    /// Offset the next appended byte will receive (== base + retained len).
    pub fn next_offset(&self) -> u64 {
        self.base + self.buf.len() as u64
    }

    pub fn retained(&self) -> usize {
        self.buf.len()
    }

    pub fn cap(&self) -> usize {
        self.cap
    }

    /// Append bytes, returning the offset of the first appended byte.
    /// Drops oldest bytes when over capacity.
    pub fn append(&mut self, data: &[u8]) -> u64 {
        let start = self.next_offset();
        self.buf.extend(data);
        self.enforce_cap();
        start
    }

    /// Shrink the capacity (used when a process exits: keep only a tail).
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap.max(1);
        self.enforce_cap();
    }

    fn enforce_cap(&mut self) {
        while self.buf.len() > self.cap {
            self.buf.pop_front();
            self.base += 1;
        }
    }

    /// Non-destructive read from `offset`, clamped into the retained range.
    /// Returns `(start_offset, bytes)` where `start_offset` is the actual
    /// offset of the first returned byte (`max(offset, base)`).
    /// Newest retained bytes, capped at `max` (startup-failure diagnostics).
    pub fn tail(&self, max: usize) -> Vec<u8> {
        let (_, data) = self.read_from(self.base());
        let start = data.len().saturating_sub(max);
        data[start..].to_vec()
    }

    pub fn read_from(&self, offset: u64) -> (u64, Vec<u8>) {
        let start = offset.max(self.base).min(self.next_offset());
        let skip = (start - self.base) as usize;
        let mut out = Vec::with_capacity(self.buf.len() - skip);
        let (a, b) = self.buf.as_slices();
        if skip < a.len() {
            out.extend_from_slice(&a[skip..]);
            out.extend_from_slice(b);
        } else {
            out.extend_from_slice(&b[skip - a.len()..]);
        }
        (start, out)
    }
}

/// Shell candidate list, in order (terminal-gaps item 6).
///
/// Android enforces W^X: no exec from app data, so the system shell
/// `/system/bin/sh` is tried first there; a busybox/toybox toolchain ships via
/// jniLibs and augments PATH, it is not the entry shell. Product position:
/// the remote hub is the primary terminal; the on-device terminal is basic.
pub fn shell_candidates(android: bool, shell_env: Option<&str>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if android {
        v.push("/system/bin/sh".to_string());
    }
    if let Some(s) = shell_env {
        if !s.is_empty() {
            v.push(s.to_string());
        }
    }
    if android {
        v.push("/system/bin/toybox sh".to_string());
        v.push("/bin/sh".to_string());
    } else {
        v.push("/bin/zsh".to_string());
        v.push("/bin/bash".to_string());
        v.push("/bin/sh".to_string());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_are_monotonic_and_reads_clamp() {
        let mut r = Ring::new(8);
        assert_eq!(r.append(b"abcd"), 0);
        assert_eq!(r.append(b"ef"), 4);
        assert_eq!(r.next_offset(), 6);
        let (start, bytes) = r.read_from(2);
        assert_eq!(start, 2);
        assert_eq!(bytes, b"cdef");
        // Reading before base clamps to base; reading past the end is empty.
        let (start, bytes) = r.read_from(0);
        assert_eq!(start, 0);
        assert_eq!(bytes, b"abcdef");
        let (start, bytes) = r.read_from(99);
        assert_eq!(start, 6);
        assert!(bytes.is_empty());
    }

    #[test]
    fn overflow_drops_oldest_and_advances_base() {
        let mut r = Ring::new(4);
        r.append(b"abcdef");
        assert_eq!(r.base(), 2);
        assert_eq!(r.retained(), 4);
        let (start, bytes) = r.read_from(0);
        assert_eq!(start, 2);
        assert_eq!(bytes, b"cdef");
        // Non-destructive: same read twice.
        let (start2, bytes2) = r.read_from(2);
        assert_eq!((start2, bytes2), (start, bytes));
    }

    #[test]
    fn set_cap_keeps_tail() {
        let mut r = Ring::new(16);
        r.append(b"0123456789");
        r.set_cap(4);
        assert_eq!(r.base(), 6);
        let (_, bytes) = r.read_from(0);
        assert_eq!(bytes, b"6789");
        // Appending after shrink keeps the new cap.
        r.append(b"ab");
        assert_eq!(r.retained(), 4);
        let (_, bytes) = r.read_from(0);
        assert_eq!(bytes, b"89ab");
    }

    #[test]
    fn shell_candidates_platform_order() {
        let unix = shell_candidates(false, Some("/usr/bin/fish"));
        assert_eq!(
            unix,
            vec!["/usr/bin/fish", "/bin/zsh", "/bin/bash", "/bin/sh"]
        );
        // Android: W^X blocks exec from app data, so the system shell leads.
        let android = shell_candidates(true, Some("/data/app/sh"));
        assert_eq!(android[0], "/system/bin/sh");
        assert!(android.contains(&"/bin/sh".to_string()));
        let android_no_env = shell_candidates(true, None);
        assert_eq!(android_no_env[0], "/system/bin/sh");
    }
}
