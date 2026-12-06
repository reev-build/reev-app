//! `execution-profile`: where the agent's commands actually run on this device.
//!
//! Reference: `packages/server/src/executionProfile.ts` + `packages/mobile/android/.../ExecutionProfileStore.java`
//! + `packages/ui/src/settings/ExecutionEnvironmentSection.tsx` (GET/PUT `/api/v1/execution-profile`,
//! POST `/api/v1/execution-profile/test`, POST `/api/v1/execution-profile/connect`).
//!
//! Four profiles, as the reference has them:
//!
//! | mode          | what runs the command                                        | on a phone |
//! |---------------|--------------------------------------------------------------|------------|
//! | `local`       | the app's own bionic shell (no glibc, no apt)                | always     |
//! | `local-debian`| Debian 13 rootfs through proot (`-0` inside the namespace)   | always     |
//! | `auto-local`  | sshd inside the *Termux app* on 127.0.0.1:8022               | needs Termux |
//! | `custom`      | a user-supplied SSH target (PC, VPS, or the phone's own sshd)| needs a target |
//!
//! The two SSH profiles are declared here but not executable in this build: the Rust host has no
//! SSH client yet, and a settings row that cannot do what it says is worse than a row that says
//! so. `availability.sshSupported` is false and [`ExecutionProfileService::save`] refuses those
//! modes with that reason, so a stored profile can never claim an environment we cannot reach.
//!
//! The engine is never root. `local-debian` spawns proot as a child; uid 0 exists only inside
//! that child's namespace. Nothing in this module or in [`crate::execution_profile`] grants the
//! app a privilege it does not already have.
use serde_json::{json, Value};
use std::fs;
use std::io::Write;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::error::{ServiceError, ServiceResult};

pub const PROFILE_FILE: &str = "execution-profile.json";
pub const STATUS_FILE: &str = "execution-status.json";
/// Guest view of the project root (the reference's `/root/Reev`).
pub const GUEST_WORKSPACE: &str = "/root/Reev";
const TEST_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    AutoLocal,
    Custom,
    Local,
    LocalDebian,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto-local" => Some(Self::AutoLocal),
            "custom" => Some(Self::Custom),
            "local" => Some(Self::Local),
            "local-debian" => Some(Self::LocalDebian),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoLocal => "auto-local",
            Self::Custom => "custom",
            Self::Local => "local",
            Self::LocalDebian => "local-debian",
        }
    }
    /// Modes that need an SSH channel this build does not have.
    pub fn needs_ssh(self) -> bool {
        matches!(self, Self::AutoLocal | Self::Custom)
    }
}

/// RFC 3339 UTC from SystemTime (no chrono): the same civil-from-days arithmetic the db-profile
/// service uses, so the two files carry identical stamps.
fn iso_now() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, mo) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

/// Where the files live. `files_dir` holds the extracted rootfs, `native_dir` the staged proot
/// binaries, `data_root` the profile and status JSON.
#[derive(Debug, Clone)]
pub struct ExecPaths {
    pub data_root: PathBuf,
    pub files_dir: PathBuf,
    pub native_dir: PathBuf,
}

impl ExecPaths {
    pub fn rootfs_dir(&self) -> PathBuf {
        self.files_dir.join("debian-rootfs")
    }
    pub fn proot(&self) -> PathBuf {
        self.native_dir.join("libproot.so")
    }
    pub fn loader(&self) -> PathBuf {
        self.native_dir.join("libprootloader.so")
    }
    fn profile(&self) -> PathBuf {
        self.data_root.join(PROFILE_FILE)
    }
    fn status(&self) -> PathBuf {
        self.data_root.join(STATUS_FILE)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub mode: Mode,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub auth_type: String,
    pub workspace_root: String,
    pub host_key_sha256: String,
    pub updated_at: String,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            // Local bionic, not Debian: the shell that needs nothing installed is the one a fresh
            // install gets. Debian is an upgrade the user opts into, and it is offline-capable
            // because the rootfs ships in the APK.
            mode: Mode::Local,
            host: "127.0.0.1".into(),
            port: 8022,
            username: String::new(),
            auth_type: "key".into(),
            workspace_root: String::new(),
            host_key_sha256: String::new(),
            updated_at: String::new(),
        }
    }
}

impl Profile {
    fn from_json(v: &Value) -> Self {
        let d = Self::default();
        Self {
            mode: v.get("mode").and_then(Value::as_str).and_then(Mode::parse).unwrap_or(d.mode),
            host: v.get("host").and_then(Value::as_str).unwrap_or(&d.host).to_string(),
            port: v.get("port").and_then(Value::as_u64).and_then(|p| u16::try_from(p).ok()).unwrap_or(d.port),
            username: v.get("username").and_then(Value::as_str).unwrap_or("").to_string(),
            auth_type: match v.get("authType").and_then(Value::as_str) {
                Some("password") => "password".into(),
                _ => "key".into(),
            },
            workspace_root: v.get("workspaceRoot").and_then(Value::as_str).unwrap_or("").to_string(),
            host_key_sha256: v.get("hostKeySha256").and_then(Value::as_str).unwrap_or("").to_string(),
            updated_at: v.get("updatedAt").and_then(Value::as_str).unwrap_or("").to_string(),
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "version": 1,
            "mode": self.mode.as_str(),
            "host": self.host,
            "port": self.port,
            "username": self.username,
            "authType": self.auth_type,
            "workspaceRoot": self.workspace_root,
            "hostKeyPinned": !self.host_key_sha256.is_empty(),
            "updatedAt": self.updated_at,
        })
    }

    fn view(&self) -> Value {
        // The pinned host key itself never leaves the device.
        self.to_json()
    }
}

/// Atomic write (tmp + rename) with 0600: the Java side of the reference watches this file with a
/// FileObserver and restarts the engine on a single CLOSE_WRITE, so a half-written profile is a
/// profile that silently disables the shell.
fn write_atomic(path: &Path, body: &str) -> ServiceResult<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(body.as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Mirrors `reev_supervisor::rootfs::is_valid_rootfs` (marker + version + sha + a real tree).
/// Duplicated as fifteen lines rather than a crate dependency: `reev-supervisor` depends on
/// `reev-agent-tools`, and pulling that whole tree into the services crate for one predicate is
/// not worth it.
fn rootfs_ready(dir: &Path, version: &str, sha: &str) -> bool {
    let marker = match fs::read_to_string(dir.join(".reev-rootfs-ready")) {
        Ok(m) => m,
        Err(_) => return false,
    };
    if !marker.contains(version) || !marker.contains(sha) {
        return false;
    }
    let loader = dir.join("lib/ld-linux-aarch64.so.1").is_file()
        || dir.join("lib/aarch64-linux-gnu/ld-linux-aarch64.so.1").is_file();
    dir.join("bin/sh").exists() && dir.join("bin/bash").exists() && dir.join("etc/os-release").is_file() && loader
}

/// Drop `updatedAt` so two views of the same settings compare equal.
fn without_stamp(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.remove("updatedAt");
    }
    v
}

pub struct ExecutionProfileService {
    paths: ExecPaths,
}

impl ExecutionProfileService {
    pub fn new(paths: ExecPaths) -> Self {
        Self { paths }
    }

    pub fn paths(&self) -> &ExecPaths {
        &self.paths
    }

    pub fn profile(&self) -> Profile {
        let explicit = self.mode_is_explicit();
        let mut p = match fs::read_to_string(self.paths.profile()) {
            Ok(s) => serde_json::from_str::<Value>(&s).map(|v| Profile::from_json(&v)).unwrap_or_default(),
            Err(_) => Profile::default(),
        };
        // No mode saved yet: the device runs what it can run. Hardcoding Local here is how a build
        // that carries a working proot runtime still ran every command in the built-in shell until
        // the user found a setting.
        if !explicit {
            p.mode = self.default_mode();
        }
        p
    }

    /// Whether the saved profile names a mode at all. A missing file, or one written before a mode
    /// was chosen, leaves the mode to [`Self::default_mode`].
    pub fn mode_is_explicit(&self) -> bool {
        fs::read_to_string(self.paths.profile())
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .map(|v| v.get("mode").is_some())
            .unwrap_or(false)
    }

    /// Whether this build can actually start the Debian guest. Defined as "there is no reason it
    /// cannot", so the row, the save and the default cannot disagree: one predicate, one sentence.
    pub fn debian_runnable(&self) -> bool {
        self.debian_locked_reason().is_empty()
    }

    /// The mode a device runs when the user has never chosen one: Debian where it can start, Local
    /// otherwise. Local stays the fallback because it needs nothing installed.
    pub fn default_mode(&self) -> Mode {
        if self.debian_runnable() {
            Mode::LocalDebian
        } else {
            Mode::Local
        }
    }

    /// Why the Debian row is not working when every file it needs is there and the guest still
    /// did not start. The boot thread probes the guest on every boot and writes what happened; this
    /// reads that line back.
    ///
    /// Deliberately not part of [`Self::debian_runnable`]. Demoting the default on a failed probe
    /// strands the user: the probe only ran while Debian was the selected mode, so a demotion would
    /// leave nothing to retry and no way back to Debian. The row stays selectable, and the sentence
    /// says what is broken instead of the row quietly lying about it.
    pub fn debian_probe_failure(&self) -> Option<String> {
        let st = self.status_json();
        // "guest-failed" is the probe's own phase since 2026-12-07; "failed" still arrives from
        // status files written before that and from the setup failures that precede a probe.
        let phase = st.get("phase").and_then(Value::as_str).unwrap_or("");
        if phase != "failed" && phase != "guest-failed" {
            return None;
        }
        // Only a Debian attempt: a failed rootfs extraction under a Local profile is a different
        // line, and the row's file checks already speak for it.
        if st.get("executionEnv").and_then(Value::as_str) != Some("local-debian") {
            return None;
        }
        let detail = st.get("detail").and_then(Value::as_str).unwrap_or("").trim().to_string();
        (!detail.is_empty()).then_some(detail)
    }

    /// The one sentence the Debian row shows under its description: why it cannot be picked, or why
    /// it can be picked and is not working. Empty when there is nothing to say.
    pub fn debian_note(&self) -> String {
        let locked = self.debian_locked_reason();
        if !locked.is_empty() {
            return locked;
        }
        self.debian_probe_failure().unwrap_or_default()
    }

    /// Why the Debian row cannot be picked, in the words the row shows; empty when it can.
    /// The three rows above it each state their own reason, and a greyed row with none is what had
    /// a user hunting a setting that was not there.
    pub fn debian_locked_reason(&self) -> String {
        if !self.paths.proot().is_file() {
            return "proot runtime missing from this build (the APK carries no libproot.so)".into();
        }
        if !self.paths.loader().is_file() {
            return "proot loader missing from this build (the APK carries no libprootloader.so)".into();
        }
        if !rootfs_ready(&self.paths.rootfs_dir(), reev_rootfs_version(), reev_rootfs_sha()) {
            return "the Debian rootfs is not extracted yet".into();
        }
        // Arch last: only the shipped aarch64 rootfs and loader exist, so a non-arm64 Android
        // build (the emulator) cannot run this guest however complete the files look. Desktop
        // hosts are exempt - no Debian profile runs there, and the tests need the real predicate.
        if cfg!(target_os = "android") && !cfg!(target_arch = "aarch64") {
            return "this device's CPU is not arm64, and the shipped Debian rootfs is".into();
        }
        String::new()
    }

    fn profile_json_without_stamp(&self) -> Value {
        match fs::read_to_string(self.paths.profile()) {
            Ok(s) => serde_json::from_str::<Value>(&s).map(without_stamp).unwrap_or(Value::Null),
            Err(_) => Value::Null,
        }
    }

    /// Status is written by the bootstrap and by the exec layer, never guessed here.
    fn status_json(&self) -> Value {
        fs::read_to_string(self.paths.status())
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .unwrap_or_else(|| json!({"phase": "unknown", "detail": "", "executionEnv": "unknown", "updatedAt": ""}))
    }

    pub fn write_status(&self, phase: &str, detail: &str, env: &str) {
        let body = json!({
            "phase": phase,
            "detail": detail,
            "executionEnv": env,
            "updatedAt": iso_now(),
        });
        let _ = write_atomic(&self.paths.status(), &body.to_string());
    }

    /// `host/execution-profile/*`: the same three operations the HTTP routes serve, so the
    /// settings section reaches them over the host channel like every other settings section
    /// (the reference's UI calls the HTTP routes because its UI is the web app; ours is Flutter).
    pub fn dispatch(&self, method: &str, args: &[Value]) -> ServiceResult<Value> {
        match method {
            "get" => Ok(self.bundle()),
            "save" => self.save(args.first().unwrap_or(&Value::Null)),
            "test" => Ok(self.test(args.first().unwrap_or(&Value::Null))),
            m => Err(ServiceError::UnknownMethod(format!("execution-profile.{m}"))),
        }
    }

    /// GET `/api/v1/execution-profile`. Same field names the reference's section reads, minus the
    /// SSH-mux connection block it cannot have here.
    pub fn bundle(&self) -> Value {
        let profile = self.profile();
        let rootfs = rootfs_ready(
            &self.paths.rootfs_dir(),
            reev_rootfs_version(),
            reev_rootfs_sha(),
        );
        json!({
            "profile": if self.paths.profile().is_file() { profile.view() } else { Value::Null },
            // What this device runs until someone chooses otherwise. The UI seeds its selection
            // from this, so a build that can start Debian is Debian on first open.
            "defaultMode": self.default_mode().as_str(),
            "status": self.status_json(),
            "availability": {
                "profileFile": self.paths.profile().is_file(),
                "prootPresent": self.paths.proot().is_file(),
                "loaderPresent": self.paths.loader().is_file(),
                "rootfsInstalled": rootfs,
                "rootfsVersion": reev_rootfs_version(),
                // One predicate for "can this build run Debian", and the sentence that explains a
                // locked row. `debianRunnable` is false whenever the reason is non-empty.
                "debianRunnable": self.debian_runnable(),
                "debianLockedReason": self.debian_locked_reason(),
                // What the row shows under its description. Locked, the lock sentence; selectable
                // but broken, the probe's own words - never an empty row over a guest that did not
                // start.
                "debianNote": self.debian_note(),
                // arm64 only: the shipped rootfs and the staged loader are aarch64.
                "archSupported": cfg!(target_arch = "aarch64"),
                // No SSH client in this build: the two SSH profiles are shown, not offered.
                "sshSupported": false,
            },
            "visible": cfg!(target_os = "android"),
            "guestWorkspace": GUEST_WORKSPACE,
        })
    }

    /// PUT `/api/v1/execution-profile`. Refuses a mode this build cannot execute instead of
    /// storing a profile that lies about where commands run.
    pub fn save(&self, input: &Value) -> ServiceResult<Value> {
        let obj = input.as_object().ok_or_else(|| ServiceError::Invalid("body must be an object".into()))?;
        let mut profile = self.profile();
        // Compare the fields that carry meaning, not the stamp: a save that changes nothing must
        // not rewrite the file (the reference restarts the engine on every write).
        let before = self
            .profile_json_without_stamp();


        if let Some(m) = obj.get("mode") {
            let raw = m.as_str().ok_or_else(|| ServiceError::Invalid("mode must be a string".into()))?;
            let mode = Mode::parse(raw).ok_or_else(|| {
                ServiceError::Invalid("mode must be auto-local, custom, local or local-debian".into())
            })?;
            if mode.needs_ssh() {
                return Err(ServiceError::Invalid(
                    "this build has no SSH client: pick Local or Local Debian".into(),
                ));
            }
            profile.mode = mode;
        }
        if let Some(h) = obj.get("host") {
            let s = h.as_str().ok_or_else(|| ServiceError::Invalid("host must be a string".into()))?;
            if !s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':')) {
                return Err(ServiceError::Invalid("host has invalid characters".into()));
            }
            profile.host = s.to_string();
        }
        if let Some(p) = obj.get("port") {
            let n = p.as_u64().ok_or_else(|| ServiceError::Invalid("port must be a number".into()))?;
            if !(1..=65535).contains(&n) {
                return Err(ServiceError::Invalid("port must be 1..65535".into()));
            }
            profile.port = n as u16;
        }
        if let Some(u) = obj.get("username") {
            let s = u.as_str().ok_or_else(|| ServiceError::Invalid("username must be a string".into()))?;
            if !s.is_empty() && !s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')) {
                return Err(ServiceError::Invalid("username has invalid characters".into()));
            }
            profile.username = s.to_string();
        }
        if let Some(a) = obj.get("authType") {
            match a.as_str() {
                Some("key") => profile.auth_type = "key".into(),
                Some("password") => profile.auth_type = "password".into(),
                _ => return Err(ServiceError::Invalid("authType must be key or password".into())),
            }
        }
        if let Some(w) = obj.get("workspaceRoot") {
            let s = w.as_str().ok_or_else(|| ServiceError::Invalid("workspaceRoot must be a string".into()))?;
            if !s.is_empty() && !s.starts_with('/') {
                return Err(ServiceError::Invalid("workspaceRoot must be an absolute POSIX path".into()));
            }
            profile.workspace_root = s.to_string();
        }
        if obj.get("clearHostKey") == Some(&json!(true)) {
            profile.host_key_sha256.clear();
        }

        // A Debian profile with no rootfs would fail every command; say it at save time.
        if profile.mode == Mode::LocalDebian
            && !rootfs_ready(&self.paths.rootfs_dir(), reev_rootfs_version(), reev_rootfs_sha())
        {
            return Err(ServiceError::Invalid(
                "the Debian rootfs is not extracted yet - finish first-run setup and try again".into(),
            ));
        }
        // The rootfs is only half of it: without the proot runtime in the APK the guest cannot
        // start at all (Android 10+ refuses exec from the app's data dir, so proot is the only
        // way in). Accepting the mode here would store a promise the next command breaks.
        if profile.mode == Mode::LocalDebian && !self.debian_runnable() {
            return Err(ServiceError::Invalid(format!(
                "Local Debian cannot be selected: {}",
                self.debian_locked_reason()
            )));
        }

        profile.updated_at = iso_now();
        let changed = without_stamp(profile.to_json()) != before;
        if changed {
            write_atomic(&self.paths.profile(), &profile.to_json().to_string())?;
        }
        Ok(json!({"ok": true, "changed": changed, "profile": profile.view()}))
    }

    /// POST `/api/v1/execution-profile/test`: TCP reachability only, and it says so.
    ///
    /// The reference authenticates for real (spawns its ssh-exec with the bridge key). This build
    /// has no SSH client, so `authenticated` is always null and `authDetail` names the gap; a
    /// green "reachable" must never be read as "login works".
    pub fn test(&self, input: &Value) -> Value {
        let profile = self.profile();
        let host = input.get("host").and_then(Value::as_str).map(str::to_string).unwrap_or(profile.host);
        let port = input
            .get("port")
            .and_then(Value::as_u64)
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(profile.port);
        let started = Instant::now();
        let addr = format!("{host}:{port}");
        let reachable = match addr.to_socket_addrs() {
            Ok(mut addrs) => match addrs.next() {
                Some(a) => TcpStream::connect_timeout(&a, TEST_TIMEOUT).is_ok(),
                None => false,
            },
            Err(_) => false,
        };
        let latency = started.elapsed().as_millis() as u64;
        json!({
            "reachable": reachable,
            "detail": if reachable {
                format!("TCP {addr} accepted the connection")
            } else {
                format!("connect {addr} failed (no listener, or no route)")
            },
            "authenticated": Value::Null,
            "authDetail": "not attempted - this build has no SSH client",
            "latencyMs": if reachable { json!(latency) } else { Value::Null },
            "host": host,
            "port": port,
        })
    }
}

/// The rootfs stamp the supervisor's bootstrap writes. Kept here so the profile view and the
/// extraction cannot drift apart.
pub fn reev_rootfs_version() -> &'static str {
    "trixie-arm64-20261205_05:24"
}
pub fn reev_rootfs_sha() -> &'static str {
    "534dfa7b43f6a222c7d88645a9a866769f3b4065b21f230fd72660642ceb6e6f"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svc(t: &Path) -> ExecutionProfileService {
        let files = t.join("files");
        std::fs::create_dir_all(&files).unwrap();
        ExecutionProfileService::new(ExecPaths {
            data_root: files.clone(),
            files_dir: files,
            native_dir: t.join("native"),
        })
    }

    /// A valid extracted tree, as the supervisor's bootstrap leaves one.
    fn stage_rootfs(s: &ExecutionProfileService) {
        let root = s.paths().rootfs_dir();
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("etc")).unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(root.join("bin/sh"), b"").unwrap();
        std::fs::write(root.join("bin/bash"), b"").unwrap();
        std::fs::write(root.join("etc/os-release"), b"ID=debian\n").unwrap();
        std::fs::write(root.join("lib/ld-linux-aarch64.so.1"), b"").unwrap();
        std::fs::write(
            root.join(".reev-rootfs-ready"),
            format!("{}\n{}\n", reev_rootfs_version(), reev_rootfs_sha()),
        )
        .unwrap();
    }

    /// The two proot binaries the APK has to carry (scripts/stage-proot.sh stages them).
    fn stage_proot(s: &ExecutionProfileService) {
        let native = s.paths().proot().parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&native).unwrap();
        std::fs::write(s.paths().proot(), b"\x7fELF").unwrap();
        std::fs::write(s.paths().loader(), b"\x7fELF").unwrap();
    }

    #[test]
    fn default_is_local_bionic_not_debian() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        assert_eq!(s.profile().mode, Mode::Local);
        let b = s.bundle();
        assert_eq!(b["profile"], Value::Null, "no file yet: the UI shows defaults, not a lie");
        assert_eq!(b["availability"]["sshSupported"], json!(false));
        assert_eq!(b["availability"]["rootfsInstalled"], json!(false));
    }

    #[test]
    fn save_refuses_a_mode_this_build_cannot_run() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        for m in ["auto-local", "custom"] {
            let e = s.save(&json!({"mode": m})).unwrap_err().to_string();
            assert!(e.contains("no SSH client"), "{e}");
        }
        // and an unknown mode is not silently coerced
        assert!(s.save(&json!({"mode": "nope"})).is_err());
    }

    #[test]
    fn save_local_persists_atomically_and_reads_back() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        let r = s.save(&json!({"mode": "local", "workspaceRoot": "/data/user/0/ai.reev/files/workspace"})).unwrap();
        assert_eq!(r["ok"], json!(true));
        let p = s.profile();
        assert_eq!(p.mode, Mode::Local);
        assert_eq!(p.workspace_root, "/data/user/0/ai.reev/files/workspace");
        assert!(!p.updated_at.is_empty());
        // a second save with identical values reports no change
        let r2 = s.save(&json!({"mode": "local", "workspaceRoot": "/data/user/0/ai.reev/files/workspace"})).unwrap();
        assert_eq!(r2["changed"], json!(false));
    }

    #[test]
    fn debian_without_a_rootfs_is_refused_at_save_time() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        let e = s.save(&json!({"mode": "local-debian"})).unwrap_err().to_string();
        assert!(e.contains("rootfs"), "{e}");
    }

    #[test]
    fn a_marked_tree_counts_as_installed() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        assert_eq!(s.bundle()["availability"]["rootfsInstalled"], json!(true));
        stage_proot(&s);
        assert!(s.save(&json!({"mode": "local-debian"})).is_ok());
    }

    #[test]
    fn the_default_follows_the_runtime_and_not_a_hardcoded_local() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        // Nothing staged: Local, as before.
        assert_eq!(s.default_mode(), Mode::Local);
        stage_rootfs(&s);
        assert_eq!(s.default_mode(), Mode::Local, "a rootfs alone cannot start the guest");
        stage_proot(&s);
        assert_eq!(s.default_mode(), Mode::LocalDebian);
        // And the effective profile follows it with no file written.
        assert_eq!(s.profile().mode, Mode::LocalDebian);
        assert!(!s.mode_is_explicit(), "no file: nothing was chosen");
        assert!(!s.paths().profile().exists(), "reading the default must not write a profile");
        assert_eq!(s.bundle()["defaultMode"], json!("local-debian"));
        assert_eq!(s.bundle()["availability"]["debianLockedReason"], json!(""));
    }

    #[test]
    fn a_saved_mode_wins_over_the_default() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        stage_proot(&s);
        s.save(&json!({"mode": "local"})).unwrap();
        assert!(s.mode_is_explicit());
        assert_eq!(s.profile().mode, Mode::Local, "a choice is not overwritten by the default");
    }

    #[test]
    fn saving_local_debian_without_the_proot_runtime_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        let e = s.save(&json!({"mode": "local-debian"})).unwrap_err().to_string();
        assert!(e.contains("proot"), "the refusal must name what is missing: {e}");
        assert_eq!(s.profile().mode, Mode::Local, "a refused save leaves the profile alone");
    }

    #[test]
    fn a_locked_row_carries_the_reason_it_is_locked() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        let b = s.bundle();
        assert_eq!(b["availability"]["debianRunnable"], json!(false));
        let why = b["availability"]["debianLockedReason"].as_str().unwrap().to_string();
        assert!(why.contains("proot runtime missing"), "{why}");
        stage_proot(&s);
        let b = s.bundle();
        assert_eq!(b["availability"]["debianRunnable"], json!(true));
        assert_eq!(b["availability"]["debianLockedReason"], json!(""));
    }

    #[test]
    fn a_failed_guest_probe_is_the_reason_and_does_not_demote_the_default() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        stage_proot(&s);
        // Every file is there: the row is offered and the device default is Debian.
        assert_eq!(s.debian_note(), "");
        assert_eq!(s.default_mode(), Mode::LocalDebian);
        // The boot thread probed the guest and it exited 2, as the device did on 2026-12-06.
        s.write_status(
            "failed",
            "Debian did not start: `printf reev-guest-ok` exited 2 - commands run in the built-in shell until this is fixed",
            "local-debian",
        );
        let b = s.bundle();
        assert_eq!(
            b["availability"]["debianRunnable"],
            json!(true),
            "a failed probe must not lock the row: the probe only runs while Debian is selected, so nothing would retry"
        );
        assert_eq!(b["defaultMode"], json!("local-debian"), "and it must not strand the user on Local");
        let note = b["availability"]["debianNote"].as_str().unwrap().to_string();
        assert!(note.contains("exited 2"), "the row must name the guest failure, not a file check: {note}");
        // Selecting Debian stays allowed; the status line is what says it is not running.
        assert!(s.save(&json!({"mode": "local-debian"})).is_ok());
        // Since 2026-12-07 the probe writes its own phase and the raw error alone: the sentence the
        // user reads is the UI's, in his language, and the diagnostic stays untranslated.
        s.write_status("guest-failed", "`printf reev-guest-ok` exited 2", "local-debian");
        assert_eq!(s.debian_note(), "`printf reev-guest-ok` exited 2", "the row shows the diagnostic verbatim");
    }

    #[test]
    fn a_guest_that_starts_clears_the_note() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        stage_proot(&s);
        s.write_status("failed", "Debian did not start: `printf reev-guest-ok` exited 2", "local-debian");
        assert!(s.debian_note().contains("exited 2"));
        s.write_status("ready", "Debian guest ready (apt, gcc and Python install inside it)", "local-debian");
        assert_eq!(s.debian_note(), "", "a note that outlived the failure is the same lie in reverse");
    }

    #[test]
    fn a_missing_file_outranks_a_failed_probe() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        stage_rootfs(&s);
        s.write_status("failed", "Debian did not start: `printf reev-guest-ok` exited 2", "local-debian");
        let note = s.debian_note();
        assert!(note.contains("proot runtime missing"), "the row names what it can check first: {note}");
        assert!(!note.contains("exited 2"), "a probe cannot have failed for a binary it never ran: {note}");
    }

    #[test]
    fn test_route_reports_tcp_only() {
        let t = tempfile::tempdir().unwrap();
        let s = svc(t.path());
        // nothing listens on port 1
        let r = s.test(&json!({"host": "127.0.0.1", "port": 1}));
        assert_eq!(r["reachable"], json!(false));
        assert_eq!(r["authenticated"], Value::Null);
        assert!(r["authDetail"].as_str().unwrap().contains("no SSH client"));
    }
}
