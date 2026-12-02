//! Services-level load test: 500 concurrent RPC calls across channels over SQLite-backed
//! services. Reports p50/p95/p99 latency, wall time and throughput; asserts only that every
//! call completes without panic (individual calls may legitimately error). Run with
//! --nocapture to see the report.
use reev_services::cipher::Cipher;
use reev_services::host_stores::ReevDataGenUiStore;
use reev_services::project::ProjectService;
use reev_services::remote_projects::RemoteProjectsService;
use reev_services::rpc::Services;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[test]
fn concurrent_rpc_load_500_calls() {
    let t = tempfile::tempdir().unwrap();
    let mut svcs = Services::open(&t.path().join("hub-state"), Cipher::from_secret("load secret"), vec![]);
    svcs.enable_gen_ui(Arc::new(ReevDataGenUiStore::open(&t.path().join("gen-ui.sqlite")).unwrap()));
    let svcs = Arc::new(svcs);
    let proj = Arc::new(ProjectService::open(&t.path().join("project.sqlite"), t.path().join("workspace"), None).unwrap());
    let rp = Arc::new(RemoteProjectsService::open(&t.path().join("remote.sqlite"), true).unwrap());

    const CALLS: usize = 500;
    const THREADS: usize = 32;
    let next = Arc::new(AtomicUsize::new(0));
    let latencies: Arc<Mutex<Vec<(usize, std::time::Duration)>>> = Arc::new(Mutex::new(Vec::with_capacity(CALLS)));
    let errors = Arc::new(AtomicUsize::new(0));

    let start = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..THREADS {
        let (svcs, proj, rp) = (svcs.clone(), proj.clone(), rp.clone());
        let (next, latencies, errors) = (next.clone(), latencies.clone(), errors.clone());
        handles.push(std::thread::spawn(move || loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= CALLS {
                break;
            }
            let t0 = Instant::now();
            let bucket = i % 8;
            match bucket {
                0 => {
                    let _ = svcs.call("setting", "get", &[]);
                }
                1 => {
                    let _ = svcs.call("setting", "update", &[json!({"general": {"theme": if i % 16 == 1 { "dark" } else { "light" }}})]);
                }
                2 => {
                    let _ = svcs.call("credential", "save", &[json!(format!("load/key-{}", i % 40)), json!("v")]);
                }
                3 => {
                    let _ = svcs.call("credential", "load", &[json!(format!("load/key-{}", i % 40))]);
                }
                4 => {
                    let target = json!({"workspacePath": "/ws/demo", "sessionId": format!("s-{}", i % 10), "path": "/ws/demo/.zcode/gen-ui/c.html"});
                    let _ = svcs.call("gen-ui", "setState", &[json!({"target": target, "state": {"modelContent": i}})]);
                }
                5 => {
                    let _ = svcs.call("gen-ui", "listState", &[json!({"workspacePath": "/ws/demo", "sessionId": format!("s-{}", i % 10)})]);
                }
                6 => {
                    let _ = proj.call("readProjects", &[]);
                }
                _ => {
                    if rp.call("readDirectory", &[], &|| {}).is_err() {
                        errors.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            latencies.lock().unwrap().push((bucket, t0.elapsed()));
        }));
    }
    for h in handles {
        h.join().expect("worker panicked");
    }
    let wall = start.elapsed();

    let mut lat: Vec<u128> = latencies.lock().unwrap().iter().map(|(_, d)| d.as_micros()).collect();
    lat.sort_unstable();
    let pct = |p: f64| lat[((lat.len() - 1) as f64 * p) as usize];
    let names = ["setting.get", "setting.update", "credential.save", "credential.load", "gen-ui.setState", "gen-ui.listState", "project.readProjects", "remote-projects.readDirectory"];
    for (b, name) in names.iter().enumerate() {
        let mut v: Vec<u128> = latencies.lock().unwrap().iter().filter(|(x, _)| *x == b).map(|(_, d)| d.as_micros()).collect();
        v.sort_unstable();
        if !v.is_empty() {
            println!("  {name}: n={} p50={}us p95={}us", v.len(), v[(v.len() - 1) / 2], v[((v.len() - 1) as f64 * 0.95) as usize]);
        }
    }
    println!(
        "LOAD-REPORT calls={} threads={} wall={:?} throughput={:.0}/s p50={}us p95={}us p99={}us max={}us errors={}",
        lat.len(),
        THREADS,
        wall,
        lat.len() as f64 / wall.as_secs_f64(),
        pct(0.50),
        pct(0.95),
        pct(0.99),
        lat.last().unwrap(),
        errors.load(Ordering::Relaxed),
    );
    assert_eq!(lat.len(), CALLS);
}
