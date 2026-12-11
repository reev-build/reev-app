//! Skill tool: loads a SKILL.md body on demand through `reev_extensions::skills` (same roots/priority as the
//! extension services, so plugin and workspace skills resolve identically).
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use reev_extensions::skills;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;

/// Byte cap on the body a Skill call returns (TS `MAX_SKILL_BYTES`). Bytes, not chars, because
/// that is the reference's measure and what the model is billed for.
pub const MAX_SKILL_BYTES: usize = 100_000;

/// `dynamic-workflows` keeps its own, larger cap (TS `WORKFLOW_SKILL_MAX_BYTES`): it is the authoring
/// manual for the workflow tools, 91,699 bytes of SKILL.md alone. The reference widened it on
/// 2026-09-30 after that skill sat pinned at the general cap, where every new feature cost an equal
/// deletion. A cap below a skill's own size is worse than no cap: the workflow gate would open on a
/// truncated manual, and the model would author against a third of the contract in false confidence.
pub const WORKFLOW_SKILL_MAX_BYTES: usize = 200_000;

/// TS `skillMaxBytes`: the requested skill's name is the discriminator, the same name the workflow
/// authoring gate uses.
pub fn max_skill_bytes(name: &str) -> usize {
    if name == crate::workflow_support::DYNAMIC_WORKFLOW_SKILL_NAME {
        WORKFLOW_SKILL_MAX_BYTES
    } else {
        MAX_SKILL_BYTES
    }
}

pub struct SkillTool {
    /// `(scope, root)` in priority order (workspace, user, plugin...).
    pub roots: Vec<(String, PathBuf)>,
    pub disabled: HashSet<String>,
}

impl SkillTool {
    pub fn new(roots: Vec<(String, PathBuf)>) -> Self {
        Self { roots, disabled: HashSet::new() }
    }
    /// Conventional roots: `<ws>/.zcode/skills`, `<ws>/.agents/skills`, `~/.zcode/skills`, `~/.agents/skills`, `~/.claude/skills`.
    pub fn standard(home: &std::path::Path, workspace: Option<&std::path::Path>) -> Self {
        let mut r = vec![];
        if let Some(w) = workspace {
            r.push(("workspace".to_string(), w.join(".zcode").join("skills")));
            r.push(("workspace".to_string(), w.join(".agents").join("skills")));
        }
        r.push(("user".to_string(), home.join(".zcode").join("skills")));
        r.push(("user".to_string(), home.join(".agents").join("skills")));
        r.push(("user".to_string(), home.join(".claude").join("skills")));
        Self::new(r)
    }
    pub fn available(&self) -> Vec<skills::Skill> {
        // A system skill is always on and has no switch, so it is not in the catalog - but it is in
        // this list, marked `system`, because the model has to be able to load it.
        let ids = skills::system_skill_ids_in(&self.roots);
        skills::mark_system(skills::list_skills(&self.roots, &self.disabled), &ids)
            .into_iter()
            .filter(|s| s.enabled)
            .collect()
    }
}

impl Tool for SkillTool {
    fn name(&self) -> &str {
        "Skill"
    }
    /// The registry's trim ceiling is `max_output_tokens * 3.3` characters, and the reference states
    /// this tool's cap in bytes only - `MAX_SKILL_BYTES`, `WORKFLOW_SKILL_MAX_BYTES`, and a result
    /// budget built from the larger of the two. Declaring nothing left the 8,000-token default
    /// cutting a legal 40,000-character body at 26,400 characters before the budget stage ran, so a
    /// skill the model was told to read arrived halved while the tool's own `truncated` counted what
    /// it had produced. Dividing the byte cap by 3 keeps the character ceiling above it (3 is below
    /// the 3.3 the ceiling multiplies by); the Agent/Task form of dividing by 4 would put the ceiling
    /// at 168,379 characters and still cut a legal ASCII body.
    fn max_output_tokens(&self) -> Option<usize> {
        Some(WORKFLOW_SKILL_MAX_BYTES / 3)
    }
    fn description(&self) -> String {
        let list: Vec<String> = self.available().iter().map(|s| format!("- {}: {}", s.name, s.description)).collect();
        format!(
            "Execute a skill: loads its instructions. Available skills:\n{}\n\nNever invent a skill name: use one from this list, or one the user typed as /<name>. Do not invoke a skill that is already running.",
            if list.is_empty() { "(none)".into() } else { list.join("\n") }
        )
    }
    fn input_schema(&self) -> Value {
        // `additionalProperties: false` because the contract says so, and because it is the only
        // thing that makes an undeclared spelling an error the model can read rather than a field
        // that is silently ignored. `name` used to reach the handler through permission_target's
        // fallback; with this it is rejected at the boundary and named as unknown.
        json!({"type":"object","properties":{
            "skill":{"type":"string","description":"The name of a skill from the available-skills list. Do not guess names."},
            "args":{"type":"string","description":"Optional arguments for the skill"}
        },"required":["skill"],"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("skill").and_then(Value::as_str).map(str::to_string)
    }
    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        // `skill` only. The legacy `name` spelling used to reach this line through
        // `permission_target`'s fallback; the contract closes the object and the registry refuses an
        // undeclared key by name (lib.rs:544-553), so the alias was unreachable from every caller and
        // is gone rather than kept as a second way to say one thing.
        let want = input.get("skill").and_then(Value::as_str).ok_or_else(|| ToolError::InvalidInput("`skill` (string) is required".into()))?;
        let want_l = want.trim().trim_start_matches('/').to_lowercase();
        let all = self.available();
        let found = all.iter().find(|s| s.id.to_lowercase() == want_l || s.name.to_lowercase() == want_l).or_else(|| {
            // `plugin:skill` style: match the part after the last ':'
            let tail = want_l.rsplit(':').next().unwrap_or(&want_l);
            all.iter().find(|s| s.name.to_lowercase() == tail)
        });
        let Some(s) = found else {
            let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
            return Err(ToolError::NotFound(format!("Unknown skill: {want}. Available: {}", names.join(", "))));
        };
        let args = input.get("args").and_then(Value::as_str).unwrap_or("");
        let base = s.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let cap = max_skill_bytes(&s.name);
        let mut body = s.body.clone();
        let truncated = body.len() > cap;
        if truncated {
            // Cut on a char boundary: the cap is in bytes, and a cut inside a character would hand
            // the model invalid UTF-8 rather than a shorter manual.
            let mut cut = cap;
            while cut > 0 && !body.is_char_boundary(cut) {
                cut -= 1;
            }
            body.truncate(cut);
        }
        let mut text = format!("Base directory for this skill: {base}\n\n{body}");
        if !args.is_empty() {
            text.push_str(&format!("\n\nARGUMENTS: {args}"));
        }
        Ok(ToolOutput::ok(text).with_meta(json!({"name":s.name,"content":body,"baseDirectory":base,"truncated":truncated})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};
    use std::sync::Arc;

    #[test]
    fn loads_skill_by_name() {
        let d = tempfile::tempdir().unwrap();
        let sk = d.path().join("skills/تقرير");
        std::fs::create_dir_all(&sk).unwrap();
        std::fs::write(sk.join("SKILL.md"), "---\nname: report\ndescription: Write reports\n---\n# Steps\n1. do it\n").unwrap();
        let st = SkillTool::new(vec![("user".into(), d.path().join("skills"))]);
        assert!(st.description().contains("report: Write reports"));
        let mut r = Registry::with_builtin();
        r.register(Arc::new(st));
        let ctx = ctx_for_tests(d.path());
        let o = r.execute(&ctx, "Skill", json!({"skill":"/Report","args":"q3"}));
        assert!(!o.is_error && o.text.contains("1. do it") && o.text.contains("ARGUMENTS: q3"), "{}", o.text);
        let o = r.execute(&ctx, "Skill", json!({"skill":"nope"}));
        assert!(o.is_error && o.text.contains("Available: report"), "{}", o.text);
        // `name` was a second spelling that reached the handler through permission_target's
        // fallback and was never in the schema. The contract sets additionalProperties: false, so
        // with that in place the alias is an unknown argument, named as such - the removal is a
        // property that is still tested, pointing the other way.
        let o = r.execute(&ctx, "Skill", json!({"name":"nope"}));
        assert!(o.is_error, "an undeclared argument is refused: {}", o.text);
        assert!(o.text.contains("unknown argument") && o.text.contains("name"), "the refusal names the property: {}", o.text);
    }

    #[test]
    fn a_system_skill_is_listed_for_the_model_with_its_own_scope() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("builtin_skills");
        for name in ["ordinary", "dynamic-workflows"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\nbody")).unwrap();
        }
        std::fs::write(root.join("index.json"), r#"{"schemaVersion":1,"skills":[{"id":"ordinary"}]}"#).unwrap();
        std::fs::write(root.join("system_skills.json"), r#"{"schemaVersion":1,"skills":[{"id":"dynamic-workflows"}]}"#).unwrap();
        let st = SkillTool::new(vec![("builtin".into(), root)]);
        let rows = st.available();
        let row = rows.iter().find(|s| s.name == "dynamic-workflows").expect("a system skill is in the model's list");
        assert_eq!(row.scope, "system");
        assert_eq!(row.id, "system:dynamic-workflows");
        assert!(st.description().contains("dynamic-workflows"), "and in the list the model reads: {}", st.description());
        assert_eq!(rows.iter().find(|s| s.name == "ordinary").unwrap().scope, "builtin");
    }

    #[test]
    fn a_skill_under_the_cap_comes_back_whole_and_the_manual_keeps_its_own() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("skills");
        let write = |name: &str, body: String| {
            std::fs::create_dir_all(root.join(name)).unwrap();
            std::fs::write(root.join(name).join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\n{body}")).unwrap();
        };
        // 40 000 chars: past the old 30 000-char cap, under the general byte cap.
        write("big", "x".repeat(40_000));
        // The authoring manual: past the general cap, under its own.
        write("dynamic-workflows", "y".repeat(150_000));
        // Past every cap: truncated.
        write("over", "z".repeat(150_000));
        let mut r = Registry::with_builtin();
        r.register(Arc::new(SkillTool::new(vec![("user".into(), root)])));
        let ctx = ctx_for_tests(d.path());
        let o = r.execute(&ctx, "Skill", json!({"skill":"big"}));
        assert_eq!(o.meta["truncated"], json!(false), "40 000 chars is under the general cap");
        assert_eq!(o.meta["content"].as_str().unwrap().matches('x').count(), 40_000);
        let o = r.execute(&ctx, "Skill", json!({"skill":"dynamic-workflows"}));
        assert_eq!(o.meta["truncated"], json!(false), "the manual keeps its own, larger cap");
        assert_eq!(o.meta["content"].as_str().unwrap().matches('y').count(), 150_000);
        let o = r.execute(&ctx, "Skill", json!({"skill":"over"}));
        assert_eq!(o.meta["truncated"], json!(true), "past the general cap, a normal skill is cut");
        assert_eq!(o.meta["content"].as_str().unwrap().matches('z').count(), MAX_SKILL_BYTES);
    }
}
