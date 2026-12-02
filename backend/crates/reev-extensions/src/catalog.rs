//! Mention catalog for the composer (`/`, `$`, `@` popups): plugins, skills, subagents, commands.
use serde_json::{json, Value};

/// Build the catalog JSON consumed by the Flutter `mentionCatalogProvider`.
/// `/` = commands + agents (not skills); `$` = skills only; `@` = plugins (+files/sessions served elsewhere).
pub fn build(commands: &[Value], agents: &[Value], skills: &[Value], plugins: &[Value]) -> Value {
    let enabled = |v: &&Value| v.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
    json!({
        "commands": commands.iter().filter(enabled).collect::<Vec<_>>(),
        "agents": agents.iter().filter(enabled).collect::<Vec<_>>(),
        "skills": skills.iter().filter(enabled).collect::<Vec<_>>(),
        "plugins": plugins,
    })
}
