//! Host service channels (skills, subagents, commands, hooks, output-style, mcp-sync, plugins,
//! mention-catalog) as `reev_protocol::services::Service` implementations.
use crate::{subagent_runs, agent_runtime, automations, bundles, catalog, commands, compat, hook_trust, hooks, instructions, mcp, output_style, plugin_sync, plugins, scheduler, skill_sync, skills, slash, subagents, tool_search};
use crate::settings_sync::SettingsSyncSvc;
use crate::skill_registry::SkillRegistrySvc;
use reev_protocol::services::{svc_err, Service, ServiceRegistry, SvcResult};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type E = (String, String);
fn bad(m: &str) -> E {
    svc_err("proto.invalidPayload", m)
}
fn io(e: std::io::Error) -> E {
    svc_err("fault.service.io", &e.to_string())
}
fn s<'a>(p: &'a Value, k: &str) -> Result<&'a str, E> {
    p.get(k)
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| bad(k))
}
fn opt_path(p: &Value, k: &str) -> Option<PathBuf> {
    p.get(k)
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Shared environment: the user's home directory (storage root is `<home>/.zcode`).
#[derive(Clone)]
pub struct Env {
    pub home: PathBuf,
}
/// Settings file for an Env home (`<home>/.zcode/v2/setting.json`).
pub fn env_settings_file(home: &Path) -> PathBuf {
    home.join(".zcode").join("v2").join("setting.json")
}
impl Env {
    fn storage(&self) -> PathBuf {
        self.home.join(".zcode")
    }
    fn state_path(&self, name: &str) -> PathBuf {
        self.storage().join("v2").join(name)
    }
    fn read_set(&self, name: &str) -> HashSet<String> {
        fs::read_to_string(self.state_path(name))
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
            .unwrap_or_default()
            .into_iter()
            .collect()
    }
    fn toggle(&self, name: &str, id: &str, enabled: bool) -> Result<(), E> {
        let mut set = self.read_set(name);
        if enabled {
            set.remove(id);
        } else {
            set.insert(id.to_string());
        }
        let mut v: Vec<_> = set.into_iter().collect();
        v.sort();
        let p = self.state_path(name);
        fs::create_dir_all(p.parent().unwrap()).map_err(io)?;
        fs::write(p, serde_json::to_vec_pretty(&v).unwrap()).map_err(io)
    }
    /// Installed records for the plugins overview / mention catalog.
    fn plugins(&self) -> Vec<plugins::InstalledPlugin> {
        plugins::read_installed(&self.storage().join("plugins"))
    }
    fn plugin_roots(&self) -> Vec<plugins::PluginRoot> {
        plugins::enabled_plugin_roots(&self.home, &plugins::read_plugin_config(&self.home))
    }
    /// Every root a skill can come from, highest priority first: workspace, user, the shipped
    /// bundle, plugin bundles, Claude-compat dirs. Shared with the Skill tool (`inproc::skill_tool_for`)
    /// so the page, the mention catalog, slash resolution and the tool all see the same catalog.
    pub fn skill_roots(&self, ws: Option<&Path>) -> Vec<(String, PathBuf)> {
        let mut r = vec![];
        if let Some(w) = ws {
            r.push(("workspace".to_string(), w.join(".zcode").join("skills")));
            r.push(("workspace".to_string(), w.join(".agents").join("skills")));
        }
        r.push(("user".into(), self.storage().join("skills")));
        r.push(("user".into(), self.home.join(".agents").join("skills")));
        // The shipped bundle (`<home>/.zcode/assets/builtin_skills`, seeded from the app assets) belongs
        // here too. Without this root the Skills page, `skills/catalog` and slash resolution see only the
        // on-disk roots, while the model's per-turn list (`skills_live`) and the Skill tool see the whole
        // bundle: the page then shows fewer skills than the model can already invoke. Lowest-priority
        // builtin scope, so a workspace or user skill with the same name still wins.
        if let Some(bundle) = crate::skill_registry::resolve_bundle_dir(&self.home) {
            r.push(("builtin".into(), bundle));
        }
        for p in self.plugin_roots() {
            // The scope carries the plugin id: two plugins may ship a skill of the same name, and a
            // bare "plugin" scope would give both the id `plugin:<name>` - one switch would then move
            // both, and the tool could not tell them apart. `plugin:<pluginId>:<name>` keeps them apart.
            let scope = format!("plugin:{}", p.plugin_id);
            r.extend(p.skill_roots().into_iter().map(|root| (scope.clone(), root)));
        }
        r.extend(self.claude_dirs(ws, "skills").into_iter().map(|d| ("claude".to_string(), d)));
        r
    }
    /// `.claude/<kind>` dirs (user + workspace) that exist, for Claude Code compatibility.
    fn claude_dirs(&self, ws: Option<&Path>, kind: &str) -> Vec<PathBuf> {
        compat::claude_roots(&self.home, ws)[kind].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(PathBuf::from)).collect()
    }
    /// Ids the user switched off, in the `scope:name` form the Skills page writes and
    /// `skills::list_skills` expects.
    pub fn disabled_skills(&self) -> HashSet<String> {
        self.read_set("skills-disabled.json")
    }
    fn skills(&self, ws: Option<&Path>) -> Vec<skills::Skill> {
        // One row per name: the same skill can exist in more than one scope (a user copy of a bundled
        // skill, two plugins shipping one name). The winner is chosen by scope precedence and carries
        // the scopes it shadows, so the page and the mention popup agree on what one row is.
        let roots = self.skill_roots(ws);
        // The catalog view: a system skill ships always-on with no switch, so it is not offered here
        // (the model's per-turn list and the Skill tool still see it - `skills::mark_system`).
        skills::collapse_by_name(skills::without_system(
            skills::list_skills(&roots, &self.disabled_skills()),
            &skills::system_skill_ids_in(&roots),
        ))
    }
    pub fn agents(&self, ws: Option<&Path>) -> (Vec<Value>, Vec<Value>) {
        // Mention-catalog view: canonical profiles only (no runtime aliases).
        let state = subagents::read_state(&self.storage());
        let builtins = subagents::create_built_in_agents(&state);
        let mut diags = vec![];
        let (mut user_agents, d) = subagents::list_agents(&self.storage().join("agents"), "user");
        diags.extend(d);
        let mut ws_agents = vec![];
        if let Some(w) = ws {
            let (mut a, d) = subagents::list_agents(&w.join(".zcode").join("agents"), "workspace");
            ws_agents.append(&mut a);
            diags.extend(d);
        }
        for d in self.claude_dirs(ws, "agents") {
            let (mut a, dd) = subagents::list_agents(&d, "workspace");
            ws_agents.append(&mut a);
            diags.extend(dd);
        }
        let reserved: HashSet<String> = builtins.iter().chain(user_agents.iter()).chain(ws_agents.iter())
            .filter_map(|a| a["name"].as_str().map(String::from)).collect();
        let (plugin_profiles, _, pd) = subagents::discover_plugin_agents(&self.home, &state, &reserved);
        diags.extend(pd);
        let all = subagents::apply_runtime_precedence(
            [builtins, user_agents, ws_agents, plugin_profiles].concat(),
        );
        (subagents::attach_enabled_state(all, &state), diags)
    }
    /// The Agent tool's `<system-reminder>` listing: every enabled profile with its tool surface,
    /// from the same discovery the mention catalog uses, so a type the UI offers is a type the model
    /// is told about. `None` when nothing is enabled.
    pub fn agent_listing(&self, ws: Option<&Path>) -> Option<String> {
        let (agents, _) = self.agents(ws);
        subagents::agent_listing_block(&agents)
    }

    /// The colour the profile was given in settings, for the Agent tool call's own input. The card
    /// paints a subagent name with this colour; None means the name matches no enabled profile or that
    /// profile has no colour, and the card falls back to the name hash, which is what every card did
    /// before this existed.
    pub fn agent_color(&self, ws: Option<&Path>, name: &str) -> Option<String> {
        let wanted = name.trim();
        if wanted.is_empty() {
            return None;
        }
        let (agents, _) = self.agents(ws);
        agents
            .iter()
            .find(|a| {
                a["enabled"].as_bool().unwrap_or(true)
                    && a["name"].as_str().map(|n| n.eq_ignore_ascii_case(wanted)).unwrap_or(false)
            })
            .and_then(|a| a["color"].as_str())
            .and_then(subagents::color_name)
            .map(String::from)
    }
    fn commands(&self, ws: Option<&Path>) -> Vec<Value> {
        let disabled = self.read_set("commands-disabled.json");
        let mut out = commands::list_commands(&self.storage().join("commands"), &disabled);
        if let Some(w) = ws {
            out.extend(commands::list_commands(
                &w.join(".zcode").join("commands"),
                &disabled,
            ));
        }
        for d in self.claude_dirs(ws, "commands") {
            out.extend(commands::list_commands(&d, &disabled));
        }
        for p in self.plugin_roots() {
            for root in p.command_roots() {
                out.extend(commands::list_commands(&root, &disabled));
            }
        }
        out
    }
}

fn within(path: &Path, roots: &[PathBuf]) -> bool {
    let Some(parent) = path.parent().and_then(|p| fs::canonicalize(p).ok()) else {
        return false;
    };
    roots
        .iter()
        .filter_map(|r| fs::canonicalize(r).ok())
        .any(|r| parent == r || parent.starts_with(&r))
}
/// validateUserAgentConfig + assertNotBuiltInName: 3-50 chars, [a-zA-Z0-9-],
/// description and system prompt required, built-in names reserved.
fn validate_agent_config(cfg: &Value) -> Result<String, E> {
    let name = cfg.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
    if name.len() < 3 || name.len() > 50 {
        return Err(bad("Name must be between 3 and 50 characters"));
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(bad("Name can only contain letters, numbers, and hyphens"));
    }
    if subagents::BUILT_IN_AGENT_NAMES.contains(&name) {
        return Err(bad("agent name is reserved by a built-in agent"));
    }
    if cfg.get("description").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty() {
        return Err(bad("Description is required"));
    }
    if cfg.get("systemPrompt").and_then(|v| v.as_str()).unwrap_or("").trim().is_empty() {
        return Err(bad("System prompt is required"));
    }
    Ok(name.to_string())
}

fn file_stem_safe(name: &str) -> Result<String, E> {
    let n = name.trim().trim_start_matches('/');
    if n.is_empty() || n.contains(['/', '\\']) || n.starts_with('.') {
        Err(bad("name"))
    } else {
        Ok(n.to_string())
    }
}

// ---------------------------------------------------------------- skills
pub struct SkillsSvc(pub Env);
impl Service for SkillsSvc {
    fn channel(&self) -> &'static str {
        "skills"
    }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "list",
            "setEnabled",
            "copyToCommon",
            "removeFromCommon",
            "deleteSkill",
            "catalog",
            "invoke",
            "resolveSlash",
            "files",
            "listModes",
            "saveMode",
        ]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let ws = opt_path(&p, "workspacePath");
        match c {
            "catalog" => Ok(json!({"skills": skills::catalog_entries(&self.0.skills(ws.as_deref()), p.get("maxDescription").and_then(|v| v.as_u64()).unwrap_or(200) as usize)})),
            "invoke" => {
                let all = self.0.skills(ws.as_deref());
                let name = s(&p, "name")?;
                let sk = all.iter().find(|k| k.enabled && k.name.eq_ignore_ascii_case(name)).ok_or_else(|| svc_err("fault.service.notFound", name))?;
                Ok(json!({"name": sk.name, "prompt": skills::render_invocation(sk, p.get("arguments").and_then(|v| v.as_str()).unwrap_or("")), "files": skills::bundled_files(sk)}))
            }
            "resolveSlash" => {
                let all = self.0.skills(ws.as_deref());
                Ok(match skills::resolve_slash(&all, s(&p, "input")?) {
                    Some((sk, args)) => json!({"match": {"name": sk.name, "arguments": args, "prompt": skills::render_invocation(sk, &args)}}),
                    None => json!({"match": null}),
                })
            }
            "files" => {
                let all = self.0.skills(ws.as_deref());
                let id = s(&p, "skillId")?;
                let sk = all.iter().find(|k| k.id == id).ok_or_else(|| svc_err("fault.service.notFound", id))?;
                Ok(json!({"files": skills::bundled_files(sk)}))
            }
            "listModes" => Ok(json!({"modes": skills::read_modes(&self.0.storage().join("v2"))})),
            "saveMode" => { skills::save_mode(&self.0.storage().join("v2"), p.get("mode").cloned().ok_or_else(|| bad("mode"))?).map_err(|e| bad(&e))?; Ok(Value::Null) }
            "list" => Ok(
                json!({"skills": self.0.skills(ws.as_deref()).iter().map(|k| k.to_json()).collect::<Vec<_>>(), "diagnostics": []}),
            ),
            "setEnabled" => {
                self.0.toggle(
                    "skills-disabled.json",
                    s(&p, "skillId")?,
                    p.get("enabled")
                        .and_then(|v| v.as_bool())
                        .ok_or_else(|| bad("enabled"))?,
                )?;
                Ok(Value::Null)
            }
            "deleteSkill" | "removeFromCommon" | "copyToCommon" => {
                let id = s(&p, "skillId")?;
                let all = self.0.skills(ws.as_deref());
                let sk = all
                    .iter()
                    .find(|k| k.id == id)
                    .ok_or_else(|| svc_err("fault.service.notFound", id))?;
                let mut roots = vec![
                    self.0.storage().join("skills"),
                    self.0.home.join(".agents").join("skills"),
                ];
                if let Some(w) = &ws {
                    roots.push(w.join(".zcode").join("skills"));
                    roots.push(w.join(".agents").join("skills"));
                }
                match c {
                    "deleteSkill" => {
                        skills::delete_skill(sk, &roots)
                            .map_err(|e| svc_err("fault.service.forbidden", &e))?;
                        Ok(Value::Null)
                    }
                    "removeFromCommon" => {
                        let common = ws
                            .as_ref()
                            .map(|w| w.join(".zcode").join("skills"))
                            .unwrap_or_else(|| self.0.storage().join("skills"));
                        skills::delete_skill(sk, &[common])
                            .map_err(|e| svc_err("fault.service.forbidden", &e))?;
                        Ok(Value::Null)
                    }
                    _ => {
                        let common = ws
                            .as_ref()
                            .map(|w| w.join(".zcode").join("skills"))
                            .unwrap_or_else(|| self.0.storage().join("skills"));
                        let src = sk.path.parent().ok_or_else(|| bad("path"))?;
                        let dst = common.join(src.file_name().ok_or_else(|| bad("path"))?);
                        copy_dir(src, &dst).map_err(io)?;
                        Ok(json!({"newPath": dst.join("SKILL.md").to_string_lossy()}))
                    }
                }
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}
fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let t = e.file_type()?;
        if t.is_dir() {
            copy_dir(&e.path(), &dst.join(e.file_name()))?;
        } else if t.is_file() {
            fs::copy(e.path(), dst.join(e.file_name()))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- subagents
pub struct SubagentsSvc(pub Env);
impl Service for SubagentsSvc {
    fn channel(&self) -> &'static str {
        "subagents"
    }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "list",
            "setEnabled",
            "setBuiltInModelOverride",
            "setPluginAgentModelOverride",
            "getPrimaryUserAgentsDirectory",
            "createAgent",
            "updateAgent",
            "deleteAgent",
        ]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let ws = opt_path(&p, "workspacePath");
        let dir_for = |scope: &str| -> Result<PathBuf, E> {
            if scope == "workspace" {
                Ok(ws
                    .clone()
                    .ok_or_else(|| bad("workspacePath"))?
                    .join(".zcode")
                    .join("agents"))
            } else {
                Ok(self.0.storage().join("agents"))
            }
        };
        match c {
            "list" => {
                // Mirrors subagentsService.list: builtins + user + workspace + plugin
                // runtime agents, precedence by name, enabled state from agents-state.json.
                let mode = p.get("mode").and_then(|v| v.as_str()).unwrap_or("allRuntimeScopes");
                let state = subagents::read_state(&self.0.storage());
                let builtins = subagents::create_built_in_agents(&state);
                let mut diags = vec![];
                let (mut user_agents, d) = subagents::list_agents(&self.0.storage().join("agents"), "user");
                diags.extend(d);
                let mut ws_agents = vec![];
                if mode != "settingsUserOnly" {
                    if let Some(w) = &ws {
                        let (mut a, d) = subagents::list_agents(&w.join(".zcode").join("agents"), "workspace");
                        ws_agents.append(&mut a);
                        diags.extend(d);
                    }
                    for d in self.0.claude_dirs(ws.as_deref(), "agents") {
                        let (mut a, dd) = subagents::list_agents(&d, "workspace");
                        ws_agents.append(&mut a);
                        diags.extend(dd);
                    }
                }
                user_agents.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
                ws_agents.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
                let reserved: HashSet<String> = builtins.iter().chain(user_agents.iter()).chain(ws_agents.iter())
                    .filter_map(|a| a["name"].as_str().map(String::from)).collect();
                let (plugin_profiles, plugin_runtime, pd) =
                    subagents::discover_plugin_agents(&self.0.home, &state, &reserved);
                diags.extend(pd);
                let discovered = if mode == "settingsUserOnly" {
                    [builtins, user_agents.clone()].concat()
                } else {
                    subagents::apply_runtime_precedence(
                        [builtins, user_agents.clone(), ws_agents, plugin_runtime].concat(),
                    )
                };
                let agents = subagents::attach_enabled_state(discovered, &state);
                let user_out: Vec<Value> = agents
                    .iter()
                    .filter(|a| a["source"].as_str() == Some("user"))
                    .cloned()
                    .collect();
                let plugin_out = subagents::attach_enabled_state(plugin_profiles, &state);
                // The hub owns the home directory, so user scope is always available
                // (original gates it to the desktop runtime).
                Ok(json!({"agents": agents, "userAgents": user_out, "pluginAgents": plugin_out,
                    "capability": {"userScopeAvailable": true}, "diagnostics": diags}))
            }
            "setBuiltInModelOverride" => {
                let name = s(&p, "agentName")?;
                let mut st = subagents::read_state(&self.0.storage());
                let mut overrides = st["builtInModelSelectionOverrides"]
                    .as_object()
                    .cloned()
                    .unwrap_or_default();
                match p.get("modelSelection").and_then(subagents::normalize_model_selection) {
                    Some(sel) => {
                        overrides.insert(name.to_string(), sel);
                    }
                    None => {
                        overrides.remove(name);
                    }
                }
                st["builtInModelSelectionOverrides"] = Value::Object(overrides);
                subagents::write_state(&self.0.storage(), &st).map_err(io)?;
                Ok(Value::Null)
            }
            "setPluginAgentModelOverride" => {
                let id = s(&p, "agentId")?;
                if !id.starts_with("plugin:") || id.trim() != id {
                    return Err(bad("agentId"));
                }
                let mut st = subagents::read_state(&self.0.storage());
                let mut overrides = st["pluginAgentModelSelectionOverrides"]
                    .as_object()
                    .cloned()
                    .unwrap_or_default();
                match p.get("modelSelection").and_then(subagents::normalize_model_selection) {
                    Some(sel) => {
                        overrides.insert(id.to_string(), sel);
                    }
                    None => {
                        overrides.remove(id);
                    }
                }
                st["pluginAgentModelSelectionOverrides"] = Value::Object(overrides);
                subagents::write_state(&self.0.storage(), &st).map_err(io)?;
                Ok(Value::Null)
            }
            "setEnabled" => {
                subagents::set_enabled(
                    &self.0.storage(),
                    s(&p, "agentId")?,
                    p.get("enabled")
                        .and_then(|v| v.as_bool())
                        .ok_or_else(|| bad("enabled"))?,
                )
                .map_err(io)?;
                Ok(Value::Null)
            }
            "getPrimaryUserAgentsDirectory" => {
                Ok(json!({"path": self.0.storage().join("agents").to_string_lossy()}))
            }
            "createAgent" | "updateAgent" => {
                let cfg = p
                    .get("config")
                    .filter(|v| v.is_object())
                    .ok_or_else(|| bad("config"))?;
                let name = validate_agent_config(cfg)?;
                let scope = p.get("scope").and_then(|v| v.as_str()).unwrap_or("user");
                let dir = dir_for(scope)?;
                let path = dir.join(format!("{}.md", name.to_lowercase()));
                if c == "createAgent" && path.exists() {
                    return Err(svc_err("fault.service.conflict", "agent exists"));
                }
                if c == "updateAgent" {
                    if let Some(old) = opt_path(&p, "oldFilePath").filter(|o| *o != path) {
                        if path.exists() {
                            return Err(svc_err("fault.service.conflict", "agent exists"));
                        }
                        if within(&old, &[dir.clone()]) {
                            let _ = fs::remove_file(&old);
                        }
                    }
                }
                let content = subagents::serialize_subagent(cfg);
                // Parse before writing so a serializer regression never lands a bad profile.
                let agent = match subagents::parse_subagent(&content, &path.to_string_lossy(), scope) {
                    subagents::Parsed::Agent(a) => a,
                    subagents::Parsed::Diagnostic { message, .. } => return Err(bad(&message)),
                };
                fs::create_dir_all(&dir).map_err(io)?;
                fs::write(&path, content).map_err(io)?;
                // Disabled state is keyed by agent id; a rename must move the old record.
                if c == "updateAgent" {
                    if let Some(old_id) = p.get("agentId").and_then(|v| v.as_str()) {
                        let new_id = agent["id"].as_str().unwrap_or("");
                        if old_id != new_id {
                            let mut st = subagents::read_state(&self.0.storage());
                            let mut ids: Vec<String> = st["disabledAgentIds"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect();
                            if ids.contains(&old_id.to_string()) {
                                ids.retain(|i| i != old_id);
                                ids.push(new_id.to_string());
                                ids.sort();
                                st["disabledAgentIds"] = json!(ids);
                                subagents::write_state(&self.0.storage(), &st).map_err(io)?;
                            }
                        }
                    }
                }
                Ok(json!({"agent": agent}))
            }
            "deleteAgent" => {
                let f = PathBuf::from(s(&p, "filePath")?);
                let mut roots = vec![self.0.storage().join("agents")];
                if let Some(w) = &ws {
                    roots.push(w.join(".zcode").join("agents"));
                }
                if !within(&f, &roots) || f.extension().is_none_or(|e| e != "md") {
                    return Err(svc_err("fault.service.forbidden", "outside agent roots"));
                }
                fs::remove_file(f).map_err(io)?;
                // Deleting an agent also drops its disabled-state record.
                if let Some(id) = p.get("agentId").and_then(|v| v.as_str()) {
                    let mut st = subagents::read_state(&self.0.storage());
                    let mut ids: Vec<String> = st["disabledAgentIds"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect();
                    if ids.contains(&id.to_string()) {
                        ids.retain(|i| i != id);
                        st["disabledAgentIds"] = json!(ids);
                        subagents::write_state(&self.0.storage(), &st).map_err(io)?;
                    }
                }
                Ok(Value::Null)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- commands
pub struct CommandsSvc(pub Env);
impl Service for CommandsSvc {
    fn channel(&self) -> &'static str {
        "commands"
    }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "list",
            "listAll",
            "writeCommandFile",
            "updateCommandFile",
            "deleteCommandFile",
            "setCommandEnabled",
            "getPrimaryUserCommandsDirectory",
        ]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let ws = opt_path(&p, "workspacePath");
        let user_dir = self.0.storage().join("commands");
        if c == "listAll" {
            let disabled = self.0.read_set("commands-disabled.json");
            let mut ws_cmds = vec![];
            if let Some(w) = &ws {
                ws_cmds.extend(commands::list_commands(&w.join(".zcode").join("commands"), &disabled));
                ws_cmds.extend(commands::list_commands(&w.join(".claude").join("commands"), &disabled));
            }
            let mut user_cmds = commands::list_commands(&user_dir, &disabled);
            user_cmds.extend(commands::list_commands(&self.0.home.join(".claude").join("commands"), &disabled));
            let mut plugin_cmds = vec![];
            for pl in self.0.plugin_roots() { for root in pl.command_roots() { plugin_cmds.extend(commands::list_commands(&root, &disabled)); } }
            let skill_cmds: Vec<Value> = self.0.skills(ws.as_deref()).iter().filter(|k| k.enabled).map(|k| json!({"name": k.name, "description": k.description, "path": k.path.to_string_lossy(), "enabled": true})).collect();
            // commands the CLI agent runtime registered (lowest precedence); `includeRuntime:false` opts out
            let runtime_cmds = if p.get("includeRuntime").and_then(|v| v.as_bool()).unwrap_or(true) { agent_runtime::catalog(&self.0.home) } else { vec![] };
            let all = slash::merge(vec![("workspace", ws_cmds), ("user", user_cmds), ("plugin", plugin_cmds), ("skill", skill_cmds), ("runtime", runtime_cmds)], p.get("includeDisabled").and_then(|v| v.as_bool()).unwrap_or(false));
            return Ok(json!({"commands": all}));
        }
        let roots = |ws: &Option<PathBuf>| {
            let mut r = vec![user_dir.clone()];
            if let Some(w) = ws {
                r.push(w.join(".zcode").join("commands"));
            }
            r
        };
        match c {
            "list" => Ok(json!({"commands": self.0.commands(ws.as_deref())})),
            "getPrimaryUserCommandsDirectory" => Ok(json!({"path": user_dir.to_string_lossy()})),
            "writeCommandFile" | "updateCommandFile" => {
                let cfg = p
                    .get("config")
                    .filter(|v| v.is_object())
                    .ok_or_else(|| bad("config"))?;
                let name = file_stem_safe(cfg.get("name").and_then(|v| v.as_str()).unwrap_or(""))?;
                let dir = if p.get("storageLevel").and_then(|v| v.as_str()) == Some("workspace") {
                    ws.clone()
                        .ok_or_else(|| bad("workspacePath"))?
                        .join(".zcode")
                        .join("commands")
                } else {
                    user_dir.clone()
                };
                let path = dir.join(format!("{name}.md"));
                let existing =
                    fs::read_to_string(opt_path(&p, "oldFilePath").unwrap_or(path.clone())).ok();
                if c == "writeCommandFile" && path.exists() {
                    return Err(svc_err("fault.service.conflict", "command exists"));
                }
                let g = |k: &str| cfg.get(k).and_then(|v| v.as_str());
                fs::create_dir_all(&dir).map_err(io)?;
                fs::write(
                    &path,
                    commands::generate_command_file(
                        g("prompt").unwrap_or(""),
                        g("description"),
                        g("argumentHint"),
                        existing.as_deref(),
                    ),
                )
                .map_err(io)?;
                if let Some(old) =
                    opt_path(&p, "oldFilePath").filter(|o| *o != path && within(o, &roots(&ws)))
                {
                    let _ = fs::remove_file(old);
                }
                let parsed = commands::parse_command_file(
                    &fs::read_to_string(&path).map_err(io)?,
                    &path.to_string_lossy(),
                )
                .ok_or_else(|| bad("parse"))?;
                Ok(
                    json!({"command": {"name": parsed.name, "prompt": parsed.prompt, "description": parsed.description, "argumentHint": parsed.argument_hint, "filePath": parsed.file_path, "enabled": true}}),
                )
            }
            "deleteCommandFile" => {
                let f = PathBuf::from(s(&p, "filePath")?);
                if !within(&f, &roots(&ws)) {
                    return Err(svc_err("fault.service.forbidden", "outside command roots"));
                }
                fs::remove_file(f).map_err(io)?;
                Ok(Value::Null)
            }
            "setCommandEnabled" => {
                let f = PathBuf::from(s(&p, "filePath")?);
                let stem = f
                    .file_stem()
                    .and_then(|x| x.to_str())
                    .ok_or_else(|| bad("filePath"))?;
                self.0.toggle(
                    "commands-disabled.json",
                    &format!("/{stem}"),
                    p.get("enabled")
                        .and_then(|v| v.as_bool())
                        .ok_or_else(|| bad("enabled"))?,
                )?;
                Ok(Value::Null)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- hooks (user scope, legacy ~/.claude/settings.json)
pub struct HooksSvc(pub Env);
impl Service for HooksSvc {
    fn channel(&self) -> &'static str {
        "hooks"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["loadHooks", "saveHooks", "templates", "match", "workspaceStatus", "trust", "revokeTrust"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        if c == "templates" {
            return Ok(json!({"templates": hooks::templates()}));
        }
        if matches!(c, "workspaceStatus" | "trust" | "revokeTrust") {
            let ws = PathBuf::from(s(&p, "workspacePath")?);
            let st = self.0.storage();
            return match c {
                "workspaceStatus" => {
                    let hooks = hook_trust::status(&st, &ws);
                    let bundle = hook_trust::bundle_digest(&hooks);
                    Ok(json!({"hooks": hooks, "bundleDigest": bundle}))
                }
                "trust" => hook_trust::grant(&st, &ws, s(&p, "hookDeclarationDigest")?, s(&p, "grantedAt")?).map(|_| Value::Null).map_err(|e| bad(&e)),
                _ => hook_trust::revoke(&st, &ws, s(&p, "hookDeclarationDigest")?).map(|r| json!({"revoked": r})).map_err(|e| bad(&e)),
            };
        }
        let path = self.0.home.join(".claude").join("settings.json");
        let cur: Value = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_else(|| json!({}));
        match c {
            "match" => {
                let all = hooks::from_legacy(&cur, "claude", "user");
                let m: Vec<Value> = hooks::matching(&all, s(&p, "event")?, p.get("tool").and_then(|v| v.as_str()).unwrap_or("")).into_iter().cloned().collect();
                Ok(json!({"hooks": m}))
            }
            "loadHooks" => Ok(
                json!({"hooks": hooks::from_legacy(&cur, "claude", "user"), "hooksEnabled": cur.get("disableAllHooks") != Some(&json!(true))}),
            ),
            "saveHooks" => {
                let list = p
                    .get("hooks")
                    .and_then(|h| h.as_array())
                    .ok_or_else(|| bad("hooks"))?;
                let mut root: Map<String, Value> = cur.as_object().cloned().unwrap_or_default();
                root.insert("hooks".into(), hooks::to_legacy(list)["hooks"].clone());
                mcp::write_text_atomic(
                    &path,
                    &format!(
                        "{}\n",
                        serde_json::to_string_pretty(&Value::Object(root)).unwrap()
                    ),
                )
                .map_err(io)?;
                Ok(Value::Null)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- output-style
pub struct OutputStyleSvc(pub Env);
impl Service for OutputStyleSvc {
    fn channel(&self) -> &'static str {
        "output-style"
    }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "listStyles",
            "addStyle",
            "updateStyle",
            "deleteStyle",
            "getUserStylesDirectory",
            "setActiveStyle",
            "getActiveStyle",
        ]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let h = &self.0.home;
        let cfg = |p: &Value| -> Result<(String, String, String), E> {
            let c = p.get("config").ok_or_else(|| bad("config"))?;
            let g = |k: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            Ok((g("name"), g("description"), g("content")))
        };
        match c {
            "listStyles" => Ok(json!({"styles": output_style::list_styles(h)})),
            "getUserStylesDirectory" => {
                Ok(json!({"path": output_style::user_dir(h).to_string_lossy()}))
            }
            "getActiveStyle" => Ok(json!({"styleId": output_style::get_active(h)})),
            "setActiveStyle" => {
                output_style::set_active(h, s(&p, "styleId")?).map_err(io)?;
                Ok(Value::Null)
            }
            "addStyle" => {
                let (n, d, ct) = cfg(&p)?;
                output_style::add_style(h, &file_stem_safe(&n)?, &n, &d, &ct).map_err(io)?;
                Ok(Value::Null)
            }
            "updateStyle" => {
                let (n, d, ct) = cfg(&p)?;
                output_style::add_style(h, &file_stem_safe(s(&p, "id")?)?, &n, &d, &ct)
                    .map_err(io)?;
                Ok(Value::Null)
            }
            "deleteStyle" => {
                output_style::delete_style(h, s(&p, "id")?)
                    .map_err(|e| svc_err("fault.service.forbidden", &e.to_string()))?;
                Ok(Value::Null)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- mcp-sync (directory-backed subset)
pub struct McpSyncSvc(pub Env);
impl Service for McpSyncSvc {
    fn channel(&self) -> &'static str {
        "mcp-sync"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["listLocalUserMcpCandidates", "loadMcpFromUserDirectory", "saveMcpToUserDirectory", "exportMcpServers", "importMcpServers"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let recs = mcp::effective_user_servers(&self.0.home);
        match c {
            "saveMcpToUserDirectory" => {
                let project = opt_path(&p, "projectPath");
                mcp::save(&self.0.home, project.as_deref(), s(&p, "action")?, s(&p, "name")?, p.get("config"), p.get("enabled").and_then(|v| v.as_bool()))
                    .map_err(|e| bad(&e))?;
                Ok(json!({"success": true}))
            }
            "exportMcpServers" => {
                let ids: Vec<String> = p.get("serverIds").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(|x| x.to_lowercase())).collect();
                let servers: Vec<Value> = recs.iter().filter(|r| ids.contains(&format!("{}:{}", r.source.as_str(), r.name.to_lowercase())))
                    .map(|r| json!({"name": r.name, "config": r.config, "enabled": r.enabled})).collect();
                Ok(json!({"servers": servers}))
            }
            "importMcpServers" => {
                let list = p.get("servers").and_then(|v| v.as_array()).ok_or_else(|| bad("servers"))?;
                let results = mcp::import(&self.0.home, list, s(&p, "localHomeDir")?, p.get("localWorkspacePath").and_then(|v| v.as_str()), p.get("remoteWorkspacePath").and_then(|v| v.as_str())).map_err(io)?;
                Ok(json!({"results": results}))
            }
            "listLocalUserMcpCandidates" => Ok(
                json!({"candidates": recs.iter().map(|r| json!({"id": format!("{}:{}", r.source.as_str(), r.name.to_lowercase()),
                "name": r.name, "config": r.config, "enabled": r.enabled, "source": r.source.as_str()})).collect::<Vec<_>>()}),
            ),
            "loadMcpFromUserDirectory" => Ok(
                json!({"servers": recs.iter().map(|r| json!({"name": r.name, "config": r.config, "enabled": r.enabled, "source": r.source.as_str(), "path": r.path.to_string_lossy()})).collect::<Vec<_>>()}),
            ),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- plugins (read-only overview; mutations need the CLI bridge)
pub struct PluginsSvc(pub Env);
impl Service for PluginsSvc {
    fn channel(&self) -> &'static str {
        "plugins"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["getOverview", "listPlugins", "installPlugin", "uninstallPlugin", "updatePlugin", "setPluginEnabled", "addPluginMarketplace",
          "removePluginMarketplace", "updatePluginMarketplace", "configurePlugin", "resetPluginConfig", "describePlugin", "validatePlugin", "cancelPluginOperation"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let agent = crate::plugins_agent::PluginsAgent::new(&self.0.home);
        let method = match c {
            "getOverview" => "plugins/overview",
            "listPlugins" => "plugins/list",
            "installPlugin" => "plugins/install",
            "uninstallPlugin" => "plugins/uninstall",
            "updatePlugin" => "plugins/update",
            "setPluginEnabled" => "plugins/setEnabled",
            "addPluginMarketplace" => "plugins/marketplace/add",
            "removePluginMarketplace" => "plugins/marketplace/remove",
            "updatePluginMarketplace" => "plugins/marketplace/update",
            "configurePlugin" => "plugins/configure",
            "resetPluginConfig" => "plugins/resetConfig",
            "describePlugin" => "plugins/describe",
            "validatePlugin" => "plugins/validate",
            "cancelPluginOperation" => "plugins/cancelOperation",
            _ => return Err(svc_err("fault.service.unknownCommand", c)),
        };
        let mut out = agent.handle(method, &p).unwrap_or_else(|| Err(("fault.service.unknownCommand".into(), c.into()))).map_err(|(code, m)| svc_err(&code, &m))?;
        if c == "getOverview" {
            // legacy discovery view (inline dirs + official cache + registry roots) stays alongside the store overview
            let legacy = json!({"plugins": self.0.plugins().iter().map(|x| json!({"name": x.id, "marketplace": x.marketplace, "rootPath": x.root.to_string_lossy(), "enabled": x.default_enabled})).collect::<Vec<_>>(), "marketplaces": []});
            out["plugins"] = legacy["plugins"].clone();
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- mention-catalog (additive: feeds the composer popups)
pub struct MentionCatalogSvc(pub Env);
impl Service for MentionCatalogSvc {
    fn channel(&self) -> &'static str {
        "mention-catalog"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["get"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        if c != "get" {
            return Err(svc_err("fault.service.unknownCommand", c));
        }
        let ws = opt_path(&p, "workspacePath");
        let skills: Vec<Value> = self
            .0
            .skills(ws.as_deref())
            .iter()
            .map(|k| k.to_json())
            .collect();
        let (agents, _) = self.0.agents(ws.as_deref());
        let plugins: Vec<Value> = self
            .0
            .plugins()
            .iter()
            .map(|x| json!({"id": x.id, "label": x.id, "marketplace": x.marketplace}))
            .collect();
        Ok(catalog::build(
            &self.0.commands(ws.as_deref()),
            &agents,
            &skills,
            &plugins,
        ))
    }
}

/// Register every extension channel into an existing hub registry.
pub fn register_all(reg: &mut ServiceRegistry, home: PathBuf) {
    // Client-side slash commands that need the live gate (`/mcp`). Installing here rather than in a host
    // means every build that has the extension layer answers the command, and the protocol keeps no
    // dependency on the manager.
    crate::slash::install_client_slash_commands();
    let env = Env { home };
    reg.register(Arc::new(SkillsSvc(env.clone())));
    reg.register(Arc::new(SubagentsSvc(env.clone())));
    reg.register(Arc::new(CommandsSvc(env.clone())));
    reg.register(Arc::new(HooksSvc(env.clone())));
    reg.register(Arc::new(OutputStyleSvc(env.clone())));
    reg.register(Arc::new(McpSyncSvc(env.clone())));
    reg.register(Arc::new(PluginsSvc(env.clone())));
    reg.register(Arc::new(AutomationsSvc(env.clone())));
    reg.register(Arc::new(ToolSearchSvc));
    reg.register(Arc::new(SkillSyncSvc(env.clone())));
    reg.register(Arc::new(PluginSyncSvc(env.clone())));
    reg.register(Arc::new(SubagentRunsSvc(env.clone(), Default::default())));
    reg.register(Arc::new(AgentRuntimeSvc(env.clone(), Default::default())));
    reg.register(Arc::new(InstructionsSvc(env.clone())));
    reg.register(Arc::new(SchedulerSvc(env.clone())));
    reg.register(Arc::new(StarterCatalogSvc(env.clone())));
    reg.register(Arc::new(McpPinsSvc(env.clone(), Default::default())));
    reg.register(Arc::new(PluginReviewSvc(env.clone())));
    reg.register(Arc::new(SkillsLiveSvc(env.clone(), Default::default())));
    reg.register(Arc::new(PluginRegistrySvc(env.clone())));
    reg.register(Arc::new(ClaudeCompatSvc(env.clone())));
    reg.register(Arc::new(SettingsSyncSvc(env.clone())));
    reg.register(Arc::new(SkillRegistrySvc(env.clone(), Default::default(), Default::default())));
    reg.register(Arc::new(MentionCatalogSvc(env)));
}


// ---------------------------------------------------------------- automations (cron + event tasks, auto-resume)
pub struct AutomationsSvc(pub Env);
impl AutomationsSvc {
    fn path(&self) -> PathBuf { self.0.state_path("automations.json") }
    fn load(&self) -> Vec<Value> { fs::read_to_string(self.path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
    fn save(&self, v: &[Value]) -> Result<(), E> {
        let p = self.path();
        fs::create_dir_all(p.parent().unwrap()).map_err(io)?;
        fs::write(p, serde_json::to_vec_pretty(v).unwrap()).map_err(io)
    }
    fn tasks(&self) -> Vec<automations::Task> { self.load().iter().filter_map(|v| automations::Task::from_json(v).ok()).collect() }
}
impl Service for AutomationsSvc {
    fn channel(&self) -> &'static str { "automations" }
    fn commands(&self) -> &'static [&'static str] { &["list", "save", "delete", "due", "markRun", "onEvent"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let mut all = self.load();
        match c {
            "list" => Ok(json!({"tasks": all})),
            "save" => {
                let t = p.get("task").ok_or_else(|| bad("task"))?;
                let parsed = automations::Task::from_json(t).map_err(|e| bad(&e))?;
                all.retain(|x| x["id"] != parsed.id.as_str());
                all.push(automations::to_json(&parsed));
                self.save(&all)?;
                Ok(Value::Null)
            }
            "delete" => { let id = s(&p, "id")?; all.retain(|x| x["id"] != id); self.save(&all)?; Ok(Value::Null) }
            "due" => {
                let now = p.get("nowMs").and_then(|v| v.as_i64()).ok_or_else(|| bad("nowMs"))?;
                Ok(json!({"due": automations::due(&self.tasks(), now).into_iter().map(|(id, at)| json!({"id": id, "scheduledMs": at})).collect::<Vec<_>>()}))
            }
            "markRun" => {
                let (id, at) = (s(&p, "id")?, p.get("atMs").and_then(|v| v.as_i64()).ok_or_else(|| bad("atMs"))?);
                let t = all.iter_mut().find(|x| x["id"] == id).ok_or_else(|| svc_err("fault.service.notFound", id))?;
                t["lastRunMs"] = json!(at);
                self.save(&all)?;
                Ok(Value::Null)
            }
            "onEvent" => {
                let tasks = self.tasks();
                Ok(json!({"tasks": automations::on_event(&tasks, s(&p, "event")?).into_iter().map(automations::to_json).collect::<Vec<_>>()}))
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- tool-search (stateless: caller passes the tool list)
pub struct ToolSearchSvc;
fn entries(p: &Value) -> Result<Vec<tool_search::ToolEntry>, E> {
    Ok(p.get("tools").and_then(|t| t.as_array()).ok_or_else(|| bad("tools"))?.iter().map(|t| {
        let g = |k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        tool_search::ToolEntry { server: g("server"), name: g("name"), description: g("description"), schema: t.get("inputSchema").cloned().unwrap_or(json!({"type": "object"})) }
    }).collect())
}
impl Service for ToolSearchSvc {
    fn channel(&self) -> &'static str { "tool-search" }
    fn commands(&self) -> &'static [&'static str] { &["search", "listing", "load"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let idx = tool_search::ToolIndex::new(entries(&p)?);
        match c {
            "search" => {
                let hits = idx.search(s(&p, "query")?, p.get("limit").and_then(|v| v.as_u64()).unwrap_or(5) as usize);
                Ok(json!({"tools": hits.iter().map(|t| json!({"name": tool_search::ToolIndex::qualified(t), "description": t.description})).collect::<Vec<_>>()}))
            }
            "listing" => Ok(json!({"tools": idx.compact_listing(p.get("maxDescription").and_then(|v| v.as_u64()).unwrap_or(80) as usize),
                "tokens": {"compact": idx.token_estimate(true), "full": idx.token_estimate(false)}})),
            "load" => {
                let names: Vec<String> = p.get("names").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                Ok(json!({"tools": idx.load(&names)}))
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- plugin-registry (installable bundles)
pub struct PluginRegistrySvc(pub Env);
impl Service for PluginRegistrySvc {
    fn channel(&self) -> &'static str { "plugin-registry" }
    fn commands(&self) -> &'static [&'static str] { &["list", "installLocal", "installRemote", "setEnabled", "uninstall", "components"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let reg = bundles::Registry { root: self.0.storage().join("plugins") };
        match c {
            "list" => Ok(json!({"plugins": reg.list().into_iter().map(|mut r| { if let Some(ip) = r["installPath"].as_str().map(PathBuf::from) { r["components"] = bundles::components(&ip); } r }).collect::<Vec<_>>()})),
            "installLocal" => {
                let rec = reg.install_local(&PathBuf::from(s(&p, "path")?), p.get("marketplace").and_then(|v| v.as_str()).unwrap_or("local")).map_err(|e| bad(&e))?;
                Ok(json!({"plugin": rec}))
            }
            "installRemote" => {
                let source = p.get("source").cloned().ok_or_else(|| bad("source"))?;
                let marketplace = p.get("marketplace").and_then(|v| v.as_str()).unwrap_or("remote");
                let staged_parent = self.0.storage().join("plugins").join(".staging");
                std::fs::create_dir_all(&staged_parent).map_err(io)?;
                let staged = crate::plugin_install::stage_from_source(&source, &staged_parent, &crate::plugin_install::http_get_ureq).map_err(|e| svc_err("fault.service.install", &e))?;
                let report = crate::plugin_install::report_json(&staged);
                let rec = reg.install_staged(&staged.dir, marketplace, report).map_err(|e| svc_err("fault.service.install", &e))?;
                Ok(json!({"plugin": rec}))
            }
            "setEnabled" => {
                let ok = reg.set_enabled(s(&p, "id")?, p.get("enabled").and_then(|v| v.as_bool()).ok_or_else(|| bad("enabled"))?).map_err(io)?;
                if ok { Ok(Value::Null) } else { Err(svc_err("fault.service.notFound", "plugin")) }
            }
            "uninstall" => {
                let ok = reg.uninstall(s(&p, "id")?, p.get("removeCache").and_then(|v| v.as_bool()).unwrap_or(true)).map_err(io)?;
                Ok(json!({"removed": ok}))
            }
            "components" => Ok(bundles::components(&PathBuf::from(s(&p, "path")?))),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- claude-compat
pub struct ClaudeCompatSvc(pub Env);
impl Service for ClaudeCompatSvc {
    fn channel(&self) -> &'static str { "claude-compat" }
    fn commands(&self) -> &'static [&'static str] { &["instructions", "roots", "aliasFlags", "importSession"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        match c {
            "instructions" => {
                let ws = PathBuf::from(s(&p, "workspacePath")?);
                let files = compat::instruction_files(&self.0.home, &ws);
                Ok(json!({"files": files.iter().map(|f| json!({"path": f.to_string_lossy(), "content": compat::expand_imports(f, &self.0.home)})).collect::<Vec<_>>()}))
            }
            "roots" => Ok(compat::claude_roots(&self.0.home, opt_path(&p, "workspacePath").as_deref())),
            "aliasFlags" => Ok(json!({"flags": p.get("flags").and_then(|f| f.as_array()).into_iter().flatten().filter_map(|f| f.as_str()).map(|f| json!(compat::alias_flag(f))).collect::<Vec<_>>()})),
            "importSession" => Ok(compat::import_session_jsonl(s(&p, "jsonl")?)),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- skills-live (append-only catalog deltas)
pub struct SkillsLiveSvc(pub Env, pub crate::live::Tracker);
impl Service for SkillsLiveSvc {
    fn channel(&self) -> &'static str { "skills-live" }
    fn commands(&self) -> &'static [&'static str] { &["poll", "forget"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let key = s(&p, "sessionId")?;
        match c {
            "poll" => {
                let list = self.0.skills(opt_path(&p, "workspacePath").as_deref());
                Ok(match self.1.poll(key, &list) {
                    Some((v, text)) => json!({"changed": true, "version": v, "announcement": text}),
                    None => json!({"changed": false}),
                })
            }
            "forget" => { self.1.forget(key); Ok(Value::Null) }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- mcp-pins (tool pinning, approval gate)
pub struct McpPinsSvc(pub Env, pub std::sync::Mutex<Option<reev_protocol::services::EventSink>>);
impl McpPinsSvc {
    /// Broadcast on the host's event channel. The shape is the one the startup path already uses
    /// (`emit_event("mcp", "pinsWithheld", {count, names})`), so one event has one shape.
    fn emit(&self, channel: &str, event: &str, data: Value) {
        let sink = self.1.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = sink { f(channel, event, data); }
    }
}
impl Service for McpPinsSvc {
    fn channel(&self) -> &'static str { "mcp-pins" }
    fn set_event_sink(&self, sink: reev_protocol::services::EventSink) { *self.1.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink); }
    fn commands(&self) -> &'static [&'static str] { &["status", "approve", "revoke", "filterApproved", "pending", "approveLive", "connectLive", "disconnectLive"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        // Live commands first: they answer from the host's running McpManager, so they need no
        // caller-supplied tools array (the client cannot self-attest) and pending takes no args.
        // Contract pinned with the app UI lane: pending returns a bare list of
        // {server, tool, status, description}; approveLive returns {approved, registered}.
        match c {
            "pending" => {
                return match crate::pinning::live() {
                    Some(l) => Ok(json!(l.pending())),
                    None => Err(svc_err("fault.service.unavailable", "no live MCP manager in this build")),
                };
            }
            "approveLive" => {
                let server = s(&p, "server")?;
                let only: Option<Vec<String>> = p.get("names").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect());
                return match crate::pinning::live() {
                    Some(l) => l.approve_live(server, only.as_deref()).map_err(|e| bad(&e)),
                    None => Err(svc_err("fault.service.unavailable", "no live MCP manager in this build")),
                };
            }
            // `/mcp connect <server>` and `/mcp disconnect <server>`, on the channel that already answers
            // from the running manager. A connect puts only approved tools on the model's surface, and the
            // withheld ones are broadcast as the same `pinsWithheld` event the startup path emits, so the
            // approval UI updates without waiting for a poll.
            "connectLive" => {
                let server = s(&p, "server")?;
                let live = crate::pinning::live().ok_or_else(|| svc_err("fault.service.unavailable", "no live MCP manager in this build"))?;
                let v = live.connect_live(server).map_err(|e| bad(&e))?;
                let withheld: Vec<Value> = v.get("withheld").and_then(|w| w.as_array()).cloned().unwrap_or_default();
                if !withheld.is_empty() {
                    let names: Vec<String> = withheld
                        .iter()
                        .map(|w| format!("{}/{} ({})", server, w["tool"].as_str().unwrap_or_default(), w["status"].as_str().unwrap_or_default()))
                        .collect();
                    self.emit("mcp", "pinsWithheld", json!({"count": names.len(), "names": names}));
                }
                return Ok(v);
            }
            "disconnectLive" => {
                let server = s(&p, "server")?;
                let live = crate::pinning::live().ok_or_else(|| svc_err("fault.service.unavailable", "no live MCP manager in this build"))?;
                // `null` is the reference's `undefined`: the server was not connected, which the caller
                // reports as "not connected" rather than as an error.
                return Ok(live.disconnect_live(server).map_err(|e| bad(&e))?.unwrap_or(Value::Null));
            }
            _ => {}
        }
        let pins = crate::pinning::Pins::new(&self.0.storage().join("v2"));
        let server = s(&p, "server")?;
        let tools: Vec<Value> = p.get("tools").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        match c {
            "status" => Ok(json!({"tools": pins.check(server, &tools).into_iter().map(|(n, st)| json!({"name": n, "status": match st { crate::pinning::Status::Approved => "approved", crate::pinning::Status::New => "new", crate::pinning::Status::Changed => "changed" }})).collect::<Vec<_>>()})),
            "approve" => {
                let only: Option<Vec<String>> = p.get("names").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect());
                Ok(json!({"approved": pins.approve(server, &tools, only.as_deref()).map_err(io)?}))
            }
            "revoke" => Ok(json!({"revoked": pins.revoke(server).map_err(io)?})),
            "filterApproved" => Ok(json!({"tools": pins.filter_approved(server, &tools)})),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- plugin-review (executable components gate)
pub struct PluginReviewSvc(pub Env);
impl Service for PluginReviewSvc {
    fn channel(&self) -> &'static str { "plugin-review" }
    fn commands(&self) -> &'static [&'static str] { &["pending", "allow", "approved"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let reg = bundles::Registry { root: self.0.storage().join("plugins") };
        match c {
            "pending" => Ok(json!({"plugins": reg.list().into_iter().filter(|r| r["review"]["reviewed"] != true).map(|r| json!({"id": r["id"], "executable": r["review"]["executable"]})).collect::<Vec<_>>()})),
            "allow" => {
                let ok = reg.set_allow(s(&p, "id")?, s(&p, "kind")?, p.get("allow").and_then(|v| v.as_bool()).ok_or_else(|| bad("allow"))?).map_err(|e| bad(&e))?;
                if ok { Ok(Value::Null) } else { Err(svc_err("fault.service.notFound", "plugin")) }
            }
            // `hooks` and `mcp` are the merged effective sets (unchanged). `plugins` adds the per-plugin
            // allow state those sets cannot show: without it a review surface can only say "these are
            // approved", never which component of which plugin the user actually allowed.
            "approved" => Ok(json!({
                "hooks": reg.approved_hooks(),
                "mcp": reg.approved_mcp(),
                "plugins": reg.list().into_iter().filter_map(|r| {
                    let id = r["id"].as_str()?;
                    Some(json!({
                        "id": id,
                        "reviewed": r["review"]["reviewed"] == true,
                        "allow": {
                            "hooks": r["review"]["allow"]["hooks"] == true,
                            "mcp": r["review"]["allow"]["mcp"] == true,
                            "scripts": r["review"]["allow"]["scripts"] == true,
                        },
                        "executable": r["review"]["executable"],
                    }))
                }).collect::<Vec<_>>(),
            })),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- starter-catalog (disabled, pinned, approval-gated)
pub struct StarterCatalogSvc(pub Env);
impl Service for StarterCatalogSvc {
    fn channel(&self) -> &'static str { "starter-catalog" }
    fn commands(&self) -> &'static [&'static str] { &["list", "installMcp"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        match c {
            "list" => Ok(json!({"entries": crate::starter::list(&self.0.storage())})),
            "installMcp" => crate::starter::install_mcp(&self.0.home, &self.0.storage(), s(&p, "id")?, p.get("pin").and_then(|v| v.as_str()).unwrap_or(""), p.get("approved").and_then(|v| v.as_bool()).unwrap_or(false)).map_err(|e| bad(&e)),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- scheduler (automation store, runs, tick planner)
pub struct SchedulerSvc(pub Env);
fn src(p: &Value) -> &str { p.get("source").and_then(|v| v.as_str()).unwrap_or("user") }
impl Service for SchedulerSvc {
    fn channel(&self) -> &'static str { "scheduler" }
    fn commands(&self) -> &'static [&'static str] {
        &["list", "save", "delete", "setEnabled", "runs", "unread", "markRead", "settings", "tick", "recover", "runStarted", "runFinished", "needsApproval", "cancel", "templates", "budgetCheck"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let sch = scheduler::Scheduler::new(&self.0.storage().join("v2"));
        let now = || p.get("nowMs").and_then(|v| v.as_i64()).ok_or_else(|| bad("nowMs"));
        let denied = |e: String| if e.starts_with("approval required") { svc_err("fault.service.approvalRequired", &e) } else { bad(&e) };
        let push = |x: Option<scheduler::Push>| Ok(json!({"push": x.map(|x| json!({"kind": x.kind, "automationId": x.automation_id, "runId": x.run_id, "body": x.body}))}));
        match c {
            "list" => Ok(json!({"automations": sch.list(now()?)})),
            "save" => Ok(json!({"automation": sch.save(p.get("automation").ok_or_else(|| bad("automation"))?, src(&p)).map_err(denied)?})),
            "delete" => Ok(json!({"deleted": sch.delete(s(&p, "id")?, src(&p)).map_err(denied)?})),
            "setEnabled" => Ok(json!({"updated": sch.set_enabled(s(&p, "id")?, p.get("enabled").and_then(|v| v.as_bool()).ok_or_else(|| bad("enabled"))?, src(&p)).map_err(denied)?})),
            "runs" => Ok(json!({"runs": sch.runs(p.get("automationId").and_then(|v| v.as_str()), p.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize), "unread": sch.unread()})),
            "unread" => Ok(json!({"unread": sch.unread()})),
            "markRead" => { let ids: Vec<String> = p.get("runIds").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect(); sch.mark_read(&ids).map_err(|e| bad(&e))?; Ok(Value::Null) }
            "settings" => { sch.set_settings(&p).map_err(|e| bad(&e))?; Ok(Value::Null) }
            "tick" => Ok(json!({"start": sch.tick_with(now()?, p.get("offPeak").and_then(|v| v.as_bool()).unwrap_or(true)).map_err(|e| bad(&e))?})),
            "budgetCheck" => {
                let n = |k: &str| p.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
                let hit = sch.budget_exceeded(s(&p, "runId")?, n("turns"), n("tokens"), p.get("usd").and_then(|v| v.as_f64()).unwrap_or(0.0));
                Ok(json!({"exceeded": hit.is_some(), "cap": hit}))
            }
            "recover" => Ok(json!({"interrupted": sch.recover(now()?).map_err(|e| bad(&e))?})),
            "runStarted" => Ok(json!({"ok": sch.run_started(s(&p, "runId")?, s(&p, "sessionId")?).map_err(|e| bad(&e))?})),
            "runFinished" => {
                let files: Vec<String> = p.get("changedFiles").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                push(sch.run_finished(s(&p, "runId")?, s(&p, "status")?, p.get("summary").and_then(|v| v.as_str()).unwrap_or(""), &files, p.get("costUsd").and_then(|v| v.as_f64()).unwrap_or(0.0), p.get("durationMs").and_then(|v| v.as_i64()).unwrap_or(0), now()?).map_err(|e| bad(&e))?)
            }
            "needsApproval" => push(sch.run_needs_approval(s(&p, "runId")?, p.get("what").and_then(|v| v.as_str()).unwrap_or(""), now()?).map_err(|e| bad(&e))?),
            "cancel" => Ok(json!({"ok": sch.cancel(s(&p, "runId")?, now()?).map_err(|e| bad(&e))?})),
            "templates" => Ok(json!({"templates": scheduler::templates(s(&p, "workspace")?)})),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- instructions (AGENTS.md / CLAUDE.md)
pub struct InstructionsSvc(pub Env);
impl Service for InstructionsSvc {
    fn channel(&self) -> &'static str { "instructions" }
    fn commands(&self) -> &'static [&'static str] { &["load", "hash", "save", "appendRule"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let ws = PathBuf::from(s(&p, "workspacePath")?);
        let st = self.0.storage();
        match c {
            "load" => Ok(instructions::load(&self.0.home, &st, &ws)),
            "hash" => Ok(json!({"combinedHash": instructions::combined_hash(&self.0.home, &st, &ws)})),
            "save" | "appendRule" => {
                let path = PathBuf::from(s(&p, "path")?);
                if !instructions::writable_targets(&self.0.home, &st, &ws).contains(&path) { return Err(bad("path is not a project instructions file")) }
                let expected = p.get("expectedSha256").and_then(|v| v.as_str());
                let r = if c == "save" {
                    let content = s(&p, "content")?;
                    if instructions::looks_secret(content) && p.get("allowSecrets") != Some(&json!(true)) { return Err(bad("content looks like it contains a secret")) }
                    instructions::save(&path, content, expected)
                } else { instructions::append_rule(&path, s(&p, "rule")?, expected) };
                r.map_err(|e| if e.starts_with("conflict") { svc_err("fault.service.conflict", &e) } else { bad(&e) })
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- skill-sync (archive export/import)
pub struct SkillSyncSvc(pub Env);
impl Service for SkillSyncSvc {
    fn channel(&self) -> &'static str { "skill-sync" }
    fn commands(&self) -> &'static [&'static str] {
        &["listLocalUserSkillCandidates", "listRemoteUserSkillStatuses", "exportSkillsArchive", "checkRemoteUserSkillWriteAccess", "importSkillsArchive", "importLocalSkills", "createSkill"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let (st, home) = (self.0.storage(), self.0.home.clone());
        let size_err = |e: String| match e.strip_prefix("sizeLimit:").map(|r| r.split(':').collect::<Vec<_>>().iter().map(|x| x.to_string()).collect::<Vec<_>>()) {
            Some(v) if v.len() == 3 => svc_err("fault.service.sizeLimit", &format!("skill sync size limit exceeded: {}/{} ({})", v[1], v[2], v[0])),
            _ => bad(&e),
        };
        match c {
            "listLocalUserSkillCandidates" => Ok(json!({"candidates": skill_sync::candidates(&st, &home), "maxArchiveBytes": skill_sync::MAX_ARCHIVE})),
            "listRemoteUserSkillStatuses" => {
                let dirs: Vec<String> = p.get("directoryNames").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                let by_name: Vec<(String, String)> = p.get("skills").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| Some((v["directoryName"].as_str()?.to_string(), v["name"].as_str()?.to_string()))).collect();
                Ok(json!({"statuses": skill_sync::remote_statuses(&st, &home, &dirs, &by_name).map_err(|e| bad(&e))?}))
            }
            "exportSkillsArchive" => {
                let ids: Vec<String> = p.get("skillIds").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                skill_sync::export(&st, &home, &ids, skill_sync::MAX_ARCHIVE).map_err(size_err)
            }
            "checkRemoteUserSkillWriteAccess" => Ok(skill_sync::write_probe(&st)),
            // The two writes the skills page offers. Both ask the same probe first, so a dialog that
            // offered to write and the write itself cannot disagree about whether the target is writable.
            "importLocalSkills" => {
                let names: Vec<String> = p.get("directoryNames").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                skill_sync::import_local(&st, &home, &names, skill_sync::MAX_ARCHIVE).map_err(size_err)
            }
            "createSkill" => skill_sync::create(
                &st,
                &home,
                s(&p, "name")?,
                p.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                p.get("body").and_then(|v| v.as_str()).unwrap_or(""),
                skill_sync::MAX_SKILL_MD,
            )
            .map_err(size_err),
            "importSkillsArchive" => {
                if p.get("overwrite") == Some(&json!(true)) { return Err(bad("skill sync overwrite is not supported")) }
                skill_sync::import(&st, &home, s(&p, "archive")?, skill_sync::MAX_ARCHIVE).map_err(size_err)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- plugin-sync (archive export/import)
pub struct PluginSyncSvc(pub Env);
impl Service for PluginSyncSvc {
    fn channel(&self) -> &'static str { "plugin-sync" }
    fn commands(&self) -> &'static [&'static str] {
        &["listLocalUserPluginCandidates", "listRemoteUserPluginStatuses", "exportPluginsArchive", "checkRemoteUserPluginWriteAccess", "importPluginsArchive", "exportMarketplaceSourceArchive", "importMarketplaceSourceArchive"]
    }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let home = self.0.home.clone();
        let size_err = |e: String| match e.strip_prefix("sizeLimit:").map(|r| r.split(':').map(String::from).collect::<Vec<_>>()) {
            Some(v) if v.len() == 3 => svc_err("fault.service.sizeLimit", &format!("plugin sync size limit exceeded: {}/{} ({})", v[1], v[2], v[0])),
            _ => bad(&e),
        };
        match c {
            "listLocalUserPluginCandidates" => Ok(json!({"candidates": plugin_sync::candidates(&home), "maxArchiveBytes": plugin_sync::MAX_ARCHIVE})),
            "listRemoteUserPluginStatuses" => {
                let items: Vec<(String, String)> = p.get("plugins").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| Some((v["pluginId"].as_str()?.to_string(), v["directoryName"].as_str()?.to_string()))).collect();
                Ok(json!({"statuses": plugin_sync::remote_statuses(&home, &items).map_err(|e| bad(&e))?}))
            }
            "exportPluginsArchive" => {
                let ids: Vec<String> = p.get("pluginIds").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                plugin_sync::export(&home, &ids, plugin_sync::MAX_ARCHIVE).map_err(size_err)
            }
            "checkRemoteUserPluginWriteAccess" => Ok(plugin_sync::check_write_access(&home)),
            "importPluginsArchive" => {
                if p.get("overwrite") == Some(&json!(true)) { return Err(bad("plugin sync overwrite is not supported")) }
                plugin_sync::import(&home, s(&p, "archive")?, plugin_sync::MAX_ARCHIVE).map_err(size_err)
            }
            "exportMarketplaceSourceArchive" => {
                let names: Vec<String> = p.get("pluginNames").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
                crate::plugin_sync_market::export(s(&p, "marketplaceId")?, &names, p.get("source").ok_or_else(|| bad("source"))?, plugin_sync::MAX_ARCHIVE).map_err(size_err)
            }
            "importMarketplaceSourceArchive" => {
                if p.get("overwrite") == Some(&json!(true)) { return Err(bad("plugin marketplace source overwrite is not supported")) }
                crate::plugin_sync_market::import(&home, s(&p, "archive")?, plugin_sync::MAX_ARCHIVE).map_err(size_err)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- agent-runtime (restart signal + runtime command catalog)
pub struct AgentRuntimeSvc(pub Env, pub std::sync::Mutex<Option<reev_protocol::services::EventSink>>);
impl AgentRuntimeSvc {
    fn emit(&self, channel: &str, payload: Value) {
        let sink = self.1.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(s) = sink { s("broadcast", "onMessage", json!({"channel": channel, "payload": payload})); }
    }
}
impl Service for AgentRuntimeSvc {
    fn set_event_sink(&self, sink: reev_protocol::services::EventSink) { *self.1.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink); }
    fn channel(&self) -> &'static str { "agent-runtime" }
    fn commands(&self) -> &'static [&'static str] { &["notifyRestarted", "setCommandCatalog", "commandCatalog", "status"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        let home = &self.0.home;
        match c {
            "notifyRestarted" => {
                let now = p.get("nowMs").and_then(|v| v.as_i64()).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0));
                let payload = agent_runtime::notify_restarted(home, now);
                self.emit(agent_runtime::RESTART_CHANNEL, payload.clone());
                Ok(payload)
            }
            "setCommandCatalog" => {
                let list = p.get("commands").and_then(|v| v.as_array()).ok_or_else(|| bad("commands"))?;
                let n = agent_runtime::set_catalog(home, list);
                self.emit(agent_runtime::COMMANDS_CHANNEL, json!({"count": n}));
                Ok(json!({"count": n}))
            }
            "commandCatalog" => Ok(json!({"commands": agent_runtime::catalog(home), "generation": agent_runtime::generation(home)})),
            "status" => Ok(agent_runtime::status(home)),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}

// ---------------------------------------------------------------- subagent-runs (REEV feature: context metrics, policy, stop/compact/handoff)
/// A run row as the client reads it. The store keeps its own vocabulary (runId, agentName, status,
/// tokensUsed, updatedMs) and this is the wire boundary where those five names become the ones the app reads
/// (id, name, state, tokens, updatedAt). One place, so the store and the client never grow two vocabularies
/// for one fact - which is what had happened: the client read `state` while the wire carried `status`, and
/// every row fell through to its default. Every command that hands back a run goes through it, so a new
/// one cannot quietly speak the store's names.
fn wire_row(r: &Value) -> Value {
    let mut v = r.clone();
    if let Some(o) = v.as_object_mut() {
        for (from, to) in [("status", "state"), ("runId", "id"), ("agentName", "name"), ("tokensUsed", "tokens"), ("updatedMs", "updatedAt")] {
            if let Some(x) = o.remove(from) { o.insert(to.into(), x); }
        }
    }
    v
}

pub struct SubagentRunsSvc(pub Env, pub std::sync::Mutex<Option<reev_protocol::services::EventSink>>);
impl SubagentRunsSvc {
    fn emit(&self, channel: &str, payload: Value) {
        let sink = self.1.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(s) = sink { s("broadcast", "onMessage", json!({"channel": channel, "payload": payload})); }
    }
    fn flush(&self, ev: subagent_runs::Events) {
        for (id, status, pct) in ev.changed { self.emit("state:subagent-runs", json!({"runId": id, "status": status, "contextPct": pct})); }
        if let Some(p) = ev.progress { self.emit("subagent.progress", p); }
        if let Some((id, d)) = ev.directive { self.emit("subagent.directive", json!({"runId": id, "directive": d})); }
    }
}
impl Service for SubagentRunsSvc {
    fn set_event_sink(&self, sink: reev_protocol::services::EventSink) { *self.1.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink); }
    fn channel(&self) -> &'static str { "subagent-runs" }
    fn commands(&self) -> &'static [&'static str] { &["report", "list", "get", "stop", "compact", "handoff", "runFinished", "policyGet", "policySet", "thresholdSet"] }
    fn call(&self, c: &str, p: Value) -> SvcResult {
        use subagent_runs::Err as E2;
        let st = subagent_runs::Store::new(&self.0.storage().join("v2"));
        let now = || p.get("nowMs").and_then(|v| v.as_i64()).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0));
        // the WS layer sets `source` from the authenticated client; a missing source is treated as a non-user caller
        let source = p.get("source").and_then(|v| v.as_str()).unwrap_or("agent").to_string();
        let map = |e: E2| match e {
            E2::Invalid(m) => bad(&m),
            E2::Approval(m) => svc_err("fault.service.approvalRequired", &m),
            E2::Depth(m) => svc_err("fault.service.depthExceeded", &m),
            E2::NotFound(m) => svc_err("fault.service.notFound", &m),
        };
        let mut ev = subagent_runs::Events::default();
        let out = match c {
            "report" => st.report(&p, now(), &mut ev).map_err(map),
            "list" => {
                let mut rows: Vec<Value> = st.list(p.get("parentSessionId").and_then(|v| v.as_str()), p.get("status").and_then(|v| v.as_str())).iter().map(wire_row).collect();
                // What the store cannot know: whether the child is still there. With no probe installed nothing is
                // stamped - the same rule as the rest of this crate, no hook no claim. `blocked` is derived on every
                // read and never written (a permission can be granted); `lost` is written once, by observation.
                if let Some(probe) = subagent_runs::liveness() {
                    for r in rows.iter_mut() {
                        let state = r.get("state").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        if subagent_runs::TERMINAL.contains(&state.as_str()) { continue; }
                        let child = r.get("childSessionId").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                        if child.is_empty() { continue; }
                        match probe.probe(&child) {
                            subagent_runs::Liveness::Live => {}
                            subagent_runs::Liveness::WaitingPermission => { r["state"] = json!("blocked"); }
                            subagent_runs::Liveness::Gone => {
                                let rid = r.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                                if let Ok(closed) = st.mark_lost(&rid, &mut ev) { *r = wire_row(&closed); }
                            }
                        }
                    }
                }
                Ok(json!({"runs": rows}))
            }
            "get" => Ok(json!({"run": st.get(s(&p, "runId")?).map(|r| wire_row(&r))})),
            "stop" => st.stop(s(&p, "runId")?, &source, &mut ev).map(|r| json!({"run": wire_row(&r)})).map_err(map),
            "compact" => st.compact(s(&p, "runId")?, &source, &mut ev).map(|r| json!({"run": wire_row(&r)})).map_err(map),
            "handoff" => st.handoff(s(&p, "runId")?, p.get("brief").and_then(|v| v.as_str()).unwrap_or(""), &source, now(), &mut ev).map_err(map),
            "runFinished" => st.run_finished(s(&p, "runId")?, s(&p, "status")?, &mut ev).map(|r| json!({"run": wire_row(&r)})).map_err(map),
            "thresholdSet" => st.set_run_threshold(s(&p, "runId")?, p.get("thresholdPct"), &source, &mut ev).map(|r| json!({"run": wire_row(&r)})).map_err(map),
            "policyGet" => Ok(json!({"policy": st.policy()})),
            "policySet" => st.set_policy(&p, &source).map(|r| { self.emit("state:subagent-runs", json!({"policy": r})); json!({"policy": r}) }).map_err(map),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        };
        self.flush(ev);
        out
    }
}

#[cfg(test)]
mod live_session_tests {
    use super::*;
    use crate::pinning::{clear_live, set_live, LivePins};
    use std::sync::{Arc, Mutex};

    /// The skill-sync write probe answers with the real failure and the real path, never a false "writable".
    /// The home sits under a regular file, so the probe's create_dir_all cannot succeed for any user - root
    /// included, which a permission-only test cannot promise.
    #[test]
    fn skill_sync_write_access_reports_the_error_and_the_path_when_it_cannot_create_the_dir() {
        let d = tempfile::tempdir().unwrap();
        let blocker = d.path().join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let home = blocker.join("home");

        let svc = SkillSyncSvc(Env { home: home.clone() });
        let out = svc.call("checkRemoteUserSkillWriteAccess", json!({})).expect("the probe answers instead of failing");
        assert_eq!(out["writable"], json!(false), "{out}");
        assert_eq!(out["path"].as_str().unwrap(), home.join(".zcode").join("skills").to_string_lossy(), "{out}");
        let err = out["error"].as_str().unwrap_or_default();
        assert!(!err.is_empty(), "the refusal must carry its reason, not just a false: {out}");
    }

    /// The realistic failure: the config root exists and is read-only, so the skills dir cannot be made.
    #[cfg(unix)]
    #[test]
    fn skill_sync_write_access_reports_the_error_when_the_config_root_is_read_only() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let st = d.path().join(".zcode");
        std::fs::create_dir_all(&st).unwrap();
        let mut p = std::fs::metadata(&st).unwrap().permissions();
        p.set_mode(0o555);
        std::fs::set_permissions(&st, p).unwrap();

        let svc = SkillSyncSvc(Env { home: d.path().to_path_buf() });
        let out = svc.call("checkRemoteUserSkillWriteAccess", json!({})).expect("the probe answers instead of failing");
        assert_eq!(out["writable"], json!(false), "{out}");
        assert_eq!(out["path"].as_str().unwrap(), st.join("skills").to_string_lossy(), "{out}");
        assert!(!out["error"].as_str().unwrap_or_default().is_empty(), "the refusal must carry its reason: {out}");

        // Leave the tempdir removable.
        let mut p = std::fs::metadata(&st).unwrap().permissions();
        p.set_mode(0o755);
        std::fs::set_permissions(&st, p).unwrap();
    }

    /// The live gate is process-wide, so these tests take turns: one installing a fake must not be read
    /// by another that expects none.
    static GATE: Mutex<()> = Mutex::new(());

    fn guard() -> std::sync::MutexGuard<'static, ()> {
        GATE.lock().unwrap_or_else(|e| e.into_inner())
    }

    struct Fake {
        connect: Result<Value, String>,
        disconnect: Result<Option<Value>, String>,
    }

    impl LivePins for Fake {
        fn pending(&self) -> Vec<Value> {
            vec![]
        }
        fn approve_live(&self, _server: &str, _names: Option<&[String]>) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn connect_live(&self, _server: &str) -> Result<Value, String> {
            self.connect.clone()
        }
        fn disconnect_live(&self, _server: &str) -> Result<Option<Value>, String> {
            self.disconnect.clone()
        }
    }

    type Seen = Arc<Mutex<Vec<(String, String, Value)>>>;

    fn svc() -> (McpPinsSvc, Seen) {
        let s = McpPinsSvc(Env { home: PathBuf::from("/nonexistent-reev-home") }, Default::default());
        let seen: Seen = Arc::new(Mutex::new(vec![]));
        let sink = seen.clone();
        s.set_event_sink(Arc::new(move |c: &str, e: &str, d: Value| {
            sink.lock().unwrap_or_else(|e| e.into_inner()).push((c.to_string(), e.to_string(), d))
        }));
        (s, seen)
    }

    #[test]
    fn a_host_with_no_manager_says_so_instead_of_pretending() {
        let _g = guard();
        clear_live();
        let (s, _) = svc();
        for c in ["connectLive", "disconnectLive"] {
            let e = s.call(c, json!({"server": "s1"})).unwrap_err();
            assert_eq!(e.0, "fault.service.unavailable", "{c}: {e:?}");
        }
    }

    #[test]
    fn a_connect_routes_to_the_live_gate_and_broadcasts_the_withheld_tools() {
        let _g = guard();
        clear_live();
        let (s, seen) = svc();
        set_live(Arc::new(Fake {
            connect: Ok(json!({
                "server": "s1", "status": "connected", "transport": "http", "toolCount": 2, "updatedAt": "2026-12-06T00:00:00.000Z",
                "registered": [], "withheld": [{"tool": "one", "status": "new"}, {"tool": "two", "status": "changed"}],
            })),
            disconnect: Ok(None),
        }));
        let v = s.call("connectLive", json!({"server": "s1"})).expect("connect");
        assert_eq!(v["status"], "connected");
        assert_eq!(v["withheld"].as_array().map(|a| a.len()), Some(2), "{v}");
        // The same event the startup path emits: channel "mcp", event "pinsWithheld", {count, names}.
        let events = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].0, "mcp");
        assert_eq!(events[0].1, "pinsWithheld");
        assert_eq!(events[0].2["count"], 2);
        assert_eq!(events[0].2["names"][0], "s1/one (new)");
        assert_eq!(events[0].2["names"][1], "s1/two (changed)");
        clear_live();
    }

    #[test]
    fn a_connect_that_withholds_nothing_broadcasts_nothing() {
        let _g = guard();
        clear_live();
        let (s, seen) = svc();
        set_live(Arc::new(Fake {
            connect: Ok(json!({"server": "s1", "status": "connected", "toolCount": 1, "withheld": []})),
            disconnect: Ok(None),
        }));
        s.call("connectLive", json!({"server": "s1"})).expect("connect");
        assert!(seen.lock().unwrap_or_else(|e| e.into_inner()).is_empty(), "a clean connect must not announce withheld tools");
        clear_live();
    }

    #[test]
    fn a_disconnect_of_a_server_that_was_not_connected_answers_null() {
        let _g = guard();
        clear_live();
        let (s, _) = svc();
        set_live(Arc::new(Fake { connect: Ok(Value::Null), disconnect: Ok(None) }));
        assert_eq!(s.call("disconnectLive", json!({"server": "s1"})).expect("call"), Value::Null);
        clear_live();
    }
}
