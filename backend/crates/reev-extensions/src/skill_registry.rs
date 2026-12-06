//! `skill-registry` channel: JS-runtime skill registry. Mirrors skillRegistry.ts:
//! built-in manifests, user/workspace discovery via skill.json (+ legacy manifest.json),
//! install/uninstall, enable state persisted in state.json, tools/prompts/triggers
//! aggregation. Note: the original keeps the cache in memory; initialize()/refresh()
//! (re)populate it, other commands operate on the current cache.
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const BUILTIN_SKILL_IDS: [&str; 9] = [
    "review-pr", "deploy-staging", "create-issue", "run-tests", "refactor",
    "generate-docs", "security-audit", "performance-profile", "autostart",
];

fn builtin_manifest(id: &str) -> Option<Value> {
    let v = match id {
        "review-pr" => json!({
            "id": "review-pr", "name": "PR Reviewer", "version": "1.0.0",
            "description": "Automated code review for pull requests", "author": "Reev Team",
            "entry": {"main": "review-pr.js"},
            "tools": [{"name": "review_pr", "description": "Review a pull request and provide feedback",
                "parameters": {"prNumber": {"type": "number", "description": "PR number to review", "required": true},
                    "focusAreas": {"type": "array", "description": "Specific areas to focus on", "required": false}}}],
            "permissions": {"fs": "read", "git": "read", "network": "none"},
            "triggers": {"manual": true, "github": ["pull_request.opened", "pull_request.synchronize"]},
            "systemPrompt": "You are an expert code reviewer. Focus on correctness, security, performance, and maintainability.",
            "minReevVersion": "1.0.0"}),
        "deploy-staging" => json!({
            "id": "deploy-staging", "name": "Deploy to Staging", "version": "1.0.0",
            "description": "Deploy application to staging environment", "author": "Reev Team",
            "entry": {"main": "deploy-staging.js"},
            "tools": [{"name": "deploy_staging", "description": "Deploy current branch to staging",
                "parameters": {"environment": {"type": "string", "description": "Target environment", "required": true, "default": "staging"},
                    "runTests": {"type": "boolean", "description": "Run tests before deploy", "required": false, "default": true}}}],
            "permissions": {"fs": "read-write", "git": "read", "network": "*", "dangerousCommands": true},
            "triggers": {"manual": true, "github": ["push"]},
            "systemPrompt": "You are a deployment engineer. Ensure safe, tested deployments with rollback plans.",
            "minReevVersion": "1.0.0"}),
        "create-issue" => json!({
            "id": "create-issue", "name": "Create Issue", "version": "1.0.0",
            "description": "Create GitHub/GitLab issues from templates", "author": "Reev Team",
            "entry": {"main": "create-issue.js"},
            "tools": [{"name": "create_issue", "description": "Create a new issue",
                "parameters": {"title": {"type": "string", "description": "Issue title", "required": true},
                    "body": {"type": "string", "description": "Issue body", "required": true},
                    "labels": {"type": "array", "description": "Labels to apply", "required": false}}}],
            "permissions": {"fs": "none", "git": "read", "network": ["github.com", "gitlab.com"]},
            "triggers": {"manual": true},
            "systemPrompt": "You create clear, actionable issues with proper context and reproduction steps.",
            "minReevVersion": "1.0.0"}),
        "run-tests" => json!({
            "id": "run-tests", "name": "Run Tests", "version": "1.0.0",
            "description": "Execute test suite and report results", "author": "Reev Team",
            "entry": {"main": "run-tests.js"},
            "tools": [{"name": "run_tests", "description": "Run test suite",
                "parameters": {"testCommand": {"type": "string", "description": "Test command to run", "required": false, "default": "npm test"},
                    "coverage": {"type": "boolean", "description": "Generate coverage report", "required": false, "default": false}}}],
            "permissions": {"fs": "read", "git": "none", "network": "none", "dangerousCommands": true},
            "triggers": {"manual": true, "internal": ["pre-commit", "pre-push"]},
            "systemPrompt": "You run tests efficiently and report failures with actionable context.",
            "minReevVersion": "1.0.0"}),
        "refactor" => json!({
            "id": "refactor", "name": "Code Refactoring", "version": "1.0.0",
            "description": "Automated code refactoring with safety checks", "author": "Reev Team",
            "entry": {"main": "refactor.js"},
            "tools": [{"name": "refactor", "description": "Refactor code",
                "parameters": {"target": {"type": "string", "description": "File or directory to refactor", "required": true},
                    "dryRun": {"type": "boolean", "description": "Preview changes without applying", "required": false, "default": true}}}],
            "permissions": {"fs": "read-write", "git": "read", "network": "none"},
            "triggers": {"manual": true},
            "systemPrompt": "You are a refactoring expert. Apply transformations safely with full test coverage.",
            "minReevVersion": "1.0.0"}),
        "generate-docs" => json!({
            "id": "generate-docs", "name": "Generate Documentation", "version": "1.0.0",
            "description": "Generate API documentation from code", "author": "Reev Team",
            "entry": {"main": "generate-docs.js"},
            "tools": [{"name": "generate_docs", "description": "Generate documentation for codebase",
                "parameters": {"outputDir": {"type": "string", "description": "Output directory", "required": true},
                    "format": {"type": "string", "description": "Output format (markdown, html)", "required": false, "default": "markdown"}}}],
            "permissions": {"fs": "read-write", "git": "read", "network": "none"},
            "triggers": {"manual": true},
            "systemPrompt": "You generate clear, comprehensive documentation from source code.",
            "minReevVersion": "1.0.0"}),
        "security-audit" => json!({
            "id": "security-audit", "name": "Security Audit", "version": "1.0.0",
            "description": "Scan codebase for security vulnerabilities", "author": "Reev Team",
            "entry": {"main": "security-audit.js"},
            "tools": [{"name": "security_audit", "description": "Run security audit",
                "parameters": {"severity": {"type": "string", "description": "Minimum severity to report", "required": false, "default": "medium"},
                    "includeDependencies": {"type": "boolean", "description": "Audit dependencies", "required": false, "default": true}}}],
            "permissions": {"fs": "read", "git": "read", "network": "*"},
            "triggers": {"manual": true, "cron": "0 2 * * *"},
            "systemPrompt": "You are a security auditor. Find vulnerabilities and provide remediation guidance.",
            "minReevVersion": "1.0.0"}),
        "performance-profile" => json!({
            "id": "performance-profile", "name": "Performance Profiling", "version": "1.0.0",
            "description": "Profile application performance and identify bottlenecks", "author": "Reev Team",
            "entry": {"main": "performance-profile.js"},
            "tools": [{"name": "profile_performance", "description": "Run performance profiling",
                "parameters": {"target": {"type": "string", "description": "Target to profile (url, command, file)", "required": true},
                    "duration": {"type": "number", "description": "Profiling duration in seconds", "required": false, "default": 30}}}],
            "permissions": {"fs": "read", "git": "none", "network": "*", "dangerousCommands": true},
            "triggers": {"manual": true},
            "systemPrompt": "You are a performance engineer. Identify bottlenecks and suggest optimizations.",
            "minReevVersion": "1.0.0"}),
        "autostart" => json!({
            "id": "autostart", "name": "Autostart Services Manager", "version": "1.0.0",
            "description": "Manage autostart services in the Debian proot environment — list, start, stop, create services and view logs",
            "author": "Reev Team",
            "entry": {"main": "autostart.js"},
            "tools": [
                {"name": "autostart_list", "description": "List all autostart services with their status", "parameters": {}},
                {"name": "autostart_start", "description": "Start an autostart service by name",
                    "parameters": {"name": {"type": "string", "description": "Service name (script filename without .sh)", "required": true}}},
                {"name": "autostart_stop", "description": "Stop an autostart service by name",
                    "parameters": {"name": {"type": "string", "description": "Service name", "required": true}}},
                {"name": "autostart_restart", "description": "Restart an autostart service by name",
                    "parameters": {"name": {"type": "string", "description": "Service name", "required": true}}},
                {"name": "autostart_create", "description": "Create a new autostart service script with optional manifest",
                    "parameters": {"name": {"type": "string", "description": "Service name (will create <name>.sh)", "required": true},
                        "script": {"type": "string", "description": "Shell script content", "required": true},
                        "manifest": {"type": "object", "description": "Optional manifest: {enabled, restart, maxRestarts, cwd, env}", "required": false, "default": {}}}},
                {"name": "autostart_delete", "description": "Delete an autostart service (script and manifest)",
                    "parameters": {"name": {"type": "string", "description": "Service name", "required": true}}},
                {"name": "autostart_logs", "description": "View logs for an autostart service",
                    "parameters": {"name": {"type": "string", "description": "Service name", "required": true},
                        "lines": {"type": "number", "description": "Number of lines to show (default 100)", "required": false, "default": 100}}},
                {"name": "autostart_status", "description": "Get detailed status of a specific autostart service",
                    "parameters": {"name": {"type": "string", "description": "Service name", "required": true}}}],
            "permissions": {"fs": "read-write", "git": "none", "network": "none", "dangerousCommands": true},
            "triggers": {"manual": true},
            "systemPrompt": "You manage autostart services in the Debian proot environment. Services are shell scripts in /root/Reev/autostart/ with optional JSON manifests. Use the provided tools to list, create, start, stop, and view logs for services. Services run with backoff restart policy (1s→2s→4s... capped at 30s, max 5 restarts by default). Logs are in /root/Reev/autostart/.logs/<name>.log.",
            "minReevVersion": "1.0.0"}),
        _ => return None,
    };
    Some(v)
}

fn is_skill_manifest(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    m.get("id").map(|x| x.is_string()).unwrap_or(false)
        && m.get("name").map(|x| x.is_string()).unwrap_or(false)
        && m.get("version").map(|x| x.is_string()).unwrap_or(false)
        && m.get("description").map(|x| x.is_string()).unwrap_or(false)
        && m.get("tools").and_then(|t| t.as_array()).map(|t| t.iter().all(|x| x.is_object())).unwrap_or(false)
        && m.get("permissions").map(|p| p.is_object()).unwrap_or(false)
}

fn installed(manifest: &Value, install_path: &Path, scope: &str, builtin: bool, user_settings: Value) -> Value {
    let mut s = manifest.as_object().cloned().unwrap_or_default();
    s.insert("installPath".into(), json!(install_path.to_string_lossy()));
    s.insert("installedAt".into(), json!(now_ms()));
    s.insert("scope".into(), json!(scope));
    s.insert("builtin".into(), json!(builtin));
    s.insert("userSettings".into(), user_settings);
    s.insert("enabled".into(), json!(true));
    Value::Object(s)
}
fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Global rule prepended to getSystemPrompts when an enabled skill declares tool requirements:
/// the agent tells the user the skill needs setup instead of self-installing.
pub const GLOBAL_SKILL_PREAMBLE: &str =
    "[Skills] If a skill you want to use requires a tool that is not installed, do not install it \
     yourself; tell the user the skill needs setup and name the missing tool(s).";

/// Whether the bundle's own `defaultEnabled` decides what ships on. `true` = the reference index is
/// the authority (13 of 51 on). `false` = every bundled skill ships on and the user turns off what he
/// does not want. This constant is the whole difference between the two shapes.
const SHIP_BUNDLE_DEFAULTS: bool = true;

#[derive(Clone)]
struct RegistryOptions {
    workspace_path: PathBuf,
    skills_dir: PathBuf,
    user_skills_dir: PathBuf,
    builtin_skills_dir: PathBuf,
    /// App-assets builtin-skills bundle (`index.json` + one dir per skill), if present.
    bundle_dir: Option<PathBuf>,
    /// `<home>`: the root the plugin surface is discovered from.
    home: PathBuf,
    /// `<home>/.zcode/v2`: where `skills-disabled.json` lives, the file the model's readers
    /// (`skills_live`, `Env::skills`) and the Skill tool take their enabled state from.
    state_dir: PathBuf,
}

/// `REEV_BUILTIN_SKILLS_BUNDLE` overrides; else `<home>/.zcode/assets/builtin_skills` when the
/// integrator extracted the APK assets there. Public so every reader of the bundled catalog (the
/// Skills page and the engine's skills-live probe) resolves the same directory from one rule.
pub fn resolve_bundle_dir(home: &Path) -> Option<PathBuf> {
    if let Ok(v) = std::env::var("REEV_BUILTIN_SKILLS_BUNDLE") {
        let v = v.trim();
        if !v.is_empty() {
            let p = PathBuf::from(v);
            if p.join("index.json").is_file() {
                return Some(p);
            }
        }
    }
    let p = home.join(".zcode").join("assets").join("builtin_skills");
    if p.join("index.json").is_file() { Some(p) } else { None }
}

/// Scope precedence for same-name rows: what the user set explicitly beats what shipped with the app.
fn row_scope_rank(s: &Value) -> u8 {
    match s.get("scope").and_then(|v| v.as_str()).unwrap_or("") {
        "workspace" => 0,
        "user" => 1,
        "builtin" => 2,
        "plugin" => 3,
        "claude" => 4,
        _ => 5,
    }
}

/// One row per name (case-insensitive), the winner chosen by scope precedence rather than by the
/// order the roots were scanned. The winner carries `shadowedScopes`, so the page can show
/// "builtin (overridden)" as a fact instead of a second row whose switch would do nothing.
fn collapse_rows(list: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(list.len());
    let mut at: HashMap<String, usize> = HashMap::new();
    for s in list {
        let key = s.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().to_lowercase();
        match at.get(&key) {
            Some(&i) => {
                if row_scope_rank(&s) < row_scope_rank(&out[i]) {
                    let mut shadowed = vec![out[i].get("scope").cloned().unwrap_or(Value::Null)];
                    shadowed.extend(out[i].get("shadowedScopes").and_then(|v| v.as_array()).cloned().unwrap_or_default());
                    let mut winner = s;
                    winner["shadowedScopes"] = Value::Array(shadowed);
                    out[i] = winner;
                } else {
                    let mut shadowed = out[i].get("shadowedScopes").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    shadowed.push(s.get("scope").cloned().unwrap_or(Value::Null));
                    out[i]["shadowedScopes"] = Value::Array(shadowed);
                }
            }
            None => {
                at.insert(key, out.len());
                out.push(s);
            }
        }
    }
    for r in out.iter_mut() {
        if let Some(a) = r.get_mut("shadowedScopes").and_then(|v| v.as_array_mut()) {
            a.sort_by(|x, y| x.as_str().unwrap_or("").cmp(y.as_str().unwrap_or("")));
            a.dedup();
        }
    }
    out
}

/// Two roots are the same directory when their canonical paths match. A root that does not exist yet
/// canonicalizes to Err, so it is compared as written.
fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

pub struct Registry {
    options: RegistryOptions,
    cache: HashMap<String, Value>,
    initialized: bool,
}
impl Registry {
    pub fn new(home: &Path, workspace_path: &Path, skills_dir: Option<&Path>, user_skills_dir: Option<&Path>) -> Self {
        Registry {
            options: RegistryOptions {
                workspace_path: workspace_path.to_path_buf(),
                skills_dir: skills_dir.map(|p| p.to_path_buf()).unwrap_or_else(|| workspace_path.join(".zcode").join("skills")),
                user_skills_dir: user_skills_dir.map(|p| p.to_path_buf()).unwrap_or_else(|| home.join(".zcode").join("skills")),
                builtin_skills_dir: home.join(".zcode").join("builtin-skills"),
                bundle_dir: resolve_bundle_dir(home),
                state_dir: home.join(".zcode").join("v2"),
                home: home.to_path_buf(),
            },
            cache: HashMap::new(),
            initialized: false,
        }
    }
    fn initialize(&mut self) {
        let _ = fs::create_dir_all(&self.options.skills_dir);
        let _ = fs::create_dir_all(&self.options.user_skills_dir);
        for id in BUILTIN_SKILL_IDS {
            let Some(m) = builtin_manifest(id) else { continue };
            let user_settings = m.get("defaultSettings").cloned().unwrap_or(json!({}));
            self.cache.insert(
                id.to_string(),
                installed(&m, &self.options.builtin_skills_dir.join(id), "builtin", true, user_settings),
            );
        }
        self.load_bundle();
        let user_dir = self.options.user_skills_dir.clone();
        let skills_dir = self.options.skills_dir.clone();
        self.discover(&user_dir, "user");
        // A workspace rooted at the user's own skills directory (a home-directory workspace, which is
        // what the service builds when no workspacePath is given) would be discovered twice, and the
        // second pass would relabel the user's skill "workspace" - the row would be theirs while the
        // scope said otherwise. One directory, one scope: the narrower one wins.
        if !same_dir(&user_dir, &skills_dir) {
            self.discover(&skills_dir, "workspace");
        }
        self.discover_plugin_skills();
        self.apply_model_enabled();
        self.initialized = true;
    }
    /// App-assets builtin-skills bundle: index.json entries become builtin skills. Class b
    /// skills surface `installState: "needs-install"` (with apt/pip/npm + approxDownloadMB)
    /// until the install tap runs their tool dependencies through the terminal executor.
    fn load_bundle(&mut self) {
        let Some(dir) = self.options.bundle_dir.clone() else { return };
        let Ok(raw) = fs::read_to_string(dir.join("index.json")) else { return };
        let Ok(idx) = serde_json::from_str::<Value>(&raw) else { return };
        let Some(skills) = idx.get("skills").and_then(|s| s.as_array()) else { return };
        for entry in skills {
            let Some(id) = entry.get("id").and_then(|i| i.as_str()).filter(|s| !s.is_empty()) else { continue };
            let mut source = entry.get("source").cloned().unwrap_or(json!({}));
            // Decision (parent): the REEV-original skills ship under MIT.
            if source.get("license").and_then(|l| l.as_str()).map(|l| l.contains("project license")).unwrap_or(false) {
                source["license"] = json!("MIT");
            }
            let class = entry.get("skillClass").and_then(|c| c.as_str()).unwrap_or("a").to_string();
            let state = self.read_builtin_state(id);
            let requires = entry.get("requires").cloned().unwrap_or(Value::Null);
            let has_reqs = ["apt", "pip", "npm"].iter().any(|k| requires.get(k).and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false));
            let install_state = state.get("installState").and_then(|s| s.as_str()).map(String::from).unwrap_or_else(|| {
                if class == "b" && has_reqs { "needs-install".to_string() } else { "ready".to_string() }
            });
            let enabled = state.get("enabled").and_then(|e| e.as_bool())
                .unwrap_or_else(|| SHIP_BUNDLE_DEFAULTS && entry.get("defaultEnabled").and_then(|d| d.as_bool()).unwrap_or(false));
            let mut skill = installed(
                &json!({
                    "id": id,
                    "name": entry.get("name").cloned().unwrap_or(json!(id)),
                    "version": "1.0.0",
                    "description": entry.get("description").cloned().unwrap_or(json!("")),
                    "author": "Reev",
                    "entry": {"main": "SKILL.md"},
                    "tools": [],
                    "permissions": {"fs": "read", "git": "none", "network": "none"},
                    "triggers": {"manual": true},
                    "minReevVersion": "1.0.0"
                }),
                &dir.join(id), "builtin", true, json!({}),
            );
            skill["skillClass"] = json!(class);
            skill["requires"] = requires;
            skill["source"] = source;
            skill["bundledBytes"] = entry.get("bundledBytes").cloned().unwrap_or(Value::Null);
            skill["installState"] = json!(install_state);
            skill["enabled"] = json!(enabled);
            self.cache.insert(id.to_string(), skill);
        }
    }
    fn builtin_state_path(&self, id: &str) -> PathBuf {
        self.options.builtin_skills_dir.join(id).join("state.json")
    }
    fn read_builtin_state(&self, id: &str) -> Value {
        fs::read_to_string(self.builtin_state_path(id))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or(json!({}))
    }
    fn write_builtin_state(&self, id: &str) {
        let Some(skill) = self.cache.get(id) else { return };
        let path = self.builtin_state_path(id);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(
            path,
            serde_json::to_string_pretty(&json!({
                "enabled": skill.get("enabled").cloned().unwrap_or(json!(true)),
                "userSettings": skill.get("userSettings").cloned().unwrap_or(json!({})),
                "installState": skill.get("installState").cloned().unwrap_or(json!("ready")),
                "installTerminalId": skill.get("installTerminalId").cloned().unwrap_or(Value::Null),
                "lastError": skill.get("lastError").cloned().unwrap_or(Value::Null),
            }))
            .unwrap_or_default(),
        );
    }
    /// Plugin-scope skills: `SKILL.md` directories under each enabled plugin's skill roots. They use
    /// the SKILL.md format, not the registry's `skill.json` manifest, so `discover` never sees them;
    /// each row carries the plugin it came from so the page can group by plugin.
    fn discover_plugin_skills(&mut self) {
        let config = crate::plugins::read_plugin_config(&self.options.home);
        for root in crate::plugins::enabled_plugin_roots(&self.options.home, &config) {
            for dir in root.skill_roots() {
                for path in crate::skills::walk_skill_paths(&dir) {
                    let Ok(text) = fs::read_to_string(&path) else { continue };
                    let sk = crate::skills::parse_skill(&text, &path, "plugin");
                    if sk.name.trim().is_empty() {
                        continue;
                    }
                    let id = format!("{}:{}", root.plugin_id, sk.name.trim().to_lowercase());
                    let install = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| dir.clone());
                    let mut row = installed(
                        &json!({
                            "id": id,
                            "name": sk.name,
                            "version": "1.0.0",
                            "description": sk.description,
                            "author": root.name,
                            "entry": {"main": "SKILL.md"},
                            "tools": [],
                            "permissions": {"fs": "read", "git": "none", "network": "none"},
                            "triggers": {"manual": true},
                            "minReevVersion": "1.0.0"
                        }),
                        &install, "plugin", false, json!({}),
                    );
                    row["pluginId"] = json!(root.plugin_id);
                    row["pluginName"] = json!(root.name);
                    row["skillClass"] = json!("a");
                    row["installState"] = json!("ready");
                    row["enabled"] = json!(true);
                    self.cache.insert(id, row);
                }
            }
        }
    }
    fn discover(&mut self, dir: &Path, scope: &str) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            if !e.path().is_dir() {
                continue;
            }
            let skill_id = e.file_name().to_string_lossy().to_string();
            self.load_skill_from_path(&e.path(), scope, &skill_id);
        }
    }
    fn load_skill_from_path(&mut self, skill_path: &Path, scope: &str, skill_id: &str) {
        let manifest_raw = fs::read_to_string(skill_path.join("skill.json"))
            .or_else(|_| fs::read_to_string(skill_path.join("manifest.json")));
        let Ok(raw) = manifest_raw else { return };
        let Ok(manifest) = serde_json::from_str::<Value>(&raw) else { return };
        if !is_skill_manifest(&manifest) {
            return;
        }
        let final_id = manifest.get("id").and_then(|i| i.as_str()).filter(|s| !s.is_empty()).unwrap_or(skill_id).to_string();
        let entry = manifest.get("entry").and_then(|e| e.get("main")).and_then(|m| m.as_str()).unwrap_or("");
        if entry.is_empty() || !skill_path.join(entry).exists() {
            return;
        }
        let user_settings = fs::read_to_string(skill_path.join("settings.json"))
            .ok()
            .and_then(|c| serde_json::from_str::<Value>(&c).ok())
            .unwrap_or_else(|| manifest.get("defaultSettings").cloned().unwrap_or(json!({})));
        self.cache.insert(final_id, installed(&manifest, skill_path, scope, false, user_settings));
    }
    fn persist_skill_state(&self, skill: &Value) -> std::io::Result<()> {
        let path = PathBuf::from(skill.get("installPath").and_then(|p| p.as_str()).unwrap_or("")).join("state.json");
        fs::write(
            path,
            serde_json::to_string_pretty(&json!({
                "enabled": skill.get("enabled").cloned().unwrap_or(json!(true)),
                "userSettings": skill.get("userSettings").cloned().unwrap_or(json!({})),
                "lastError": skill.get("lastError").cloned().unwrap_or(Value::Null),
            }))?,
        )
    }

    /// The id the model's readers use for a row: `scope:name`, lowercased - the key of
    /// `v2/skills-disabled.json` (see `skills::list_skills`).
    fn effective_id(row: &Value) -> String {
        let scope = row.get("scope").and_then(|v| v.as_str()).unwrap_or("user");
        let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
        if scope.starts_with("plugin") {
            if let Some(pid) = row.get("pluginId").and_then(|v| v.as_str()) {
                // Same id form the model's readers build from a `plugin:<pluginId>` scope.
                return format!("plugin:{pid}:{name}");
            }
        }
        format!("{scope}:{name}")
    }
    fn disabled_path(&self) -> PathBuf {
        self.options.state_dir.join("skills-disabled.json")
    }
    fn read_disabled(&self) -> HashSet<String> {
        fs::read_to_string(self.disabled_path())
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
            .unwrap_or_default()
            .into_iter()
            .collect()
    }
    fn write_disabled(&self, set: &HashSet<String>) {
        let mut v: Vec<&String> = set.iter().collect();
        v.sort();
        if let Some(d) = self.disabled_path().parent() {
            let _ = fs::create_dir_all(d);
        }
        if let Ok(t) = serde_json::to_string_pretty(&v) {
            let _ = fs::write(self.disabled_path(), t);
        }
    }
    /// Push one toggle into the file the model reads, so the page's switch and the model's view are
    /// the same switch instead of two files nobody crosses.
    fn mirror_enabled(&self, id: &str, enabled: bool) {
        let mut d = self.read_disabled();
        if enabled {
            d.remove(id);
        } else {
            d.insert(id.to_string());
        }
        self.write_disabled(&d);
    }
    /// One truth for "is this skill on": `v2/skills-disabled.json`. Rows that ship off, and rows whose
    /// `state.json` already records a user choice, are reconciled into that file once, then every row
    /// takes its state from it - so the page cannot show 13 on while the model is offered 51.
    fn apply_model_enabled(&mut self) {
        let mut disabled = self.read_disabled();
        let mut changed = false;
        for row in self.cache.values_mut() {
            let id = Self::effective_id(row);
            let install = row.get("installPath").and_then(|p| p.as_str()).unwrap_or("");
            let chosen = Path::new(install).join("state.json").is_file();
            let on = row.get("enabled") == Some(&json!(true));
            let ships_off = SHIP_BUNDLE_DEFAULTS && row.get("builtin") == Some(&json!(true)) && !on;
            if chosen || ships_off {
                if on {
                    changed |= disabled.remove(&id);
                } else {
                    changed |= disabled.insert(id.clone());
                }
            }
            row["enabled"] = json!(!disabled.contains(&id));
        }
        if changed {
            self.write_disabled(&disabled);
        }
    }
    pub fn get_skill(&self, id: &str) -> Option<Value> { self.cache.get(id).cloned() }
    pub fn all(&self) -> Vec<Value> { self.cache.values().cloned().collect() }
    pub fn list(&self, scope: &str, enabled_only: bool) -> Vec<Value> {
        let mut out: Vec<Value> = self
            .cache
            .values()
            .filter(|s| match scope {
                "all" => true,
                "builtin" => s.get("builtin") == Some(&json!(true)),
                "user" => s.get("builtin") != Some(&json!(true))
                    && s.get("installPath").and_then(|p| p.as_str()).map(|p| p.starts_with(&self.options.user_skills_dir.to_string_lossy().to_string())).unwrap_or(false),
                "workspace" => s.get("builtin") != Some(&json!(true))
                    && s.get("installPath").and_then(|p| p.as_str()).map(|p| p.starts_with(&self.options.skills_dir.to_string_lossy().to_string())).unwrap_or(false),
                _ => false,
            })
            .filter(|s| !enabled_only || s.get("enabled") == Some(&json!(true)))
            .cloned()
            .collect();
        out.sort_by(|a, b| a.get("id").and_then(|x| x.as_str()).cmp(&b.get("id").and_then(|x| x.as_str())));
        collapse_rows(out)
    }
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> bool {
        let Some(mut s) = self.cache.get(id).cloned() else { return false };
        s["enabled"] = json!(enabled);
        // The model reads `v2/skills-disabled.json`, not this registry: a toggle that stops here is a
        // switch that lies. Same id form the model's readers use.
        self.mirror_enabled(&Self::effective_id(&s), enabled);
        let is_builtin = s.get("builtin") == Some(&json!(true));
        if s.get("scope").and_then(|v| v.as_str()).map(|x| x.starts_with("plugin")).unwrap_or(false) {
            // Never write into a plugin's own directory; the v2 file is the record.
            self.cache.insert(id.to_string(), s);
        } else if is_builtin {
            self.cache.insert(id.to_string(), s);
            self.write_builtin_state(id);
        } else {
            let _ = self.persist_skill_state(&s);
            self.cache.insert(id.to_string(), s);
        }
        true
    }
    /// Terminal command lines that install a class-b skill's tool dependencies.
    pub fn dep_commands(requires: &Value) -> Vec<String> {
        let pkgs = |k: &str| -> Vec<String> {
            requires.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let (apt, pip, npm) = (pkgs("apt"), pkgs("pip"), pkgs("npm"));
        let mut cmds: Vec<String> = vec![];
        if !apt.is_empty() {
            cmds.push(format!("apt-get install -y {}", apt.join(" ")));
        }
        if !pip.is_empty() {
            cmds.push(format!("pip3 install --user {}", pip.join(" ")));
        }
        if !npm.is_empty() {
            cmds.push(format!("npm install -g {}", npm.join(" ")));
        }
        cmds
    }
    /// Install-tap: run a class-b skill's apt/pip/npm dependencies through the terminal
    /// executor (when wired) and mark the skill `installing`; without a dispatcher the
    /// commands are returned for the shell to run.
    pub fn install_deps(
        &mut self,
        id: &str,
        dispatch: Option<&reev_protocol::services::DispatchFn>,
    ) -> Result<Value, String> {
        let Some(mut skill) = self.cache.get(id).cloned() else { return Err(format!("unknown skill {id}")) };
        if skill.get("builtin") != Some(&json!(true)) {
            return Err("installSkillDeps applies to builtin bundle skills".into());
        }
        let requires = skill.get("requires").cloned().unwrap_or(Value::Null);
        let cmds = Self::dep_commands(&requires);
        if cmds.is_empty() {
            skill["installState"] = json!("ready");
            self.cache.insert(id.to_string(), skill);
            self.write_builtin_state(id);
            return Ok(json!({"started": false, "commands": [], "installState": "ready"}));
        }
        let Some(dispatch) = dispatch else {
            return Ok(json!({"started": false, "commands": cmds, "installState": "needs-install"}));
        };
        let created = dispatch("terminal", "create", json!({"cols": 120, "rows": 32}))
            .ok_or("terminal channel unavailable")?
            .map_err(|e| e.1)?;
        let term_id = created.get("id").and_then(|i| i.as_str()).ok_or("terminal id")?.to_string();
        let script = format!("{}
exit $?
", cmds.join(" && "));
        let _ = dispatch("terminal", "write", json!({"id": term_id, "data": script}));
        skill["installState"] = json!("installing");
        skill["installTerminalId"] = json!(term_id);
        self.cache.insert(id.to_string(), skill);
        self.write_builtin_state(id);
        Ok(json!({"started": true, "terminalId": term_id, "commands": cmds, "installState": "installing"}))
    }
    /// Poll the install terminal of any `installing` skill and settle it (`installed` on
    /// exit 0, `needs-install` + lastError otherwise).
    pub fn sync_install_states(&mut self, dispatch: Option<&reev_protocol::services::DispatchFn>) {
        let Some(dispatch) = dispatch else { return };
        let ids: Vec<(String, String)> = self
            .cache
            .values()
            .filter(|s| s.get("installState") == Some(&json!("installing")))
            .filter_map(|s| {
                let id = s.get("id").and_then(|i| i.as_str())?.to_string();
                let t = s.get("installTerminalId").and_then(|i| i.as_str())?.to_string();
                Some((id, t))
            })
            .collect();
        for (id, term) in ids {
            let Ok(read) = dispatch("terminal", "read", json!({"id": term})).unwrap_or(Ok(Value::Null)) else { continue };
            if read.get("exited").and_then(|e| e.as_bool()) != Some(true) {
                continue;
            }
            let ok = read.get("exitCode").and_then(|c| c.as_i64()) == Some(0);
            let Some(mut skill) = self.cache.get(&id).cloned() else { continue };
            skill["installState"] = json!(if ok { "installed" } else { "needs-install" });
            skill["installTerminalId"] = Value::Null;
            if !ok {
                skill["lastError"] = json!("dependency install failed");
            }
            self.cache.insert(id.clone(), skill);
            self.write_builtin_state(&id);
        }
    }
    pub fn install(&mut self, entry: &Value, scope: &str) -> Result<Value, String> {
        let manifest = entry.get("manifest").cloned().unwrap_or(Value::Null);
        let id = manifest.get("id").and_then(|i| i.as_str()).ok_or("manifest.id required")?.to_string();
        let target_dir = if scope == "user" { self.options.user_skills_dir.clone() } else { self.options.skills_dir.clone() };
        let skill_dir = target_dir.join(&id);
        fs::create_dir_all(&skill_dir).map_err(|e| e.to_string())?;
        fs::write(skill_dir.join("skill.json"), serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if let Some(ds) = manifest.get("defaultSettings") {
            fs::write(skill_dir.join("settings.json"), serde_json::to_string_pretty(ds).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        self.load_skill_from_path(&skill_dir, scope, &id);
        self.cache.get(&id).cloned().ok_or_else(|| format!("Failed to load installed skill: {id}"))
    }
    pub fn uninstall(&mut self, id: &str) -> bool {
        let Some(s) = self.cache.get(id).cloned() else { return false };
        if s.get("builtin") == Some(&json!(true)) {
            return false;
        }
        if let Some(p) = s.get("installPath").and_then(|p| p.as_str()) {
            let _ = fs::remove_dir_all(p);
        }
        self.cache.remove(id);
        true
    }
    pub fn update_settings(&mut self, id: &str, settings: &Map<String, Value>) -> bool {
        let Some(mut s) = self.cache.get(id).cloned() else { return false };
        let mut merged = s.get("userSettings").and_then(|u| u.as_object()).cloned().unwrap_or_default();
        merged.extend(settings.clone());
        s["userSettings"] = Value::Object(merged);
        if s.get("builtin") != Some(&json!(true)) {
            let _ = self.persist_skill_state(&s);
        }
        self.cache.insert(id.to_string(), s);
        true
    }
    pub fn stats(&self) -> Value {
        let all: Vec<&Value> = self.cache.values().collect();
        let count = |f: &dyn Fn(&Value) -> bool| all.iter().filter(|s| f(s)).count();
        json!({
            "totalSkills": all.len(),
            "builtinSkills": count(&|s| s.get("builtin") == Some(&json!(true))),
            "userSkills": count(&|s| s.get("builtin") != Some(&json!(true)) && s.get("installPath").and_then(|p| p.as_str()).map(|p| p.starts_with(&self.options.user_skills_dir.to_string_lossy().to_string())).unwrap_or(false)),
            "workspaceSkills": count(&|s| s.get("builtin") != Some(&json!(true)) && s.get("installPath").and_then(|p| p.as_str()).map(|p| p.starts_with(&self.options.skills_dir.to_string_lossy().to_string())).unwrap_or(false)),
            "enabledSkills": count(&|s| s.get("enabled") == Some(&json!(true))),
        })
    }
    pub fn search(&self, query: &str) -> Vec<Value> {
        let q = query.to_lowercase();
        self.cache
            .values()
            .filter(|s| {
                let has = |k: &str| s.get(k).and_then(|v| v.as_str()).map(|v| v.to_lowercase().contains(&q)).unwrap_or(false);
                has("id") || has("name") || has("description")
                    || s.get("keywords").and_then(|k| k.as_array()).map(|k| k.iter().any(|x| x.as_str().map(|x| x.to_lowercase().contains(&q)).unwrap_or(false))).unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    pub fn all_tools(&self) -> Vec<Value> {
        let mut tools = vec![];
        for s in self.cache.values().filter(|s| s.get("enabled") == Some(&json!(true))) {
            for t in s.get("tools").and_then(|t| t.as_array()).cloned().unwrap_or_default() {
                let mut t = t.as_object().cloned().unwrap_or_default();
                let name = t.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
                let id = s.get("id").and_then(|i| i.as_str()).unwrap_or("");
                t.insert("name".into(), json!(format!("{id}:{name}")));
                tools.push(Value::Object(t));
            }
        }
        tools
    }
    pub fn all_system_prompts(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let any_requires = self.cache.values().any(|s| {
            s.get("enabled") == Some(&json!(true))
                && ["apt", "pip", "npm"].iter().any(|k| s.get("requires").and_then(|r| r.get(k)).and_then(|v| v.as_array()).map(|a| !a.is_empty()).unwrap_or(false))
        });
        if any_requires {
            out.push(GLOBAL_SKILL_PREAMBLE.to_string());
        }
        out.extend(
            self.cache
                .values()
                .filter(|s| s.get("enabled") == Some(&json!(true)))
                .filter_map(|s| {
                    let p = s.get("systemPrompt").and_then(|p| p.as_str())?;
                    let name = s.get("name").and_then(|n| n.as_str()).unwrap_or("");
                    Some(format!("[Skill: {name}] {p}"))
                }),
        );
        out
    }
    pub fn all_triggers(&self) -> Map<String, Value> {
        let mut out = Map::new();
        for s in self.cache.values().filter(|s| s.get("enabled") == Some(&json!(true))) {
            if let (Some(id), Some(t)) = (s.get("id").and_then(|i| i.as_str()), s.get("triggers").cloned()) {
                out.insert(id.to_string(), t);
            }
        }
        out
    }
    pub fn refresh(&mut self) {
        self.cache.clear();
        self.initialized = false;
        self.initialize();
    }
}

pub struct SkillRegistrySvc(
    pub crate::rpc::Env,
    pub Mutex<HashMap<PathBuf, Registry>>,
    pub Mutex<Option<reev_protocol::services::DispatchFn>>,
);
impl reev_protocol::services::Service for SkillRegistrySvc {
    fn set_dispatch(&self, d: reev_protocol::services::DispatchFn) {
        *crate::lock_recover(&self.2) = Some(d);
    }
    fn channel(&self) -> &'static str { "skill-registry" }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "initialize", "getSkill", "listSkills", "setSkillEnabled", "installSkill",
            "uninstallSkill", "updateSkillSettings", "getStats", "searchSkills",
            "getAllTools", "getSystemPrompts", "getAllTriggers", "refresh", "installSkillDeps",
        ]
    }
    fn call(&self, c: &str, p: Value) -> reev_protocol::services::SvcResult {
        use reev_protocol::services::svc_err;
        let ws = p.get("workspacePath").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(PathBuf::from);
        let key = ws.clone().unwrap_or_else(|| self.0.home.clone());
        let mut map = crate::lock_recover(&self.1);
        let reg = map.entry(key.clone()).or_insert_with(|| {
            let mut r = Registry::new(&self.0.home, &key, None, None);
            r.initialize();
            r
        });
        let dispatch = crate::lock_recover(&self.2).clone();
        if matches!(c, "getSkill" | "listSkills" | "getStats") {
            reg.sync_install_states(dispatch.as_ref());
        }
        match c {
            "initialize" | "refresh" => {
                reg.refresh();
                Ok(Value::Null)
            }
            "getSkill" => Ok(json!({"skill": p.get("skillId").and_then(|i| i.as_str()).and_then(|i| reg.get_skill(i)).unwrap_or(Value::Null)})),
            "listSkills" => {
                let scope = p.get("scope").and_then(|s| s.as_str()).unwrap_or("all");
                let enabled_only = p.get("enabledOnly").and_then(|e| e.as_bool()).unwrap_or(false);
                Ok(json!({"skills": reg.list(scope, enabled_only)}))
            }
            "setSkillEnabled" => {
                let id = p.get("skillId").and_then(|i| i.as_str()).ok_or_else(|| svc_err("proto.invalidPayload", "skillId"))?;
                let enabled = p.get("enabled").and_then(|e| e.as_bool()).ok_or_else(|| svc_err("proto.invalidPayload", "enabled"))?;
                Ok(json!({"success": reg.set_enabled(id, enabled)}))
            }
            "installSkill" => {
                let entry = p.get("entry").cloned().ok_or_else(|| svc_err("proto.invalidPayload", "entry"))?;
                let scope = p.get("scope").and_then(|s| s.as_str()).unwrap_or("workspace");
                match reg.install(&entry, scope) {
                    Ok(skill) => Ok(json!({"skill": skill})),
                    Err(e) => Err(svc_err("fault.service.install", &e)),
                }
            }
            "uninstallSkill" => {
                let id = p.get("skillId").and_then(|i| i.as_str()).ok_or_else(|| svc_err("proto.invalidPayload", "skillId"))?;
                Ok(json!({"success": reg.uninstall(id)}))
            }
            "installSkillDeps" => {
                let id = p.get("skillId").and_then(|i| i.as_str()).ok_or_else(|| svc_err("proto.invalidPayload", "skillId"))?;
                match reg.install_deps(id, dispatch.as_ref()) {
                    Ok(v) => Ok(v),
                    Err(e) => Err(svc_err("fault.service.install", &e)),
                }
            }
            "updateSkillSettings" => {
                let id = p.get("skillId").and_then(|i| i.as_str()).ok_or_else(|| svc_err("proto.invalidPayload", "skillId"))?;
                let settings = p.get("settings").and_then(|s| s.as_object()).cloned().unwrap_or_default();
                Ok(json!({"success": reg.update_settings(id, &settings)}))
            }
            "getStats" => Ok(json!({"stats": reg.stats()})),
            "searchSkills" => {
                let q = p.get("query").and_then(|s| s.as_str()).unwrap_or("");
                Ok(json!({"skills": reg.search(q)}))
            }
            "getAllTools" => Ok(json!({"tools": reg.all_tools()})),
            "getSystemPrompts" => Ok(json!({"prompts": reg.all_system_prompts()})),
            "getAllTriggers" => Ok(json!({"triggers": Value::Object(reg.all_triggers())})),
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}
