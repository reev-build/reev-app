//! `SaveWorkflow` and `ListSavedWorkflows`: the two model-facing tools of the saved-workflow
//! archive. The canonical contracts already live in `contract/tools.json`; what was missing was a
//! handler for either of them, which is why the model could describe a saved workflow and never
//! write or find one.
//!
//! The archive itself is behind [`SavedWorkflowFiles`] (`save`, `list`, `resolve`, `parse`,
//! `validate_args`), so these handlers hold no paths of their own: a device without an archive
//! answers through [`SaveFailure::Unsupported`] instead of pretending to save.

use crate::contract;
use crate::messaging::{budget_tokens, call_info, parse_input};
use crate::workflow_support::{
    read_workflow_script_file, require_dynamic_workflow_skill, SavedWorkflowDraft, SavedWorkflowFiles,
    SkillProbe,
};
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub const SAVE_WORKFLOW_SOURCE_ERROR: &str =
    "Pass exactly one of `script` (the body inline) or `script_path` (a draft file to save without re-emitting it).";

fn contract_of(name: &str) -> &'static contract::Contract {
    contract::get(name).unwrap_or_else(|| panic!("contract/{name} is embedded"))
}

fn args_decl_text(decl: Option<&Value>) -> String {
    let Some(Value::Object(decl)) = decl else { return String::new() };
    if decl.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = vec![];
    for (k, spec) in decl {
        let ty = spec.get("type").and_then(Value::as_str).unwrap_or("json");
        let required = spec.get("required") == Some(&json!(true));
        let default = spec
            .get("default")
            .map(|d| format!(", default {}", d))
            .unwrap_or_default();
        parts.push(format!("{k} ({ty}, {}{default})", if required { "required" } else { "optional" }));
    }
    parts.join(", ")
}

// ---------------------------------------------------------------------------
// SaveWorkflow
// ---------------------------------------------------------------------------

pub struct SaveWorkflow {
    pub files: Arc<dyn SavedWorkflowFiles>,
    pub skill_probe: Option<SkillProbe>,
}

impl SaveWorkflow {
    pub fn new(files: Arc<dyn SavedWorkflowFiles>) -> Self {
        Self { files, skill_probe: None }
    }
    pub fn with_skill_probe(mut self, probe: SkillProbe) -> Self {
        self.skill_probe = Some(probe);
        self
    }
}

/// The shown description is the contract's text plus one sentence about a call shape the
/// model-facing layer accepts and the schema cannot state: `args` as a list of
/// "name:type[?][=default]" strings, which `simple::adapt_save_wf` expands into the declaration
/// object. Only that layer takes both spellings - the canonical schema declares the declaration
/// object and the handler refuses an array - and the sentence is there because the model reaches
/// SaveWorkflow through the adapter. The dump stays letter-for-letter; only what the model reads
/// learns the rule, so a model never has to discover it from an error.
fn shown_description(base: &str) -> String {
    format!(
        "{base}\n\n`args` may also be a list of strings, one per argument, written \"name:type\", \"name:type?\" for optional, or \"name:type=default\"; each one is expanded into the declaration object described above."
    )
}

impl Tool for SaveWorkflow {
    fn name(&self) -> &str {
        "SaveWorkflow"
    }
    fn description(&self) -> String {
        shown_description(&contract_of("SaveWorkflow").provider_description())
    }
    fn input_schema(&self) -> Value {
        contract_of("SaveWorkflow").input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Edit
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract_of("SaveWorkflow"))
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract_of("SaveWorkflow");
        parse_input(c, &input)?;
        // The skill carries the file format and the argument rules; saving without it is refused
        // exactly as CreateWorkflow refuses an unanalysed script.
        if let Some(f) = require_dynamic_workflow_skill(self.skill_probe.as_ref(), "SaveWorkflow", &call_info(ctx).session_id) {
            return Err(ToolError::Failed(f.message));
        }
        let obj = input.as_object().cloned().unwrap_or_default();
        let name = obj.get("name").and_then(Value::as_str).unwrap_or_default().trim().to_string();
        if name.is_empty() {
            return Err(ToolError::InvalidInput("`name` (string) is required".into()));
        }
        let description = obj
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if description.is_empty() {
            return Err(ToolError::InvalidInput("`description` (string) is required".into()));
        }
        let scope = obj.get("scope").and_then(Value::as_str).unwrap_or_default().to_string();
        if scope != "project" && scope != "global" {
            return Err(ToolError::InvalidInput(
                "`scope` is required: \"project\" when the script depends on this repository, otherwise \"global\"".into(),
            ));
        }
        let when_to_use = obj
            .get("whenToUse")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let inline = obj.get("script").and_then(Value::as_str);
        // `path` is the same field as `script_path` (both are in the contract), so it is held to the
        // same rule as `script` vs `script_path`: two spellings of one answer are refused, not
        // silently resolved in favour of one of them.
        if obj.contains_key("script_path") && obj.contains_key("path") {
            return Err(ToolError::InvalidInput(
                "`script_path` and `path` are the same field: pass one of them, not both".into(),
            ));
        }
        let script_path = obj
            .get("script_path")
            .and_then(Value::as_str)
            .or_else(|| obj.get("path").and_then(Value::as_str));
        if inline.is_some() == script_path.is_some() {
            return Err(ToolError::InvalidInput(SAVE_WORKFLOW_SOURCE_ERROR.into()));
        }
        let (script, file_decl) = match script_path {
            Some(p) => {
                let file = read_workflow_script_file(self.files.as_ref(), &ctx.cwd(), p, true)
                    .map_err(ToolError::Failed)?;
                (file.script, file.args_decl)
            }
            None => (inline.unwrap_or_default().to_string(), None),
        };
        if script.trim().is_empty() {
            return Err(ToolError::InvalidInput(
                "the script body is empty; pass the body in `script` or a file that holds it in `script_path`".into(),
            ));
        }
        let args_decl = match obj.get("args") {
            Some(Value::Object(_)) => obj.get("args").cloned(),
            Some(Value::Null) | None => file_decl,
            Some(_) => {
                return Err(ToolError::InvalidInput(
                    "`args` must be an object mapping each argument name to {type, description?, required?, default?}".into(),
                ))
            }
        };
        let overwrite = obj.get("overwrite").and_then(Value::as_bool).unwrap_or(false);
        let draft = SavedWorkflowDraft {
            name: name.clone(),
            description: description.clone(),
            when_to_use,
            args_decl: args_decl.clone(),
            script,
            scope: scope.clone(),
            overwrite,
        };
        match self.files.save(&ctx.cwd(), &draft) {
            Ok(w) => {
                let mut text = format!(
                    "Saved the workflow \"{name}\" ({}) at {}.",
                    w.scope, w.path
                );
                if w.overwritten {
                    text.push_str(" It replaced the file that was already there.");
                }
                if let Some(s) = w.shadowing.as_deref() {
                    text.push_str(match s {
                        "hides_global" => " A global workflow of the same name exists; this project one is the one that runs here.",
                        "hidden_by_project" => " A project workflow of the same name exists and hides this global one in that project.",
                        _ => "",
                    });
                }
                let args = args_decl_text(args_decl.as_ref());
                if !args.is_empty() {
                    text.push_str(&format!(" It takes: {args}."));
                }
                // The call shape the contract declares and the one ListSavedWorkflows documents:
                // `saved: {name, args}`. The flat `saved_name`/`saved_args` spelling the adapter also
                // accepts is not what the schema the model reads declares, and two surfaces naming
                // two spellings for one call is how a model learns the wrong one.
                text.push_str(&format!(
                    " Run it with CreateWorkflow({{\"saved\": {{\"name\": \"{name}\"}}}}) (add \"args\" inside that object for its arguments)."
                ));
                Ok(ToolOutput::ok(text.clone()).with_meta(json!({
                    "ok": true,
                    "response": text,
                    "name": name,
                    "scope": w.scope,
                    "path": w.path,
                    "diagnostics": [],
                    "overwritten": w.overwritten,
                })))
            }
            // Not a failure of the call: the model can answer this in one more turn.
            Err(crate::workflow_support::SaveFailure::TargetExists(p)) => {
                let text = format!(
                    "A workflow named \"{name}\" already exists at {p}, so nothing was written. Call SaveWorkflow again with `overwrite: true` to replace it, or save under a different name."
                );
                Ok(ToolOutput::ok(text.clone()).with_meta(json!({
                    "ok": false,
                    "response": text,
                    "name": name,
                    "scope": scope,
                    "path": p,
                    "diagnostics": [],
                })))
            }
            Err(crate::workflow_support::SaveFailure::InvalidName(detail)) => Err(
                ToolError::InvalidInput(format!("`{name}` is not a usable workflow name: {detail}")),
            ),
            Err(crate::workflow_support::SaveFailure::ArgsDecl(detail)) => {
                Err(ToolError::InvalidInput(detail))
            }
            Err(crate::workflow_support::SaveFailure::Unsupported(message)) => {
                Err(ToolError::Failed(message))
            }
            Err(crate::workflow_support::SaveFailure::Io(e)) => Err(ToolError::Failed(format!(
                "The workflow could not be written: {e}. Nothing was saved."
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// ListSavedWorkflows
// ---------------------------------------------------------------------------

pub struct ListSavedWorkflows {
    pub files: Arc<dyn SavedWorkflowFiles>,
}

impl ListSavedWorkflows {
    pub fn new(files: Arc<dyn SavedWorkflowFiles>) -> Self {
        Self { files }
    }
}

fn row_json(row: &crate::workflow_support::SavedWorkflowRow) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), json!(row.name));
    m.insert("description".into(), json!(row.description));
    m.insert("scope".into(), json!(row.scope));
    m.insert("path".into(), json!(row.path));
    if let Some(w) = row.when_to_use.as_deref().filter(|w| !w.is_empty()) {
        m.insert("whenToUse".into(), json!(w));
    }
    if let Some(a) = row.args_decl.as_ref().filter(|a| a.as_object().map(|o| !o.is_empty()).unwrap_or(false)) {
        m.insert("args".into(), a.clone());
    }
    Value::Object(m)
}

impl Tool for ListSavedWorkflows {
    fn name(&self) -> &str {
        "ListSavedWorkflows"
    }
    fn description(&self) -> String {
        contract_of("ListSavedWorkflows").provider_description()
    }
    fn input_schema(&self) -> Value {
        contract_of("ListSavedWorkflows").input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Read
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract_of("ListSavedWorkflows"))
    }

    fn call(&self, ctx: &ToolCtx, _input: Value) -> ToolResult {
        let list = self.files.list(&ctx.cwd());
        let mut lines: Vec<String> = vec![];
        if list.workflows.is_empty() && list.invalid.is_empty() {
            lines.push(
                "There are no saved workflows yet, in this project or globally. Save one with SaveWorkflow, or pass a script inline to CreateWorkflow."
                    .to_string(),
            );
        }
        for row in &list.workflows {
            let mut line = format!("- {} ({}): {}", row.name, row.scope, row.description);
            if let Some(w) = row.when_to_use.as_deref().filter(|w| !w.is_empty()) {
                line.push_str(&format!(" When to use: {w}"));
            }
            let args = args_decl_text(row.args_decl.as_ref());
            if !args.is_empty() {
                line.push_str(&format!(" Args: {args}."));
            }
            lines.push(line);
        }
        if !list.invalid.is_empty() {
            lines.push("These saved files could not be read:".to_string());
            for bad in &list.invalid {
                lines.push(format!("- {}: {}", bad.path, bad.reason));
            }
        }
        Ok(ToolOutput::ok(lines.join("\n")).with_meta(json!({
            "workflows": list.workflows.iter().map(row_json).collect::<Vec<_>>(),
            "invalid": list
                .invalid
                .iter()
                .map(|b| json!({"path": b.path, "reason": b.reason, "code": b.code}))
                .collect::<Vec<_>>(),
        })))
    }
}

#[cfg(test)]
mod tests {
    /// The string-args form is a real call shape here and the schema cannot express it, so the shown
    /// description has to say it. Same rule as the js tool's rewording: the contract dump keeps its
    /// own words, and the test fails if the sentence drifts out of what the model actually reads.
    #[test]
    fn shown_description_documents_the_string_args_form() {
        let base = contract_of("SaveWorkflow").provider_description();
        let shown = shown_description(&base);
        assert!(shown.starts_with(&base), "the contract text is kept, not replaced");
        assert!(shown.contains("`args` may also be a list of strings"), "{shown}");
        assert!(shown.contains("name:type=default"), "{shown}");
        assert!(!base.contains("may also be a list of strings"), "the dump is untouched");
    }

    use super::*;
    use crate::workflow_support::{
        InvalidSavedWorkflow, SavedWorkflowList, SavedWorkflowRow, SaveFailure, SavedWrite,
    };
    use std::path::Path;

    #[derive(Default)]
    struct FakeFiles {
        rows: Vec<SavedWorkflowRow>,
        invalid: Vec<InvalidSavedWorkflow>,
        saves: std::sync::Mutex<Vec<SavedWorkflowDraft>>,
        fail_with: Option<SaveFailure>,
        exists: bool,
    }

    impl SavedWorkflowFiles for FakeFiles {
        fn resolve(
            &self,
            _cwd: &Path,
            _name: &str,
            _scope: Option<&str>,
        ) -> Result<crate::workflow_support::SavedResolved, crate::workflow_support::SavedResolveFailure>
        {
            Err(crate::workflow_support::SavedResolveFailure::NotFound)
        }
        fn list_names(&self, _cwd: &Path, _scope: &str) -> Vec<String> {
            vec![]
        }
        fn parse(
            &self,
            _source: &str,
        ) -> Result<crate::workflow_support::ParsedScriptFile, crate::workflow_support::ParseFailure>
        {
            Err(crate::workflow_support::ParseFailure { reason: "none".into(), detail: "".into() })
        }
        fn validate_args(
            &self,
            _declaration: Option<&Value>,
            args: Option<&Value>,
        ) -> Result<Value, Vec<String>> {
            Ok(args.cloned().unwrap_or_else(|| json!({})))
        }
        fn save(&self, _cwd: &Path, draft: &SavedWorkflowDraft) -> Result<SavedWrite, SaveFailure> {
            if let Some(f) = &self.fail_with {
                return Err(f.clone());
            }
            self.saves.lock().unwrap().push(draft.clone());
            Ok(SavedWrite {
                path: "/w/out.dwf.ts".into(),
                scope: draft.scope.clone(),
                overwritten: self.exists,
                shadowing: None,
            })
        }
        fn list(&self, _cwd: &Path) -> SavedWorkflowList {
            SavedWorkflowList { workflows: self.rows.clone(), invalid: self.invalid.clone() }
        }
    }

    fn ctx() -> ToolCtx {
        crate::ctx_for_tests(Path::new("/tmp"))
    }

    #[test]
    fn save_writes_the_draft_it_was_given() {
        let files = Arc::new(FakeFiles::default());
        let tool = SaveWorkflow::new(files.clone());
        let out = tool
            .call(
                &ctx(),
                json!({
                    "name": "nightly",
                    "description": "Audit the repo",
                    "whenToUse": "When the user asks for an audit",
                    "scope": "project",
                    "script": "return 1;",
                    "args": {"depth": {"type": "number", "default": 2}}
                }),
            )
            .unwrap();
        assert!(!out.is_error);
        assert_eq!(out.meta["ok"], json!(true));
        assert_eq!(out.meta["name"], json!("nightly"));
        assert_eq!(out.meta["diagnostics"], json!([]));
        let saves = files.saves.lock().unwrap();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].script, "return 1;");
        assert_eq!(saves[0].scope, "project");
        assert_eq!(saves[0].args_decl, Some(json!({"depth": {"type": "number", "default": 2}})));
    }

    #[test]
    fn a_taken_name_asks_for_overwrite_instead_of_failing() {
        let files = Arc::new(FakeFiles {
            fail_with: Some(SaveFailure::TargetExists("/w/nightly.dwf.ts".into())),
            ..Default::default()
        });
        let tool = SaveWorkflow::new(files);
        let out = tool
            .call(
                &ctx(),
                json!({"name": "nightly", "description": "d", "scope": "project", "script": "x"}),
            )
            .unwrap();
        assert!(!out.is_error, "a taken name is a question, not an error");
        assert_eq!(out.meta["ok"], json!(false));
        assert!(out.text.contains("overwrite: true"), "{}", out.text);
    }

    #[test]
    fn both_sources_or_neither_is_refused_before_the_store_is_touched() {
        let files = Arc::new(FakeFiles::default());
        let tool = SaveWorkflow::new(files.clone());
        let err = tool
            .call(&ctx(), json!({"name": "n", "description": "d", "scope": "project"}))
            .unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)));
        let err = tool
            .call(
                &ctx(),
                json!({"name": "n", "description": "d", "scope": "project", "script": "a", "script_path": "b"}),
            )
            .unwrap_err();
        assert!(format!("{err}").contains("exactly one"), "{err}");
        assert!(files.saves.lock().unwrap().is_empty());
    }

    #[test]
    fn a_device_with_no_archive_says_what_to_do_instead() {
        struct NoArchive;
        impl SavedWorkflowFiles for NoArchive {
            fn resolve(
                &self,
                _: &Path,
                _: &str,
                _: Option<&str>,
            ) -> Result<crate::workflow_support::SavedResolved, crate::workflow_support::SavedResolveFailure>
            {
                Err(crate::workflow_support::SavedResolveFailure::NotFound)
            }
            fn list_names(&self, _: &Path, _: &str) -> Vec<String> {
                vec![]
            }
            fn parse(
                &self,
                _: &str,
            ) -> Result<crate::workflow_support::ParsedScriptFile, crate::workflow_support::ParseFailure>
            {
                Err(crate::workflow_support::ParseFailure { reason: "x".into(), detail: "y".into() })
            }
            fn validate_args(&self, _: Option<&Value>, a: Option<&Value>) -> Result<Value, Vec<String>> {
                Ok(a.cloned().unwrap_or_else(|| json!({})))
            }
        }
        let tool = SaveWorkflow::new(Arc::new(NoArchive));
        let err = tool
            .call(
                &ctx(),
                json!({"name": "n", "description": "d", "scope": "project", "script": "x"}),
            )
            .unwrap_err();
        let text = format!("{err}");
        assert!(text.contains("cannot store saved workflows"), "{text}");
        assert!(text.contains("inline"), "the message tells the model what to do instead: {text}");
    }

    #[test]
    fn list_names_the_workflows_and_the_broken_files() {
        let files = Arc::new(FakeFiles {
            rows: vec![SavedWorkflowRow {
                name: "nightly".into(),
                description: "Audit the repo".into(),
                when_to_use: Some("When asked for an audit".into()),
                args_decl: Some(json!({"depth": {"type": "number", "default": 2}})),
                scope: "project".into(),
                path: "/p/.zcode/workflows/nightly.dwf.ts".into(),
            }],
            invalid: vec![InvalidSavedWorkflow {
                path: "/p/.zcode/workflows/broken.dwf.ts".into(),
                reason: "unterminated: never closed".into(),
                code: crate::workflow_support::CODE_PARSE_ERROR,
            }],
            ..Default::default()
        });
        let tool = ListSavedWorkflows::new(files);
        let out = tool.call(&ctx(), json!({})).unwrap();
        assert!(out.text.contains("nightly (project): Audit the repo"), "{}", out.text);
        // The code reaches the caller, not only the struct: a surface that only gets prose has to
        // show English in an Arabic UI or drop the reason.
        assert_eq!(out.meta["invalid"][0]["code"], json!("parse_error"), "{}", out.meta);
        assert!(out.text.contains("depth (number, optional, default 2)"), "{}", out.text);
        assert!(out.text.contains("broken.dwf.ts"), "{}", out.text);
        assert_eq!(out.meta["workflows"][0]["name"], json!("nightly"));
        assert_eq!(out.meta["invalid"][0]["path"], json!("/p/.zcode/workflows/broken.dwf.ts"));
    }

    #[test]
    fn an_empty_archive_says_so_without_inventing_rows() {
        let tool = ListSavedWorkflows::new(Arc::new(FakeFiles::default()));
        let out = tool.call(&ctx(), json!({})).unwrap();
        assert!(out.text.contains("no saved workflows yet"), "{}", out.text);
        assert_eq!(out.meta["workflows"], json!([]));
    }

    #[test]
    fn save_workflow_does_not_offer_a_shadowing_input() {
        // `shadowing` is what the save result *reports* (hides_global / hidden_by_project, read off
        // the other archive after the write). Nothing reads it as an input: the draft is built from
        // name, description, whenToUse, args, script/script_path and scope, and the file that gets
        // written holds no shadowing field. Offering it told the model it could pick which scope
        // wins, and the save then ignored the pick.
        let r = {
            let mut r = crate::Registry::new();
            r.register(Arc::new(SaveWorkflow::new(Arc::new(FakeFiles::default()))));
            r
        };
        let canonical = r.get("SaveWorkflow").expect("registered").input_schema();
        assert!(canonical["properties"].get("shadowing").is_none(), "the canonical schema still offers it: {canonical}");
        // the model is shown the simple layer, so that schema has to drop it too
        let simple = (crate::simple::find("SaveWorkflow").expect("model-facing entry").schema)();
        assert!(simple["properties"].get("shadowing").is_none(), "the model-facing schema still offers it: {simple}");
        // a call that passes it anyway is refused by name, not accepted and dropped
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let e = r
            .prepare_input(
                &ctx,
                "SaveWorkflow",
                &json!({"name": "n", "description": "d", "scope": "project", "script": "x", "shadowing": "hides_global"}),
            )
            .expect_err("an input nothing reads must not be accepted");
        assert!(e.text.contains("shadowing"), "the refusal names the key: {}", e.text);
        // and the same call without it still passes the schema check
        let ok = r.prepare_input(&ctx, "SaveWorkflow", &json!({"name": "n", "description": "d", "scope": "project", "script": "x"}));
        assert!(ok.is_ok(), "the declared call must still pass the schema check: {:?}", ok.err().map(|e| e.text));
    }

    #[test]
    fn save_workflow_describes_path_as_the_script_file_it_reads() {
        // The model-facing schema called `path` an "Override file path for the saved workflow (rare)",
        // which reads as "choose where the file is written". The handler reads it as the same field as
        // `script_path` - the file holding the *script body* - and always saves to the archive's own
        // path (saved_workflow_tools.rs:114-119). A model asking to place the file somewhere would
        // have got a save in the default place, or SAVE_WORKFLOW_SOURCE_ERROR if it also passed a
        // script: the tool did one thing while its text described another.
        let simple = (crate::simple::find("SaveWorkflow").expect("model-facing entry").schema)();
        let d = simple["properties"]["path"]["description"].as_str().unwrap_or_default();
        assert!(d.contains("script_path"), "the description has to say which field this is: {d}");
        assert!(!d.to_lowercase().contains("override"), "and must not read as a choice of where the file goes: {d}");
    }

    #[test]
    fn save_workflow_refuses_both_spellings_of_the_script_file() {
        // `script` and `script_path` are refused together because they are two answers to one
        // question. `path` is the same field as `script_path`, so it gets the same rule: the handler
        // used to prefer `script_path` and drop `path` without a word.
        let files = Arc::new(FakeFiles::default());
        let tool = SaveWorkflow::new(files.clone());
        let err = tool
            .call(&ctx(), json!({"name": "n", "description": "d", "scope": "project", "script_path": "a.ts", "path": "b.ts"}))
            .unwrap_err();
        let text = format!("{err}");
        assert!(text.contains("are the same field"), "the refusal says why: {text}");
        assert!(text.contains("script_path") && text.contains("`path`"), "{text}");
        assert!(files.saves.lock().unwrap().is_empty(), "nothing may be written when the two spellings disagree");
        // and the single spelling still saves
        let ok = tool.call(&ctx(), json!({"name": "n", "description": "d", "scope": "project", "script": "x"})).unwrap();
        assert!(!ok.is_error, "{}", ok.text);
        assert_eq!(files.saves.lock().unwrap().len(), 1);
    }
}
