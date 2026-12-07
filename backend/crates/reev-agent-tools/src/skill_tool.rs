//! Skill tool: loads a SKILL.md body on demand through `reev_extensions::skills` (same roots/priority as the
//! extension services, so plugin and workspace skills resolve identically).
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use reev_extensions::skills;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;

pub const MAX_SKILL_CHARS: usize = 30_000;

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
        skills::list_skills(&self.roots, &self.disabled).into_iter().filter(|s| s.enabled).collect()
    }
}

impl Tool for SkillTool {
    fn name(&self) -> &str {
        "Skill"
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
        let mut body = s.body.clone();
        let truncated = body.chars().count() > MAX_SKILL_CHARS;
        if truncated {
            body = body.chars().take(MAX_SKILL_CHARS).collect();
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
}
