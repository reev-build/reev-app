use crate::norm::{fold_stream, is_word_char, normalize, normalize_with, strip_clitics, tokens_with, NormOptions};
use crate::{FtsIndex, Result};
use rusqlite::types::Value;

/// Options for [`FtsIndex::search`]. `SearchOptions::default()` gives 20 results, relevance order, prefix match on the last word.
#[derive(Debug, Clone)]
pub struct SearchOptions {
    /// Only messages of this session.
    pub session_id: Option<String>,
    /// Only messages of sessions in this project.
    pub project: Option<String>,
    /// Only messages with this role.
    pub role: Option<String>,
    /// Only messages at or after this time (epoch ms).
    pub since: Option<i64>,
    /// Only messages at or before this time (epoch ms).
    pub until: Option<i64>,
    /// Maximum hits.
    pub limit: usize,
    /// Hits to skip.
    pub offset: usize,
    /// Treat the last word as a prefix (search-as-you-type). Default true.
    pub prefix_last: bool,
    /// Keep only the best message per session (offset is ignored when set).
    pub best_per_session: bool,
    /// Result order. `Relevance` (default) is exact bm25 over every match. `Recent` returns the newest matches
    /// first and stops after `limit`, so it costs the same for a stopword as for a rare word.
    pub rank: Rank,
    /// Only with `Rank::Relevance`: rank just the newest `n` matches of the FTS query (bounds the work for
    /// stopword-like queries). Filters (session, role, time) are applied after the cap. None = no cap.
    pub scan_cap: Option<usize>,
}

/// Result ordering for [`FtsIndex::search`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rank {
    /// bm25 relevance, ties by newest timestamp. Exact; cost grows with the number of matches.
    #[default]
    Relevance,
    /// Newest index entries first (insertion order of the index, which follows message arrival). Early stop.
    Recent,
}
impl Default for SearchOptions {
    fn default() -> Self {
        Self { session_id: None, project: None, role: None, since: None, until: None, limit: 20, offset: 0, prefix_last: true, best_per_session: false, rank: Rank::Relevance, scan_cap: None }
    }
}

/// A message hit.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageHit {
    /// Message id.
    pub message_id: String,
    /// Owning session id.
    pub session_id: String,
    /// Title of the owning session.
    pub session_title: String,
    /// Order within the session.
    pub seq: i64,
    /// Message role.
    pub role: String,
    /// Message time (epoch ms).
    pub ts: i64,
    /// Higher is better (negated bm25).
    pub score: f64,
    /// Text excerpt around the match.
    pub snippet: String,
    /// UTF-16 ranges inside `snippet`.
    pub highlights: Vec<(u32, u32)>,
    /// Per-term evidence for why this hit ranked here.
    pub explain: Explain,
}
/// Why one hit ranked where it did. Built from the same tokenization pass that produces the snippet, so
/// explaining a result costs no extra query and no second scan of the message text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Explain {
    /// One entry per query term, in query order, with its occurrences in this message.
    pub terms: Vec<TermEvidence>,
    /// The owning session's title also matches the query.
    pub in_title: bool,
}
/// One query term and where it was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermEvidence {
    /// The term as the index sees it (normalized, phrases joined by a space).
    pub term: String,
    /// Occurrences in the message text.
    pub count: u32,
    /// Matched as a prefix of a word (the last term of a search-as-you-type query).
    pub prefix: bool,
    /// Occurrences in the owning session's title.
    pub in_title: u32,
}

/// A session whose title matched.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionHit {
    /// Session id.
    pub session_id: String,
    /// Session title.
    pub title: String,
    /// Project, if any.
    pub project: Option<String>,
    /// Last update time (epoch ms).
    pub updated_at: i64,
    /// Higher is better.
    pub score: f64,
}
/// One match of find-in-conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindMatch {
    /// Message id.
    pub message_id: String,
    /// Order of the message within the session.
    pub seq: i64,
    /// Position in the whole result list (0-based), for next/previous navigation.
    pub index: usize,
    /// UTF-16 range inside the ORIGINAL message text.
    pub start: u32,
    /// End of the range (UTF-16 offset, exclusive).
    pub end: u32,
}

struct Term {
    words: Vec<String>,
    phrase: bool,
}

/// Split a user query into bare words and "quoted phrases", normalized with the index options.
fn parse(q: &str, o: &NormOptions) -> Vec<Term> {
    let mut out = Vec::new();
    let mut rest = q;
    while !rest.is_empty() {
        if let Some(open) = rest.find('"') {
            let (before, after) = rest.split_at(open);
            push_words(before, &mut out, o);
            let after = &after[1..];
            match after.find('"') {
                Some(close) => {
                    let w = tokens_with(&after[..close], o);
                    // A quoted run is exact at any length. One word in quotes is still a phrase, so it is
                    // matched whole and can never be the prefix term: quoting a word to force an exact
                    // match is what people expect from a search box, and a quoted term that also matched
                    // "payments" would be the one case where quoting changed nothing at all.
                    if !w.is_empty() {
                        out.push(Term { words: w, phrase: true });
                    }
                    rest = &after[close + 1..];
                }
                None => {
                    push_words(after, &mut out, o);
                    break;
                }
            }
        } else {
            push_words(rest, &mut out, o);
            break;
        }
    }
    out
}
/// A query the person wrapped in quotes means the same thing here as in the search box: search for the text
/// inside. Stripped only when the whole query is one quoted run, so a stray quote in the middle stays
/// literal rather than being silently dropped.
fn strip_outer_quotes(q: &str) -> &str {
    let t = q.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        let inner = &t[1..t.len() - 1];
        if !inner.contains('"') {
            return inner;
        }
    }
    t
}

fn push_words(s: &str, out: &mut Vec<Term>, o: &NormOptions) {
    for w in tokens_with(s, o) {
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

/// `(word, is_prefix, term index)` for every word of the query, in query order.
fn match_targets(terms: &[Term], prefix_last: bool) -> Vec<(String, bool, usize)> {
    let n = terms.len();
    let mut v = Vec::new();
    for (i, t) in terms.iter().enumerate() {
        for w in &t.words {
            v.push((w.clone(), prefix_last && i + 1 == n && !t.phrase, i));
        }
    }
    v
}

/// Word spans (char indices) of `chars` with their normalized form.
fn word_spans(chars: &[char], o: &NormOptions) -> Vec<(usize, usize, String)> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if is_word_char(chars[i]) {
            let s = i;
            while i < chars.len() && is_word_char(chars[i]) {
                i += 1;
            }
            let n = normalize_with(&chars[s..i].iter().collect::<String>(), o);
            if !n.is_empty() {
                let n = if o.strip_clitics { strip_clitics(&n).to_string() } else { n };
                if !n.is_empty() {
                    v.push((s, i, n));
                }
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

/// Whether each query term was matched as a prefix, folded up from the per-word targets.
fn prefix_flags(targets: &[(String, bool, usize)], terms: &[Term]) -> Vec<bool> {
    let mut prefix = vec![false; terms.len()];
    for (_, p, ti) in targets {
        if *ti < terms.len() {
            prefix[*ti] |= *p;
        }
    }
    prefix
}

/// Occurrences of one term in `spans`, counted the way the term was matched: a word once per word that
/// matches it (or starts with it, when it is the prefix term), a phrase once per consecutive run of its
/// words. Counting a phrase by summing its words would report three occurrences of a phrase that appears
/// once, which is not a number a reader can check.
fn count_term(term: &Term, spans: &[(usize, usize, String)], prefix: bool) -> u32 {
    if term.phrase {
        let k = term.words.len();
        if k == 0 || spans.len() < k {
            return 0;
        }
        return spans
            .windows(k)
            .filter(|w| w.iter().zip(&term.words).all(|((_, _, s), t)| s == t))
            .count() as u32;
    }
    let t = term.words.first().map(String::as_str).unwrap_or("");
    spans
        .iter()
        .filter(|(_, _, w)| w.as_str() == t || (prefix && w.starts_with(t)))
        .count() as u32
}

/// The excerpt, its highlight ranges, and the occurrence count of every query term in the WHOLE text
/// (not just the excerpt), counted over the word spans already built here for the highlights.
fn snippet(text: &str, targets: &[(String, bool, usize)], terms: &[Term], o: &NormOptions) -> (String, Vec<(u32, u32)>, Vec<u32>) {
    let chars: Vec<char> = text.chars().collect();
    let spans = word_spans(&chars, o);
    let prefix = prefix_flags(targets, terms);
    let counts: Vec<u32> = terms.iter().enumerate().map(|(i, t)| count_term(t, &spans, prefix[i])).collect();
    let hit = |w: &str| targets.iter().any(|(t, p, _)| w == t || (*p && w.starts_with(t.as_str())));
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
    (out, hl, counts)
}

/// Fold the per-term counts and the title into evidence. Counts are what a reader can check by
/// eye ("this word appears three times"), which is the point: the number is the evidence, not a claim
/// about how the index scored the row.
fn explain(targets: &[(String, bool, usize)], counts: &[u32], terms: &[Term], title: &str, o: &NormOptions) -> Explain {
    let tchars: Vec<char> = title.chars().collect();
    let tspans = word_spans(&tchars, o);
    let prefix = prefix_flags(targets, terms);
    let ev: Vec<TermEvidence> = terms
        .iter()
        .enumerate()
        .map(|(i, t)| TermEvidence {
            term: t.words.join(" "),
            count: counts.get(i).copied().unwrap_or(0),
            prefix: prefix[i],
            in_title: count_term(t, &tspans, prefix[i]),
        })
        .collect();
    Explain { in_title: ev.iter().any(|t| t.in_title > 0), terms: ev }
}

impl FtsIndex {
    /// Global or per-session ranked search. Empty or punctuation-only queries return nothing.
    pub fn search(&self, query: &str, o: &SearchOptions) -> Result<Vec<MessageHit>> {
        let terms = parse(query, &self.opts);
        let Some(expr) = fts_expr(&terms, o.prefix_last) else { return Ok(vec![]) };
        let targets = match_targets(&terms, o.prefix_last);
        let capped = o.rank == Rank::Relevance && o.scan_cap.is_some();
        let mut args: Vec<Value> = vec![];
        let mut sql = if capped {
            // rank only the newest `cap` FTS matches: the subquery walks the index by rowid DESC and stops at the cap
            args.push(Value::Text(expr));
            args.push(Value::Integer(o.scan_cap.unwrap_or(0).max(1) as i64));
            String::from(
                "SELECT m.message_id, m.session_id, s.title, m.seq, m.role, m.ts, m.text, f.r
                 FROM (SELECT rowid AS rid, bm25(msg_fts) AS r FROM msg_fts WHERE msg_fts MATCH ? ORDER BY rowid DESC LIMIT ?) f
                 JOIN messages m ON m.id = f.rid JOIN sessions s ON s.session_id = m.session_id
                 WHERE 1=1",
            )
        } else {
            args.push(Value::Text(expr));
            String::from(
                "SELECT m.message_id, m.session_id, s.title, m.seq, m.role, m.ts, m.text, bm25(msg_fts)
                 FROM msg_fts JOIN messages m ON m.id = msg_fts.rowid JOIN sessions s ON s.session_id = m.session_id
                 WHERE msg_fts MATCH ?",
            )
        };
        if let Some(v) = &o.session_id { sql += " AND m.session_id = ?"; args.push(Value::Text(v.clone())); }
        if let Some(v) = &o.project { sql += " AND s.project = ?"; args.push(Value::Text(v.clone())); }
        if let Some(v) = &o.role { sql += " AND m.role = ?"; args.push(Value::Text(v.clone())); }
        if let Some(v) = o.since { sql += " AND m.ts >= ?"; args.push(Value::Integer(v)); }
        if let Some(v) = o.until { sql += " AND m.ts <= ?"; args.push(Value::Integer(v)); }
        sql += match (o.rank, capped) {
            (Rank::Recent, _) => " ORDER BY msg_fts.rowid DESC LIMIT ? OFFSET ?",
            (_, true) => " ORDER BY f.r, m.ts DESC, m.id LIMIT ? OFFSET ?",
            _ => " ORDER BY bm25(msg_fts), m.ts DESC, m.id LIMIT ? OFFSET ?",
        };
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
            let (snippet, highlights, counts) = snippet(&text, &targets, &terms, &self.opts);
            let ev = explain(&targets, &counts, &terms, &session_title, &self.opts);
            out.push(MessageHit { message_id, session_id, session_title, seq, role, ts, score: -bm, snippet, highlights, explain: ev });
            if o.best_per_session && out.len() >= o.limit {
                break;
            }
        }
        Ok(out)
    }

    /// How many messages match `query`, counting at most `cap + 1` (cheap even for a stopword).
    pub fn match_count_upto(&self, query: &str, prefix_last: bool, cap: usize) -> Result<usize> {
        let Some(expr) = fts_expr(&parse(query, &self.opts), prefix_last) else { return Ok(0) };
        Ok(self.db.query_row("SELECT count(*) FROM (SELECT 1 FROM msg_fts WHERE msg_fts MATCH ?1 LIMIT ?2)", rusqlite::params![expr, cap as i64 + 1], |r| r.get::<_, i64>(0))? as usize)
    }

    /// Exact relevance when the query matches at most `cap` messages, otherwise newest-first with early stop.
    /// Returns the hits and `true` when it fell back to `Rank::Recent` (show "showing recent matches").
    pub fn search_adaptive(&self, query: &str, o: &SearchOptions, cap: usize) -> Result<(Vec<MessageHit>, bool)> {
        if o.rank == Rank::Relevance && self.match_count_upto(query, o.prefix_last, cap)? > cap {
            let r = SearchOptions { rank: Rank::Recent, scan_cap: None, ..o.clone() };
            return Ok((self.search(query, &r)?, true));
        }
        Ok((self.search(query, o)?, false))
    }

    /// Session title search (for a global "find session" box).
    pub fn search_sessions(&self, query: &str, limit: usize) -> Result<Vec<SessionHit>> {
        let terms = parse(query, &self.opts);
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
    /// (typing "سلا" finds "سلام"). Latin diacritics are not folded here. `max` caps the result. A fully
    /// quoted query searches for the text inside, so quoting a word does not search for quote characters
    /// and quietly find nothing.
    pub fn find_in_session(&self, session_id: &str, query: &str, max: usize) -> Result<Vec<FindMatch>> {
        let q: Vec<char> = normalize(strip_outer_quotes(query)).chars().collect();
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

/// Budgeted history retrieval: what a sync/restore flow sends instead of a
/// full transcript replay.
#[derive(Debug, Clone, PartialEq)]
pub struct RetrieveReport {
    /// Hits in rank order, trimmed to the byte budget.
    pub hits: Vec<MessageHit>,
    /// Total bytes the hits would occupy on the wire: snippet plus a fixed
    /// per-hit envelope (id, session, role, ts as JSON).
    pub bytes: u64,
    /// Hits the search returned before the budget cut.
    pub scanned: usize,
}

/// Estimated JSON envelope size per hit (message_id, session_id, role, ts).
pub const RETRIEVE_HIT_OVERHEAD: u64 = 80;

impl FtsIndex {
    /// FTS-backed history retrieval: run `search`, then pack hits in rank
    /// order until their snippets would exceed `max_bytes` on the wire. The
    /// caller sends `report.hits` instead of replaying the whole transcript.
    pub fn retrieve(&self, query: &str, o: &SearchOptions, max_bytes: u64) -> Result<RetrieveReport> {
        let hits = self.search(query, o)?;
        let scanned = hits.len();
        let mut out = Vec::new();
        let mut bytes = 0u64;
        for h in hits {
            let cost = h.snippet.len() as u64 + RETRIEVE_HIT_OVERHEAD;
            if !out.is_empty() && bytes + cost > max_bytes {
                break;
            }
            bytes += cost;
            out.push(h);
        }
        Ok(RetrieveReport { hits: out, bytes, scanned })
    }
}

/// What the engine asks for when building compact context from history.
#[derive(Debug, Clone)]
pub struct HistoryContextRequest {
    /// Latest user turn text; used as the retrieval query. Empty = recency tail only.
    pub query: String,
    /// Total byte budget for the returned block. The recency tail takes at
    /// most half; retrieval gets the rest.
    pub max_bytes: u64,
    /// Session to draw the recency tail from (usually the active one). None =
    /// the most recent messages across all sessions.
    pub session_id: Option<String>,
    /// How many recent messages the tail holds (before the budget cut).
    pub recent: usize,
}

/// The built context block plus what went into it.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryContext {
    /// Engine-ready block: `## Recent` (oldest first), then `## Related
    /// history` (rank order). A message in both appears once, under Recent.
    pub text: String,
    /// `text.len()`.
    pub bytes: u64,
    /// Tail messages included.
    pub recent_included: usize,
    /// Retrieved hits included.
    pub hits_included: usize,
    /// Hits the search returned before budget/dedupe cuts.
    pub hits_scanned: usize,
    /// Message ids included, tail first then hits, in render order. Lets the
    /// caller dedupe against context it already holds.
    pub included_ids: Vec<String>,
}

impl FtsIndex {
    /// Build compact context from history for the engine: a recency tail plus
    /// FTS-retrieved older messages, deduped, within `req.max_bytes`.
    /// Read-only. Format is stable: one `[session #seq role] text` line per
    /// message under `## Recent` / `## Related history` headings.
    pub fn build_history_context(&self, req: &HistoryContextRequest) -> Result<HistoryContext> {
        let mut text = String::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut ids: Vec<String> = Vec::new();
        let mut recent_included = 0usize;

        // 1. recency tail, at most half the budget, oldest first
        let tail_budget = req.max_bytes / 2;
        let sql = "SELECT m.message_id, m.session_id, s.title, m.seq, m.role, m.text FROM messages m JOIN sessions s ON s.session_id=m.session_id WHERE (?1 IS NULL OR m.session_id=?1) ORDER BY m.ts DESC, m.seq DESC LIMIT ?2";
        let mut st = self.db.prepare(sql)?;
        let tail: Vec<(String, String, String, i64, String, String)> = st
            .query_map(rusqlite::params![req.session_id.as_deref(), req.recent as i64], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        // tail comes newest-first; keep the newest that fit, then flip to oldest-first for reading
        let mut kept: Vec<(String, String)> = vec![];
        let mut tail_bytes = 0u64;
        for (mid, _sid, title, seq, role, body) in tail {
            let line = format!("[{title} #{seq} {role}] {body}\n");
            if !kept.is_empty() && tail_bytes + line.len() as u64 > tail_budget {
                break;
            }
            tail_bytes += line.len() as u64;
            kept.push((mid.clone(), line));
            seen.insert(mid);
            recent_included += 1;
        }
        kept.reverse();
        let mut tail_lines = String::new();
        for (mid, line) in kept {
            tail_lines.push_str(&line);
            ids.push(mid);
        }
        if !tail_lines.is_empty() {
            text.push_str("## Recent\n");
            text.push_str(&tail_lines);
        }

        // 2. retrieval over the rest of the budget, deduped against the tail
        let mut hits_included = 0usize;
        let mut hits_scanned = 0usize;
        let rest = req.max_bytes.saturating_sub(text.len() as u64);
        if !req.query.trim().is_empty() && rest > 0 {
            let o = SearchOptions { limit: 64, prefix_last: false, rank: Rank::Relevance, scan_cap: Some(2000), ..SearchOptions::default() };
            let rep = self.retrieve(&req.query, &o, rest.saturating_sub("## Related history\n".len() as u64))?;
            hits_scanned = rep.scanned;
            let mut lines = String::new();
            for h in rep.hits {
                if seen.contains(&h.message_id) {
                    continue;
                }
                let line = format!("[{} #{} {}] {}\n", h.session_title, h.seq, h.role, h.snippet);
                if hits_included > 0 && (text.len() + lines.len() + line.len()) as u64 > req.max_bytes {
                    break;
                }
                lines.push_str(&line);
                ids.push(h.message_id.clone());
                seen.insert(h.message_id);
                hits_included += 1;
            }
            if !lines.is_empty() {
                text.push_str("## Related history\n");
                text.push_str(&lines);
            }
        }

        let bytes = text.len() as u64;
        Ok(HistoryContext { text, bytes, recent_included, hits_included, hits_scanned, included_ids: ids })
    }
}
