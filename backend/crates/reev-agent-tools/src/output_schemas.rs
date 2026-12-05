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
        // LS has no contract in the dump. This is Glob's shape on purpose: both answer "what is
        // here", and one consumer should not need two shapes to read two listings.
        "LS" => Some(json!({
            "type": "object",
            "properties": {
                "durationMs": {"type": "integer", "minimum": 0},
                "numFiles": {"type": "integer", "minimum": 0},
                "filenames": {"type": "array", "items": {"type": "string"}},
                "truncated": {"type": "boolean"}
            },
            "required": ["durationMs", "numFiles", "filenames", "truncated"],
            "additionalProperties": false
        })),
        _ => None,
    }
}
