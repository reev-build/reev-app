//! Every tool in the reference contract is at least known to this tree.
//!
//! This is a drift check, and it is deliberately a weak one. What it proves: a name in
//! `contract/tools.json` (`contract::all()`) is either registered by `Registry::with_builtin()` or
//! appears as a name literal somewhere in the sources below. What it does NOT prove is that the tool
//! has a handler or that a session can reach it - a name found in a schema entry is not a handler,
//! and this test passed `ListWorkflowRuns` for exactly that reason while no implementation existed.
//!
//! Reachability is a different question, and source text cannot answer it: macro-declared tools
//! (`CronCreateTool`, the `Db*` family) declare their names inside a macro, and the host registers
//! several tools through variables (`reg.register(Arc::new(fill))`), so the strict matchers miss real
//! tools while the loose one accepts schema strings. That assertion belongs to a test that reads the
//! live registry the host builds, not to this one.

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// Contract entries that this tree neither builds in nor gives a schema, each with the reason.
    /// Compared for equality both ways: a new unknown entry fails the test, and building or deleting
    /// one of these fails it too until the entry comes off the list.
    const KNOWN_UNKNOWN: &[(&str, &str)] = &[
        ("GetWorkflowRun", "being built next, to the spec the workflow messages already write"),
        ("ResumeWorkflowRun", "not ported: workflow_fill.rs tells the model so in its own words"),
        ("ReplyToChannel", "reference Feishu/Lark tool, no device equivalent; schema removed in d302"),
    ];

    /// Source roots that can name a contract tool, relative to this crate.
    const ROOTS: &[&str] = &["src", "../reev-agent-tools/src"];

    fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    #[test]
    fn every_contract_tool_is_built_in_or_has_a_schema_entry() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for root in ROOTS {
            rs_files(&here.join(root), &mut files);
        }
        assert!(files.len() > 100, "the source walk has to see the tree: {} files", files.len());
        // Skip this file: its own prose names contract tools, and a test that vouches for itself
        // through its own strings is the false green this file exists to avoid.
        let sources: Vec<String> = files
            .iter()
            .filter(|p| p.file_name().is_none_or(|n| n != "toolset_coverage.rs"))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect();

        let builtin: BTreeSet<String> = reev_agent_tools::Registry::with_builtin().names().into_iter().collect();
        let mut unknown = Vec::new();
        for c in reev_agent_tools::contract::all() {
            if builtin.contains(&c.name) {
                continue;
            }
            let literal = format!("\"{}\"", c.name);
            if !sources.iter().any(|s| s.contains(&literal)) {
                unknown.push(c.name.clone());
            }
        }
        let known: Vec<&str> = KNOWN_UNKNOWN.iter().map(|(n, _)| *n).collect();
        let new_gaps: Vec<&String> = unknown.iter().filter(|n| !known.contains(&n.as_str())).collect();
        assert!(
            new_gaps.is_empty(),
            "contract entries nothing in this tree mentions: {new_gaps:?}\n\
             Each is in contract/tools.json and appears in no schema and no built-in registry. \
             This test only checks that a name is known here - a name found in a schema is NOT a \
             handler, and reachability is asserted by the test that reads the live registry."
        );
        let fixed: Vec<&str> = known.iter().copied().filter(|n| !unknown.iter().any(|u| u == n)).collect();
        assert!(
            fixed.is_empty(),
            "these are in KNOWN_UNKNOWN but the tree now names them: {fixed:?}\n\
             Remove them from the list so it keeps meaning what it says."
        );
    }
}
