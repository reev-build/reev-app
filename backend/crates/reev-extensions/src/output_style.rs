//! Output styles. Mirrors outputStyleService.ts (built-ins + `~/.claude/output-styles/*.md`, active in settings.json).
use crate::frontmatter::{self, get_str};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub fn builtin_styles() -> Vec<Value> {
    vec![
        json!({"id":"default","name":"Default","description":"Completes coding tasks efficiently and provides concise responses","content":"","isBuiltIn":true,"enabled":true}),
        json!({"id":"explanatory","name":"Explanatory","description":"Explains implementation choices and codebase patterns","content":"","isBuiltIn":true,"enabled":false}),
        json!({"id":"learning","name":"Learning","description":"Pauses and asks you to write small pieces of code for hands-on practice","content":"","isBuiltIn":true,"enabled":false}),
    ]
}
pub fn user_dir(home: &Path) -> PathBuf {
    home.join(".claude").join("output-styles")
}
fn settings(home: &Path) -> PathBuf {
    home.join(".claude").join("settings.json")
}

pub fn get_active(home: &Path) -> Option<String> {
    let v: Value = serde_json::from_str(&fs::read_to_string(settings(home)).ok()?).ok()?;
    v.get("outputStyle")?.as_str().map(String::from)
}
pub fn set_active(home: &Path, id: &str) -> std::io::Result<()> {
    let mut v: Value = fs::read_to_string(settings(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({}));
    v["outputStyle"] = json!(id);
    fs::create_dir_all(home.join(".claude"))?;
    fs::write(settings(home), serde_json::to_vec_pretty(&v)?)
}
pub fn list_styles(home: &Path) -> Vec<Value> {
    let active = get_active(home).unwrap_or_else(|| "default".into());
    let mut out: Vec<Value> = builtin_styles()
        .into_iter()
        .map(|mut s| {
            s["enabled"] = json!(s["id"] == active.as_str());
            s
        })
        .collect();
    if let Ok(rd) = fs::read_dir(user_dir(home)) {
        let mut fs_: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "md"))
            .collect();
        fs_.sort();
        for p in fs_ {
            let Ok(t) = fs::read_to_string(&p) else {
                continue;
            };
            let id = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let (fm, body) = frontmatter::split(&t);
            let m = fm
                .as_deref()
                .map(frontmatter::parse_loose)
                .unwrap_or_default();
            out.push(json!({"id": id, "name": get_str(&m,"name").unwrap_or(id.clone()), "description": get_str(&m,"description").unwrap_or_default(),
                "content": body.trim(), "isBuiltIn": false, "enabled": id == active}));
        }
    }
    out
}
pub fn add_style(
    home: &Path,
    id: &str,
    name: &str,
    description: &str,
    content: &str,
) -> std::io::Result<()> {
    if id.is_empty() || id.contains(['/', '\\']) || id.starts_with('.') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "bad style id",
        ));
    }
    fs::create_dir_all(user_dir(home))?;
    fs::write(
        user_dir(home).join(format!("{id}.md")),
        format!("---\nname: {name}\ndescription: {description}\n---\n\n{content}\n"),
    )
}
pub fn delete_style(home: &Path, id: &str) -> std::io::Result<()> {
    if id.contains(['/', '\\']) || builtin_styles().iter().any(|s| s["id"] == id) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "cannot delete",
        ));
    }
    fs::remove_file(user_dir(home).join(format!("{id}.md")))
}
