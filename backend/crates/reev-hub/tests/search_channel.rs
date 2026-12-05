use reev_fts::hub::HubConfig;
use reev_hub::search::register_search;
use reev_protocol::services::ServiceRegistry;
use serde_json::json;

#[test]
fn search_channels_register_and_answer() {
    let d = tempfile::tempdir().unwrap();
    let cfg = HubConfig { fts_db: d.path().join("fts.db"), cli_db: None, export_dir: d.path().join("exp"), backup_dir: d.path().join("bak"), engine_sessions: None, feed: Default::default() };
    std::fs::create_dir_all(&cfg.export_dir).unwrap();
    std::fs::create_dir_all(&cfg.backup_dir).unwrap();
    let mut r = ServiceRegistry::with_defaults();
    let w = register_search(&mut r, cfg).unwrap();
    let st = r.dispatch("host/search/status", json!({})).unwrap().unwrap();
    assert_eq!(st["messages"], 0);
    let h = r.dispatch("host/search/messages", json!({"query": "hello"})).unwrap().unwrap();
    assert_eq!(h["hits"], json!([]));
    let e = r.dispatch("host/search/messages", json!({})).unwrap().unwrap_err();
    assert_eq!(e.0, "search.bad_params");
    assert_eq!(r.dispatch("host/export/list", json!({})).unwrap().unwrap()["files"], json!([]));
    // sync without a CLI db is refused by the hub, not a crash; debounce admits one per window
    assert!(w.request_sync(std::time::Duration::from_secs(60)));
    assert!(!w.request_sync(std::time::Duration::from_secs(60)));
}

#[test]
fn broad_queries_degrade_to_recent_and_set_the_flag() {
    use reev_fts::{FtsIndex, MessageRec};
    let d = tempfile::tempdir().unwrap();
    let fts_db = d.path().join("fts.db");
    {
        let mut ix = FtsIndex::open(&fts_db).unwrap();
        let recs: Vec<MessageRec> = (0..20_050)
            .map(|i| MessageRec {
                message_id: format!("m{i}"),
                session_id: format!("s{}", i / 50),
                seq: (i % 50) as i64,
                role: "user".into(),
                ts: i as i64,
                text: format!("common {}", if i == 7 { "needleword" } else { "filler" }),
            })
            .collect();
        ix.upsert_messages(&recs).unwrap();
    }
    let cfg = HubConfig { fts_db, cli_db: None, export_dir: d.path().join("exp"), backup_dir: d.path().join("bak"), engine_sessions: None, feed: Default::default() };
    let mut r = ServiceRegistry::with_defaults();
    let _w = register_search(&mut r, cfg).unwrap();
    let broad = r.dispatch("host/search/messages", json!({"query": "common", "limit": 3})).unwrap().unwrap();
    assert_eq!(broad["degraded"], true);
    assert_eq!(broad["hits"][0]["messageId"], "m20049", "newest first when degraded");
    let rare = r.dispatch("host/search/messages", json!({"query": "needleword"})).unwrap().unwrap();
    assert_eq!(rare["degraded"], false);
    assert_eq!(rare["hits"][0]["messageId"], "m7");
    // an explicit rank keeps the Hub's own behavior
    let ex = r.dispatch("host/search/messages", json!({"query": "common", "limit": 3, "rank": "recent"})).unwrap().unwrap();
    assert_eq!(ex["degraded"], false);
}
