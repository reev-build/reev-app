//! Latency bench for tool ops (file/search/shell/git). Run: cargo test --release -p reev-agent-tools --test bench_tools -- --ignored --nocapture
use reev_agent_tools::{ctx_for_tests, Registry};
use serde_json::{json, Value};
use std::time::Instant;

fn pct(v: &mut Vec<f64>, p: f64) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[((v.len() - 1) as f64 * p).round() as usize] }

fn bench(name: &str, n: usize, mut f: impl FnMut()) {
    for _ in 0..3 { f(); }
    let mut v = Vec::new();
    for _ in 0..n { let t = Instant::now(); f(); v.push(t.elapsed().as_secs_f64() * 1000.0); }
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    println!("BENCH {name:<34} n={n:<4} mean={mean:8.3}ms p50={:8.3} p99={:8.3}", pct(&mut v.clone(), 0.5), pct(&mut v, 0.99));
}

#[test]
#[ignore]
fn tools_latency() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    let ctx = ctx_for_tests(root);
    let t = Instant::now();
    let r = Registry::with_builtin();
    println!("BENCH registry_with_builtin_ms={:.3}", t.elapsed().as_secs_f64() * 1000.0);
    // repo of 400 small files
    for i in 0..400 {
        let dir = root.join(format!("src/d{}", i % 20));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("f{i}.rs")), format!("// file {i}\nfn main_{i}() {{ println!(\"hello {i}\"); }}\n").repeat(20)).unwrap();
    }
    let big = "line of text with some words\n".repeat(20000);
    std::fs::write(root.join("big.txt"), &big).unwrap();
    let f = root.join("src/d1/f1.rs").to_string_lossy().to_string();
    let ok = |o: reev_agent_tools::ToolOutput| assert!(!o.is_error, "{:?}", o.text);
    bench("Read small file", 200, || ok(r.execute(&ctx, "Read", json!({"file_path": f}))));
    bench("Read 580KB file (may truncate)", 100, || { let _ = r.execute(&ctx, "Read", json!({"file_path": root.join("big.txt").to_string_lossy()})); });
    let w = root.join("w.txt").to_string_lossy().to_string();
    bench("Write small file", 200, || ok(r.execute(&ctx, "Write", json!({"file_path": w, "content": "hello\n"}))));
    bench("Edit small file", 100, || {
        ok(r.execute(&ctx, "Write", json!({"file_path": w, "content": "alpha\n"})));
        ok(r.execute(&ctx, "Edit", json!({"file_path": w, "old_string": "alpha", "new_string": "beta"})));
    });
    bench("Glob **/*.rs (400 files)", 50, || ok(r.execute(&ctx, "Glob", json!({"pattern": "**/*.rs"}))));
    bench("Grep hello (400 files)", 50, || ok(r.execute(&ctx, "Grep", json!({"pattern": "hello 17", "path": root.to_string_lossy()}))));
    let t0 = Instant::now();
    ok(r.execute(&ctx, "CodeSearch", json!({"query":"hello 17 main"})));
    println!("BENCH CodeSearch cold index (400 files) ms={:.2}", t0.elapsed().as_secs_f64() * 1000.0);
    bench("CodeSearch warm (400 files, hybrid)", 50, || ok(r.execute(&ctx, "CodeSearch", json!({"query":"main function printing hello"}))));
    bench("LS dir", 100, || ok(r.execute(&ctx, "LS", json!({"path": root.join("src").to_string_lossy()}))));
    bench("Bash echo (spawn)", 50, || ok(r.execute(&ctx, "Bash", json!({"command": "echo hi"}))));
    bench("Bash wc -l big", 50, || ok(r.execute(&ctx, "Bash", json!({"command": "wc -l big.txt"}))));
    // git ops through the terminal tool
    let g = |c: &str| { let o = r.execute(&ctx, "Bash", json!({"command": c})); assert!(!o.is_error, "{c}: {:?}", o.text); };
    g("git init -q && git config user.email a@b && git config user.name n && git add -A && git commit -qm init");
    bench("Bash git status (400 files)", 30, || g("git status --porcelain"));
    bench("Bash git log -1", 30, || g("git log -1 --oneline"));
    bench("Bash git diff (clean)", 30, || g("git diff"));
    let _: Value = Value::Null;
}
