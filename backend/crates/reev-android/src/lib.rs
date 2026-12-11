//! In-process host for the device: hub (WS) + `runtime` supervisor channel.
//! Safe core in `HubRuntime`; `ffi` is the thin C ABI; `jni_glue` (android only) maps to Kotlin.

/// Lock poisoning is self-healing for this state (it is rebuilt or re-read on the next call), so
/// recover the guard instead of cascading a panic from an unrelated thread - the same wedge class
/// as the engine (overlay 103) and tools (overlay 104) fixes.
#[allow(dead_code)]
pub(crate) fn lock_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
mod ffi;
pub mod commit_message;
pub mod micro;
pub mod egress_approval;
pub mod http_api;
pub mod history_recovery;
mod inproc;
/// The app's tool registry build, exposed for `tests/host.rs`: the off-peak join (tools registered from
/// the armed host) only exists inside `register_app_tools`, so the ordering test has to call the
/// production function rather than rebuild the same lines beside it.
#[doc(hidden)]
pub use inproc::{register_app_tools, AppToolDeps};
pub mod subagent_port;
pub mod subagent_runs_port;
pub mod mention_reader;
pub mod instr_glue;
pub mod browser_bridge;
pub mod notify_bridge;
pub mod workflow_host;
pub mod user_roots;
pub mod files_channel;
pub mod browser_tool;
pub mod memory_extract;
pub mod mcp_status;
pub mod mcp_live;
pub mod model_catalog;
pub mod session_context_port;
pub mod skills_glue;
pub mod selftest;
#[cfg(target_os = "android")]
mod jni_glue;

#[cfg(feature = "node")]
use reev_hub::{build_registry, LazyCliAgent};
use reev_hub::Bootstrap;
use reev_protocol::handshake::HelloMessage;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::services::ServiceRegistry;
use reev_protocol::ws::{bind_loopback, ServerConfig};
use reev_services::cipher::Cipher;
#[cfg(feature = "node")]
use reev_supervisor::{PowerMode, RuntimePaths, Supervisor, SupervisorConfig};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

/// Input from Kotlin (JSON).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartConfig {
    pub files_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub native_dir: PathBuf,
    pub workspace: PathBuf,
    #[serde(default)]
    pub ca_bundle: Option<PathBuf>,
    #[serde(default)]
    pub power_mode: String,
    /// Start the Node server/CLI supervisor too (default false; ignored in inproc modes, which never spawn Node).
    #[serde(default = "no")]
    pub start_node: bool,
    #[serde(default = "node_port")]
    pub node_port: u16,
    /// Agent backend: "inproc" (Rust engine, no child process) or "cli" (legacy Node CLI over stdio).
    #[serde(default = "default_agent")]
    pub agent_mode: String,
    /// Directory holding the web UI (`index.html` + assets) served on the hub port. Omitted by older callers;
    /// falls back to `REEV_WEB_STATIC_ROOT`/`ZCODE_WEB_STATIC_ROOT`/`REEV_WEB_ROOT`, then to
    /// `<files>/node-assets/web` and `<files>/web` when either exists.
    #[serde(default)]
    pub web_root: Option<PathBuf>,
    /// Port the hub listens on. The device WebView loads a fixed `http://127.0.0.1:3030`, so the hub binds that
    /// port when it is free and falls back to an OS-chosen port otherwise (the real port is reported back to
    /// Kotlin either way).
    #[serde(default = "default_static_port")]
    pub static_port: u16,
    /// Cipher secret supplied by the platform, replacing the `<files>/.zcode/hub-secret` file read.
    /// Android: Kotlin unwraps it from the Keystore-wrapped `hub-secret.enc` and passes it here, so the
    /// plaintext never touches disk. Omitted by desktop callers, host tests and older Android builds,
    /// which keep the 0600 file.
    #[serde(default)]
    pub hub_secret: Option<String>,
}
fn default_agent() -> String {
    // Rust-only by default: the in-process engine. "cli" (legacy Node) is opt-in and desktop-only.
    "inproc".into()
}
fn no() -> bool {
    false
}
fn node_port() -> u16 {
    3030
}
fn default_static_port() -> u16 {
    // Same port the reference server and the WebView use.
    3030
}
/// Bind the WebView's fixed port when it is free, else an OS-chosen loopback port.
async fn bind_preferred(port: u16) -> std::io::Result<(tokio::net::TcpListener, std::net::SocketAddr)> {
    if port != 0 {
        if let Ok(l) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            let a = l.local_addr()?;
            return Ok((l, a));
        }
    }
    bind_loopback().await
}

/// Output to Kotlin/Dart (JSON).
#[derive(Debug, Clone, Serialize)]
pub struct StartInfo {
    pub port: u16,
    pub token: String,
}

/// What the start path did with the skills bundle, returned by `seed_builtin_skills_on_start`.
///
/// The answer used to live in a process-global counter that a test read before and after the call,
/// so any other test deferring a seed moved it in between: `a_first_install_seeds_before_start_returns`
/// failed with "first install must not go off-thread" while passing alone and inside its module.
/// The call knows what it did, so it says so and no test reads shared state to find out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeedOnStart {
    /// Copied on the start path: first install, already current, or no bundle to copy.
    Copied,
    /// Handed to `reev-skills-seed`; the tree lands on that thread.
    Deferred,
}

pub struct HubRuntime {
    pub info: StartInfo,
    registry: ServiceRegistry,
    #[cfg(feature = "node")]
    supervisor: Option<Supervisor>,
    #[cfg(feature = "node")]
    agent: Option<Arc<LazyCliAgent>>,
    inproc: Option<Arc<inproc::InProcAgent>>,
    engine: Option<reev_agent_core::Engine>,
    mock: bool,
    files_dir: PathBuf,
    start_ms: u64,
    shutdown: Option<mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

/// 32 random bytes, hex. Android: /dev/urandom is the kernel CSPRNG.
fn random_hex(n: usize) -> std::io::Result<String> {
    use std::io::Read;
    let mut b = vec![0u8; n];
    fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Initialize platform logging once: android_logger on Android (tag REEV), no-op elsewhere
/// (host builds keep their existing eprintln output; the `log` facade needs no backend there).
pub fn platform_log_init() {
    #[cfg(target_os = "android")]
    {
        use std::sync::Once;
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("REEV"));
        });
    }
}

/// Fallback cipher secret file, 0600: desktop builds, host tests, and any Android caller that does not
/// pass `hubSecret`. On device the secret arrives in `StartConfig::hub_secret` from the Keystore wrap,
/// so this file is never created there.
fn load_secret(dir: &Path) -> std::io::Result<String> {
    fs::create_dir_all(dir)?;
    let p = dir.join("hub-secret");
    if let Ok(s) = fs::read_to_string(&p) {
        if s.len() >= 64 {
            return Ok(s.trim().to_string());
        }
    }
    let s = random_hex(32)?;
    fs::write(&p, &s)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600))?;
    }
    Ok(s)
}

/// `<files>/.zcode/credential-key-lost.json`: the one-shot marker the app reads at launch and deletes
/// after it shows the sentence. Written when the credential store does not decrypt with this boot's
/// secret, which means the Keystore key is gone or the store arrived from another device. A write
/// failure costs the message and never the boot.
fn write_key_loss_notice(files_dir: &Path, why: &str) {
    let dir = files_dir.join(".zcode");
    if let Err(e) = fs::create_dir_all(&dir) {
        log::warn!("key-loss marker: cannot create {}: {e}", dir.display());
        return;
    }
    let at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let body = serde_json::json!({ "version": 1, "reason": why, "at_ms": at_ms }).to_string();
    let p = dir.join("credential-key-lost.json");
    let tmp = dir.join("credential-key-lost.json.tmp");
    if let Err(e) = fs::write(&tmp, body.as_bytes()) {
        log::warn!("key-loss marker: write {} failed: {e}", tmp.display());
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    if let Err(e) = fs::rename(&tmp, &p) {
        log::warn!("key-loss marker: rename to {} failed: {e}", p.display());
    }
}

/// o124: the hub publishes its CURRENT endpoint every start (`<files>/.zcode/endpoint.json`).
/// Port and token rotate per start by design, so any client-persisted endpoint is stale by
/// construction; this file is the always-fresh source of truth (the RUNTIME_READY broadcast stays
/// the primary channel). Atomic write (tmp + rename), 0600 like the hub secret. A write failure
/// never blocks the start: the broadcast path still works.
fn endpoint_file(files_dir: &Path) -> std::path::PathBuf {
    files_dir.join(".zcode").join("endpoint.json")
}

fn write_endpoint(files_dir: &Path, port: u16, token: &str) -> std::io::Result<()> {
    let dir = files_dir.join(".zcode");
    fs::create_dir_all(&dir)?;
    let body = serde_json::json!({
        "version": 1,
        "port": port,
        "token": token,
        "pid": std::process::id(),
        "started_at": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
    });
    let tmp = dir.join("endpoint.json.tmp");
    {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        use std::io::Write;
        f.write_all(serde_json::to_string(&body).unwrap_or_default().as_bytes())?;
        f.sync_all()?;
    }
    fs::rename(&tmp, endpoint_file(files_dir))
}

/// Remove our own endpoint file on clean stop. A stale file must not outlive the hub: compare the
/// token first so a second runtime in the same files dir never deletes the live one's file.
fn remove_endpoint_if_ours(files_dir: &Path, token: &str) {
    let p = endpoint_file(files_dir);
    let Ok(t) = fs::read_to_string(&p) else { return };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return };
    if v.get("token").and_then(serde_json::Value::as_str) == Some(token) {
        let _ = fs::remove_file(&p);
    }
}

impl HubRuntime {
    pub fn start(cfg: StartConfig) -> Result<Self, String> {
        Self::start_with_model(cfg, None)
    }

    /// `model` None = real provider client; Some = injected one (tests). Only used when `agent_mode == "inproc"`.
    pub fn start_with_model(cfg: StartConfig, model: Option<Arc<dyn reev_agent_core::ModelClient>>) -> Result<Self, String> {
        platform_log_init();
        // Logcat markers: the emulator reads these to see where hub start succeeds or fails.
        log::info!("REEV_HUB_START begin agent_mode={} start_node={} data={}", cfg.agent_mode, cfg.start_node, cfg.files_dir.display());
        let r = Self::start_inner(cfg, model);
        match &r {
            Ok(h) => log::info!("REEV_HUB_START ok port={} start_ms={}", h.info.port, h.start_ms),
            Err(e) => log::info!("REEV_HUB_START err {e}"),
        }
        r
    }

    /// Builtin-skills bundle seeding (assets integration): the APK ships `assets/builtin_skills`
    /// (repo `assets/builtin_skills/`); the shell or CI copies it onto the device filesystem. The ext
    /// skill-registry reads `<home>/.zcode/assets/builtin_skills` (or `REEV_BUILTIN_SKILLS_BUNDLE`).
    /// We sync from the first candidate source that carries an index.json: env
    /// `REEV_BUILTIN_SKILLS_SRC`, then `<files>/assets/builtin_skills`. Re-copy when the index differs.
    ///
    /// On an app update that re-copy is the whole bundle (666 files, ~12 MB), so the start path only
    /// decides and `seed_builtin_skills_on_start` moves the copy off-thread. First install stays
    /// synchronous: nothing is up yet to read a half-built tree, and a reader must never find the
    /// skills dir empty. Updates publish by rename, so a reader sees the previous complete bundle or
    /// the new one - never a mix.
    pub(crate) fn seed_builtin_skills(data_dir: &std::path::Path) {
        Self::recover_bundle(data_dir);
        let dest = Self::bundle_dest(data_dir);
        let Some(src) = Self::bundle_src(data_dir) else {
            // No Rust-side source. The Kotlin extractor (ReevBuiltinSkills) seeds the dest directly
            // from APK assets; report which case we are in so an empty Skills page is diagnosable
            // from logcat.
            let dest_idx = dest.join("index.json");
            if dest_idx.is_file() {
                log::info!("REEV_SKILLS seed outcome=external count={} dest={}", Self::bundle_count(&dest_idx), dest.display());
            } else {
                log::warn!("REEV_SKILLS seed outcome=missing dest={} (no bundle source and nothing seeded)", dest.display());
            }
            return;
        };
        let idx = src.join("index.json");
        let count = Self::bundle_count(&idx);
        if Self::seed_pending_src(data_dir).is_none() {
            log::info!("REEV_SKILLS seed outcome=current count={count} src={}", src.display());
            return;
        }
        match Self::copy_bundle(&src, data_dir) {
            Ok(()) => log::info!("REEV_SKILLS seed outcome=seeded count={count} src={}", src.display()),
            Err(e) => log::warn!("REEV_SKILLS seed outcome=error src={} err={e}", src.display()),
        }
    }

    /// Seed the bundled official plugin trees into the plugin cache.
    ///
    /// The APK carries them as `assets/builtin_plugins`; ReevBuiltinPlugins extracts that to
    /// `<files>/.zcode/assets/builtin_plugins`, and `plugins_seed` does the rest - marker, atomic
    /// replace, per-definition gating, default-enabled state. Nothing to do when the build shipped no
    /// bundle, which is a log line rather than an error: a store with an empty installed list still
    /// works, it just has nothing installed.
    pub(crate) fn seed_builtin_plugins(data_dir: &std::path::Path) {
        let storage = data_dir.join(".zcode");
        let source = storage.join("assets").join("builtin_plugins");
        if !source.is_dir() {
            log::info!("REEV_PLUGINS seed outcome=missing src={}", source.display());
            return;
        }
        let report = reev_extensions::plugins_seed::seed(&storage, &source);
        log::info!(
            "REEV_PLUGINS seed outcome=done seeded={} skipped={} failed={} src={}",
            report.seeded.len(),
            report.skipped.len(),
            report.failed.len(),
            source.display()
        );
        for (name, why) in &report.failed {
            log::warn!("REEV_PLUGINS seed failed name={name} err={why}");
        }
    }

    /// The start path: an update re-copies the bundle on its own thread, so the hub and every
    /// `state_json` read do not wait for it (`ffi::start_json` holds the RUNTIME mutex for all of
    /// `start_inner`). Anything else - first install, already current, no bundle - runs here, where it
    /// is either free or needed before a reader can ask.
    fn seed_builtin_skills_on_start(data_dir: &std::path::Path) -> SeedOnStart {
        let seeded = Self::bundle_dest(data_dir).join("index.json").is_file();
        let pending = Self::seed_pending_src(data_dir);
        if seeded && pending.is_some() {
            let d = data_dir.to_path_buf();
            log::info!("REEV_SKILLS seed outcome=deferred (update, copy on reev-skills-seed)");
            let spawned = std::thread::Builder::new()
                .name("reev-skills-seed".into())
                .spawn(move || Self::seed_builtin_skills(&d));
            match spawned {
                Ok(_) => return SeedOnStart::Deferred,
                // A thread we cannot start is not a reason to leave the bundle stale with no record.
                // The copy then happens here, so the answer is Copied: the enum says what happened,
                // not what was intended.
                Err(e) => log::warn!("REEV_SKILLS seed outcome=error spawn failed err={e}; copying on the start path"),
            }
        }
        Self::seed_builtin_skills(data_dir);
        SeedOnStart::Copied
    }

    /// Reclaim `<files>/rows-spill/<sanitized-session-id>/` directories whose session is gone. The
    /// publisher creates one per session that ever spilled (rows past the 2000-row resident window)
    /// and nothing removed it when the session was deleted, so the leak grew with how much the user
    /// used a session. Runs at start, before the hub and any turn exist, so nothing can be writing.
    /// A directory is kept when its name is the one `reev_protocol::publisher::spill_dir_name` gives a
    /// session the store still lists. Directories named under the previous scheme (sanitized id only)
    /// therefore match nothing and are reclaimed here, which is why a naming change needs no migration.
    /// Returns (kept, removed).
    fn prune_orphan_spills(data_dir: &std::path::Path) -> (usize, usize) {
        let root = data_dir.join("rows-spill");
        let Ok(rd) = fs::read_dir(&root) else { return (0, 0) };
        let mut live: Vec<String> = Vec::new();
        if let Ok(srd) = fs::read_dir(data_dir.join("agent").join("sessions")) {
            for e in srd.flatten() {
                live.push(reev_protocol::publisher::spill_dir_name(&e.file_name().to_string_lossy()));
            }
        }
        let (mut kept, mut removed) = (0usize, 0usize);
        for e in rd.flatten() {
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if live.iter().any(|id| *id == name) {
                kept += 1;
                continue;
            }
            if fs::remove_dir_all(e.path()).is_ok() {
                removed += 1;
            }
        }
        if removed > 0 || kept > 0 {
            log::info!("REEV_ROWS_SPILL prune kept={kept} removed={removed} root={}", root.display());
        }
        (kept, removed)
    }

    /// `<files>/.zcode/assets/builtin_skills`: what the extension skill registry reads
    /// (`reev_extensions::skill_registry::resolve_bundle_dir`) and the only dir this seed writes.
    fn bundle_dest(data_dir: &std::path::Path) -> std::path::PathBuf {
        data_dir.join(".zcode").join("assets").join("builtin_skills")
    }

    /// First candidate source that carries an index.json.
    fn bundle_src(data_dir: &std::path::Path) -> Option<std::path::PathBuf> {
        [
            std::env::var("REEV_BUILTIN_SKILLS_SRC").ok().map(std::path::PathBuf::from),
            Some(data_dir.join("assets").join("builtin_skills")),
        ]
        .into_iter()
        .flatten()
        .find(|src| src.join("index.json").is_file())
    }

    /// Skill count from an index.json: array of entries, or {"skills": [...]}. 0 on any parse miss.
    fn bundle_count(idx: &std::path::Path) -> usize {
        let Ok(bytes) = fs::read(idx) else { return 0 };
        match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(serde_json::Value::Array(a)) => a.len(),
            Ok(v) => v.get("skills").and_then(|s| s.as_array()).map(|a| a.len()).unwrap_or(0),
            Err(_) => 0,
        }
    }

    /// The source of a pending re-copy: Some when a source exists and its index.json differs from the
    /// seeded one. Two small file reads, so it is safe to run on the start path.
    fn seed_pending_src(data_dir: &std::path::Path) -> Option<std::path::PathBuf> {
        let src = Self::bundle_src(data_dir)?;
        let fresh = fs::read(src.join("index.json")).ok()?;
        let current = fs::read(Self::bundle_dest(data_dir).join("index.json")).ok();
        if current.as_deref() == Some(fresh.as_slice()) { None } else { Some(src) }
    }

    /// Finish a publish that was killed between its two renames, and drop a half-copied staging tree.
    fn recover_bundle(data_dir: &std::path::Path) {
        let assets = data_dir.join(".zcode").join("assets");
        let _ = fs::remove_dir_all(assets.join(".builtin_skills.staging"));
        let dest = Self::bundle_dest(data_dir);
        let old = assets.join(".builtin_skills.old");
        if !dest.exists() && old.is_dir() {
            let _ = fs::rename(&old, &dest);
        }
    }

    /// Copy the bundle into place so that any index.json a reader can open names skills whose bodies are
    /// already on disk. Bodies first, each one written beside its target and renamed over it (a half-written
    /// SKILL.md is the same defect as a missing one); index.json last, swapped the same way; prune only
    /// after the swap, and only what the new index does not name.
    ///
    /// The previous shape staged the tree and swapped the whole directory with two renames. That is atomic
    /// per rename but not across them: between `rename(dest, old)` and `rename(staging, dest)` there is no
    /// dest at all, so a reader that opened index.json a moment earlier and then looked for a body found a
    /// complete index and an empty directory. The tree was never half-copied - it briefly did not exist -
    /// which is the intermittent empty skills list on device.
    fn copy_bundle(src: &std::path::Path, data_dir: &std::path::Path) -> std::io::Result<()> {
        let dest = Self::bundle_dest(data_dir);
        fs::create_dir_all(&dest)?;
        let kept = Self::publish_bodies(src, &dest)?;
        Self::copy_file_atomic(&src.join("index.json"), &dest.join("index.json"))?;
        Self::prune_removed(&dest, &kept);
        Ok(())
    }

    /// Every body the source carries, published under `dest` and never removed. Safe to call on its own:
    /// that is the state a publish killed before the index swap leaves behind, and it must stay readable.
    ///
    /// Returns the top-level names it published, which is what the prune keeps. The names come from the same
    /// place that writes the directories - the bundle source - not from index.json: the builder names each
    /// directory after the skill's id (scripts/build-builtin-skills.mjs:248 copies to `join(out, s.id)` and
    /// :256 writes the same `s.id` into the index), and the shipped bundle is 51 ids and 51 directories with
    /// no exception either way. Reading the ids back out of the index would make a bundle whose index has a
    /// shape we did not expect prune to an empty keep-set, and wiping the bundle is worse than the stale
    /// directories it was cleaning up.
    fn publish_bodies(src: &std::path::Path, dest: &std::path::Path) -> std::io::Result<std::collections::HashSet<String>> {
        let mut kept = std::collections::HashSet::new();
        for ent in fs::read_dir(src)? {
            let ent = ent?;
            if ent.file_name() == std::ffi::OsStr::new("index.json") { continue }
            let target = dest.join(ent.file_name());
            if ent.file_type()?.is_dir() {
                Self::copy_tree_atomic(&ent.path(), &target)?;
            } else {
                Self::copy_file_atomic(&ent.path(), &target)?;
            }
            kept.insert(ent.file_name().to_string_lossy().to_string());
        }
        Ok(kept)
    }

    /// Remove what this publish did not put there. Called only after the index swap: pruning first would
    /// delete bodies the currently-readable index still refers to, which is the same torn read from the
    /// other side. An empty keep-set prunes nothing - a publish that carried no bodies tells us nothing
    /// about what belongs on disk, and wiping the bundle would empty the skills list for good.
    fn prune_removed(dest: &std::path::Path, kept: &std::collections::HashSet<String>) {
        if kept.is_empty() { return }
        let Ok(rd) = fs::read_dir(dest) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == "index.json" || kept.contains(&name) { continue }
            if name.ends_with(".tmp") {
                // A publish killed mid-write leaves its scratch file here; it is ours to remove.
                let _ = fs::remove_file(e.path());
            } else if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }

    fn copy_tree_atomic(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
        fs::create_dir_all(dst)?;
        for ent in fs::read_dir(src)? {
            let ent = ent?;
            let (s, d) = (ent.path(), dst.join(ent.file_name()));
            if ent.file_type()?.is_dir() {
                Self::copy_tree_atomic(&s, &d)?;
            } else {
                Self::copy_file_atomic(&s, &d)?;
            }
        }
        Ok(())
    }

    /// Write beside the target and rename over it, so no reader ever sees a partially written file.
    fn copy_file_atomic(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
        let mut tmp = dst.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = std::path::PathBuf::from(tmp);
        fs::copy(src, &tmp)?;
        fs::rename(&tmp, dst)?;
        Ok(())
    }


    fn start_inner(cfg: StartConfig, model: Option<Arc<dyn reev_agent_core::ModelClient>>) -> Result<Self, String> {
        let t_start = std::time::Instant::now();
        // Panics on hub/worker threads are otherwise invisible on device (stderr is not captured),
        // which made ws connection drops undiagnosable. Route them to logcat once per process.
        static PANIC_HOOK: std::sync::Once = std::sync::Once::new();
        PANIC_HOOK.call_once(|| {
            std::panic::set_hook(Box::new(|info| {
                let thread = std::thread::current();
                log::error!(target: "REEV", "REEV_PANIC thread={} {info}", thread.name().unwrap_or("<unnamed>"));
            }));
        });
        let e = |x: std::io::Error| x.to_string();
        let data_dir = cfg.files_dir.clone();
        // Kept for the hub's data roots, which are set inside a closure that has already moved the rest.
        let files_root = cfg.files_dir.clone();
        // Review/memory/checkpoint services resolve <ZCODE_DATA_BASE_DIR>/...; keep it equal to files_dir so
        // the snapshot store (files_dir/snapshots) and the review reads agree. Set before any worker thread starts.
        std::env::set_var("ZCODE_DATA_BASE_DIR", &data_dir);
        Self::seed_builtin_skills_on_start(&data_dir);
        Self::seed_builtin_plugins(&data_dir);
        Self::prune_orphan_spills(&data_dir);
        // Default Android workspace root: Kotlin normally passes one; when it does not, fall back
        // to <files>/workspace. The Files panel lists it, so it must exist before the first session.
        let workspace = if cfg.workspace.as_os_str().is_empty() { cfg.files_dir.join("workspace") } else { cfg.workspace.clone() };
        fs::create_dir_all(&workspace).map_err(e)?;
        // Prompt attachments survive a restart (UploadStore reads this at construction).
        let attach = cfg.files_dir.join("attachments");
        fs::create_dir_all(&attach).map_err(e)?;
        if std::env::var_os("REEV_ATTACH_DIR").is_none() {
            std::env::set_var("REEV_ATTACH_DIR", &attach);
        }
        // User-chosen folders (all-files access mode), persisted in files_dir/user-roots.json.
        user_roots::init(&cfg.files_dir);
        // Background Bash job logs: <files_dir>/exec/<sessionId>/<jobId>-stdout.log, pruned on start.
        reev_agent_tools::bash::Jobs::shared().set_log_root(cfg.files_dir.join("exec"));
        // First run: make the default workspace the active workspace so host/access/getActiveWorkspace,
        // the Files panel and the agent tools' sandbox all agree on one root.
        user_roots::ensure_active_default(&workspace);
        // Cipher secret. A platform-supplied value wins and the file is never read or written; a caller
        // that sends a malformed one is a bug, not a fallback, because minting a fresh file secret there
        // would put the plaintext path back in play under a key nothing else knows.
        let secret = match cfg.hub_secret.as_deref().map(str::trim) {
            Some(s) if s.len() >= 64 => s.to_string(),
            Some(s) => return Err(format!("hubSecret: expected at least 64 characters, got {}", s.len())),
            None => load_secret(&data_dir.join(".zcode")).map_err(e)?,
        };
        let token = random_hex(32).map_err(e)?;
        // OPENSSL_CONF target: neutral file so the Termux-built node never looks at com.termux paths (§26.7)
        let conf = cfg.files_dir.join("empty-openssl.cnf");
        if !conf.is_file() || fs::metadata(&conf).map(|m| m.len()).unwrap_or(0) == 0 {
            fs::create_dir_all(&cfg.files_dir).map_err(e)?;
            fs::write(&conf, "# Reev: neutral OpenSSL config (no termux paths)\n").map_err(e)?;
        }

        #[cfg(feature = "node")]
        let (sup, agent) = {
        let paths = RuntimePaths {
            files_dir: cfg.files_dir.clone(),
            cache_dir: cfg.cache_dir.clone(),
            native_dir: cfg.native_dir.clone(),
            workspace: workspace.clone(),
            ca_bundle: cfg.ca_bundle.clone(),
        };
        let sup_cfg = SupervisorConfig::new(paths, PowerMode::parse(&cfg.power_mode));
        let agent = LazyCliAgent::from_supervisor(&sup_cfg);
        let sup = Supervisor::new(sup_cfg);
        (sup, agent)
        };
        let mock = cfg.agent_mode == "inproc-mock";
        // Without the `node` feature there is no Node runtime in the binary: every mode is in-process.
        #[cfg(feature = "node")]
        let inproc_mode = cfg.agent_mode == "inproc" || mock;
        #[cfg(not(feature = "node"))]
        let inproc_mode = {
            if !(cfg.agent_mode == "inproc" || mock) {
                log::warn!("REEV agent_mode={} needs the `node` feature; using inproc", cfg.agent_mode);
            }
            true
        };
        #[cfg_attr(not(feature = "node"), allow(unused_assignments))]
        let mut inproc_agent = None;
        #[cfg_attr(not(feature = "node"), allow(unused_assignments))]
        let mut inproc_engine = None;
        reev_hub::set_preview_roots(vec![workspace.clone()]);
        let boot = |agent: Arc<dyn reev_extensions::plugin_management::AgentClient>| Bootstrap {
            home: cfg.files_dir.clone(),
            data_dir: data_dir.clone(),
            cipher: Cipher::from_secret(&secret),
            oauth_adapters: vec![],
            #[cfg(feature = "node")]
            runtime: if inproc_mode { None } else { Some((sup.clone(), cfg.node_port)) },
            #[cfg(not(feature = "node"))]
            runtime: None,
            agent: Some(agent),
            search: Some(reev_hub::search::SearchPaths {
                fts_db: data_dir.join("search").join("fts.db"),
                cli_db: None,
                export_dir: data_dir.join("search").join("export"),
                backup_dir: data_dir.join("search").join("backup"),
                // The engine's own session files are the only record of what the user wrote on device
                // (no CLI db): the search index is fed from here.
                engine_sessions: Some(cfg.files_dir.join("agent").join("sessions")),
            }),
        };
        // Z.AI / BigModel OAuth adapters over a rustls (ureq) client; env overrides come from the process environment.
        let env_map: std::collections::HashMap<String, String> = std::env::vars().collect();
        let http: Arc<dyn reev_services::oauth_providers::HttpClient> = Arc::new(reev_services::http_ureq::UreqClient::new());
        let adapters = reev_services::oauth_providers::default_adapters(&env_map, http.clone()).unwrap_or_default();
        let mut services = reev_services::rpc::Services::open(&data_dir, Cipher::from_secret(&secret), adapters);
        // gen-ui: widget state is the engine's own files, `<data>/gen-ui/state/<session>/<widget>.json`
        // (`inproc.rs` GenUiCfg.state -> FileGenUiState), and generated documents live in
        // `<data>/gen-ui/widgets`. The channel writes the same file set the engine reads, so there is
        // one writer and one reader and nothing to keep in sync. Without this the registered `gen-ui`
        // channel answers GEN_UI_STORE_NOT_CONFIGURED / GEN_UI_DOC_ROOT_NOT_CONFIGURED on device.
        let gen_ui_root = data_dir.join("gen-ui");
        services.enable_gen_ui(std::sync::Arc::new(reev_services::host_stores::EngineGenUiStateStore::open(gen_ui_root.join("state"))));
        services.enable_gen_ui_documents(gen_ui_root.join("widgets"));
        let services = Arc::new(services);
        // Credential sentinel: prove credentials.json still decrypts with this boot's secret, and leave
        // the one-shot marker when it does not. Runs before anything reads a credential, so a lost key
        // reaches the user as one sentence at launch instead of a chain of per-provider sign-outs.
        if let reev_services::credential::KeyCheck::Lost(why) = services.credentials.check_key() {
            log::warn!("credential store does not decrypt with this boot's secret: {why}");
            write_key_loss_notice(&data_dir, &why);
        }
        // Execution profile: which shell the bash tool runs. Local (the app's own shell) by
        // default; Local Debian through proot once the rootfs is extracted and the profile says so.
        // Same file names and routes as the reference (`execution-profile.json`,
        // GET/PUT /api/v1/execution-profile, POST /test).
        let exec_profile = Arc::new(reev_services::execution_profile::ExecutionProfileService::new(
            reev_services::execution_profile::ExecPaths {
                data_root: data_dir.clone(),
                files_dir: cfg.files_dir.clone(),
                native_dir: cfg.native_dir.clone(),
            },
        ));
        // First-boot rootfs: extract the archive the APK ships (Kotlin copies the asset to
        // `<files>/debian-rootfs.tar.xz`), verify it, then install the proot route. Nothing here
        // downloads anything: a fresh install works offline.
        let rootfs_boot = Arc::new(reev_supervisor::Bootstrap::new(
            reev_supervisor::BootPaths {
                files_dir: cfg.files_dir.clone(),
                cache_dir: cfg.cache_dir.clone(),
                native_dir: cfg.native_dir.clone(),
                rootfs_archive: cfg.files_dir.join(EXEC_ROOTFS_ASSET),
                rootfs_version: reev_supervisor::rootfs::ROOTFS_VERSION.to_string(),
                rootfs_sha: reev_supervisor::rootfs::ROOTFS_SHA256.to_string(),
            },
            Arc::new(reev_supervisor::extract::RustExtractor),
        ));
        let exec_boot = ExecBoot {
            boot: rootfs_boot.clone(),
            profile: exec_profile.clone(),
            workspace: workspace.clone(),
            native: cfg.native_dir.clone(),
            files: cfg.files_dir.clone(),
            cache: cfg.cache_dir.clone(),
        };
        services.oauth.set_env(env_map.clone());
        services.oauth.set_provider_logout(std::sync::Arc::new(|provider, _id| {
            log::info!(target: "REEV", "oauth: provider logout requested: {provider}");
            Ok(())
        }));
        services.oauth.set_polling(reev_services::oauth::PollingConfig { http, env: env_map });
        reev_protocol::services::vault_secrets::install_vault_secret_resolver(services.credentials.clone());
    // The idle-time host is armed HERE, before any agent or tool registry is built: the off-peak tools
    // are registered from `OffPeakHost::shared()` while the agent is built (inproc.rs), so arming after
    // that leaves the phone with no idle-time tools at all - absent rather than refused, which is the
    // defect this line exists to prevent. Arming is idempotent and never fatal, so the registry build
    // that used to do it still does, harmlessly.
    let offpeak_armed = reev_hub::offpeak_host::OffPeakHost::arm(
        services.clone(),
        &data_dir,
        Arc::new(reev_services::http_ureq::UreqClient::default()),
        std::env::vars().collect(),
    );
    // Named ordering, not an unwrap: if this is ever moved below the agent build again, the log says why
    // the tools are missing instead of leaving a bare None to be discovered on a device.
    if offpeak_armed.is_none() {
        log::warn!(target: "REEV", "REEV_OFFPEAK_ORDER idle-time host could not be armed before the agent build; off-peak tools will be absent");
    }
        let mut registry = if inproc_mode {
            let (a, eng) = match model {
                Some(m) => inproc::build_agent(&cfg.files_dir, &cfg.cache_dir, &workspace, m),
                None if mock => inproc::build_mock_agent(&cfg.files_dir, &cfg.cache_dir, &workspace),
                None => inproc::build_production_agent(&cfg.files_dir, &cfg.cache_dir, &data_dir, &workspace, services.clone()),
            }
            .map_err(e)?;
            // Subagent run rows derive "still running" from the engine that holds the child sessions,
            // and that derivation needs the engine handle. `build_registry_shared` is handed channels,
            // never the engine, so the probe is installed here: after the engine exists, before any
            // read of a run row can happen. A build that skips this leaves a crashed child on screen
            // as running, because the store then makes no claim.
            reev_hub::subagent_liveness::install(eng.clone());
            // The AskUserQuestion switch's live path: a `setting/update` over the hub reaches this engine, not
            // only the file the next boot reads. Every in-process path lands here (model-backed and production
            // builds alike), and it is the same `set_enabled` the HTTP route calls.
            {
                let e = eng.clone();
                services.set_ask_auto_resolution(std::sync::Arc::new(move |on: bool| e.auto_resolution().set_enabled(on)));
            }
            let core = a.core().clone();
            let r = reev_hub::build_registry_with_agent_shared(boot(a.clone()), core, Some(services.clone()));
            inproc_agent = Some(a);
            inproc_engine = Some(eng);
            r
        } else {
            #[cfg(feature = "node")]
            { build_registry(boot(agent.clone())) }
            #[cfg(not(feature = "node"))]
            { unreachable!("inproc_mode is always true without the node feature") }
        };

        // `access` channel: user-chosen folders (all-files access mode). Kotlin owns the permission; this owns the roots.
        registry.register(Arc::new(reev_protocol::services_backend::FnChannel::new(
            "access",
            &["status", "listRoots", "addRoot", "removeRoot", "getActiveWorkspace", "setActiveWorkspace"],
            Box::new(|c, a, _| {
                let args = a.first().cloned().unwrap_or(serde_json::Value::Null);
                user_roots::call(c, &args).map_err(reev_services::ServiceError::Project)
            }),
        )));

        // `files` channel: Files tab CRUD over workspace + files_dir + user-chosen roots.
        {
            let static_roots = vec![workspace.clone(), cfg.files_dir.clone()];
            registry.register(Arc::new(reev_protocol::services_backend::FnChannel::new(
                "files",
                files_channel::COMMANDS,
                Box::new(move |c, a, _| {
                    let args = a.first().cloned().unwrap_or(serde_json::Value::Null);
                    files_channel::call(c, &args, &static_roots).map_err(reev_services::ServiceError::Project)
                }),
            )));
        }

        // `execution-profile` channel: which shell the bash tool runs, and what the execution layer
        // is doing. The settings section reads it here; `/api/v1/execution-profile` on the hub port
        // serves the same service for the reference's web UI, so the two cannot disagree.
        {
            let svc = exec_profile.clone();
            registry.register(Arc::new(reev_protocol::services_backend::FnChannel::new(
                "execution-profile",
                &["get", "save", "test"],
                Box::new(move |c, a, _| svc.dispatch(c, a)),
            )));
        }

        registry.register(Arc::new(mcp_status::McpStatusSvc(mcp_status::McpStatus::new(&cfg.files_dir))));

        // ext d22: the extensions registry tracks CLI runtime restarts + its slash-command catalog.
        // Bump the generation on every (re)spawn (initial start and crash recovery alike) and once now,
        // so clients can invalidate cached command catalogs. host/agent-runtime/* is registered by register_all.
        #[cfg(feature = "node")]
        {
            let r = registry.clone();
            sup.set_on_restart(std::sync::Arc::new(move || {
                let _ = r.dispatch("host/agent-runtime/notifyRestarted", serde_json::json!({}));
            }));
        }
        let _ = registry.dispatch("host/agent-runtime/notifyRestarted", serde_json::json!({}));
        if inproc_mode {
            // The in-process engine advertises no runtime slash commands of its own (slash commands are resolved
            // host-side by the extensions registry), so its catalog is explicitly empty rather than unset.
            let _ = registry.dispatch("host/agent-runtime/setCommandCatalog", serde_json::json!({"commands": []}));
        }

        let (ready_tx, ready_rx) = mpsc::channel::<Result<u16, String>>();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let reg2 = registry.clone();
        let tok = token.clone();
        let roots = vec![workspace.clone()];
        let idx_base = data_dir.clone();
        let http_base = data_dir.clone();
        let devices = reev_hub::device_store(&data_dir);
        let seqlog_dir = data_dir.join("seqlog");
        let spill_dir = data_dir.join("rows-spill");
        let static_port = cfg.static_port;
        // Web UI to serve on the hub port (`GET /` -> index.html). The device build stages it under the app's
        // files dir; an explicit config or env path wins so the build can move it.
        let web_static_root = cfg
            .web_root
            .clone()
            .or_else(|| std::env::var("REEV_WEB_STATIC_ROOT").ok().filter(|v| !v.trim().is_empty()).map(std::path::PathBuf::from))
            .or_else(|| std::env::var("ZCODE_WEB_STATIC_ROOT").ok().filter(|v| !v.trim().is_empty()).map(std::path::PathBuf::from))
            .or_else(|| std::env::var("REEV_WEB_ROOT").ok().filter(|v| !v.trim().is_empty()).map(std::path::PathBuf::from))
            .or_else(|| {
                [cfg.files_dir.join("node-assets").join("web"), cfg.files_dir.join("web")]
                    .into_iter()
                    .find(|p| p.join("index.html").is_file())
            });
        // `<files>/agent/settings.json`: the file the in-process engine reads permissionTimeoutSeconds and hooks
        // from (inproc.rs:126 / :868). Resolved here, before the hub thread takes its captures, so the hub's HTTP
        // options can carry it without moving `files_dir` out from under the endpoint write below.
        let agent_settings_file = cfg.files_dir.join("agent").join("settings.json");
        // `<files>/.zcode/AGENTS.md`: the user-level instruction file every session's system prompt already
        // reads (instr_glue.rs -> reev_extensions::instructions::load_order puts `<storage>/AGENTS.md` first), so
        // the Personalization editor and the engine cannot disagree about which file holds the person's standing
        // instructions. Resolved here for the same reason as the settings file: before the hub thread captures.
        let user_instructions_file = cfg.files_dir.join(".zcode").join("AGENTS.md");
        // The recorder the engine writes through and the hub answers `turnChanges` from are one
        // instance (ChangeRecorder::shared keys one per sessions root). Two would mean the reader holds
        // none of the writer's turns and answers "not observed" for work that happened.
        let sessions_root = cfg.files_dir.join("agent").join("sessions");
        // The hub's HTTP layer needs the engine handle for the question switch: the route writes the file and then
        // tells the running registry, so a change reaches a live engine instead of waiting for the next start.
        let http_engine = inproc_engine.clone();
        // The derived stores' only bound-enforcer: the FTS WAL fold, the snapshot prune and the materialized
        // attachment sweep. Every one of them had a bound and, in production, no caller at all, so none of them
        // ever ran on a device. Started before the hub thread so the first pass lands at boot rather than ten
        // minutes in; the loop keeps its own tick after that.
        match reev_hub::maintenance::start(
            reev_hub::maintenance::MaintenancePaths::for_device(&files_root, &data_dir),
            reev_hub::maintenance::MAINTENANCE_INTERVAL,
            Some(Arc::new(|r: &reev_hub::maintenance::MaintenanceReport| {
                log::info!(target: "REEV", "REEV_MAINTENANCE {r:?}");
            })),
        ) {
            Ok(_) => log::info!(target: "REEV", "REEV_MAINTENANCE started"),
            Err(e) => log::warn!(target: "REEV", "REEV_MAINTENANCE unavailable: {e}"),
        }
        // Which writer grows the storage, answered by the app rather than by a person watching Android
        // settings: every writer root is sized on a short interval, the deltas are published to
        // `<files>/disk-growth.json`, and every window that moved leaves one logcat line. The loop only
        // stats, its walks are bounded, and it publishes what a sample cost, so the instrument cannot
        // itself become the growth it is measuring.
        match reev_hub::growth::start(
            reev_hub::growth::GrowthPaths::for_device(&files_root, &cfg.cache_dir),
            reev_hub::growth::GROWTH_SAMPLE_INTERVAL,
            Some(Arc::new(|s: &reev_hub::growth::GrowthSnapshot| {
                if s.burst_rate_bps >= reev_hub::growth::GROWTH_BURST_BPS {
                    log::warn!(target: "REEV", "REEV_DISK_GROWTH burst writer={} rate_bps={} window_ms={}",
                        s.burst.as_deref().unwrap_or("-"), s.burst_rate_bps, s.window_ms);
                }
                log::info!(target: "REEV", "REEV_DISK_GROWTH {}", s.one_line());
            })),
        ) {
            Ok(_) => log::info!(target: "REEV", "REEV_DISK_GROWTH started"),
            Err(e) => log::warn!(target: "REEV", "REEV_DISK_GROWTH unavailable: {e}"),
        }
        let thread = std::thread::Builder::new()
            .name("reev-hub".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
                    Ok(r) => r,
                    Err(x) => {
                        let _ = ready_tx.send(Err(x.to_string()));
                        return;
                    }
                };
                rt.block_on(async {
                    let (l, addr) = match bind_preferred(static_port).await {
                        Ok(v) => v,
                        Err(x) => {
                            let _ = ready_tx.send(Err(x.to_string()));
                            return;
                        }
                    };
                    let server = ServerConfig {
                        token: Arc::new(tok),
                        allowed_origins: vec![
                            "https://reev.local".into(),
                            format!("http://127.0.0.1:{}", addr.port()),
                        ],
                        allow_missing_origin: true,
                        allowed_hosts: vec![
                            format!("127.0.0.1:{}", addr.port()),
                            format!("localhost:{}", addr.port()),
                        ],
                        host_caps: HelloMessage::mobile_default_capabilities(),
                        // F10: on by default if the bind is ever moved off loopback
                        auth_rate: reev_protocol::auth_rate::AuthRateLimiter::for_bind(&addr).map(std::sync::Arc::new),
                    };
                    let mut hc = HubConfig::new(server);
                    // The data roots the hub reads but does not own: the session store, the snapshot store and the
                    // attachment copies. One object, shared with the maintenance pass, so the sessions index and
                    // the sweeps cannot disagree about where a session's files live.
                    hc.paths = Some(std::sync::Arc::new(reev_protocol::hub::HubPaths::new(
                        files_root.join("agent").join("sessions"),
                        files_root.join("snapshots"),
                        files_root.join("attachments"),
                    )));
                    // Connection lifecycle to logcat: the hub emits conn_open/conn_close/keepalive_timeout/
                    // handler_panic/conn_force_closed events, but nothing on device subscribed them, so a
                    // dropping websocket left no trace. One line per event is the recycle evidence.
                    hc.on_event = Some(std::sync::Arc::new(|v: serde_json::Value| {
                        let ev = v.get("ev").and_then(|e| e.as_str()).unwrap_or("");
                        if matches!(ev, "conn_open" | "conn_close" | "conn_force_closed" | "keepalive_timeout" | "handler_panic" | "refused") {
                            log::info!(target: "REEV", "REEV_WS {v}");
                        }
                    }));
                    hc.services = reg2;
                    hc.devices = Some(devices);
                    hc.log_dir = Some(seqlog_dir);
                    // approval-needed / run-finished -> Kotlin (ReevNative.setNotifier) for a backgrounded app
                    hc.notifier = Some(std::sync::Arc::new(|n: serde_json::Value| crate::notify_bridge::global().emit(&n)));
                    hc.publisher.spill_dir = Some(spill_dir);
                    let mut http_roots = vec![http_base.join(".zcode").join("workspace"), http_base.join(".zcode")];
                    http_roots.extend(roots.iter().cloned());
                    if let Ok(h) = std::env::var("REEV_EXEC_HOME") {
                        if !h.trim().is_empty() {
                            http_roots.push(std::path::PathBuf::from(h.trim()));
                        }
                    }
                    let mut http_opts = reev_protocol::http_routes::HttpOptions { roots: http_roots, cache_dir: Some(http_base.join(".zcode")), allow_private_hosts: false, oauth_callback: None, dyn_roots: None, pressure: None, api: None, settings_file: Some(agent_settings_file), user_instructions_file: Some(user_instructions_file), ..Default::default() };
                    // Device pressure (onTrimMemory / thermal): release what the hub itself holds and nothing
                    // that is still running. Finished background jobs are pure cache once they exit - their
                    // rings are up to 1 MiB each - so under pressure the older ones go first and at the
                    // critical/severe levels all of them do. Running jobs, terminal PTYs and in-flight turns
                    // are deliberately untouched: killing live work on a pressure signal is data loss, and we
                    // have no idleness signal to tell a silent long build from an idle shell.
                    http_opts.pressure = Some(std::sync::Arc::new(|level: &str| {
                        let age = match level {
                            "running_critical" | "thermal_severe" => std::time::Duration::ZERO,
                            _ => std::time::Duration::from_secs(600),
                        };
                        reev_agent_tools::bash::Jobs::shared().reclaim_finished(age)
                    }));
                    http_opts.oauth_callback = Some(Arc::new(|params: std::collections::HashMap<String, String>| {
                        reev_agent_tools::mcp_oauth_flow::global()
                            .complete(&params)
                            .map(|_| "Authorization complete.".to_string())
                    }));
                    http_opts.dyn_roots = Some(user_roots::source());
                    if let Some(eng) = http_engine.as_ref() {
                        let e = eng.clone();
                        http_opts.ask_auto_resolution =
                            Some(std::sync::Arc::new(move |on: bool| e.auto_resolution().set_enabled(on)));
                    }
                    // Staged web UI served on the hub port (`index.html` + assets). Unset: no static serving, as before.
                    http_opts.static_root = web_static_root.clone();
                    // JSON POST/PUT routes the TS UI calls: model-provider fetch/test, db-profile.
                    http_opts.api = Some(http_api::api_handler(services.clone(), exec_profile.clone()));
                    hc.http = Some(http_opts);
                    hc.allowed_roots = roots;
                    hc.dyn_allowed_roots = Some(user_roots::source());
                    hc.index_provider = Some(Arc::new(move |ws: &str| stored_summaries(&idx_base, ws)));
                    // Session writes now poke the search index (debounced); the read path also feeds it,
                    // so this is the push half, not the only trigger.
                    hc.on_session_write = Some(reev_hub::search::sync_hook());
                    // A relaunched app opens saved sessions with their history: rows are rebuilt from the engine's persisted events.
                    hc.provider = reev_hub::seed::engine_seed_provider(hc.services.clone());
                    {
                        let root = sessions_root.clone();
                        hc.turn_changes = Some(Arc::new(move |sid: &str, turn: Option<&str>| {
                            reev_agent_tools::change_log::ChangeRecorder::shared(&root)
                                .turn_changes_payload(sid, turn)
                                .map_err(|e| ("fault.turnChanges.encode".to_string(), e))
                        }));
                    }
                    // `v4/conversation/fileRewindPreview`: the row's own turn, forwarded to the engine's
                    // read-only preview (`session/previewFileRewind`). The callback reads the turn id the
                    // row already carries and can reach no restore, so a preview cannot become an apply.
                    hc.file_rewind_preview = Some(reev_hub::rewind::preview_callback(hc.services.clone()));
                    // `actions.canRewindFiles` on a turn header: true only when the snapshot store opened
                    // at boot, which is the one fact that decides whether a rewind can happen at all.
                    hc.can_rewind_files = Some(std::sync::Arc::new(reev_hub::rewind::rewinder_available));
                    let hc = hc.with_engine_executor();
                    let hub = Hub::new(hc);
                    reev_hub::share_svc::bind_hub(&hub);
                    let _ = ready_tx.send(Ok(addr.port()));
                    // Boot work after the listener is up, so the UI is served while 450 MB unpacks.
                    // `ensure` is idempotent: on every later start it is one marker check.
                    exec_boot.boot.spawn_after_listen();
                    {
                        let b = exec_boot.clone();
                        let _ = std::thread::Builder::new().name("reev-exec-route".into()).spawn(move || b.install_route());
                    }
                    tokio::select! {
                        _ = hub.serve(l) => { log::warn!(target: "REEV", "REEV_HUB_SERVE ended: listener loop returned (all sockets now refuse)"); }
                        _ = tokio::task::spawn_blocking(move || { let _ = stop_rx.recv(); }) => { log::info!(target: "REEV", "REEV_HUB_SERVE ended: stop requested"); }
                    }
                });
                rt.shutdown_background();
            })
            .map_err(|x| x.to_string())?;
        let port = ready_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|x| x.to_string())??;
        // Optional direct-TLS front for LAN/remote clients: off unless REEV_DIRECT_TLS_BIND=<ip:port> is set.
        if let Some(bind) = std::env::var("REEV_DIRECT_TLS_BIND").ok().and_then(|v| v.trim().parse::<std::net::SocketAddr>().ok()) {
            let names: Vec<String> = std::env::var("REEV_DIRECT_TLS_NAMES")
                .map(|v| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
                .unwrap_or_default();
            let names = if names.is_empty() { vec!["localhost".to_string()] } else { names };
            let upstream = std::net::SocketAddr::from(([127, 0, 0, 1], port));
            let store = reev_hub::device_store(&data_dir);
            match reev_services::tls_front::start_direct_tls(&data_dir.join("tls"), &names, bind, upstream, &store) {
                Ok(a) => eprintln!("reev: direct TLS listening on {a}"),
                Err(e) => eprintln!("reev: direct TLS disabled: {e}"),
            }
        }
        #[cfg(feature = "node")]
        if cfg.start_node && !inproc_mode {
            sup.start();
        }
        match write_endpoint(&cfg.files_dir, port, &token) {
            Ok(()) => log::info!("REEV_HUB_START endpoint written port={}", port),
            Err(x) => log::warn!("REEV_HUB_START endpoint write failed: {x}"),
        }
        Ok(Self {
            info: StartInfo { port, token },
            registry,
            #[cfg(feature = "node")]
            supervisor: Some(sup),
            #[cfg(feature = "node")]
            agent: if inproc_mode { None } else { Some(agent) },
            inproc: inproc_agent,
            engine: inproc_engine,
            mock,
            files_dir: cfg.files_dir.clone(),
            start_ms: t_start.elapsed().as_millis() as u64,
            shutdown: Some(stop_tx),
            thread: Some(thread),
        })
    }

    /// Real WebSocket client against this runtime's own port (see `selftest`).
    pub fn selftest(&self) -> String {
        selftest::run(self.info.port, &self.info.token, self.engine.clone(), self.mock, &self.files_dir, self.start_ms)
    }

    pub fn registry(&self) -> &ServiceRegistry {
        &self.registry
    }

    pub fn stop(&mut self) {
        #[cfg(feature = "node")]
        if let Some(a) = self.agent.take() {
            a.shutdown();
        }
        if let Some(a) = self.inproc.take() {
            a.shutdown();
        }
        #[cfg(feature = "node")]
        if let Some(s) = self.supervisor.take() {
            s.stop();
        }
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(t) = self.thread.take() {
            // onDestroy runs on the main thread, so this join must not be able to outlive the app's
            // own shutdown: a change in the hub thread (or in what it waits on) would otherwise turn
            // into an app that will not close, with nothing in the log to say which thread was stuck.
            if !join_bounded(t, HUB_JOIN_LIMIT) {
                log::warn!(
                    target: "REEV",
                    "hub thread did not finish within {HUB_JOIN_LIMIT:?} of the shutdown signal; leaving it detached"
                );
            }
        }
        remove_endpoint_if_ours(&self.files_dir, &self.info.token);
    }
}

impl Drop for HubRuntime {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Stored sessions of one workspace from the CLI session store (read-only), as sessions-index
/// summaries. `None` when the store does not exist yet; an empty list for a known-empty workspace.
/// Sidebar seed: the engine's own persisted sessions (`files_dir/agent/sessions`, what the device actually writes)
/// merged with the legacy CLI sqlite store (empty on device unless a Node-era store was migrated).
fn stored_summaries(base: &std::path::Path, ws: &str) -> Option<Vec<reev_index::SessionSummary>> {
    let mut out = legacy_stored_summaries(base, ws).unwrap_or_default();
    for s in engine_summaries(base, ws) {
        if !out.iter().any(|o| o.session_id == s.session_id) {
            out.push(s);
        }
    }
    Some(out)
}

fn engine_summaries(base: &std::path::Path, ws: &str) -> Vec<reev_index::SessionSummary> {
    use reev_agent_core::SessionStore;
    use reev_index::{SessionPhase, SessionSummary, TitleSource};
    let dir = base.join("agent").join("sessions");
    if !dir.is_dir() {
        return vec![];
    }
    let Ok(store) = reev_agent_core::FileStore::new(&dir) else { return vec![] };
    store
        .list()
        .unwrap_or_default()
        .into_iter()
        // A workflow actor is not a conversation anyone opens; a child run is, nested under its parent, so it
        // keeps its row here the same way the live index keeps it (hub.rs index_sync_locked).
        .filter(|m| !m.workflow_actor)
        .filter(|m| m.turn_count > 0 || m.message_count > 0)
        .filter(|m| {
            let key = m.workspace.as_ref().and_then(|w| w["workspaceKey"].as_str().or_else(|| w["workspacePath"].as_str())).unwrap_or(m.cwd.as_str());
            key == ws
        })
        .map(|m| SessionSummary {
            session_id: m.session_id.clone(),
            workspace_id: ws.to_string(),
            parent_session_id: m.parent_session_id.clone(),
            title: m.title.clone(),
            title_source: Some(TitleSource::Default),
            last_outcome: None,
            phase: if m.turn_count > 0 { SessionPhase::CompletedSuccess } else { SessionPhase::Draft },
            session_ended: false,
            has_background_work: false,
            workflow_activity: None,
            pending_interaction: None,
            pending_interaction_summary: None,
            goal_status: None,
            change_summary: store
                .change_summary(&m.session_id)
                .and_then(|c| serde_json::to_value(&c).ok())
                .and_then(|v| serde_json::from_value(v).ok()),
            last_activity_at: (m.updated_at as i64).into(),
            last_assistant_preview: None,
            created_at: (m.created_at as i64).into(),
            pinned: m.pinned,
            archived: m.archived,
            // Derived from the store root this function already opened; the session id is the only other input.
            session_file_path: Some(dir.join(&m.session_id).join("messages.jsonl").to_string_lossy().into_owned()),
            event_log_path: Some(dir.join(&m.session_id).join("events.jsonl").to_string_lossy().into_owned()),
        })
        .collect()
}

fn legacy_stored_summaries(base: &std::path::Path, ws: &str) -> Option<Vec<reev_index::SessionSummary>> {
    use reev_index::{SessionPhase, SessionSummary, TitleSource, LastOutcome};
    let paths = reev_data::db::DataPaths { data_base: base.to_path_buf() };
    let db_path = paths.cli_store();
    if !db_path.exists() {
        return Some(vec![]);
    }
    let conn = reev_data::db::open_cli_store_read_only(&db_path).ok()?;
    let rows = reev_data::clistore::list_sessions(
        &conn,
        &reev_data::clistore::ListSessionsInput { workspace_id: Some(Some(ws.to_string())), ..Default::default() },
    )
    .ok()?;
    Some(
        rows.iter()
            .filter_map(|r| {
                let outcome = match r["lastOutcome"].as_str() {
                    Some("completed") | Some("success") => Some(LastOutcome::Completed),
                    Some("error") => Some(LastOutcome::Error),
                    Some("interrupted") => Some(LastOutcome::Interrupted),
                    _ => None,
                };
                Some(SessionSummary {
                    session_id: r["id"].as_str()?.to_string(),
                    workspace_id: ws.to_string(),
                    parent_session_id: r["parentID"].as_str().map(str::to_string),
                    title: r["title"].as_str().unwrap_or("").to_string(),
                    title_source: Some(match r["titleSource"].as_str() {
                        Some("custom") => TitleSource::Custom,
                        Some("generated") => TitleSource::Generated,
                        _ => TitleSource::Default,
                    }),
                    last_outcome: outcome,
                    phase: match outcome {
                        Some(LastOutcome::Completed) => SessionPhase::CompletedSuccess,
                        Some(LastOutcome::Interrupted) => SessionPhase::CompletedInterrupted,
                        Some(LastOutcome::Error) => SessionPhase::Error,
                        None => SessionPhase::Draft,
                    },
                    session_ended: false,
                    has_background_work: false,
                    workflow_activity: None,
                    pending_interaction: None,
                    pending_interaction_summary: None,
                    goal_status: None,
                    // A migrated CLI session has no recorder file; its totals live in the CLI store's own
                    // summary columns, which this path does not read.
                    change_summary: None,
                    last_activity_at: r["time"]["updated"].as_i64()?.into(),
                    last_assistant_preview: None,
                    created_at: r["time"]["created"].as_i64()?.into(),
                    pinned: false,
                    archived: false,
                    // A migrated CLI session's files live in the CLI's own home, which this path does not open, so
                    // it reports no paths rather than pointing at a directory it has not looked in.
                    session_file_path: None,
                    event_log_path: None,
                })
            })
            .collect(),
    )
}

#[cfg(test)]
#[cfg(test)]
mod toolset_coverage;

mod sidebar_seed_tests {
    use super::*;
    #[test]
    fn engine_sessions_seed_the_sidebar_after_restart() {
        let d = tempfile::tempdir().unwrap();
        let (_a, eng) = inproc::build_mock_agent(d.path(), d.path(), d.path()).unwrap();
        let ws = d.path().join("proj");
        std::fs::create_dir_all(&ws).unwrap();
        let wsp = ws.to_string_lossy().to_string();
        let id = eng.handle("session/create", serde_json::json!({"workspacePath": wsp, "cwd": wsp})).unwrap()["sessionId"].as_str().unwrap().to_string();
        // No messages yet: an empty draft, hidden from the sidebar (overlay 82).
        assert!(!stored_summaries(d.path(), &wsp).unwrap().iter().any(|s| s.session_id == id));
        // One real turn makes it a sidebar session that survives restart.
        eng.handle("session/send", serde_json::json!({"sessionId": id, "text": "hi"})).unwrap();
        assert!(eng.wait_idle(&id, std::time::Duration::from_secs(5)));
        drop(eng);
        let got = stored_summaries(d.path(), &wsp).unwrap();
        assert!(got.iter().any(|s| s.session_id == id), "{} summaries", got.len());
        assert!(stored_summaries(d.path(), "/elsewhere").unwrap().is_empty());
    }
}

#[cfg(test)]
mod endpoint_tests {
    use super::*;

    #[test]
    fn endpoint_file_is_written_read_back_and_removed_only_for_its_owner() {
        let d = std::env::temp_dir().join(format!("reev-endpoint-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        write_endpoint(&d, 4141, "tok-a").unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(endpoint_file(&d)).unwrap()).unwrap();
        assert_eq!(v["port"], 4141);
        assert_eq!(v["token"], "tok-a");
        assert_eq!(v["pid"], std::process::id());
        assert!(v["started_at"].as_u64().unwrap() > 0);
        // a second start overwrites: the file is always the CURRENT endpoint
        write_endpoint(&d, 4242, "tok-b").unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(endpoint_file(&d)).unwrap()).unwrap();
        assert_eq!((v["port"].as_u64().unwrap(), v["token"].as_str().unwrap()), (4242, "tok-b"));
        // the older runtime's stop does not delete the newer one's file
        remove_endpoint_if_ours(&d, "tok-a");
        assert!(endpoint_file(&d).is_file());
        remove_endpoint_if_ours(&d, "tok-b");
        assert!(!endpoint_file(&d).exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// The bundled-skills path end to end: APK assets -> seeded device dir -> the engine's skills probe.
#[cfg(test)]
mod bundled_skills_tests {
    use std::fs;

    /// The APK ships `assets/builtin_skills`; on device the shell or the Kotlin extractor puts it at
    /// `<files>/assets/builtin_skills`, `seed_builtin_skills` copies it to
    /// `<files>/.zcode/assets/builtin_skills`, and `skills_live` must then see it from a root that has
    /// nothing else in it. This is the regression that would otherwise be silent: the app removes Node,
    /// the bundle stops being staged, and no skill is listed on a fresh install.
    #[test]
    fn a_fresh_device_root_seeds_and_lists_the_bundled_skills() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let src = files.join("assets").join("builtin_skills");
        fs::create_dir_all(src.join("pdf")).unwrap();
        fs::write(src.join("pdf").join("SKILL.md"), "---\nname: pdf\ndescription: PDFs\n---\nbody").unwrap();
        fs::create_dir_all(src.join("pptx")).unwrap();
        fs::write(src.join("pptx").join("SKILL.md"), "---\nname: pptx\ndescription: Decks\n---\nbody").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"pdf"},{"id":"pptx"}]}"#).unwrap();

        crate::HubRuntime::seed_builtin_skills(&files);

        let seeded = files.join(".zcode").join("assets").join("builtin_skills");
        assert!(seeded.join("index.json").is_file(), "index.json must land in the seeded dir");
        assert!(seeded.join("pdf").join("SKILL.md").is_file(), "skill bodies must land in the seeded dir");
        let ws = files.join("workspace");
        fs::create_dir_all(&ws).unwrap();
        let names = crate::skills_glue::skills_live(&files, ws.to_string_lossy().as_ref());
        // contains, not equals: an ambient REEV_BUILTIN_SKILLS_BUNDLE adds the real catalog to this root
        assert!(names.contains(&"pdf".to_string()), "seeded skill not visible: {names:?}");
        assert!(names.contains(&"pptx".to_string()), "seeded skill not visible: {names:?}");
    }

    /// Seeding twice with the same index is a no-op (the second pass reports "current" and does not
    /// re-copy), and a changed index re-copies - the bundle is replaceable without wiping user state.
    #[test]
    fn reseeding_is_idempotent_and_picks_up_a_new_bundle() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let src = files.join("assets").join("builtin_skills");
        fs::create_dir_all(src.join("pdf")).unwrap();
        fs::write(src.join("pdf").join("SKILL.md"), "---\nname: pdf\n---\nbody").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"pdf"}]}"#).unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        let dest = files.join(".zcode").join("assets").join("builtin_skills");
        // a marker the second, unchanged pass must not disturb
        fs::write(dest.join("marker"), "x").unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        assert!(dest.join("marker").is_file(), "an unchanged bundle must not be re-copied");
        // a new bundle version does re-copy
        fs::create_dir_all(src.join("xlsx")).unwrap();
        fs::write(src.join("xlsx").join("SKILL.md"), "---\nname: xlsx\n---\nbody").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"pdf"},{"id":"xlsx"}]}"#).unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        assert!(dest.join("xlsx").join("SKILL.md").is_file(), "a changed index must re-copy the bundle");
    }

    /// First install stays on the start path on purpose: the hub is not serving yet, so the copy
    /// cannot delay anyone, and going off-thread would let a reader find an empty skills dir.
    #[test]
    fn a_first_install_seeds_before_start_returns() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let src = files.join("assets").join("builtin_skills");
        fs::create_dir_all(src.join("pdf")).unwrap();
        fs::write(src.join("pdf").join("SKILL.md"), "---\nname: pdf\n---\nbody").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"pdf"}]}"#).unwrap();
        let outcome = crate::HubRuntime::seed_builtin_skills_on_start(&files);
        assert_eq!(outcome, crate::SeedOnStart::Copied, "first install must not go off-thread");
        let dest = files.join(".zcode").join("assets").join("builtin_skills");
        assert!(dest.join("index.json").is_file(), "the tree must be complete when start returns");
        assert!(dest.join("pdf").join("SKILL.md").is_file());
    }

    /// The copy an app update triggers runs on its own thread - that is the whole point of the split -
    /// and the tree that lands is complete, with no staging or previous tree left behind.
    #[test]
    fn an_update_seeds_off_the_start_path_and_publishes_a_complete_tree() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let src = files.join("assets").join("builtin_skills");
        fs::create_dir_all(src.join("pdf")).unwrap();
        fs::write(src.join("pdf").join("SKILL.md"), "---\nname: pdf\n---\nv1").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"pdf"}]}"#).unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        let dest = files.join(".zcode").join("assets").join("builtin_skills");
        assert!(dest.join("index.json").is_file());

        // the next app version ships a bigger bundle
        fs::create_dir_all(src.join("xlsx")).unwrap();
        fs::write(src.join("xlsx").join("SKILL.md"), "---\nname: xlsx\n---\nv2").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"pdf"},{"id":"xlsx"}]}"#).unwrap();
        let outcome = crate::HubRuntime::seed_builtin_skills_on_start(&files);
        assert_eq!(outcome, crate::SeedOnStart::Deferred, "an update must not copy on the start path");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let idx = fs::read_to_string(dest.join("index.json")).unwrap_or_default();
            if idx.contains("xlsx") {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the background seed never published: {idx}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(dest.join("xlsx").join("SKILL.md").is_file(), "the new skill must land with the new index");
        assert!(!files.join(".zcode/assets/.builtin_skills.staging").exists(), "no staging tree may be left behind");
        assert!(!files.join(".zcode/assets/.builtin_skills.old").exists(), "no previous tree may be left behind");
        let ws = files.join("workspace");
        fs::create_dir_all(&ws).unwrap();
        let names = crate::skills_glue::skills_live(&files, ws.to_string_lossy().as_ref());
        assert!(names.contains(&"xlsx".to_string()), "seeded skill not visible: {names:?}");
    }

    /// A reader that asks while an update is being published sees the previous complete bundle or the
    /// new one: any index.json it can open names skills whose bodies are already on disk.
    #[test]
    fn a_reader_never_sees_a_half_seeded_tree() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let src = files.join("assets").join("builtin_skills");
        fs::create_dir_all(src.join("s0")).unwrap();
        fs::write(src.join("s0").join("SKILL.md"), "v0").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"s0"}]}"#).unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        let dest = files.join(".zcode").join("assets").join("builtin_skills");

        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        let d2 = dest.clone();
        let reader = std::thread::spawn(move || {
            let mut reads = 0usize;
            while !s2.load(Ordering::Relaxed) {
                let Ok(bytes) = fs::read(d2.join("index.json")) else { continue };
                let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else { continue };
                for e in v["skills"].as_array().cloned().unwrap_or_default() {
                    let id = e["id"].as_str().unwrap_or("");
                    assert!(
                        d2.join(id).join("SKILL.md").is_file(),
                        "reader saw {id} in index.json with no body on disk"
                    );
                }
                reads += 1;
            }
            reads
        });
        for i in 1..=5 {
            let id = format!("s{i}");
            fs::create_dir_all(src.join(&id)).unwrap();
            fs::write(src.join(&id).join("SKILL.md"), format!("v{i}")).unwrap();
            let mut ids: Vec<String> = (0..=i).map(|n| format!("{{\"id\":\"s{n}\"}}")).collect();
            ids.dedup();
            fs::write(src.join("index.json"), format!("{{\"skills\":[{}]}}", ids.join(","))).unwrap();
            crate::HubRuntime::seed_builtin_skills(&files);
        }
        stop.store(true, Ordering::Relaxed);
        let reads = reader.join().unwrap();
        assert!(reads > 0, "the reader never observed a complete bundle");
    }

    /// The property the staged swap used to provide, restated in the new order: a publish killed after the
    /// bodies are copied and before the index swap leaves the old index readable with every body it names
    /// still on disk. Nothing the readable index refers to may disappear.
    #[test]
    fn a_publish_killed_before_the_index_swap_leaves_the_old_bundle_readable() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let src = files.join("assets").join("builtin_skills");
        fs::create_dir_all(src.join("s0")).unwrap();
        fs::write(src.join("s0").join("SKILL.md"), "v0").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"s0"}]}"#).unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        let dest = crate::HubRuntime::bundle_dest(&files);
        // A newer bundle in the source: bodies published, index swap never reached.
        fs::create_dir_all(src.join("s1")).unwrap();
        fs::write(src.join("s1").join("SKILL.md"), "v1").unwrap();
        fs::write(src.join("index.json"), r#"{"skills":[{"id":"s0"},{"id":"s1"}]}"#).unwrap();
        let kept = crate::HubRuntime::publish_bodies(&src, &dest).unwrap();
        assert!(kept.contains("s0") && kept.contains("s1"), "the publish reports what it put there: {kept:?}");
        let idx: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(dest.join("index.json")).unwrap()).unwrap();
        let named = idx["skills"].as_array().unwrap();
        assert_eq!(named.len(), 1, "the index was not swapped: {idx}");
        for e in named {
            let id = e["id"].as_str().unwrap();
            assert!(dest.join(id).join("SKILL.md").is_file(), "the readable index names {id} with no body");
        }
    }

    /// A publish killed between its two renames leaves the previous tree at `.builtin_skills.old` with
    /// no dest. The next start must put it back instead of reading as "never seeded".
    #[test]
    fn a_publish_killed_between_its_renames_is_recovered() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let assets = files.join(".zcode").join("assets");
        let old = assets.join(".builtin_skills.old");
        fs::create_dir_all(old.join("pdf")).unwrap();
        fs::write(old.join("pdf").join("SKILL.md"), "body").unwrap();
        fs::write(old.join("index.json"), r#"{"skills":[{"id":"pdf"}]}"#).unwrap();
        crate::HubRuntime::seed_builtin_skills(&files);
        let dest = assets.join("builtin_skills");
        assert!(dest.join("index.json").is_file(), "the previous tree must be restored, not lost");
        assert!(dest.join("pdf").join("SKILL.md").is_file());
        assert!(!old.exists(), "the recovered tree must not also stay behind");
    }
}

#[cfg(test)]
mod spill_prune_tests {
    use std::fs;

    /// A spill directory is reclaimed when its session is gone and kept when it is not; a plain file
    /// in the same root is not ours to delete.
    #[test]
    fn orphan_spill_dirs_are_reclaimed_and_live_ones_kept() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        let live = files.join("agent").join("sessions").join("sess_live");
        fs::create_dir_all(&live).unwrap();
        let root = files.join("rows-spill");
        let live_dir = root.join(reev_protocol::publisher::spill_dir_name("sess_live"));
        fs::create_dir_all(&live_dir).unwrap();
        fs::write(live_dir.join("rows-spill.jsonl"), "{\"rowId\":1}\n").unwrap();
        let dead_dir = root.join(reev_protocol::publisher::spill_dir_name("sess_deleted"));
        fs::create_dir_all(&dead_dir).unwrap();
        fs::write(dead_dir.join("rows-spill.jsonl"), "{\"rowId\":2}\n").unwrap();
        // a directory named under the old scheme (sanitized id, no hash) is reclaimed too
        fs::create_dir_all(root.join("sess_old_scheme")).unwrap();
        fs::write(root.join("notes.txt"), "not ours").unwrap();
        let (kept, removed) = crate::HubRuntime::prune_orphan_spills(&files);
        assert_eq!((kept, removed), (1, 2));
        assert!(live_dir.join("rows-spill.jsonl").is_file(), "a live session keeps its spilled rows");
        assert!(!dead_dir.exists(), "the deleted session's spill dir must be gone");
        assert!(!root.join("sess_old_scheme").exists(), "an old-scheme directory is reclaimed, not migrated");
        assert!(root.join("notes.txt").is_file(), "a file this code did not create must survive");
    }

    /// A sanitized-id collision keeps rows: the directory is kept when ANY live session sanitizes to
    /// that name, because dropping the wrong session's history is the worse error.
    #[test]
    fn a_sanitized_collision_keeps_the_directory() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        // "s:a" and "s.a" sanitize to the same readable prefix; the hash keeps the two directories
        // distinct, and the live one is kept because its name is the one the publisher would use
        fs::create_dir_all(files.join("agent").join("sessions").join("s:a")).unwrap();
        let root = files.join("rows-spill");
        let live = root.join(reev_protocol::publisher::spill_dir_name("s:a"));
        let other = root.join(reev_protocol::publisher::spill_dir_name("s.a"));
        assert_ne!(live, other, "a sanitized collision must not share a directory");
        assert!(live.file_name().unwrap().to_string_lossy().starts_with("s_a-"));
        fs::create_dir_all(&live).unwrap();
        fs::create_dir_all(&other).unwrap();
        let (kept, removed) = crate::HubRuntime::prune_orphan_spills(&files);
        assert_eq!((kept, removed), (1, 1));
        assert!(live.is_dir() && !other.exists());
    }
}

/// Where Kotlin puts the shipped rootfs archive inside `filesDir`.
pub const EXEC_ROOTFS_ASSET: &str = "debian-rootfs.tar.xz";

/// Everything the boot thread needs to turn a profile into a working shell. Cloned into the
/// listener task so no `cfg` field has to be captured piecemeal.
#[derive(Clone)]
struct ExecBoot {
    boot: Arc<reev_supervisor::Bootstrap>,
    profile: Arc<reev_services::execution_profile::ExecutionProfileService>,
    workspace: PathBuf,
    native: PathBuf,
    files: PathBuf,
    cache: PathBuf,
}

impl ExecBoot {
    /// Wait for the rootfs, probe the Debian guest, and install the proot route when the profile
    /// selects Local Debian. A failure lands in the profile's status file, which is what the
    /// settings section shows; it never disables the Local profile, because the bionic shell depends
    /// on none of this.
    fn install_route(&self) {
        use reev_services::execution_profile::Mode;
        let debian_mode = self.profile.profile().mode == Mode::LocalDebian;
        // Extract on every profile: switching to Debian later must not need a second start.
        if let Err(e) = self.boot.wait_ready(std::time::Duration::from_secs(300)) {
            self.profile.write_status("failed", &e, if debian_mode { "local-debian" } else { "local" });
            return;
        }
        let spec = reev_supervisor::proot::ProotSpec {
            bins: reev_supervisor::proot::ProotBins {
                proot: self.native.join("libproot.so"),
                loader: self.native.join("libprootloader.so"),
            },
            rootfs: self.files.join("debian-rootfs"),
            host_workspace: self.workspace.clone(),
            guest_workspace: PathBuf::from(reev_services::execution_profile::GUEST_WORKSPACE),
            tmp_dir: self.cache.clone(),
            l2s_dir: self.files.join("debian-rootfs").join(".l2s"),
            resolv_conf: None,
            allow_sdcard: false,
            bind_sys: false,
            // Never reachable from the guest: the hub secret, the credential store, agent state.
            protected: vec![
                self.files.join("hub-secret"),
                self.files.join("token"),
                self.files.join(".zcode"),
                self.files.join("agent"),
                self.files.join("credentials"),
            ],
        };
        if !spec.ready() {
            // Nothing to probe. Under Local the row already names the missing file
            // (`debian_locked_reason`), so all this has to say is that the rootfs is there.
            if debian_mode {
                self.profile.write_status(
                    "failed",
                    "proot binaries missing from nativeLibraryDir (libproot.so / libprootloader.so) - Local Debian cannot start",
                    "local-debian",
                );
            } else {
                self.write_boot_status("Debian rootfs extracted (Local profile active)", "local");
            }
            return;
        }
        if let Err(e) = spec.ensure_mount_points() {
            self.profile.write_status("failed", &format!("Debian workspace mount point: {e}"), "local-debian");
            return;
        }
        match spec.argv_prefix(&self.workspace) {
            Ok(prefix) => {
                let route = reev_agent_tools::exec_route::ExecRoute {
                    program: spec.bins.proot.clone(),
                    prefix,
                    env: spec.env(),
                    host_home: self.workspace.clone(),
                    guest_home: PathBuf::from(reev_services::execution_profile::GUEST_WORKSPACE),
                    label: "Debian (proot)".into(),
                };
                // `spec.ready()` proves the pieces are on disk and `argv_prefix()` proves they can
                // be described. Neither proves proot starts a Debian process, and on 2026-12-06 the
                // settings row read "ready" over a guest that had never executed anything. So run
                // one command inside it and let its result write the line: a route is installed
                // only when a guest process has actually run and printed its marker.
                //
                // This runs on every boot, whichever profile is active. The row and the default
                // are decided from the files on disk, so a boot that skipped the probe would leave
                // the settings line claiming a Debian nobody had tried - and a user debugging his
                // own code in the built-in shell.
                let (program, args, env) = reev_agent_tools::exec_route::invocation(
                    &route,
                    &route.host_home,
                    reev_supervisor::proot::PROBE_COMMAND,
                );
                match reev_supervisor::proot::probe(
                    &program,
                    &args,
                    &env,
                    &self.cache,
                    reev_supervisor::proot::PROBE_TIMEOUT,
                ) {
                    Ok(()) => {
                        if debian_mode {
                            reev_agent_tools::exec_route::install(Some(route));
                            self.write_boot_status(
                                "Debian guest ready (apt, gcc and Python install inside it)",
                                "local-debian",
                            );
                        } else {
                            // The guest starts, but this profile is Local: no route goes in, and the
                            // line stays about the shell the commands actually use.
                            reev_agent_tools::exec_route::install(None);
                            self.write_boot_status(
                                "Debian rootfs extracted (Local profile active)",
                                "local",
                            );
                        }
                    }
                    Err(e) => {
                        // No route: every command falls back to the built-in shell, and the line
                        // says so rather than claiming a Debian that did not start. Nothing is
                        // persisted to the profile - a transient failure must not pin the user to
                        // Local for good.
                        reev_agent_tools::exec_route::install(None);
                        log::error!(target: "REEV", "REEV_BOOT_GUEST_PROBE_FAILED {e}");
                        // "guest-failed" is the phase the settings line keys its words off, and
                        // the detail is the raw error: a diagnostic stays untranslated, because a
                        // translated one is a diagnostic nobody can search for. The sentence the
                        // user reads ("commands are running in the built-in shell") belongs to the
                        // UI, in his language, and is not written here.
                        self.profile.write_status("guest-failed", &e.to_string(), "local-debian");
                    }
                }
            }
            Err(e) => self.profile.write_status("failed", &e.to_string(), "local-debian"),
        }
    }

    /// The status line the settings section shows once the rootfs settles. When the upgrade fell
    /// back the sandbox works but it is the previous one, and writing "ready" there is the silent
    /// success that hides a failed upgrade: the phase says which tree is serving and the detail
    /// says what is true, in one sentence.
    fn write_boot_status(&self, ready_detail: &str, env: &str) {
        match self.boot.upgrade_failed() {
            Some(why) => {
                log::warn!(target: "REEV", "REEV_BOOT_UPGRADE_FAILED {why}");
                self.profile.write_status(
                    "ready-previous",
                    reev_supervisor::rootfs::UPGRADE_FALLBACK_NOTICE,
                    env,
                )
            }
            None => self.profile.write_status("ready", ready_detail, env),
        }
    }
}

#[cfg(test)]
mod session_index_row_tests {
    use super::engine_summaries;
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    /// A meta the store will deserialize: the fields without a serde default are the ones spelled out here.
    fn meta(id: &str, kind: &str, parent: Option<&str>, actor: bool) -> serde_json::Value {
        json!({
            "sessionId": id,
            "title": id,
            "cwd": "/w",
            "model": null,
            "thoughtLevel": null,
            "mode": "build",
            "createdAt": 1,
            "updatedAt": 2,
            "messageCount": 2,
            "turnCount": 1,
            "usage": {"inputTokens": 0, "outputTokens": 0},
            "workspace": {"workspaceKey": "w1", "workspacePath": "/w"},
            "parentSessionId": parent,
            "kind": kind,
            "workflowActor": actor,
            "followupMode": "",
            "autoDrainOff": false,
            "goal": null,
            "goalIterations": 0,
            "feedback": {},
            "discardedContexts": [],
            "highspeedMetrics": {},
            "intents": {},
            "pendingSwitch": null,
            "switchSeq": 0,
            "appliedSwitchClientIds": [],
            "nextSeq": 0,
        })
    }

    fn write(base: &Path, v: &serde_json::Value) {
        let sid = v["sessionId"].as_str().unwrap();
        let d = base.join("agent").join("sessions").join(sid);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("meta.json"), serde_json::to_vec(v).unwrap()).unwrap();
        fs::write(d.join("messages.jsonl"), "{\"role\":\"user\",\"content\":\"hi\"}\n").unwrap();
    }

    /// The cold seed used to drop every child run, so a restart erased the rows the live index had published.
    /// A child is a row now, with the parent that nests it; a workflow actor still is not a conversation.
    #[test]
    fn a_child_run_gets_a_row_with_its_parent_and_an_actor_does_not() {
        let t = tempfile::tempdir().unwrap();
        let files = t.path().join("files");
        write(&files, &meta("ses_parent", "main", None, false));
        write(&files, &meta("ses_child", "subagent", Some("ses_parent"), false));
        write(&files, &meta("ses_actor", "workflow_actor", Some("ses_parent"), true));
        let rows = engine_summaries(&files, "w1");
        let ids: Vec<&str> = rows.iter().map(|r| r.session_id.as_str()).collect();
        assert!(ids.contains(&"ses_parent"));
        assert!(ids.contains(&"ses_child"), "a child run is a row, nested under its parent");
        assert!(!ids.contains(&"ses_actor"), "a workflow actor is not a conversation anyone opens");
        let child = rows.iter().find(|r| r.session_id == "ses_child").expect("child row");
        assert_eq!(child.parent_session_id.as_deref(), Some("ses_parent"));
        assert!(
            child.session_file_path.as_deref().unwrap_or_default().ends_with("ses_child/messages.jsonl"),
            "the child's own transcript, not the parent's: {:?}",
            child.session_file_path
        );
    }
}

#[cfg(test)]
mod guest_launch_argv_tests {
    use std::path::PathBuf;

    /// The argv the boot probe and every command actually spawn is the spec's prefix plus the exec
    /// layer's tail. Each half had its own test and both passed while the composition carried
    /// `-w <cwd> /bin/bash -c -l` twice, so bash saw `-w` and exited 2 on device.
    #[test]
    fn the_spawned_argv_has_one_cwd_and_one_shell() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("files/workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let spec = reev_supervisor::proot::ProotSpec {
            bins: reev_supervisor::proot::ProotBins {
                proot: t.path().join("native/libproot.so"),
                loader: t.path().join("native/libprootloader.so"),
            },
            rootfs: t.path().join("files/debian-rootfs"),
            host_workspace: ws.clone(),
            guest_workspace: PathBuf::from("/root/Reev"),
            tmp_dir: t.path().join("cache"),
            l2s_dir: t.path().join("files/debian-rootfs/.l2s"),
            resolv_conf: None,
            allow_sdcard: false,
            bind_sys: false,
            protected: vec![],
        };
        let route = reev_agent_tools::exec_route::ExecRoute {
            program: spec.bins.proot.clone(),
            prefix: spec.argv_prefix(&ws).unwrap(),
            env: spec.env(),
            host_home: ws.clone(),
            guest_home: PathBuf::from("/root/Reev"),
            label: "Debian (proot)".into(),
        };
        let (_, args, _) = reev_agent_tools::exec_route::invocation(&route, &ws, "printf reev-guest-ok");
        assert_eq!(args.iter().filter(|a| *a == "-w").count(), 1, "{args:?}");
        assert_eq!(args.iter().filter(|a| *a == "/bin/bash").count(), 1, "{args:?}");
        let n = args.len();
        assert_eq!(&args[n - 4..], &["/bin/bash", "-c", "-l", "printf reev-guest-ok"]);
        // and it is the same argv the spec itself would build
        assert_eq!(args, spec.argv(&ws, "printf reev-guest-ok").unwrap());
    }
}

/// How long `stop()` waits for the hub thread before leaving it detached. The healthy case is
/// milliseconds; this is long enough not to cut a slow-but-working shutdown short and short enough
/// that a stuck one does not freeze the UI thread it was called from.
const HUB_JOIN_LIMIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Wait for `t` to finish, but never past `limit`. Returns `true` when it finished and was joined,
/// `false` when it is still running: the caller then leaves it detached instead of blocking. A
/// detached thread is not a failure, and the caller's log line must not call it one.
fn join_bounded(t: std::thread::JoinHandle<()>, limit: std::time::Duration) -> bool {
    let deadline = std::time::Instant::now() + limit;
    while !t.is_finished() {
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = t.join();
    true
}

#[cfg(test)]
mod tests {
    use super::join_bounded;
    use std::time::{Duration, Instant};

    #[test]
    fn join_bounded_joins_a_thread_that_finishes() {
        let t = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(30)));
        assert!(join_bounded(t, Duration::from_secs(5)));
    }

    #[test]
    fn join_bounded_gives_up_on_a_thread_that_does_not_finish() {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let t = std::thread::spawn(move || {
            let _ = rx.recv();
        });
        let started = Instant::now();
        assert!(!join_bounded(t, Duration::from_millis(100)), "a thread that is still running must not be joined");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the deadline decides, not the thread: took {:?}",
            started.elapsed()
        );
        drop(tx); // let the helper thread end instead of leaking it for the rest of the run
    }
}
