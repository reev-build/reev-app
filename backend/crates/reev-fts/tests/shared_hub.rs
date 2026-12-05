use reev_fts::hub::*;
use serde_json::json;

fn hub(dir: &std::path::Path) -> SharedHub {
    SharedHub::open(HubConfig { fts_db: dir.join("fts.sqlite"), cli_db: None, export_dir: dir.join("exports"), backup_dir: dir.join("backups"), engine_sessions: None, feed: Default::default() }).unwrap()
}

#[test]
fn shared_hub_serializes_concurrent_calls_from_many_threads() {
    let d = tempfile::tempdir().unwrap();
    let h = hub(d.path());
    // no sync source here: load data through export/import so the shared handle is the only access path
    {
        let mut ix = reev_fts::FtsIndex::open_in_memory().unwrap();
        for i in 0..50 {
            ix.upsert_message(&reev_fts::MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 5), seq: i, role: "user".into(), ts: i, text: format!("رسالة رقم {i} عن المشروع") }).unwrap();
        }
        ix.export_to(&d.path().join("exports/seed.reevx"), &Default::default()).unwrap();
    };
    ();
    h.call("export.import", &json!({"name": "seed"})).unwrap();
    let threads: Vec<_> = (0..8)
        .map(|t| {
            let h = h.clone();
            std::thread::spawn(move || {
                for i in 0..20 {
                    let r = h.call("search.messages", &json!({"query": "المشروع", "limit": 5})).unwrap();
                    assert_eq!(r["hits"].as_array().unwrap().len(), 5);
                    if t == 0 && i % 5 == 0 {
                        h.call("backup.create", &json!({"name": format!("b{i}")})).unwrap();
                    }
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(h.call("search.status", &json!({})).unwrap()["messages"], 50);
}

#[test]
fn a_panic_in_one_caller_does_not_wedge_the_hub() {
    let d = tempfile::tempdir().unwrap();
    let h = hub(d.path());
    let h2 = h.clone();
    let r = std::thread::spawn(move || {
        let _ = h2.call("search.status", &json!({}));
        panic!("caller bug");
    })
    .join();
    assert!(r.is_err());
    assert!(h.call("search.status", &json!({})).is_ok());
}

#[cfg(feature = "async")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn async_calls_run_off_the_runtime_threads() {
    let d = tempfile::tempdir().unwrap();
    let h = hub(d.path());
    let mut joins = vec![];
    for _ in 0..16 {
        let h = h.clone();
        joins.push(tokio::spawn(async move { h.call_async("search.status", json!({})).await }));
    }
    for j in joins {
        assert_eq!(j.await.unwrap().unwrap()["sessions"], 0);
    }
    let e = h.call_async("bogus", json!({})).await.unwrap_err();
    assert_eq!(e.code, "unknown_method");
}
