//! Result schemas for harness tools the reference contract dump does not cover.
//!
//! `contract/tools.json` is dumped verbatim from the reference and is the authority for every tool
//! it lists. ApplyPatch, MultiEdit, LS, CodeSearch and RepoMap are ours - the reference either has
//! no such tool or no contract for it - so their result shapes have no contract to match. Leaving
//! them schemaless is what made their wrong shapes invisible: a caller reads a field that was
//! never promised and nothing fails.
//!
//! These are our own schemas, written down so the shape sweep can check them and so a caller can
//! rely on a field existing. They are deliberately shaped like the reference's nearest equivalent
//! (Edit for the write tools) so one consumer can handle both.
//!
//! Every field earns its place by what a caller can do with it:
//! - `originalFile` + `content`: undo in one step, with no follow-up Read.
//! - `structuredPatch`: render the change, or apply the inverse.
//! - per-edit / per-file entries: tell which part of a batch applied, instead of a count that
//!   cannot be acted on.

use serde_json::{json, Value};

/// The hunk shape the reference uses for `structuredPatch`, reused so one renderer handles all.
fn structured_patch_schema() -> Value {
    json!({
        "type": "array",
        "items": {
            "type": "object",
            "properties": {
                "oldStart": {"type": "integer"},
                "oldLines": {"type": "integer"},
                "newStart": {"type": "integer"},
                "newLines": {"type": "integer"},
                "lines": {"type": "array", "items": {"type": "string"}}
            },
            "required": ["oldStart", "oldLines", "newStart", "newLines", "lines"],
            "additionalProperties": false
        }
    })
}

/// GetWorkflowRun's result as THIS port returns it, not the reference's object.
///
/// The reference (apps/zcode-cli/packages/contracts/src/tools/get-workflow-run.ts:181-269, which
/// extends WorkflowRunSummarySchema at list-workflow-runs.ts:64-83) describes a run read from a
/// journal: usage, log narration, a health read, a subagent roster. This app's port
/// (`WorkflowRunsPort::detail`, workflow_host.rs:518-523) holds run state and nothing else, so the
/// contract dump's schema for this tool described an object the handler could never return - and no
/// test compared them, because the sweep only ever drove the tools in `with_builtin`.
///
/// Every field the reference declares and this schema does not is listed here with which kind of
/// omission it is, because the two are not the same fact:
///   impossible for this port - the data does not exist here: createdAt, updatedAt (the port keeps
///   no timestamps), summary, generatedAt, usage, logTail (no journal, so nothing to summarize and
///   nothing to narrate), resumedFrom, supersededBy, phases, result, error, artifacts,
///   maxConcurrency, subagentModel, modelBindings (the app's run state carries none of them).
///   deferrable - the port could carry it and we have not built it: ownedByThisSession (a comparison
///   of parentSessionId against the calling session), possiblyInterrupted (needs a liveness read),
///   health (a derived read over the same state), actors and subagents (the app has the roster in
///   get-workflow-run-roster.rs; the port does not project it yet).
///
/// Ours and not the reference's: parentSessionId, which this app tracks and the reference does not.
fn get_workflow_run_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "runId": {"type": "string"},
            "label": {"type": "string"},
            "labelSource": {"type": "string", "enum": ["name", "script"]},
            "status": {"type": ["string", "null"]},
            "stopReason": {"type": ["string", "null"]},
            "scriptPath": {"type": ["string", "null"]},
            "parentSessionId": {"type": ["string", "null"]},
            "holes": {"type": "array", "items": {"type": "object"}},
            "pendingQuestions": {"type": "array", "items": {"type": "object"}},
            // The pipeline's own keys, on every stored result of an artifact tool (tool_store::meta_for).
            // A schema that forbids them fails the moment a result is big enough to be stored, which is
            // what the reference's `.strict()` did here.
            "artifactBytes": {"type": "integer"},
            "artifactComplete": {"type": "boolean"},
            "artifactPath": {"type": "string"},
            "artifactRefused": {"type": "string"},
            // and the cut keys every result can carry (the pipeline stamps them on a shortened result)
            "truncated": {"type": "boolean"},
            "pipelineCut": {"type": "object"}
        },
        "required": ["runId", "label", "labelSource", "status", "holes", "pendingQuestions"],
        "additionalProperties": false
    })
}

/// TaskOutput's result: the reference's shape (task-output.ts:66-82) plus the fields this handler
/// adds, each of which names a loss the reference does not name.
///
/// retrieval_status and task are the reference's and were missing from our handler entirely - the
/// contract declared them, the model formatter over there reads them, and nothing compared the two
/// because no sample ever drove this tool with a result big enough to be stored. They are emitted
/// now. What we add is ours on purpose: `truncated` is the summary, `droppedBytes` is the log cap's
/// loss, `ringDroppedBytes` is what fell out of the ring before this read, `collapsedLines` is the
/// repeat runs this reply folded away, and `untrusted`/`origin` mark the text as agent-produced.
/// Deleting them to satisfy the reference's `.strict()` would delete information rather than shape
/// it, so they are declared here instead.
fn task_output_schema() -> Value {
    let artifact = json!({
        "artifactBytes": {"type": "integer"},
        "artifactComplete": {"type": "boolean"},
        "artifactPath": {"type": "string"},
        "artifactRefused": {"type": "string"},
        "truncated": {"type": "boolean"},
        "pipelineCut": {"type": "object"}
    });
    let mut props = serde_json::Map::new();
    props.insert("retrieval_status".into(), json!({"type": "string", "enum": ["success", "not_ready", "timeout"]}));
    props.insert("task".into(), json!({
        "type": ["object", "null"],
        "properties": {
            "task_id": {"type": "string"},
            "task_type": {"type": "string"},
            "status": {"type": "string"},
            "description": {"type": "string"},
            "output": {"type": "string"},
            "exitCode": {"type": ["integer", "null"]},
            "error": {"type": "string"},
            "prompt": {"type": "string"},
            "result": {"type": "string"},
            "outputFile": {"type": "string"},
            "activity": {"type": "object"}
        },
        "required": ["task_id", "task_type", "status", "description", "output"]
    }));
    for (k, v) in [
        ("task_id", json!({"type": "string"})),
        ("status", json!({"type": "string"})),
        ("exitCode", json!({"type": ["integer", "null"]})),
        ("untrusted", json!({"type": "boolean"})),
        ("origin", json!({"type": "string"})),
        ("output", json!({"type": "string"})),
        ("droppedBytes", json!({"type": "integer"})),
        ("ringDroppedBytes", json!({"type": "integer"})),
        ("collapsedLines", json!({"type": "integer"})),
        ("outputPath", json!({"type": "string"})),
    ] {
        props.insert(k.into(), v);
    }
    if let Some(extra) = artifact.as_object() {
        for (k, v) in extra {
            props.insert(k.clone(), v.clone());
        }
    }
    json!({
        "type": "object",
        "properties": Value::Object(props),
        "required": ["retrieval_status", "task", "task_id", "status", "untrusted", "origin", "output"],
        "additionalProperties": false
    })
}

pub fn get(name: &str) -> Option<Value> {
    match name {
        "GetWorkflowRun" => Some(get_workflow_run_schema()),
        "TaskOutput" => Some(task_output_schema()),
        "MultiEdit" => Some(json!({
            "type": "object",
            "properties": {
                "filePath": {"type": "string"},
                "originalFile": {"type": "string"},
                "content": {"type": "string"},
                "structuredPatch": structured_patch_schema(),
                "edits": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "oldString": {"type": "string"},
                            "newString": {"type": "string"},
                            "replaceAll": {"type": "boolean"},
                            "applied": {"type": "boolean"}
                        },
                        "required": ["oldString", "newString", "replaceAll", "applied"],
                        "additionalProperties": false
                    }
                },
                "numEdits": {"type": "integer", "minimum": 0},
                "userModified": {"type": "boolean"}
            },
            "required": ["filePath", "originalFile", "content", "structuredPatch", "edits", "numEdits"],
            "additionalProperties": false
        })),
        // LS has no contract in the dump. It carried a `filenames` array copied from Glob; it is gone
        // because it cost 95 KB of a 175 KB peak on a 1000-entry listing and nothing reads it. The
        // listing itself is the answer, and every path in it is named in the text. The count is
        // `numEntries` because that is what it counts - directories are entries, not files.
        "LS" => Some(json!({
            "type": "object",
            "properties": {
                "durationMs": {"type": "integer", "minimum": 0},
                "numEntries": {"type": "integer", "minimum": 0},
                "truncated": {"type": "boolean"}
            },
            "required": ["durationMs", "numEntries", "truncated"],
            "additionalProperties": false
        })),
        // ApplyPatch. It writes files, so the one thing a caller must be able to do afterwards is
        // name what changed: `files` is the touched paths with what happened to each, not a count.
        "ApplyPatch" => Some(json!({
            "type": "object",
            "properties": {
                "summary": {"type": "string"},
                "numFiles": {"type": "integer", "minimum": 0},
                "files": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "path": {"type": "string"},
                            "op": {"type": "string", "enum": ["written", "removed"]}
                        },
                        "required": ["path", "op"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["summary", "numFiles", "files"],
            "additionalProperties": false
        })),
        // CodeSearch. `results` is the answer; the three counters describe the index the answer came
        // from, and each is named for what it counts rather than `files`/`chunks`/`reindexed`.
        "CodeSearch" => Some(json!({
            "type": "object",
            "properties": {
                "results": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "path": {"type": "string"},
                            "startLine": {"type": "integer", "minimum": 1},
                            "endLine": {"type": "integer", "minimum": 1},
                            "score": {"type": "number"},
                            "snippet": {"type": "array", "items": {"type": "string"}}
                        },
                        "required": ["path", "startLine", "endLine", "score", "snippet"],
                        "additionalProperties": false
                    }
                },
                "mode": {"type": "string"},
                "indexedFiles": {"type": "integer", "minimum": 0},
                "indexedChunks": {"type": "integer", "minimum": 0},
                "reindexedFiles": {"type": "integer", "minimum": 0}
            },
            "required": ["results", "mode", "indexedFiles", "indexedChunks", "reindexedFiles"],
            "additionalProperties": false
        })),
        // RepoMap. The budget it was given is the story: how many files it showed, how many it left
        // out to stay inside max_tokens, and how many it found.
        "RepoMap" => Some(json!({
            "type": "object",
            "properties": {
                "filesShown": {"type": "integer", "minimum": 0},
                "filesOmitted": {"type": "integer", "minimum": 0},
                "filesTotal": {"type": "integer", "minimum": 0}
            },
            "required": ["filesShown", "filesOmitted", "filesTotal"],
            "additionalProperties": false
        })),
        _ => None,
    }
}
