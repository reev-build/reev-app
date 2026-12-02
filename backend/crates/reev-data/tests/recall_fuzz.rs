//! Property/fuzz pass over the recall store: random op sequences (put / get /
//! get_by_id / delete_session) against an exact LRU oracle, with crash points
//! (the store is leaked without Drop, then reopened via open_recovering).
use reev_data::recall::{RecallLimits, RecallStore};
use std::collections::HashMap;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

const PIECES: &[&str] = &["كلمة", "نص", "token", "x1", "🙂", "👨‍👩‍👧", "\u{200F}", "\u{200E}", "\"", "\n", " مَكْتَب "];

fn random_text(r: &mut Rng) -> String {
    let n = r.below(30);
    let mut s = String::new();
    for _ in 0..n {
        s.push_str(PIECES[r.below(PIECES.len())]);
    }
    s
}

/// Exact model of the store: (body, last_used) per key, global tick =
/// max(last_used)+1, evict lowest last_used until within limits.
struct Oracle {
    map: HashMap<(String, String), (String, i64)>,
    limits: RecallLimits,
}
impl Oracle {
    fn tick(&self) -> i64 {
        self.map.values().map(|(_, t)| *t).max().unwrap_or(0) + 1
    }
    fn put(&mut self, sid: &str, id: &str, text: &str) -> bool {
        if text.len() as u64 > self.limits.max_bytes {
            return false;
        }
        let t = self.tick();
        self.map.insert((sid.into(), id.into()), (text.into(), t));
        loop {
            let n = self.map.len();
            let total: u64 = self.map.values().map(|(b, _)| b.len() as u64).sum();
            if n <= self.limits.max_entries && total <= self.limits.max_bytes {
                break;
            }
            if let Some(k) = self.map.iter().min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone()) {
                self.map.remove(&k);
            } else {
                break;
            }
        }
        true
    }
    fn get(&mut self, sid: &str, id: &str) -> Option<String> {
        let t = self.tick();
        let e = self.map.get_mut(&(sid.into(), id.into()))?;
        e.1 = t;
        Some(e.0.clone())
    }
    fn get_by_id(&mut self, id: &str) -> Option<String> {
        let k = self.map.iter().filter(|((_, i), _)| i == id).max_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone())?;
        self.get(&k.0, &k.1)
    }
    fn delete_session(&mut self, sid: &str) -> usize {
        let keys: Vec<_> = self.map.keys().filter(|(s, _)| s == sid).cloned().collect();
        let n = keys.len();
        for k in keys {
            self.map.remove(&k);
        }
        n
    }
}

#[test]
fn random_ops_with_crash_points_match_oracle() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("recall.sqlite");
    let limits = RecallLimits { max_entries: 50, max_bytes: 16 << 10 };
    let mut store = RecallStore::open(&path, limits).unwrap();
    let mut oracle = Oracle { map: HashMap::new(), limits };
    let mut r = Rng(0xCAFEF00D);
    let mut crashes = 0;

    for step in 0..1200 {
        match r.below(10) {
            0..=4 => {
                let sid = format!("s{}", r.below(8));
                let id = format!("id{}", r.below(120));
                let text = random_text(&mut r);
                let out = store.put(&sid, &id, &text).unwrap();
                let want = oracle.put(&sid, &id, &text);
                assert_eq!(out.stored, want, "step {step}: stored mismatch");
            }
            5..=6 => {
                let sid = format!("s{}", r.below(8));
                let id = format!("id{}", r.below(120));
                assert_eq!(store.get(&sid, &id).unwrap(), oracle.get(&sid, &id), "step {step}: get");
            }
            7 => {
                let id = format!("id{}", r.below(120));
                assert_eq!(store.get_by_id(&id).unwrap(), oracle.get_by_id(&id), "step {step}: get_by_id");
            }
            8 => {
                let sid = format!("s{}", r.below(8));
                assert_eq!(store.delete_session(&sid).unwrap(), oracle.delete_session(&sid), "step {step}: delete_session");
            }
            _ => {
                // crash point: leak the store (no Drop, no clean close), then
                // reopen with recovery. WAL replay must make this transparent.
                std::mem::forget(store);
                let (s, recovered) = RecallStore::open_recovering(&path, limits).unwrap();
                assert!(!recovered, "step {step}: unclean close must not count as damage");
                s.quick_check().unwrap();
                store = s;
                crashes += 1;
                // durability spot check: a recently touched entry survives
                if let Some(((sid, id), (body, _))) = oracle.map.iter().max_by_key(|(_, (_, t))| *t).map(|(k, v)| (k.clone(), v.clone())) {
                    assert_eq!(store.get(&sid, &id).unwrap(), Some(body), "step {step}: entry lost across crash");
                    oracle.get(&sid, &id);
                }
            }
        }
        let (n, b) = store.usage().unwrap();
        assert!(n <= limits.max_entries && b <= limits.max_bytes, "step {step}: limits exceeded ({n}, {b})");
        assert_eq!(n, oracle.map.len(), "step {step}: entry count drifted from oracle");
    }
    assert!(crashes > 20, "expected many crash points, got {crashes}");
    // final: clean close, reopen, everything still matches
    drop(store);
    let (store, recovered) = RecallStore::open_recovering(&path, limits).unwrap();
    assert!(!recovered);
    for ((sid, id), (body, _)) in &oracle.map {
        assert_eq!(store.get(sid, id).unwrap(), Some(body.clone()), "final: {sid}/{id}");
    }
}
