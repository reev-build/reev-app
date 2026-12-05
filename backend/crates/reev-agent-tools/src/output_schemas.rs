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

pub fn get(name: &str) -> Option<Value> {
    match name {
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
