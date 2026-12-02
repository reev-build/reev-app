use crate::norm::{fold_stream, is_word_char, normalize};
use crate::{FtsIndex, Result};
use rusqlite::types::Value;

#[derive(Debug, Clone)]
pub struct SearchOptions {
    pub session_id: Option<String>,
    pub project: Option<String>,
    pub role: Option<String>,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub limit: usize,
    pub offset: usize,
    /// Treat the last word as a prefix (search-as-you-type). Default true.
    pub prefix_last: bool,
    /// Keep only the best message per session (offset is ignored when set).
    pub best_per_session: bool,
}
impl Default for SearchOptions {
    fn default() -> Self {
        Self { session_id: None, project: None, role: None, since: None, until: None, limit: 20, offset: 0, prefix_last: true, best_per_session: false }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MessageHit {
    pub message_id: String,
    pub session_id: String,
    pub session_title: String,
    pub seq: i64,
    pub role: String,
    pub ts: i64,
    /// Higher is better (negated bm25).
    pub score: f64,
    pub snippet: String,
    /// UTF-16 ranges inside `snippet`.
    pub highlights: Vec<(u32, u32)>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct SessionHit {
    pub session_id: String,
    pub title: String,
    pub project: Option<String>,
    pub updated_at: i64,
    pub score: f64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindMatch {
    pub message_id: String,
    pub seq: i64,
    /// Position in the whole result list (0-based), for next/previous navigation.
    pub index: usize,
    /// UTF-16 range inside the ORIGINAL message text.
    pub start: u32,
    pub end: u32,
}

struct Term {
    words: Vec<String>,
    phrase: bool,
}

/// Split a user query into bare words and "quoted phrases", normalized.
fn parse(q: &str) -> Vec<Term> {
    let mut out = Vec::new();
    let mut rest = q;
    while !rest.is_empty() {
        if let Some(open) = rest.find('"') {
            let (before, after) = rest.split_at(open);
            push_words(before, &mut out);
            let after = &after[1..];
            match after.find('"') {
                Some(close) => {
                    let w = crate::norm::tokens(&after[..close]);
                    if w.len() > 1 {
                        out.push(Term { words: w, phrase: true });
                    } else if let Some(x) = w.into_iter().next() {
                        out.push(Term { words: vec![x], phrase: false });
                    }
                    rest = &after[close + 1..];
                }
                None => {
                    push_words(after, &mut out);
                    break;
                }
            }
        } else {
            push_words(rest, &mut out);
            break;
        }
    }
    out
}
fn push_words(s: &str, out: &mut Vec<Term>) {
    for w in crate::norm::tokens(s) {
        out.push(Term { words: vec![w], phrase: false });
    }
}

fn fts_expr(terms: &[Term], prefix_last: bool) -> Option<String> {
    if terms.is_empty() {
        return None;
    }
    let n = terms.len();
    let parts: Vec<String> = terms
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let body = t.words.join(" ");
            let star = prefix_last && i + 1 == n && !t.phrase;
            format!("\"{}\"{}", body, if star { " *" } else { "" })
        })
        .collect();
    // FTS5 syntax for prefix is `"abc" *`
    Some(parts.join(" "))
}

fn match_targets(terms: &[Term], prefix_last: bool) -> Vec<(String, bool)> {
    let n = terms.len();
    let mut v = Vec::new();
    for (i, t) in terms.iter().enumerate() {
        for w in &t.words {
            v.push((w.clone(), prefix_last && i + 1 == n && !t.phrase));
        }
    }
    v
}

/// Word spans (char indices) of `chars` with their normalized form.
fn word_spans(chars: &[char]) -> Vec<(usize, usize, String)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if is_word_char(chars[i]) {
            let s = i;
            while i < chars.len() && is_word_char(chars[i]) {
                i += 1;
            }
            let n = normalize(&chars[s..i].iter().collect::<String>());
            if !n.is_empty() {
                v.push((s, i, n));
            }
        } else {
            i += 1;
        }
    }
    v
}
fn utf16_len(c: &[char]) -> u32 {
    c.iter().map(|c| c.len_utf16() as u32).sum()
}

fn snippet(text: &str, targets: &[(String, bool)]) -> (String, Vec<(u32, u32)>) {
    let chars: Vec<char> = text.chars().collect();
    let spans = word_spans(&chars);
    let hit = |w: &str| targets.iter().any(|(t, p)| w == t || (*p && w.starts_with(t.as_str())));
    let first = spans.iter().find(|(_, _, w)| hit(w)).map(|(s, _, _)| *s);
    let (mut b, mut e) = match first {
        Some(s) => (s.saturating_sub(40), (s + 100).min(chars.len())),
        None => (0, 140.min(chars.len())),
    };
    while b > 0 && b < chars.len() && is_word_char(chars[b - 1]) && is_word_char(chars[b]) {
        b += 1;
    }
    while e < chars.len() && e > b && is_word_char(chars[e - 1]) && is_word_char(chars[e]) {
        e -= 1;
    }
    let mut out = String::new();
    let lead: u32 = if b > 0 { out.push('…'); 1 } else { 0 };
    out.extend(&chars[b..e]);
    if e < chars.len() {
        out.push('…');
    }
    let mut hl = Vec::new();
    for (s, t, w) in &spans {
        if *s >= b && *t <= e && hit(w) {
            hl.push((lead + utf16_len(&chars[b..*s]), lead + utf16_len(&chars[b..*t])));
        }
    }
    (out, hl)
}

impl FtsIndex {
    /// Global or per-session ranked search. Empty or punctuation-only queries return nothing.
    pub fn search(&self, query: &str, o: &SearchOptions) -> Result<Vec<MessageHit>> {
        let terms = parse(query);
        let Some(expr) = fts_expr(&terms, o.prefix_last) else { return Ok(vec![]) };
        let targets = match_targets(&terms, o.prefix_last);
        let mut sql = String::from(
            "SELECT m.message_id, m.session_id, s.title, m.seq, m.role, m.ts, m.text, bm25(msg_fts)
             FROM msg_fts JOIN messages m ON m.id = msg_fts.rowid JOIN sessions s ON s.session_id = m.session_id
             WHERE msg_fts MATCH ?",
        );
        let mut args: Vec<Value> = vec![Value::Text(expr)];
        if let Some(v) = &o.session_id { sql += " AND m.session_id = ?"; args.push(Value::Text(v.clone())); }
        if let Some(v) = &o.project { sql += " AND s.project = ?"; args.push(Value::Text(v.clone())); }
        if let Some(v) = &o.role { sql += " AND m.role = ?"; args.push(Value::Text(v.clone())); }
        if let Some(v) = o.since { sql += " AND m.ts >= ?"; args.push(Value::Integer(v)); }
        if let Some(v) = o.until { sql += " AND m.ts <= ?"; args.push(Value::Integer(v)); }
        sql += " ORDER BY bm25(msg_fts), m.ts DESC, m.id LIMIT ? OFFSET ?";
        let (lim, off) = if o.best_per_session { (2000usize, 0usize) } else { (o.limit, o.offset) };
        args.push(Value::Integer(lim as i64));
        args.push(Value::Integer(off as i64));
        let mut st = self.db.prepare(&sql)?;
        let rows = st.query_map(rusqlite::params_from_iter(args), |r| {
            Ok((
                r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?, r.get::<_, i64>(5)?, r.get::<_, String>(6)?, r.get::<_, f64>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for r in rows {
            let (message_id, session_id, session_title, seq, role, ts, text, bm) = r?;
            if o.best_per_session && !seen.insert(session_id.clone()) {
                continue;
            }
            let (snippet, highlights) = snippet(&text, &targets);
            out.push(MessageHit { message_id, session_id, session_title, seq, role, ts, score: -bm, snippet, highlights });
            if o.best_per_session && out.len() >= o.limit {
                break;
            }
        }
        Ok(out)
    }

    /// Session title search (for a global "find session" box).
    pub fn search_sessions(&self, query: &str, limit: usize) -> Result<Vec<SessionHit>> {
        let terms = parse(query);
        let Some(expr) = fts_expr(&terms, true) else { return Ok(vec![]) };
        let mut st = self.db.prepare(
            "SELECT s.session_id, s.title, s.project, s.updated_at, bm25(session_fts)
             FROM session_fts JOIN sessions s ON s.rowid = session_fts.rowid
             WHERE session_fts MATCH ?1 ORDER BY bm25(session_fts), s.updated_at DESC LIMIT ?2",
        )?;
        let rows = st.query_map(rusqlite::params![expr, limit as i64], |r| {
            Ok(SessionHit { session_id: r.get(0)?, title: r.get(1)?, project: r.get(2)?, updated_at: r.get(3)?, score: -r.get::<_, f64>(4)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Find-in-conversation: every case/diacritic-insensitive substring match in the session, in
    /// message order, with UTF-16 ranges into the original text. Substring, not word, semantics
    /// (typing "سلا" finds "سلام"). Latin diacritics are not folded here. `max` caps the result.
    pub fn find_in_session(&self, session_id: &str, query: &str, max: usize) -> Result<Vec<FindMatch>> {
        let q: Vec<char> = normalize(query.trim()).chars().collect();
        if q.is_empty() {
            return Ok(vec![]);
        }
        let mut st = self.db.prepare("SELECT message_id, seq, text FROM messages WHERE session_id=?1 ORDER BY seq, id")?;
        let rows = st.query_map([session_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?;
        let mut out = Vec::new();
        'outer: for r in rows {
            let (message_id, seq, text) = r?;
            let f = fold_stream(&text);
            let mut i = 0;
            while i + q.len() <= f.chars.len() {
                if f.chars[i..i + q.len()] == q[..] {
                    out.push(FindMatch { message_id: message_id.clone(), seq, index: out.len(), start: f.src[i].0, end: f.src[i + q.len() - 1].1 });
                    if out.len() >= max {
                        break 'outer;
                    }
                    i += q.len();
                } else {
                    i += 1;
                }
            }
        }
        Ok(out)
    }
}
