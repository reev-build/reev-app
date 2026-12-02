use reev_agent_tools::repo_map::{build_entries, render};
use reev_context::est_tokens;
fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let e = build_entries(std::path::Path::new(&root), &[]);
    let raw: usize = e.iter().map(|f| est_tokens(&std::fs::read_to_string(std::path::Path::new(&root).join(&f.path)).unwrap_or_default())).sum();
    println!("files with symbols: {}, raw source tokens: {}", e.len(), raw);
    for max in [800usize, 1500, 4000] {
        let (t, shown, omitted) = render(&e, max);
        println!("max_tokens {max}: output {} tokens, {shown} files shown, {omitted} omitted", est_tokens(&t));
    }
    let f = build_entries(std::path::Path::new(&root), &["cscontext".into()]);
    let (t, _, _) = render(&f, 400);
    println!("--- focus=cscontext, 400 tokens ---\n{t}");
    let (t, _, _) = render(&e, 400);
    println!("--- no focus, 400 tokens (first 25 lines) ---\n{}", t.lines().take(25).collect::<Vec<_>>().join("\n"));
}
