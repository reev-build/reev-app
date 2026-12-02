use reev_search::*;

fn put(ix: &mut SemanticIndex, kind: &str, id: &str, text: &str) -> usize {
    ix.upsert_source(kind, id, &chunk_lines(text, 20, 4)).unwrap()
}

#[test]
fn tokens_split_identifiers() {
    assert_eq!(tokens("fooBarBaz_qux-1 HTTPServer"), ["foo", "bar", "baz", "qux", "1", "httpserver"]);
}

#[test]
fn finds_related_code_by_subwords_and_ranks_unrelated_lower() {
    let mut ix = SemanticIndex::open_in_memory().unwrap();
    put(&mut ix, "code", "src/session_store.rs", "fn list_sessions(db: &Connection) {\n  // load session summaries from the store\n}");
    put(&mut ix, "code", "src/color.rs", "fn blend_color(a: Rgb, b: Rgb) -> Rgb { mix pixels }");
    put(&mut ix, "session", "s1", "we fixed the sessions list loading bug in the store");
    let hits = ix.search("sessionList load summary", None, 3, 0.05).unwrap();
    assert_eq!(hits[0].source_id, "src/session_store.rs");
    assert!(hits.iter().all(|h| h.source_id != "src/color.rs"), "{hits:?}");
    assert_eq!(ix.search("sessionList", Some("code"), 5, 0.0).unwrap().iter().filter(|h| h.kind != "code").count(), 0);
    // typo tolerance via trigrams
    let typo = ix.search("sesion storr", Some("code"), 1, 0.0).unwrap();
    
    assert_eq!(typo[0].source_id, "src/session_store.rs");
}

#[test]
fn upsert_is_incremental_and_delete_removes() {
    let mut ix = SemanticIndex::open_in_memory().unwrap();
    let text = (0..60).map(|i| format!("line number {i} alpha")).collect::<Vec<_>>().join("\n");
    let first = put(&mut ix, "code", "a.rs", &text);
    assert!(first >= 3);
    assert_eq!(put(&mut ix, "code", "a.rs", &text), 0);
    let changed = text.replace("line number 59 alpha", "completely different tail");
    assert_eq!(put(&mut ix, "code", "a.rs", &changed), 1);
    let short = put(&mut ix, "code", "a.rs", "tiny");
    assert_eq!(short, 1);
    assert_eq!(ix.len().unwrap(), 1);
    assert_eq!(ix.delete_source("code", "a.rs").unwrap(), 1);
    assert!(ix.is_empty().unwrap());
}

#[test]
fn embedder_change_rebuilds_and_persists_on_disk() {
    struct Other;
    impl Embedder for Other {
        fn id(&self) -> &str { "other" }
        fn dim(&self) -> usize { 4 }
        fn embed(&self, _: &str) -> Vec<f32> { vec![1.0, 0.0, 0.0, 0.0] }
    }
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("s.sqlite");
    {
        let mut ix = SemanticIndex::open(&p).unwrap();
        put(&mut ix, "code", "a", "hello world");
    }
    assert_eq!(SemanticIndex::open(&p).unwrap().len().unwrap(), 1);
    let ix = SemanticIndex::open_with(rusqlite::Connection::open(&p).unwrap(), Other).unwrap();
    assert!(ix.is_empty().unwrap());
}

#[test]
fn min_score_and_empty_query() {
    let mut ix = SemanticIndex::open_in_memory().unwrap();
    put(&mut ix, "code", "a", "database migration");
    assert!(ix.search("", None, 5, 0.2).unwrap().is_empty());
    assert!(ix.search("zzzzqqqq", None, 5, 0.5).unwrap().is_empty());
}

#[test]
fn rrf_merges_fts_and_semantic_lists() {
    let fts = vec!["a".to_string(), "b".into(), "c".into()];
    let sem = vec!["c".to_string(), "d".into(), "a".into(), "a".into()];
    let f = rrf_fuse(&[fts, sem], 3);
    let ids: Vec<&str> = f.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(ids, ["a", "c", "b"]);
    assert!(rrf_fuse(&[], 5).is_empty());
}

#[test]
fn chunking_overlaps_and_skips_blank() {
    let t = (1..=10).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
    let c = chunk_lines(&t, 4, 1);
    assert_eq!(c.iter().map(|x| x.0).collect::<Vec<_>>(), [1, 4, 7]);
    assert!(chunk_lines("\n\n  \n", 4, 1).is_empty());
}

#[test]
fn pruned_path_finds_planted_needle_in_large_index() {
    let mut ix = SemanticIndex::open_in_memory().unwrap();
    let filler = ["alpha", "beta", "gamma", "delta", "omega", "sigma"];
    for s in 0..40 {
        let chunks: Vec<(usize, String)> = (0..500).map(|i| (i + 1, format!("{} {} {}{}", filler[(i + s) % 6], filler[(i * 7 + s) % 6], filler[i % 6], i * 31 + s))).collect();
        ix.upsert_source("code", &format!("f{s}"), &chunks).unwrap();
    }
    ix.upsert_source("code", "needle.rs", &[(1, "fn reconcileLegacyHandoff(owner: HostId) { migrate tasks index }".to_string())]).unwrap();
    assert!(ix.len().unwrap() > 16_000);
    let hits = ix.search("reconcile legacy handoff migrate", None, 3, 0.1).unwrap();
    assert_eq!(hits[0].source_id, "needle.rs");
    let exact = ix.search_exact("reconcile legacy handoff migrate", None, 1, 0.1).unwrap();
    assert_eq!(exact[0].source_id, hits[0].source_id);
    // cache invalidates after a write
    ix.delete_source("code", "needle.rs").unwrap();
    assert!(ix.search("reconcile legacy handoff migrate", None, 3, 0.3).unwrap().is_empty());
}
