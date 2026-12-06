//! Every tool in the reference contract has to be implemented and registered by something.
//!
//! Twice in one night a tool existed, the contract knew it, and nothing registered it: `ListModels`
//! (fixed in d297) and the off-peak pair. Both were found by hand. This test is the mechanical
//! version, so the next one is found by CI instead.
//!
//! The reference's toolset is `contract/tools.json` (`contract::all()`). Every name in it has to be
//! reachable in this tree. Two sources count, and they answer different halves of the question:
//!
//! - `Registry::with_builtin()` is asked at runtime, so the built-in surface is whatever it really
//!   registers, not what a grep believes it registers.
//! - The host and tool sources are read from disk and searched for the name as a string literal,
//!   because a tool declares its own name in `name()`. Matching on declarations rather than struct
//!   names is what makes this honest across the tree's naming: the contract says `CronCreate` and
//!   the struct is `CronCreateTool`, the contract says `submit_result` and the struct is
//!   `SubmitResult`.
//!
//! A contract entry that appears in neither is a tool the model may be told to call and no session
//! has. That is the failure this test exists for.

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// Source roots that can declare a tool, relative to this crate.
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

    /// Contract entries with no tool in the tree, each with the reason it is missing. Two kinds:
    /// not ported yet, and ported but never reachable. Both are failures the day they stop being
    /// true as well: the test compares for equality, so implementing one of these turns the test
    /// red until the entry is removed from this list. That is deliberate - a known-gap list that
    /// only ever grows is how a defect becomes permanent.
    const KNOWN_UNIMPLEMENTED: &[(&str, &str)] = &[
        (
            "ResumeWorkflowRun",
            "not ported: workflow_fill.rs tells the model it is unavailable in this build, and its own \
             test asserts the message does not name it",
        ),
        (
            "GetWorkflowRun",
            "no tool declares it, and simple.rs:578 offers it to the model by name in the AmendWorkflow \
             schema description - the ListModels defect, still open",
        ),
    ];

    #[test]
    fn every_contract_tool_is_implemented_somewhere() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for root in ROOTS {
            rs_files(&here.join(root), &mut files);
        }
        assert!(files.len() > 100, "the source walk has to see the tree: {} files", files.len());
        // Skip this file: it names the known gaps, so it would vouch for itself.
        let sources: Vec<String> = files
            .iter()
            .filter(|p| p.file_name().is_none_or(|n| n != "toolset_coverage.rs"))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect();

        let builtin: BTreeSet<String> = reev_agent_tools::Registry::with_builtin().names().into_iter().collect();
        let mut missing = Vec::new();
        for c in reev_agent_tools::contract::all() {
            if builtin.contains(&c.name) {
                continue;
            }
            let declared = format!("\"{}\"", c.name);
            if !sources.iter().any(|s| s.contains(&declared)) {
                missing.push(c.name.clone());
            }
        }
        let known: Vec<String> = KNOWN_UNIMPLEMENTED.iter().map(|(n, _)| n.to_string()).collect();
        let new_gaps: Vec<&String> = missing.iter().filter(|n| !known.iter().any(|k| k == *n)).collect();
        assert!(
            new_gaps.is_empty(),
            "contract tools with no implementation in the tree: {new_gaps:?}\n\
             Each name is in contract/tools.json and in no tool's name(). Either build it or delete \
             the contract entry - this is the ListModels/off-peak defect, one level earlier."
        );
        let fixed: Vec<&String> = known.iter().filter(|n| !missing.iter().any(|m| m == *n)).collect();
        assert!(
            fixed.is_empty(),
            "these are in KNOWN_UNIMPLEMENTED but the tree now implements them: {fixed:?}\n\
             Remove them from the list, so the test keeps meaning what it says."
        );
    }
}
