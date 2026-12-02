//! Git CLI process runner mirroring the original `gitCommandProvider`
//! (`packages/services/src/git/providers/gitCommandProvider.ts` and `git/config.ts`).
//! Same environment scrubbing, same fixed variables, same timeout/output budgets.
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const GIT_COMMAND_TIMEOUT: Duration = Duration::from_millis(15_000);
pub const GIT_PUSH_TIMEOUT: Duration = Duration::from_millis(10 * 60_000);
pub const GIT_DIFF_TIMEOUT: Duration = Duration::from_millis(20_000);
pub const GIT_OUTPUT_BYTES: usize = 512 * 1024;
pub const GIT_PUSH_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
pub const GIT_DIFF_BYTES: usize = 1024 * 1024;

/// Local-repo env that must not leak into spawned git commands (original list).
const GIT_LOCAL_ENV_VARS: &[&str] = &[
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_INTERNAL_SUPER_PREFIX",
    "GIT_NAMESPACE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

#[derive(Debug, Clone)]
pub struct GitOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub output_truncated: bool,
}

fn read_capped<R: Read + Send + 'static>(mut r: R, cap: usize) -> std::thread::JoinHandle<(Vec<u8>, bool)> {
    std::thread::spawn(move || {
        let mut buf: Vec<u8> = Vec::new();
        let mut truncated = false;
        let mut chunk = [0u8; 16384];
        loop {
            match r.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if buf.len() < cap {
                        let take = (cap - buf.len()).min(n);
                        buf.extend_from_slice(&chunk[..take]);
                        if take < n {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
            }
        }
        (buf, truncated)
    })
}

/// User-facing reason git operations are unavailable when `git_binary()` is
/// `None` on this device (no git binary, and this build has no built-in git
/// engine). Surfaces in the Review tab and git command errors.
pub const GIT_UNAVAILABLE_MESSAGE: &str = "Git is not available on this device: no git binary was found and this build does not include the built-in git engine (gix). File review still works, but git operations (diff, status, commit) are disabled.";

/// Resolve the git binary once: $ZCODE_GIT_BINARY, then "git" on PATH.
/// `None` means git is unavailable (original `resolveGitBinary` -> null).
pub fn git_binary() -> Option<&'static str> {
    static BIN: OnceLock<Option<String>> = OnceLock::new();
    BIN.get_or_init(|| {
        let candidates = [std::env::var("ZCODE_GIT_BINARY").ok(), Some("git".to_string())];
        for candidate in candidates.into_iter().flatten() {
            let ok = Command::new(&candidate)
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                return Some(candidate);
            }
        }
        None
    })
    .as_deref()
}

/// Run git with the original's env scrub + fixed vars, timeout kill, and output caps.
/// IO/spawn errors come back as Err(message); process-level failures are GitOutput.
pub fn run_git(
    cwd: &str,
    args: &[&str],
    env_extra: &[(&str, &str)],
    timeout: Duration,
    max_output: usize,
) -> Result<GitOutput, String> {
    let bin = git_binary().ok_or_else(|| GIT_UNAVAILABLE_MESSAGE.to_string())?;
    let mut cmd = Command::new(bin);
    cmd.current_dir(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for var in GIT_LOCAL_ENV_VARS {
        cmd.env_remove(var);
    }
    cmd.env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat")
        .env("TERM", "dumb")
        .env("LC_ALL", "C")
        .env("LANG", "C");
    for (k, v) in env_extra {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().map_err(|e| format!("spawn git: {e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "spawn git: missing stdout pipe".to_string())?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| "spawn git: missing stderr pipe".to_string())?;
    let out_handle = read_capped(stdout, max_output);
    let err_handle = read_capped(stderr, max_output);

    let start = Instant::now();
    let mut timed_out = false;
    let exit_code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code(),
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(format!("wait git: {e}")),
        }
    };
    let (out_bytes, out_trunc) = out_handle.join().unwrap_or_default();
    let (err_bytes, err_trunc) = err_handle.join().unwrap_or_default();
    Ok(GitOutput {
        stdout: String::from_utf8_lossy(&out_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&err_bytes).into_owned(),
        exit_code,
        timed_out,
        output_truncated: out_trunc || err_trunc,
    })
}

/// Original `ensureGitCommandSucceeded`: timeout, truncation, exit-code checks.
pub fn ensure_ok(label: &str, out: &GitOutput, allowed: &[i32]) -> Result<(), String> {
    if out.timed_out {
        return Err(format!("{label} timed out"));
    }
    if out.output_truncated {
        return Err(format!("{label} output exceeded limit"));
    }
    if allowed.contains(&out.exit_code.unwrap_or(-1)) {
        return Ok(());
    }
    let detail = {
        let e = out.stderr.trim();
        let o = out.stdout.trim();
        if !e.is_empty() {
            e.to_string()
        } else if !o.is_empty() {
            o.to_string()
        } else {
            format!("exitCode={}", out.exit_code.map(|c| c.to_string()).unwrap_or_else(|| "null".into()))
        }
    };
    Err(format!("{label} failed: {detail}"))
}
