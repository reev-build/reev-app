//! /status helpers. Ports services/src/bots/statusFormatting.ts (all but the per-turn change summary,
//! which depends on the session change-summary builder).
use serde_json::Value;

const SEC: i64 = 1_000;
const MIN: i64 = 60 * SEC;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;
const KEYS: [&str; 5] = ["command", "path", "file_path", "filePath", "prompt"];

pub fn task_status(task: &Value) -> &str { task.get("status").and_then(Value::as_str).unwrap_or("running") }

pub fn format_running_duration(ms: i64) -> String {
    let ms = ms.max(0);
    let (d, h, m, s) = (ms / DAY, (ms % DAY) / HOUR, (ms % HOUR) / MIN, (ms % MIN) / SEC);
    let mut p = vec![];
    if d > 0 { p.push(format!("{d}d")); }
    if h > 0 { p.push(format!("{h}h")); }
    if m > 0 { p.push(format!("{m}m")); }
    if s > 0 || p.is_empty() { p.push(format!("{s}s")); }
    p.join(" ")
}

pub fn format_status_task_line(task: &Value, label: &str) -> String {
    format!("{label}: {} ({})", task["title"].as_str().unwrap_or(""), task["taskId"].as_str().unwrap_or(""))
}

fn last_msg<'a>(snap: &'a Value, role: &str) -> Option<&'a Value> {
    snap.get("messages")?.as_array()?.iter().rev().find(|m| m["role"] == role)
}
fn started_at(snap: &Value, task: &Value) -> Option<i64> {
    last_msg(snap, "assistant").and_then(|m| m["timestamp"].as_i64())
        .or_else(|| last_msg(snap, "user").and_then(|m| m["timestamp"].as_i64()))
        .or_else(|| task["createdAt"].as_i64()).or_else(|| task["updatedAt"].as_i64())
}
/// Worked duration; `now_ms` is injected for tests. `snap` may be Null.
pub fn task_worked_duration_ms(snap: &Value, task: &Value, now_ms: i64) -> Option<i64> {
    if task_status(task) == "running" { return started_at(snap, task).map(|s| (now_ms - s).max(0)); }
    if let Some(d) = last_msg(snap, "assistant").and_then(|m| m["durationMs"].as_i64()) { return Some(d); }
    match (task["updatedAt"].as_i64(), task["createdAt"].as_i64()) {
        (Some(u), Some(c)) if u >= c => Some(u - c),
        _ => None,
    }
}

pub fn normalize_progress_text(v: &str) -> String { v.split_whitespace().collect::<Vec<_>>().join(" ") }
fn utf16_len(s: &str) -> usize { s.encode_utf16().count() }
fn truncate_progress(v: &str, max: usize) -> String {
    if utf16_len(v) <= max { return v.to_string(); }
    let u: Vec<u16> = v.encode_utf16().take(max - 3).collect();
    format!("{}...", String::from_utf16_lossy(&u))
}
/// Keeps the last `max` UTF-16 units.
pub fn truncate_live_progress(v: &str, max: usize) -> String {
    let u: Vec<u16> = v.encode_utf16().collect();
    if u.len() <= max { v.to_string() } else { String::from_utf16_lossy(&u[u.len() - max..]) }
}

fn string_field(v: &Value, keys: &[&str]) -> Option<String> {
    if let Some(s) = v.as_str() { let t = normalize_progress_text(s); return (!t.is_empty()).then_some(t); }
    let o = v.as_object()?;
    keys.iter().find_map(|k| o.get(*k).and_then(Value::as_str).map(normalize_progress_text).filter(|t| !t.is_empty()))
}
fn tool_progress_with(title: String, status: Option<&str>, sources: [&Value; 3]) -> String {
    let detail = sources.iter().find_map(|s| string_field(s, &KEYS));
    let st = status.filter(|s| !s.is_empty()).map(|s| format!(" [{s}]")).unwrap_or_default();
    match detail { Some(d) => format!("{title}{st}: {d}"), None => format!("{title}{st}") }
}
fn persisted_tool_progress(t: &Value) -> Option<String> {
    if t.is_null() { return None; }
    let title = ["title", "toolName", "kind"].iter().find_map(|k| t[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("tool");
    Some(tool_progress_with(normalize_progress_text(title), t["status"].as_str(), [&t["input"], &t["output"], &t["raw"]]))
}
/// Live tool_call / tool_call_update stream event.
pub fn stream_tool_progress(e: &Value) -> Option<String> {
    let title = ["title", "kind"].iter().find_map(|k| e[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("tool");
    Some(tool_progress_with(normalize_progress_text(title), e["status"].as_str(), [&e["input"], &e["content"], &e["raw"]]))
}

pub fn latest_task_progress(snap: &Value) -> Option<String> {
    let msgs = snap.get("messages")?.as_array()?;
    for m in msgs.iter().rev() {
        if m["role"] != "assistant" { continue; }
        let tools = m["tools"].as_array();
        if let Some(parts) = m["parts"].as_array() {
            for p in parts.iter().rev() {
                let ty = p["type"].as_str().unwrap_or("");
                if (ty == "content" || ty == "thought") && p["content"].as_str().is_some_and(|c| !c.trim().is_empty()) {
                    return Some(truncate_progress(&normalize_progress_text(p["content"].as_str().unwrap()), 180));
                }
                if ty == "tool-call" {
                    let t = p["toolIndex"].as_u64().and_then(|i| tools.and_then(|t| t.get(i as usize)));
                    if let Some(s) = t.and_then(persisted_tool_progress) { return Some(truncate_progress(&s, 180)); }
                }
            }
        }
        let text = string_field(&m["content"], &[]).or_else(|| string_field(&m["thought"], &[])).or_else(|| tools.and_then(|t| t.last()).and_then(persisted_tool_progress));
        if let Some(t) = text { return Some(truncate_progress(&t, 180)); }
    }
    None
}
