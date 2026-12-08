//! The saved-workflow archive on a real filesystem: TS `saved-workflows/{frontmatter,store,args}.ts`
//! behind [`SavedWorkflowFiles`], plus the writer `SaveWorkflow` needs and the reader the workflows
//! hub lists from.
//!
//! Two archives, exactly like the reference: `<cwd>/.zcode/workflows/<name>.dwf.ts` (project) and
//! `<global root>/workflows/<name>.dwf.ts` (global, `~/.zcode/workflows` on a desktop). Lookup order
//! is project then global, so a project file shadows a global one of the same name.
//!
//! File shape (the fixtures in `workflow_create.rs` and `workflow_amend.rs` pin it):
//!
//! ```text
//! /* zcode-workflow
//! name: nightly-audit
//! description: Audit the repo for stale TODOs.
//! whenToUse: When the user asks for a TODO sweep.
//! args: {"depth":{"type":"number","default":2}}
//! */
//! <script body>
//! ```
//!
//! The parser is tolerant on purpose: a `key: value` line whose value is not JSON is read as a
//! plain string, so a hand-written `description: does a thing` parses as well as the quoted form
//! this writer emits. Unknown keys are ignored rather than rejected - a saved file that carries an
//! extra line is still a workflow, and `ListSavedWorkflows` has an `invalid` bucket for the files
//! that genuinely cannot be read.

use crate::workflow_support::{
    js_trim, ParseFailure, ParsedScriptFile, SaveFailure, SavedResolveFailure, SavedResolved,
    SavedWorkflowDraft, SavedWorkflowFiles, SavedWorkflowList, SavedWorkflowRow, SavedWrite,
};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// The metadata-block opening marker (TS `SAVED_WORKFLOW_SENTINEL`).
pub const SAVED_WORKFLOW_SENTINEL: &str = "/* zcode-workflow";
/// Project archive, relative to the session working directory.
pub const PROJECT_ARCHIVE_DIR: &str = ".zcode/workflows";
/// Global archive, relative to the user's home (`~/.zcode/workflows`).
pub const GLOBAL_ARCHIVE_DIR: &str = "workflows";
/// Saved files end with this; `listSavedWorkflows` keys names on the stem.
pub const SAVED_WORKFLOW_EXT: &str = ".dwf.ts";
/// TS `SAVED_WORKFLOW_NAME_MAX_CHARS`.
pub const SAVED_WORKFLOW_NAME_MAX_CHARS: usize = 64;

/// File-safe identifier: letters, digits, dot, dash and underscore; not all dots.
pub fn saved_workflow_name_detail(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("it is empty".into());
    }
    if name.chars().count() > SAVED_WORKFLOW_NAME_MAX_CHARS {
        return Some(format!("it is longer than {SAVED_WORKFLOW_NAME_MAX_CHARS} characters"));
    }
    if let Some(bad) = name
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')))
    {
        return Some(format!("it contains `{bad}`; use letters, digits, dot, dash and underscore"));
    }
    if name.chars().all(|c| c == '.') {
        return Some("it is only dots".into());
    }
    None
}

fn scope_dir(cwd: &Path, global_root: &Path, scope: &str) -> Option<PathBuf> {
    match scope {
        "project" => Some(cwd.join(PROJECT_ARCHIVE_DIR)),
        "global" => Some(global_root.to_path_buf()),
        _ => None,
    }
}

/// Metadata block of one saved file, plus its body.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedWorkflowMeta {
    pub name: Option<String>,
    pub description: Option<String>,
    pub when_to_use: Option<String>,
    pub args_decl: Option<Value>,
    pub body_line_offset: u32,
    pub script: String,
}

/// The archive: one global root (the app's files dir on a phone), project roots taken per call
/// from the session's working directory.
#[derive(Debug, Clone)]
pub struct FsSavedWorkflows {
    global_root: PathBuf,
}

impl FsSavedWorkflows {
    /// `global_root` is the directory holding global saved workflows, i.e. `<home>/workflows`.
    pub fn new(global_root: impl Into<PathBuf>) -> Self {
        Self { global_root: global_root.into() }
    }

    pub fn global_root(&self) -> &Path {
        &self.global_root
    }

    pub fn path_for(&self, cwd: &Path, name: &str, scope: &str) -> Option<PathBuf> {
        let dir = scope_dir(cwd, &self.global_root, scope)?;
        Some(dir.join(format!("{name}{SAVED_WORKFLOW_EXT}")))
    }

    /// Parse one file's metadata block and body.
    pub fn parse_meta(&self, source: &str) -> Result<SavedWorkflowMeta, ParseFailure> {
        let lines: Vec<&str> = source.split('\n').collect();
        let mut first = 0;
        while first < lines.len() && js_trim(lines[first]).is_empty() {
            first += 1;
        }
        if first >= lines.len() || js_trim(lines[first]) != SAVED_WORKFLOW_SENTINEL {
            return Err(ParseFailure {
                reason: "missing_sentinel".into(),
                detail: format!("the first line must be `{SAVED_WORKFLOW_SENTINEL}`"),
            });
        }
        let end = lines
            .iter()
            .enumerate()
            .skip(first + 1)
            .find(|(_, l)| js_trim(l) == "*/")
            .map(|(i, _)| i)
            .ok_or_else(|| ParseFailure {
                reason: "unterminated".into(),
                detail: format!("the `{SAVED_WORKFLOW_SENTINEL}` block is never closed with `*/`"),
            })?;
        let mut meta = SavedWorkflowMeta {
            name: None,
            description: None,
            when_to_use: None,
            args_decl: None,
            body_line_offset: end as u32 + 1,
            script: if end + 1 < lines.len() { lines[end + 1..].join("\n") } else { String::new() },
        };
        for line in &lines[first + 1..end] {
            let t = js_trim(line);
            if t.is_empty() {
                continue;
            }
            let Some((key, value)) = t.split_once(':') else {
                return Err(ParseFailure {
                    reason: "bad_line".into(),
                    detail: format!("`{t}` is not a `key: value` line"),
                });
            };
            let key = js_trim(key);
            let raw = js_trim(value);
            let parsed = serde_json::from_str::<Value>(raw).unwrap_or_else(|_| json!(raw));
            match key {
                "args" => match parsed {
                    Value::Object(_) => meta.args_decl = Some(parsed),
                    Value::Null => {}
                    _ => {
                        return Err(ParseFailure {
                            reason: "bad_args".into(),
                            detail: "`args` must be a JSON object of argument declarations".into(),
                        })
                    }
                },
                "name" => meta.name = parsed.as_str().map(str::to_string),
                "description" => meta.description = parsed.as_str().map(str::to_string),
                "whenToUse" => meta.when_to_use = parsed.as_str().map(str::to_string),
                // Tolerated, not rejected: see the module note.
                _ => {}
            }
        }
        Ok(meta)
    }

    /// Every readable file of one archive, and the ones that could not be read.
    fn read_archive(
        &self,
        dir: &Path,
        scope: &str,
        out: &mut SavedWorkflowList,
    ) {
        let entries = match std::fs::read_dir(dir) {
            Ok(e) => e,
            // An archive that does not exist yet is empty, not an error: the first save creates it.
            Err(_) => return,
        };
        let mut names: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.file_name().map(|n| n.to_string_lossy().ends_with(SAVED_WORKFLOW_EXT)).unwrap_or(false))
            .collect();
        names.sort();
        for path in names {
            let shown = path.to_string_lossy().into_owned();
            let stem = path
                .file_name()
                .map(|n| n.to_string_lossy().trim_end_matches(SAVED_WORKFLOW_EXT).to_string())
                .unwrap_or_default();
            let source = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) => {
                    out.invalid.push(crate::workflow_support::InvalidSavedWorkflow {
                        path: shown,
                        reason: format!("it could not be read: {e}"),
                        code: crate::workflow_support::CODE_READ_ERROR,
                    });
                    continue;
                }
            };
            match self.parse_meta(&source) {
                Ok(meta) => out.workflows.push(SavedWorkflowRow {
                    name: meta.name.filter(|n| !n.is_empty()).unwrap_or(stem),
                    description: meta.description.unwrap_or_default(),
                    when_to_use: meta.when_to_use,
                    args_decl: meta.args_decl,
                    scope: scope.to_string(),
                    path: shown,
                }),
                Err(p) => out.invalid.push(crate::workflow_support::InvalidSavedWorkflow {
                    path: shown,
                    reason: format!("{}: {}", p.reason, p.detail),
                    code: crate::workflow_support::CODE_PARSE_ERROR,
                }),
            }
        }
    }

    /// One file as the hub's list wants it (`null` when the file is gone or unreadable).
    pub fn row(&self, cwd: &Path, name: &str, scope: &str) -> Option<SavedWorkflowRow> {
        let path = self.path_for(cwd, name, scope)?;
        let source = std::fs::read_to_string(&path).ok()?;
        let meta = self.parse_meta(&source).ok()?;
        Some(SavedWorkflowRow {
            name: meta.name.filter(|n| !n.is_empty()).unwrap_or_else(|| name.to_string()),
            description: meta.description.unwrap_or_default(),
            when_to_use: meta.when_to_use,
            args_decl: meta.args_decl,
            scope: scope.to_string(),
            path: path.to_string_lossy().into_owned(),
        })
    }

    fn validate_decl(args_decl: Option<&Value>) -> Result<(), String> {
        let Some(Value::Object(decl)) = args_decl else { return Ok(()) };
        for (key, spec) in decl {
            let Some(obj) = spec.as_object() else {
                return Err(format!("argument `{key}` must be an object like {{\"type\":\"string\"}}"));
            };
            let ty = obj.get("type").and_then(Value::as_str).unwrap_or_default();
            if !matches!(ty, "string" | "number" | "boolean" | "json") {
                return Err(format!(
                    "argument `{key}` has type `{ty}`; use string, number, boolean or json"
                ));
            }
            if let Some(extra) = obj.keys().find(|k| !matches!(k.as_str(), "type" | "description" | "required" | "default")) {
                return Err(format!(
                    "argument `{key}` carries `{extra}`; a declaration takes type, description, required and default"
                ));
            }
        }
        Ok(())
    }
}

fn json_string(s: &str) -> String {
    serde_json::to_string(&Value::String(s.to_string())).unwrap_or_else(|_| "\"\"".into())
}

/// Render one saved file: metadata block, then the body.
pub fn render_saved_workflow(draft: &SavedWorkflowDraft) -> String {
    let mut out = String::new();
    out.push_str(SAVED_WORKFLOW_SENTINEL);
    out.push('\n');
    out.push_str(&format!("name: {}\n", json_string(&draft.name)));
    out.push_str(&format!("description: {}\n", json_string(&draft.description)));
    if let Some(w) = draft.when_to_use.as_deref().filter(|w| !w.trim().is_empty()) {
        out.push_str(&format!("whenToUse: {}\n", json_string(w)));
    }
    if let Some(decl) = &draft.args_decl {
        out.push_str(&format!("args: {}\n", serde_json::to_string(decl).unwrap_or_else(|_| "{}".into())));
    }
    out.push_str("*/\n");
    out.push_str(draft.script.trim_end_matches('\n'));
    out.push('\n');
    out
}

impl SavedWorkflowFiles for FsSavedWorkflows {
    fn parse(&self, source: &str) -> Result<ParsedScriptFile, ParseFailure> {
        let meta = self.parse_meta(source)?;
        Ok(ParsedScriptFile {
            script: meta.script,
            args_decl: meta.args_decl,
            body_line_offset: meta.body_line_offset,
        })
    }

    fn list_names(&self, cwd: &Path, scope: &str) -> Vec<String> {
        let Some(dir) = scope_dir(cwd, &self.global_root, scope) else { return vec![] };
        let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.strip_suffix(SAVED_WORKFLOW_EXT).map(str::to_string)
            })
            .collect();
        names.sort();
        names
    }

    fn resolve(
        &self,
        cwd: &Path,
        name: &str,
        scope: Option<&str>,
    ) -> Result<SavedResolved, SavedResolveFailure> {
        if let Some(detail) = saved_workflow_name_detail(name) {
            return Err(SavedResolveFailure::InvalidName { detail });
        }
        let scopes: Vec<&str> = match scope {
            None => vec!["project", "global"],
            Some(s @ ("project" | "global")) => vec![s],
            Some(other) => {
                return Err(SavedResolveFailure::InvalidName {
                    detail: format!("`{other}` is not a scope; use project or global"),
                })
            }
        };
        for s in scopes {
            let Some(path) = self.path_for(cwd, name, s) else { continue };
            if !path.exists() {
                continue;
            }
            let shown = path.to_string_lossy().into_owned();
            let source = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) => return Err(SavedResolveFailure::ReadError { path: shown, detail: e.to_string() }),
            };
            let meta = match self.parse_meta(&source) {
                Ok(m) => m,
                Err(p) => {
                    return Err(SavedResolveFailure::ParseError {
                        path: shown,
                        detail: format!("{}: {}", p.reason, p.detail),
                    })
                }
            };
            return Ok(SavedResolved {
                name: name.to_string(),
                scope: s.to_string(),
                path: shown,
                source,
                script: meta.script,
                args_decl: meta.args_decl,
                body_line_offset: meta.body_line_offset,
            });
        }
        Err(SavedResolveFailure::NotFound)
    }

    fn validate_args(
        &self,
        declaration: Option<&Value>,
        args: Option<&Value>,
    ) -> Result<Value, Vec<String>> {
        let mut out = Map::new();
        let decl = declaration.and_then(Value::as_object);
        let Some(decl) = decl else {
            // No declaration: the args travel as given (the reference passes them through).
            if let Some(Value::Object(given)) = args {
                return Ok(Value::Object(given.clone()));
            }
            return Ok(Value::Object(out));
        };
        let mut errors: Vec<String> = vec![];
        if let Some(extra) = args.and_then(Value::as_object).map(|a| {
            a.keys()
                .filter(|k| !decl.contains_key(*k))
                .cloned()
                .collect::<Vec<_>>()
        }) {
            for k in extra {
                errors.push(format!("{k} is not an argument of this workflow"));
            }
        }
        for (key, spec) in decl {
            let given = args.and_then(|a| a.get(key));
            let ty = spec.get("type").and_then(Value::as_str).unwrap_or("json");
            match given {
                Some(v) => {
                    if !arg_matches(ty, v) {
                        errors.push(format!("{key} must be a {ty}, got {}", json_type_name(v)));
                    } else {
                        out.insert(key.clone(), v.clone());
                    }
                }
                None => match spec.get("default") {
                    Some(d) => {
                        out.insert(key.clone(), d.clone());
                    }
                    None if spec.get("required") == Some(&json!(true)) => {
                        errors.push(format!("{key} is required"))
                    }
                    None => {}
                },
            }
        }
        if errors.is_empty() {
            Ok(Value::Object(out))
        } else {
            Err(errors)
        }
    }

    fn save(&self, cwd: &Path, draft: &SavedWorkflowDraft) -> Result<SavedWrite, SaveFailure> {
        if let Some(detail) = saved_workflow_name_detail(&draft.name) {
            return Err(SaveFailure::InvalidName(detail));
        }
        if !matches!(draft.scope.as_str(), "project" | "global") {
            return Err(SaveFailure::InvalidName(format!(
                "`{}` is not a scope; use project or global",
                draft.scope
            )));
        }
        Self::validate_decl(draft.args_decl.as_ref()).map_err(SaveFailure::ArgsDecl)?;
        if draft.script.trim().is_empty() {
            return Err(SaveFailure::Io("the script body is empty".into()));
        }
        let path = self
            .path_for(cwd, &draft.name, &draft.scope)
            .ok_or_else(|| SaveFailure::InvalidName("no archive for that scope".into()))?;
        let existed = path.exists();
        if existed && !draft.overwrite {
            return Err(SaveFailure::TargetExists(path.to_string_lossy().into_owned()));
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| SaveFailure::Io(format!("{}: {e}", dir.to_string_lossy())))?;
        }
        let rendered = render_saved_workflow(draft);
        // Write-then-rename: a crash mid-write must not leave a half file where a workflow was.
        let tmp = path.with_extension("dwf.ts.tmp");
        std::fs::write(&tmp, rendered.as_bytes())
            .map_err(|e| SaveFailure::Io(format!("{}: {e}", tmp.to_string_lossy())))?;
        std::fs::rename(&tmp, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            SaveFailure::Io(format!("{}: {e}", path.to_string_lossy()))
        })?;
        let other = if draft.scope == "project" { "global" } else { "project" };
        let shadowing = self
            .path_for(cwd, &draft.name, other)
            .filter(|p| p.exists())
            .map(|_| {
                if draft.scope == "project" {
                    "hides_global".to_string()
                } else {
                    "hidden_by_project".to_string()
                }
            });
        Ok(SavedWrite {
            path: path.to_string_lossy().into_owned(),
            scope: draft.scope.clone(),
            overwritten: existed,
            shadowing,
        })
    }

    fn list(&self, cwd: &Path) -> SavedWorkflowList {
        let mut out = SavedWorkflowList::default();
        for scope in ["project", "global"] {
            if let Some(dir) = scope_dir(cwd, &self.global_root, scope) {
                self.read_archive(&dir, scope, &mut out);
            }
        }
        out
    }
}

impl FsSavedWorkflows {
    /// `SavedWorkflowFiles::resolve` with the working directory spelled out (the hub path).
    pub fn resolve_in(
        &self,
        cwd: &Path,
        name: &str,
        scope: Option<&str>,
    ) -> reev_workflow::service::SavedLookup {
        use reev_workflow::service::{SavedLookup, SavedWorkflow};
        match SavedWorkflowFiles::resolve(self, cwd, name, scope) {
            Ok(r) => {
                let description = self
                    .parse_meta(&r.source)
                    .ok()
                    .and_then(|m| m.description)
                    .unwrap_or_default();
                SavedLookup::Found(SavedWorkflow {
                    name: r.name,
                    scope: r.scope,
                    path: r.path,
                    script: r.script,
                    description,
                    args_schema: r.args_decl,
                })
            }
            Err(SavedResolveFailure::InvalidName { detail }) => SavedLookup::InvalidName(detail),
            Err(SavedResolveFailure::NotFound) => SavedLookup::NotFound,
            Err(SavedResolveFailure::ParseError { path, detail })
            | Err(SavedResolveFailure::ReadError { path, detail }) => {
                SavedLookup::Unreadable { path, detail }
            }
        }
    }
}

fn arg_matches(ty: &str, v: &Value) -> bool {
    match ty {
        "string" => v.is_string(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        _ => true,
    }
}

fn json_type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "saved-wf-{tag}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn cwd(&self) -> PathBuf {
            self.0.join("project")
        }
        fn global(&self) -> PathBuf {
            self.0.join("home/workflows")
        }
        fn store(&self) -> FsSavedWorkflows {
            FsSavedWorkflows::new(self.global())
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn draft(name: &str, scope: &str) -> SavedWorkflowDraft {
        SavedWorkflowDraft {
            name: name.into(),
            description: "Audit the repo".into(),
            when_to_use: Some("When the user asks for an audit".into()),
            args_decl: Some(json!({"depth": {"type": "number", "default": 2}})),
            script: "return 1;".into(),
            scope: scope.into(),
            overwrite: false,
        }
    }

    #[test]
    fn an_invalid_saved_workflow_carries_a_code_a_surface_can_branch_on() {
        // What this breaks to fail: the code fields. With prose only, a surface in an Arabic UI has to
        // show English or drop the reason, and the two failures below are indistinguishable to it.
        let t = Temp::new("invalid-codes");
        let store = t.store();
        let cwd = t.cwd();
        let dir = cwd.join(".zcode/workflows");
        std::fs::create_dir_all(&dir).unwrap();
        // Reads, does not parse: no sentinel block.
        std::fs::write(dir.join(format!("broken{SAVED_WORKFLOW_EXT}")), "not a workflow file\n").unwrap();
        // Cannot be read at all: the file is there and the process may not open it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join(format!("locked{SAVED_WORKFLOW_EXT}"));
            std::fs::write(&p, "irrelevant\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
        }

        let list = store.list(&cwd);
        let code_for = |name: &str| list.invalid.iter().find(|b| b.path.contains(name)).map(|b| b.code);
        assert_eq!(code_for("broken"), Some(crate::workflow_support::CODE_PARSE_ERROR), "{:?}", list.invalid);
        #[cfg(unix)]
        assert_eq!(code_for("locked"), Some(crate::workflow_support::CODE_READ_ERROR), "{:?}", list.invalid);
        for bad in &list.invalid {
            assert!(!bad.reason.is_empty(), "the prose survives beside the code: {bad:?}");
        }
    }

    #[test]
    fn save_then_list_then_resolve_round_trips() {
        let t = Temp::new("roundtrip");
        let store = t.store();
        let cwd = t.cwd();
        let w = store.save(&cwd, &draft("nightly", "project")).unwrap();
        assert!(w.path.ends_with(".zcode/workflows/nightly.dwf.ts"), "{}", w.path);
        assert!(!w.overwritten);

        // The file on disk is the thing that was written: read it back through the list path.
        let list = store.list(&cwd);
        assert!(list.invalid.is_empty(), "{:?}", list.invalid);
        assert_eq!(list.workflows.len(), 1);
        let row = &list.workflows[0];
        assert_eq!(row.name, "nightly");
        assert_eq!(row.scope, "project");
        assert_eq!(row.description, "Audit the repo");
        assert_eq!(row.when_to_use.as_deref(), Some("When the user asks for an audit"));
        assert_eq!(row.args_decl, Some(json!({"depth": {"type": "number", "default": 2}})));

        // And the resolve path used by CreateWorkflow returns the body without the block.
        let r = SavedWorkflowFiles::resolve(&store, &cwd, "nightly", None).unwrap();
        assert_eq!(r.script, "return 1;\n");
        assert_eq!(r.scope, "project");
        assert_eq!(r.args_decl, Some(json!({"depth": {"type": "number", "default": 2}})));

        // list_names agrees with list().
        assert_eq!(store.list_names(&cwd, "project"), vec!["nightly".to_string()]);
    }

    #[test]
    fn negative_control_a_file_that_never_landed_is_not_listed() {
        // What this test breaks to fail: the write. If `save` reported success without the bytes
        // reaching the archive, `list` would still be empty and this assertion would fail.
        let t = Temp::new("negative");
        let store = t.store();
        let cwd = t.cwd();
        let path = store.path_for(&cwd, "ghost", "project").unwrap();
        assert!(!path.exists());
        assert!(store.list(&cwd).workflows.is_empty());
        store.save(&cwd, &draft("ghost", "project")).unwrap();
        assert!(path.exists(), "save must leave the file where list() looks for it");
        assert_eq!(store.list(&cwd).workflows.len(), 1);
    }

    #[test]
    fn overwrite_is_refused_until_asked_for() {
        let t = Temp::new("overwrite");
        let store = t.store();
        let cwd = t.cwd();
        store.save(&cwd, &draft("twice", "project")).unwrap();
        match store.save(&cwd, &draft("twice", "project")) {
            Err(SaveFailure::TargetExists(p)) => assert!(p.ends_with("twice.dwf.ts")),
            other => panic!("expected TargetExists, got {other:?}"),
        }
        let mut second = draft("twice", "project");
        second.overwrite = true;
        second.description = "Second description".into();
        let w = store.save(&cwd, &second).unwrap();
        assert!(w.overwritten);
        assert_eq!(store.list(&cwd).workflows[0].description, "Second description");
    }

    #[test]
    fn project_shadows_global_and_the_save_says_so() {
        let t = Temp::new("shadow");
        let store = t.store();
        let cwd = t.cwd();
        store.save(&cwd, &draft("shared", "global")).unwrap();
        let w = store.save(&cwd, &draft("shared", "project")).unwrap();
        assert_eq!(w.shadowing.as_deref(), Some("hides_global"));
        // Lookup order: the project file wins.
        let r = SavedWorkflowFiles::resolve(&store, &cwd, "shared", None).unwrap();
        assert_eq!(r.scope, "project");
        // Both archives still list it, and the global row keeps its own scope.
        let list = store.list(&cwd);
        assert_eq!(list.workflows.len(), 2);
        assert_eq!(list.workflows.iter().filter(|w| w.scope == "global").count(), 1);
    }

    #[test]
    fn an_unreadable_file_is_named_not_skipped() {
        let t = Temp::new("invalid");
        let store = t.store();
        let cwd = t.cwd();
        let dir = cwd.join(PROJECT_ARCHIVE_DIR);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken.dwf.ts"), "/* zcode-workflow\nname: broken\n").unwrap();
        let list = store.list(&cwd);
        assert!(list.workflows.is_empty());
        assert_eq!(list.invalid.len(), 1);
        assert!(list.invalid[0].path.ends_with("broken.dwf.ts"));
        assert!(list.invalid[0].reason.contains("unterminated"), "{}", list.invalid[0].reason);
    }

    #[test]
    fn args_validation_applies_defaults_and_reports_missing() {
        let t = Temp::new("args");
        let store = t.store();
        let decl = json!({
            "topic": {"type": "string", "required": true},
            "depth": {"type": "number", "default": 2}
        });
        let ok = store.validate_args(Some(&decl), Some(&json!({"topic": "x"}))).unwrap();
        assert_eq!(ok, json!({"topic": "x", "depth": 2}));
        let err = store.validate_args(Some(&decl), Some(&json!({}))).unwrap_err();
        assert_eq!(err, vec!["topic is required".to_string()]);
        let wrong = store.validate_args(Some(&decl), Some(&json!({"topic": 5}))).unwrap_err();
        assert_eq!(wrong, vec!["topic must be a string, got number".to_string()]);
    }

    #[test]
    fn hand_written_metadata_parses_without_quotes() {
        let t = Temp::new("handwritten");
        let store = t.store();
        let src = "/* zcode-workflow\ndescription: does a thing\nargs:{\"n\":{\"type\":\"number\"}}\n*/\nbody();\n";
        let meta = store.parse_meta(src).unwrap();
        assert_eq!(meta.description.as_deref(), Some("does a thing"));
        assert_eq!(meta.args_decl, Some(json!({"n": {"type": "number"}})));
        assert_eq!(meta.script, "body();\n");
        assert_eq!(meta.body_line_offset, 4);
    }

    #[test]
    fn a_bad_name_is_refused_before_anything_is_written() {
        let t = Temp::new("name");
        let store = t.store();
        let cwd = t.cwd();
        match store.save(&cwd, &draft("has space", "project")) {
            Err(SaveFailure::InvalidName(d)) => assert!(d.contains("use letters"), "{d}"),
            other => panic!("expected InvalidName, got {other:?}"),
        }
        assert!(!cwd.join(PROJECT_ARCHIVE_DIR).exists());
    }
}
