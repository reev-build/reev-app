//! Measures what edit results cost the model: echoing the whole new file vs the diff REEV returns.
//! cargo run --release -p reev-context --example diff_bench -- crates
use reev_context::{diff_edit_result, edit_result, est_tokens};
use std::path::Path;
fn walk(p: &Path, out: &mut Vec<String>) {
    if let Ok(rd) = std::fs::read_dir(p) {
        let mut v: Vec<_> = rd.flatten().collect();
        v.sort_by_key(|e| e.path());
        for e in v {
            let p = e.path();
            if p.is_dir() { if !p.ends_with("target") { walk(&p, out) } }
            else if p.extension().map_or(false, |x| x == "rs") {
                if let Ok(s) = std::fs::read_to_string(&p) { if s.lines().count() >= 40 { out.push(s) } }
            }
        }
    }
}
fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| "crates".into());
    let mut files = vec![];
    walk(Path::new(&root), &mut files);
    println!("files: {}, total lines: {}", files.len(), files.iter().map(|f| f.lines().count()).sum::<usize>());
    println!("\n| edit kind | mean full-file tokens | mean diff tokens | diff / full | files where diff > full | edit_result (capped) tokens | capped / full |\n|---|---|---|---|---|---|---|");
    for (name, kind) in [("1 line changed", 0u8), ("10-line function inserted", 1), ("30% of lines changed", 2), ("whole file rewritten", 3)] {
        let (mut full, mut dif, mut worse, mut capped) = (0usize, 0usize, 0usize, 0usize);
        for (fi, f) in files.iter().enumerate() {
            let lines: Vec<&str> = f.lines().collect();
            let n = lines.len();
            let pos = (fi * 7919) % n;
            let new: String = match kind {
                0 => lines.iter().enumerate().map(|(i, l)| if i == pos { format!("{l} // edited\n") } else { format!("{l}\n") }).collect(),
                1 => lines.iter().enumerate().flat_map(|(i, l)| { let mut v = vec![format!("{l}\n")]; if i == pos { for k in 0..10 { v.push(format!("    let inserted_{k} = {k};\n")) } } v }).collect(),
                2 => lines.iter().enumerate().map(|(i, l)| if i % 10 < 3 { format!("{l} // x\n") } else { format!("{l}\n") }).collect(),
                _ => lines.iter().map(|l| format!("{l} // rewritten\n")).collect(),
            };
            let d = diff_edit_result("f.rs", f, &new, 3);
            let (ft, dt) = (est_tokens(&new), est_tokens(&d));
            capped += est_tokens(&edit_result("f.rs", f, &new, 3));
            full += ft; dif += dt; if dt > ft { worse += 1 }
        }
        let n = files.len();
        println!("| {} | {} | {} | {:.1}% | {} | {} | {:.1}% |", name, full / n, dif / n, 100.0 * dif as f64 / full as f64, worse, capped / n, 100.0 * capped as f64 / full as f64);
    }
    // perf on a big file
    let big_a: String = (0..8000).map(|i| format!("let v{i} = {i};\n")).collect();
    let mut big_b = big_a.clone();
    big_b = big_b.replace("let v4000 = 4000;", "let v4000 = 4001;");
    let t = std::time::Instant::now();
    let d = diff_edit_result("big.rs", &big_a, &big_b, 3);
    println!("\n8000-line file, 1 line changed: {} us, diff {} tokens vs full {} tokens", t.elapsed().as_micros(), est_tokens(&d), est_tokens(&big_b));
}
