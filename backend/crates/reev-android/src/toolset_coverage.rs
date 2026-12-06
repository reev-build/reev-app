//! Every tool in the reference contract is at least known to this tree.
//!
//! This is a drift check, and it is deliberately a weak one. What it proves: a name in
//! `contract/tools.json` (`contract::all()`) is either registered by `Registry::with_builtin()` or
//! has a schema entry somewhere in the sources below. What it does NOT prove is that the tool has a
//! handler or that a session can reach it - a name found in a schema entry is not a handler, and
//! this test passed `ListWorkflowRuns` for exactly that reason while no implementation existed.
//!
//! "A schema entry" means the name appears in code. Prose does not count, and neither does the
//! list of tools this tree does not serve: `EXPECTED_SKIPS` in contract.rs names every contract
//! tool `Registry::with_builtin()` leaves out, so a mention there is the list vouching for itself.
//! That is exactly how `ReplyToChannel` read as "known" while the only thing naming it was the
//! list of things nothing serves.
//!
//! `ReplyToChannel` is gone from the contract as of this change. The reference does implement it -
//! `reply-to-channel.ts` replies into the current Feishu/Lark conversation with native mentions via
//! `context.topicResourcePort.reply`, with a permission-service entry and tests - and this tree has
//! neither a channel to reply into nor a topic-resource port, so the entry advertised a capability
//! that could only ever refuse. Removing it is the gap record; building it is a feature with its own
//! scoping (a channel model, mention resolution, a port) and not a line in a sweep.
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
    /// Empty, and that is the point. It held `ReplyToChannel`, a contract entry the reference backs
    /// with a real handler and this tree never could: the entry is gone from contract/tools.json now,
    /// so there is nothing left to name. A new entry that lands in the contract with no schema and no
    /// registration fails this test until someone either builds it or removes it and writes down why.
    const KNOWN_UNKNOWN: &[(&str, &str)] = &[];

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

    /// The text a name has to appear in to count as a schema entry: code, not prose.
    ///
    /// Two exclusions, and both are the point of this guard.
    ///
    /// Full-line comments are prose. A name in a doc comment is a name somebody wrote *about*;
    /// the tree does not serve it because a comment says so.
    ///
    /// `EXPECTED_SKIPS` is the list of contract tools `Registry::with_builtin()` leaves out. It
    /// names every one of them by design, so counting a mention there made the list its own
    /// evidence: `ReplyToChannel` was "known" only because this declaration named it.
    fn code_only(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut in_skip_list = false;
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("const EXPECTED_SKIPS") {
                in_skip_list = true;
            }
            if in_skip_list {
                if trimmed.ends_with("];") {
                    in_skip_list = false;
                }
                continue;
            }
            if trimmed.starts_with("//") {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    /// The code of every source that can name a contract tool, this file excluded.
    ///
    /// A test that vouches for itself through its own strings is the false green this file exists
    /// to avoid, and `KNOWN_UNKNOWN` below is such a string.
    fn tree_code() -> Vec<String> {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for root in ROOTS {
            rs_files(&here.join(root), &mut files);
        }
        assert!(files.len() > 100, "the source walk has to see the tree: {} files", files.len());
        files
            .iter()
            .filter(|p| p.file_name().is_none_or(|n| n != "toolset_coverage.rs"))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .map(|s| code_only(&s))
            .collect()
    }

    fn builtin() -> BTreeSet<String> {
        reev_agent_tools::Registry::with_builtin().names().into_iter().collect()
    }

    fn contract_names() -> Vec<&'static str> {
        reev_agent_tools::contract::all().iter().map(|c| c.name.as_str()).collect()
    }

    /// Contract names this tree neither registers nor gives a schema entry.
    fn unaccounted(contract: &[&str], builtin: &BTreeSet<String>, code: &[String]) -> Vec<String> {
        contract
            .iter()
            .filter(|n| !builtin.contains(**n))
            .filter(|n| {
                let literal = format!("\"{n}\"");
                !code.iter().any(|s| s.contains(&literal))
            })
            .map(|n| (*n).to_string())
            .collect()
    }

    /// The guard as a function of its inputs, so its two directions can be proved on text a test
    /// controls and not only on the tree as it happens to look today. `Ok` carries the names it
    /// accepted as known-unserved.
    fn check(contract: &[&str], builtin: &BTreeSet<String>, code: &[String]) -> Result<Vec<String>, String> {
        let unknown = unaccounted(contract, builtin, code);
        let known: Vec<&str> = KNOWN_UNKNOWN.iter().map(|(n, _)| *n).collect();
        let new_gaps: Vec<&String> = unknown.iter().filter(|n| !known.contains(&n.as_str())).collect();
        if !new_gaps.is_empty() {
            return Err(format!(
                "contract entries nothing in this tree mentions: {new_gaps:?}\n\
                 Each is in contract/tools.json and appears in no schema and no built-in registry. \
                 This test only checks that a name is known here - a name found in a schema is NOT a \
                 handler, and reachability is asserted by the test that reads the live registry."
            ));
        }
        let fixed: Vec<&str> = known.iter().copied().filter(|n| !unknown.iter().any(|u| u.as_str() == *n)).collect();
        if !fixed.is_empty() {
            return Err(format!(
                "these are in KNOWN_UNKNOWN but the tree now names them: {fixed:?}\n\
                 Remove them from the list so it keeps meaning what it says."
            ));
        }
        Ok(unknown)
    }

    #[test]
    fn every_contract_tool_is_built_in_or_has_a_schema_entry() {
        let code = tree_code();
        if let Err(why) = check(&contract_names(), &builtin(), &code) {
            panic!("{why}");
        }
    }

    /// The guard as it stands today: no contract entry is unserved, and the list of known-unknowns is
    /// empty. It used to hold `ReplyToChannel`; that entry is removed from the contract, so this test
    /// now proves the empty case rather than the named one.
    #[test]
    fn no_contract_tool_is_unserved_today() {
        let code = tree_code();
        let unknown = unaccounted(&contract_names(), &builtin(), &code);
        assert_eq!(
            unknown,
            Vec::<String>::new(),
            "a contract entry with no schema and no registration: build it, or remove it and record why"
        );
        let accepted = check(&contract_names(), &builtin(), &code).expect("an empty known-unknown list is accepted");
        assert!(accepted.is_empty(), "accepted as known-unserved, not as served");
    }

    /// A skip list naming a tool is not a schema entry. Both halves, proved on the accounting itself
    /// rather than through the known-unknown list: the same name inside the declaration is not
    /// evidence, and the same name in a code position is.
    #[test]
    fn a_skip_list_mention_is_not_a_schema_entry() {
        let no_builtin = BTreeSet::new();
        let skip_list = "const EXPECTED_SKIPS: &[&str] = &[\n    \"SomeSkippedTool\",\n];\n";
        assert_eq!(
            unaccounted(&["SomeSkippedTool"], &no_builtin, &[code_only(skip_list)]),
            vec!["SomeSkippedTool".to_string()],
            "a name that appears only in the skip list is not a schema entry"
        );
        let schema_entry = "fn name(&self) -> &str { \"SomeSkippedTool\" }\n";
        assert!(
            unaccounted(&["SomeSkippedTool"], &no_builtin, &[code_only(schema_entry)]).is_empty(),
            "a name in a code position is a schema entry"
        );
    }

    /// And a name that only prose mentions goes red, so a comment cannot stand in for an entry.
    #[test]
    fn a_name_that_has_only_a_mention_goes_red() {
        let no_builtin = BTreeSet::new();
        let prose = "// the model is told to call \"ListModels\" when it needs the ids\n";
        let err = check(&["ListModels"], &no_builtin, &[code_only(prose)])
            .expect_err("a mention is not an entry");
        assert!(err.contains("nothing in this tree mentions"), "{err}");
    }
}
