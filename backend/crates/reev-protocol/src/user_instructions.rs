//! `~/.zcode/AGENTS.md`: the user-level instruction file, read and written as a document.
//!
//! The CLI injects this file into every session's user context (`scope: "user"`, truncated at 100KB), so a save
//! here is what makes a person's standing instructions apply to every conversation.
//!
//! The path is `<files>/.zcode/AGENTS.md`, not `$HOME/.zcode/AGENTS.md` as the reference app has it. On a device our
//! engine's home is the app's files directory, and the file it already puts first in the system prompt is
//! `<storage>/AGENTS.md` where `storage = files_dir/.zcode` (`reev-android/src/instr_glue.rs::project_instructions`
//! -> `reev_extensions::instructions::load_order`). Writing to `$HOME` would be a settings page that changes
//! nothing. If you are here to "fix" this back to `$HOME` because the reference says so, read `load_order` first. It is a plain markdown file,
//! not a setting: the reference app's Personalization section is an editor over it and nothing else, and the same
//! file is the target of the CLAUDE.md migration (`reev-services/src/settings_sync.rs`), so both paths are ordinary
//! reads and writes of one file rather than two stores that must agree.
//!
//! Four rules, each from a way this goes wrong:
//!
//! - a missing file is an empty document, and every other read error is an error. Collapsing "I could not read it"
//!   into "it is empty" hands the editor a blank baseline, and the first save then overwrites a file the person
//!   could not see. The route reports the failure and the editor offers retry instead.
//! - the byte cap is enforced here, on the server, not in the widget: 100 KiB, the same number the CLI truncates
//!   at. A save past it would answer ok and then be silently half-read by every session, which is the failure the
//!   counter in the editor exists to prevent and the server exists to make impossible.
//! - the write is atomic and private (0600): a temp file in the same directory, synced, renamed over the target.
//!   The instructions are the person's own words and may name their employer, their machine or their keys, so the
//!   file must not be readable by another account on the same device.
//! - the answer is what the file holds after the write, read back through the read path, so "saved" means the
//!   bytes are on disk rather than that a write was attempted.
use serde_json::{json, Value};
use std::path::Path;

/// The route this document is served on, read and written.
pub const PATH: &str = "/api/mobile/user-instructions";

/// The transport's bound for this route's request body. The document itself is capped at
/// [`USER_INSTRUCTIONS_MAX_BYTES`] on the decoded text; this is only room for JSON escaping of a document that
/// size (a 100 KiB file of quotes or backslashes is 200 KiB once escaped), so a legal save is never answered by the
/// HTTP layer's 413 instead of the named refusal.
pub const MAX_BODY: usize = 256 * 1024;

/// 100 KiB. The CLI's reader truncates at the same number (`DEFAULT_MAX_BYTES` in
/// `apps/zcode-cli/packages/adapters/src/context/index.ts` of the reference), so a file at the cap is read whole
/// and a file past it is not. Both sides change together or not at all.
pub const USER_INSTRUCTIONS_MAX_BYTES: usize = 100 * 1024;

/// The error code the reference app's service throws for an oversized save. Kept as the same string so the two
/// clients and the two services describe the same refusal.
pub const USER_INSTRUCTIONS_TOO_LARGE: &str = "user_instructions_too_large";

/// The document, and the facts the editor needs beside it. `bytes` is counted the way the cap is counted (UTF-8
/// bytes, not characters), because a counter that disagrees with the limit is how a person types 60,000 Arabic
/// letters, watches a 60/100 KB counter and then gets a refusal at save.
fn document(path: &Path, content: &str, exists: bool) -> Value {
    json!({
        "content": content,
        "filePath": path.display().to_string(),
        "exists": exists,
        "bytes": content.len(),
        "maxBytes": USER_INSTRUCTIONS_MAX_BYTES,
    })
}

/// What the file holds. A missing file is an empty document (`exists: false`); anything else that stops the read is
/// a 500 with the reason, never an empty document.
pub fn read_user_instructions(path: &Path) -> Result<Value, (u16, Value)> {
    match std::fs::read(path) {
        Ok(bytes) => {
            // Lossy rather than an error: a file that is not valid UTF-8 is still the person's file, and refusing
            // to open it would leave them no way to fix it from the editor. The read is not a write, so nothing
            // is lost by showing it.
            let content = String::from_utf8_lossy(&bytes).into_owned();
            Ok(document(path, &content, true))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(document(path, "", false)),
        Err(e) => Err((
            500,
            json!({
                "ok": false,
                "fault": "settings.userInstructions.unreadable",
                "reason": e.to_string(),
            }),
        )),
    }
}

/// Save the whole document. Refuses a body that is not a string, refuses past the cap, and answers with the file
/// read back.
pub fn write_user_instructions(path: &Path, requested: &Value) -> Result<Value, (u16, Value)> {
    let Some(content) = requested.as_str() else {
        return Err((
            400,
            json!({
                "ok": false,
                "fault": "settings.userInstructions.notAString",
                "given": requested,
            }),
        ));
    };
    let bytes = content.len();
    if bytes > USER_INSTRUCTIONS_MAX_BYTES {
        return Err((
            400,
            json!({
                "ok": false,
                "fault": "settings.userInstructions.tooLarge",
                "code": USER_INSTRUCTIONS_TOO_LARGE,
                "bytes": bytes,
                "maxBytes": USER_INSTRUCTIONS_MAX_BYTES,
            }),
        ));
    }
    // Atomic, private, and creates `~/.zcode` when the CLI has never run on this device. The helper opens the temp
    // file 0600 and renames it over the target, so the mode survives the swap instead of widening to the umask.
    reev_services::fsutil::atomic_write(path, content.as_bytes(), true).map_err(|e| {
        (
            500,
            json!({
                "ok": false,
                "fault": "settings.userInstructions.unwritable",
                "reason": e.to_string(),
            }),
        )
    })?;
    read_user_instructions(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> (tempfile::TempDir, std::path::PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(".zcode").join("AGENTS.md");
        (t, p)
    }

    #[test]
    fn a_missing_file_is_an_empty_document_and_not_an_error() {
        let (_t, p) = tmp();
        let v = read_user_instructions(&p).unwrap();
        assert_eq!(v["content"], json!(""));
        assert_eq!(v["exists"], json!(false), "the editor words 'never written' differently from 'written empty'");
        assert_eq!(v["bytes"], json!(0));
        assert_eq!(v["maxBytes"], json!(USER_INSTRUCTIONS_MAX_BYTES));
    }

    #[test]
    fn a_read_that_fails_for_any_other_reason_is_an_error_rather_than_an_empty_file() {
        let (_t, p) = tmp();
        // A directory where the file should be: present, so not NotFound, and unreadable as a document.
        std::fs::create_dir_all(&p).unwrap();
        let (status, body) = read_user_instructions(&p).unwrap_err();
        assert_eq!(status, 500);
        assert_eq!(body["fault"], json!("settings.userInstructions.unreadable"));
        assert!(
            body["reason"].as_str().is_some_and(|r| !r.is_empty()),
            "the reason travels: an unexplained 500 is the same dead end as an empty editor"
        );
    }

    #[test]
    fn saving_creates_the_directory_and_the_file_and_answers_with_what_landed() {
        let (_t, p) = tmp();
        assert!(!p.parent().unwrap().exists(), "the home has never run the CLI");
        let out = write_user_instructions(&p, &json!("always answer in Arabic")).unwrap();
        assert_eq!(out["content"], json!("always answer in Arabic"));
        assert_eq!(out["exists"], json!(true));
        assert_eq!(out["bytes"], json!("always answer in Arabic".len()));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "always answer in Arabic");
        assert_eq!(read_user_instructions(&p).unwrap(), out, "read back is the write's answer, not a second opinion");
    }

    #[test]
    fn saving_an_empty_document_empties_the_file_instead_of_deleting_it() {
        let (_t, p) = tmp();
        write_user_instructions(&p, &json!("something")).unwrap();
        let out = write_user_instructions(&p, &json!("")).unwrap();
        assert_eq!(out["content"], json!(""));
        assert_eq!(out["exists"], json!(true), "cleared is a decision the person made, not a file that never existed");
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "");
    }

    #[test]
    fn the_cap_counts_utf8_bytes_not_characters() {
        let (_t, p) = tmp();
        // 51,200 Arabic letters are 102,400 bytes: exactly at the cap, so it saves.
        let at_cap = "ع".repeat(USER_INSTRUCTIONS_MAX_BYTES / 2);
        assert_eq!(at_cap.len(), USER_INSTRUCTIONS_MAX_BYTES);
        let out = write_user_instructions(&p, &json!(at_cap)).unwrap();
        assert_eq!(out["bytes"], json!(USER_INSTRUCTIONS_MAX_BYTES));

        // One more letter is 102,402 bytes: past it, so it is refused and the file keeps what it had.
        let over = format!("{at_cap}ع");
        let (status, body) = write_user_instructions(&p, &json!(over)).unwrap_err();
        assert_eq!(status, 400);
        assert_eq!(body["fault"], json!("settings.userInstructions.tooLarge"));
        assert_eq!(body["code"], json!(USER_INSTRUCTIONS_TOO_LARGE));
        assert_eq!(body["bytes"], json!(USER_INSTRUCTIONS_MAX_BYTES + 2));
        assert_eq!(body["maxBytes"], json!(USER_INSTRUCTIONS_MAX_BYTES));
        assert_eq!(
            std::fs::read_to_string(&p).unwrap().len(),
            USER_INSTRUCTIONS_MAX_BYTES,
            "a refused save leaves the previous document in place"
        );
    }

    #[test]
    fn a_body_that_is_not_text_is_refused_rather_than_coerced() {
        let (_t, p) = tmp();
        let (status, body) = write_user_instructions(&p, &json!({"content": "x"})).unwrap_err();
        assert_eq!(status, 400);
        assert_eq!(body["fault"], json!("settings.userInstructions.notAString"));
        let (status, _) = write_user_instructions(&p, &Value::Null).unwrap_err();
        assert_eq!(status, 400);
        assert!(!p.exists(), "a refused save writes nothing at all, not even an empty file");
    }

    #[cfg(unix)]
    #[test]
    fn the_saved_file_is_private_to_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let (_t, p) = tmp();
        write_user_instructions(&p, &json!("my employer is ...")).unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the person's own words are not for another account on the same device");
    }

    #[cfg(unix)]
    #[test]
    fn a_save_over_an_existing_wider_file_tightens_it_instead_of_keeping_the_old_mode() {
        use std::os::unix::fs::PermissionsExt;
        let (_t, p) = tmp();
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "old").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_user_instructions(&p, &json!("new")).unwrap();
        let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the rename must not carry the old file's mode forward");
    }
}
