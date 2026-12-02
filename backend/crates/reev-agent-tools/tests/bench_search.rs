//! Search bench + relevance eval. Run: cargo test --release -p reev-agent-tools --test bench_search -- --ignored --nocapture
//! REEV_BENCH_ROOT=<dir> to index a real tree (default: the workspace `crates/` dir).
use reev_agent_tools::{ctx_for_tests, Registry};
use serde_json::{json, Value};
use std::time::Instant;

fn pct(v: &mut Vec<f64>, p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f64 * p).round() as usize]
}

fn bench(name: &str, n: usize, mut f: impl FnMut()) {
    for _ in 0..3 {
        f();
    }
    let mut v = Vec::new();
    for _ in 0..n {
        let t = Instant::now();
        f();
        v.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    println!("BENCH {name:<40} n={n:<4} mean={mean:8.3}ms p50={:8.3} p99={:8.3}", pct(&mut v.clone(), 0.5), pct(&mut v, 0.99));
}

#[test]
#[ignore]
fn search_bench() {
    let root = std::env::var("REEV_BENCH_ROOT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".."));
    let root = root.canonicalize().unwrap();
    // index only `src/` trees (the bench file itself contains the eval queries, which would contaminate the eval)
    let tmp = tempfile::tempdir().unwrap();
    for e in ignore::WalkBuilder::new(&root).build().filter_map(Result::ok).filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)) {
        let rel = e.path().strip_prefix(&root).unwrap();
        if rel.components().any(|c| c.as_os_str() == "src") {
            let to = tmp.path().join(rel);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(e.path(), to).unwrap();
        }
    }
    let root = tmp.path().to_path_buf();
    let ctx = ctx_for_tests(&root);
    let r = Registry::with_builtin();
    let n_files = ignore::WalkBuilder::new(&root).build().filter_map(Result::ok).filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false)).count();
    println!("BENCH root={} files={n_files}", root.display());
    let t = Instant::now();
    let o = r.execute(&ctx, "CodeSearch", json!({"query":"warm up"}));
    println!("BENCH CodeSearch cold index+query ms={:.2} :: {}", t.elapsed().as_secs_f64() * 1000.0, o.text.lines().next().unwrap_or(""));
    bench("Grep literal (files_with_matches)", 30, || {
        let _ = r.execute(&ctx, "Grep", json!({"pattern":"permission","path":root.to_string_lossy()}));
    });
    bench("Grep content -n -C2", 30, || {
        let _ = r.execute(&ctx, "Grep", json!({"pattern":"fn .*permission","output_mode":"content","-C":2,"path":root.to_string_lossy(),"head_limit":50}));
    });
    for (m, q) in [("hybrid", "where are dangerous shell commands detected"), ("keyword", "where are dangerous shell commands detected"), ("semantic", "where are dangerous shell commands detected")] {
        bench(&format!("CodeSearch warm {m}"), 30, || {
            let _ = r.execute(&ctx, "CodeSearch", json!({"query":q,"mode":m}));
        });
    }
    // relevance: (query, expected path substring)
    let cases = [
        ("kill the process group when a command times out", "bash.rs"),
        ("ask the user before running a dangerous command", "perm"),
        ("convert html page to markdown text", "web.rs"),
        ("apply a unified diff patch to files", "patch.rs"),
        ("glob pattern matching with braces", "glob.rs"),
        ("mcp server json-rpc over stdio", "mcp_client.rs"),
        ("write a file atomically via temp file rename", "fs_tools.rs"),
        ("todo list and plan mode", "todo.rs"),
        ("reject api keys and secrets in provider config", "admin.rs"),
        ("search code by meaning with embeddings", "semantic.rs"),
    ];
    for mode in ["keyword", "semantic", "hybrid"] {
        let (mut h1, mut h3) = (0, 0);
        for (q, want) in cases {
            let o = r.execute(&ctx, "CodeSearch", json!({"query":q,"mode":mode,"limit":5,"snippet_lines":0}));
            let paths: Vec<String> = o.meta["results"].as_array().map(|a| a.iter().map(|x| x["path"].as_str().unwrap().to_string()).collect()).unwrap_or_default();
            if paths.first().map(|p| p.contains(want)).unwrap_or(false) {
                h1 += 1;
            } else if mode == "hybrid" {
                println!("MISS {q:?} want {want} got {:?}", paths.iter().map(|p| p.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>());
            }
            if paths.iter().take(3).any(|p| p.contains(want)) {
                h3 += 1;
            }
        }
        println!("EVAL {mode:<9} hit@1={h1}/{} hit@3={h3}/{}", cases.len(), cases.len());
    }
    let _: Value = Value::Null;
}
