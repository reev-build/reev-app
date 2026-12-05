//! Browser connection backend, ported from `packages/shared/src/browser-use/*`,
//! `packages/server/src/mobileBrowserExecutor.ts` and the node-repl browser broker
//! (`bootstrap/src/app/node-repl-browser-broker.ts`, `node-repl-host/src/browser-bridge.ts`).
//!
//! The engine side of the host bridge: command/result schemas (zod-faithful validation),
//! the mobile stdio executor (REEV_BROWSER_REQ/RES relay to the Android Supervisor), and
//! the unix-socket broker that lets the Rust REPL reach browser backends. The Android
//! WebView side implements `/downloads/browser-host-bridge-spec.md`.

pub mod broker;
pub mod executor;
pub mod repl_bridge;
pub mod schemas;
pub mod stealth;
pub mod validate;

#[cfg(test)]
mod tests;

/// BROWSER_VIEWPORT_LIMITS.
pub const VIEWPORT_MIN_WIDTH: u32 = 320;
pub const VIEWPORT_MAX_WIDTH: u32 = 3840;
pub const VIEWPORT_MIN_HEIGHT: u32 = 320;
pub const VIEWPORT_MAX_HEIGHT: u32 = 2160;
/// DEFAULT_AGENT_BROWSER_VIEWPORT.
pub const DEFAULT_AGENT_VIEWPORT: (u32, u32) = (1280, 720);
/// BROWSER_VIEWPORT_ZOOM_OPTIONS / DEFAULT_BROWSER_VIEWPORT_ZOOM.
pub const VIEWPORT_ZOOM_OPTIONS: [&str; 7] = ["fit", "50", "75", "100", "125", "150", "200"];
pub const DEFAULT_VIEWPORT_ZOOM: &str = "fit";

pub const NODE_REPL_BROWSER_BROKER_SOCKET_ENV: &str = "ZCODE_NODE_REPL_BROWSER_BROKER_SOCKET";
pub const NODE_REPL_BROWSER_BROKER_TOKEN_ENV: &str = "ZCODE_NODE_REPL_BROWSER_BROKER_TOKEN";

/// mobileBrowserExecutor.ts transport constants.
pub const REQUEST_PREFIX: &str = "REEV_BROWSER_REQ ";
pub const RESPONSE_PREFIX: &str = "REEV_BROWSER_RES ";
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
pub const MAX_RESPONSE_BYTES: usize = 32 * 1024 * 1024;
/// node-repl-browser-broker.ts.
pub const MAX_REQUEST_BYTES: usize = 1024 * 1024;
/// browser-bridge.ts list cache.
pub const LIST_CACHE_TTL_MS: u64 = 30_000;

/// 16 random bytes from /dev/urandom (Android-safe; no rand dependency).
pub fn random_bytes(n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut buf = vec![0u8; n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .expect("read /dev/urandom");
    buf
}

/// randomUUID(): RFC 4122 v4 from /dev/urandom.
pub fn uuid_v4() -> String {
    let mut b = random_bytes(16);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// randomBytes(32).toString("hex") — the broker token.
pub fn broker_token() -> String {
    random_bytes(32).iter().map(|x| format!("{x:02x}")).collect()
}
