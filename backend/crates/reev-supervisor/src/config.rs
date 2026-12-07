use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PORT: u16 = 3030;
/// Loopback only: the supervisor probes 127.0.0.1 and nothing off-device needs this port.
pub const HOST: &str = "127.0.0.1";
pub const ARTIFACT_HOST: &str = "127.0.0.2";
pub const READY_TIMEOUT_MS: u64 = 90_000;

/// The supervised CLI's own temp directory, under the app cache.
///
/// It is a subdirectory rather than the cache root on purpose. The cache
/// directory is shared: the rootfs extraction scratch (`debian-rootfs.candidate`)
/// and the app's media previews live there too, and a child process that writes
/// temp files at will - npm and npx caches, tsx and esbuild scratch, archives it
/// downloads - must not be able to fill a directory whose other occupants are
/// someone else's data. Owning a directory is also what makes trimming it safe:
/// the supervisor clears it only when the process tree that writes there is
/// gone, so nothing is ever mid-write when a file disappears.
pub const CLI_TMP_DIR: &str = "cli-tmp";

/// Every file under `dir`, by size. Used to report what a trim freed.
fn tree_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    for e in rd.flatten() {
        let p = e.path();
        match e.metadata() {
            Ok(m) if m.is_dir() => total += tree_size(&p),
            Ok(m) => total += m.len(),
            Err(_) => {}
        }
    }
    total
}

/// Clear the CLI's temp directory. Called when the supervised process tree is
/// gone, never while it runs: these are that process's scratch files and only
/// it knows when they stop being needed.
///
/// Returns `(entries removed, bytes freed)` so the caller can say what a trim
/// cost rather than deleting silently.
pub fn trim_cli_tmp(dir: &Path) -> (usize, u64) {
    let mut entries = 0usize;
    let mut bytes = 0u64;
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, 0) };
    for e in rd.flatten() {
        let p = e.path();
        let is_dir = e.metadata().map(|m| m.is_dir()).unwrap_or(false);
        let size = if is_dir { tree_size(&p) } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
        let removed = if is_dir {
            std::fs::remove_dir_all(&p).is_ok()
        } else {
            std::fs::remove_file(&p).is_ok()
        };
        if removed {
            entries += 1;
            bytes += size;
        }
    }
    (entries, bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    Performance,
    Balanced,
    Saver,
}

impl PowerMode {
    pub fn parse(s: &str) -> Self {
        match s {
            "performance" => Self::Performance,
            "saver" => Self::Saver,
            _ => Self::Balanced,
        }
    }
    /// `nice` prefix applied before the node binary.
    pub fn nice_prefix(self) -> Vec<String> {
        match self {
            Self::Performance => vec!["nice".into(), "-n".into(), "-5".into()],
            Self::Saver => vec!["nice".into(), "-n".into(), "10".into()],
            Self::Balanced => vec![],
        }
    }
    pub fn node_options(self) -> &'static str {
        match self {
            Self::Saver => "--max-old-space-size=512 --expose-gc",
            _ => "--max-old-space-size=1024 --expose-gc",
        }
    }
}

/// Where everything lives on device. `native_dir` = nativeLibraryDir (libnode.so, exec allowed).
#[derive(Debug, Clone)]
pub struct RuntimePaths {
    pub files_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub native_dir: PathBuf,
    pub workspace: PathBuf,
    pub ca_bundle: Option<PathBuf>,
}

impl RuntimePaths {
    pub fn runtime_dir(&self) -> PathBuf {
        self.files_dir.join("node-assets")
    }
    pub fn node_binary(&self) -> PathBuf {
        self.native_dir.join("libnode.so")
    }
    pub fn server_entry(&self) -> PathBuf {
        self.runtime_dir().join("server/entry-http.cjs")
    }
    pub fn cli_entry(&self) -> PathBuf {
        self.runtime_dir().join("cli/zcode.cjs")
    }
    pub fn web_root(&self) -> PathBuf {
        self.runtime_dir().join("web")
    }
    pub fn required(&self) -> Vec<PathBuf> {
        vec![
            self.node_binary(),
            self.server_entry(),
            self.cli_entry(),
        ]
    }
    pub fn missing(&self) -> Vec<PathBuf> {
        self.required()
            .into_iter()
            .filter(|p| !p.exists())
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub paths: RuntimePaths,
    pub power: PowerMode,
    pub port: u16,
    /// Extra env (e.g. execution-profile / db secret); applied last.
    pub extra_env: BTreeMap<String, String>,
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn json_quote(v: &str) -> String {
    let mut o = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl SupervisorConfig {
    pub fn new(paths: RuntimePaths, power: PowerMode) -> Self {
        Self {
            paths,
            power,
            port: PORT,
            extra_env: BTreeMap::new(),
        }
    }

    /// The CLI's temp directory: `cacheDir/cli-tmp`, created by the supervisor
    /// before it spawns the child and cleared when the child's tree is gone.
    pub fn tmp_dir(&self) -> PathBuf {
        self.paths.cache_dir.join(CLI_TMP_DIR)
    }

    /// Clean environment: nothing inherited from the host (mirrors `env.clear()` + puts).
    pub fn build_env(&self) -> BTreeMap<String, String> {
        let p = &self.paths;
        let mut e = BTreeMap::new();
        if let Some(ca) = &p.ca_bundle {
            let conf = p.files_dir.join("empty-openssl.cnf");
            e.insert("OPENSSL_CONF".into(), s(&conf));
            e.insert("SSL_CERT_FILE".into(), s(ca));
            e.insert("ZCODE_AGENT_CA_CERT".into(), s(ca));
        }
        e.insert("HOME".into(), s(&p.files_dir));
        e.insert("TMPDIR".into(), s(&self.tmp_dir()));
        e.insert("PATH".into(), "/system/bin:/system/xbin".into());
        e.insert("LD_LIBRARY_PATH".into(), s(&p.native_dir));
        e.insert("PORT".into(), self.port.to_string());
        e.insert("ZCODE_SERVER_HOST".into(), HOST.into());
        e.insert("ZCODE_DATA_BASE_DIR".into(), s(&p.files_dir));
        e.insert("ZCODE_WEB_STATIC_ROOT".into(), s(&p.web_root()));
        e.insert("ZCODE_SERVER_WORKSPACE".into(), s(&p.workspace));
        e.insert("ZCODE_AGENT_SERVER_COMMAND".into(), s(&p.node_binary()));
        e.insert("REEV_NODE_BIN".into(), s(&p.node_binary()));
        e.insert(
            "ZCODE_AGENT_SERVER_ARGS_JSON".into(),
            format!(
                "[{},\"app-server\",\"--stdio\"]",
                json_quote(&s(&p.cli_entry()))
            ),
        );
        for (k, v) in [
            ("ZCODE_ENV", "production"),
            ("ZCODE_MEMORY_SAMPLE_HEARTBEAT_MS", "30000"),
            ("ZCODE_MOBILE_IDLE_RECLAIM", "1"),
            ("ZCODE_MOBILE_PERF_SPANS", "1"),
            ("ZCODE_LAZY_HYDRATION", "1"),
            ("ZCODE_LOG_LEVEL", "silent"),
            ("ZCODE_DISABLE_FILE_LOGGING", "1"),
            ("ZCODE_MOBILE_NOTIFY", "1"),
            ("ZCODE_MOBILE_AUTOMATIONS", "1"),
            ("ZCODE_MOBILE_BROWSER", "1"),
            ("ZCODE_MOBILE_PTY", "1"),
            ("ZCODE_MOBILE_UI", "1"),
            ("ZCODE_SESSION_RESIDENT_TARGET_COUNT", "2"),
            ("ZCODE_SESSION_RESIDENT_HIGH_WATER_COUNT", "4"),
            ("ZCODE_SESSION_RESIDENT_IDLE_TIMEOUT_MS", "120000"),
        ] {
            e.insert(k.into(), v.into());
        }
        e.insert(
            "NODE_COMPILE_CACHE".into(),
            s(&p.files_dir.join("node-compile-cache")),
        );
        if self.power != PowerMode::Saver {
            e.insert("ZCODE_MOBILE_WARM_BOOT".into(), "1".into());
        }
        e.insert("NODE_OPTIONS".into(), self.power.node_options().into());
        for (k, v) in &self.extra_env {
            e.insert(k.clone(), v.clone());
        }
        e
    }

    /// `(program, args, cwd, env)` for a Node CLI `app-server --stdio` child.
    pub fn cli_command(&self) -> (String, Vec<String>, String, Vec<(String, String)>) {
        (
            s(&self.paths.node_binary()),
            vec![s(&self.paths.cli_entry()), "app-server".into(), "--stdio".into()],
            s(&self.paths.workspace),
            self.build_env().into_iter().collect(),
        )
    }

    /// argv: [nice -n N] node server-entry
    pub fn argv(&self) -> Vec<String> {
        let mut a = self.power.nice_prefix();
        a.push(s(&self.paths.node_binary()));
        a.push(s(&self.paths.server_entry()));
        a
    }
}
