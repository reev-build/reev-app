use std::collections::VecDeque;

pub const TAIL_LIMIT: usize = 200;
pub const LOG_LINE_MAX: usize = 500;

/// Bounded diagnostic tail (200 lines, 500 chars each), as the original.
#[derive(Debug, Default)]
pub struct Tail {
    lines: VecDeque<String>,
    total: u64,
}

impl Tail {
    pub fn push(&mut self, raw: &str) {
        let mut line: String = raw
            .trim_end_matches(['\r', '\n'])
            .chars()
            .take(LOG_LINE_MAX)
            .collect();
        if raw.chars().count() > LOG_LINE_MAX {
            line.push('…');
        }
        if self.lines.len() >= TAIL_LIMIT {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
        self.total += 1;
    }
    /// Lines pushed after sequence `seq` still held in the ring, plus the new sequence.
    pub fn since(&self, seq: u64) -> (Vec<String>, u64) {
        let held = self.lines.len() as u64;
        let first = self.total - held;
        let skip = seq.saturating_sub(first).min(held) as usize;
        (self.lines.iter().skip(skip).cloned().collect(), self.total)
    }
    pub fn snapshot(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }
    pub fn len(&self) -> usize {
        self.lines.len()
    }
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}
