//! Hub device auth store for remote pairing (design: pairing/remote hub).
//! - Pairing code: single-use, ~5 min, 50 random bits, kept only as a SHA-256 hash in memory.
//! - Redeem gives a per-device 256-bit token, shown once; only its SHA-256 is stored (`devices.json`, 0600).
//! - A new device can only be approved by an already paired `full` device (the very first one by the local
//!   hub owner, `Requester::Local`, and only while no device exists).
//! - Failed codes lock pairing after `MAX_BAD_CODES`; failed tokens are rate limited per peer.
//! - Tokens, codes and hashes are never logged or returned except the token at issue time.
use crate::fsutil::{atomic_write, with_file_lock};
use crate::{ServiceError, ServiceResult};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const COMMANDS: &[&str] = &["createCode", "list", "revoke", "rotate", "revokeAll", "setTier", "pinInfo"];
pub const CODE_TTL_MS: i64 = 5 * 60_000;
pub const MAX_BAD_CODES: u32 = 5;
pub const LOCK_MS: i64 = 15 * 60_000;
pub const MAX_AUTH_FAILURES: u32 = 10;
pub const AUTH_WINDOW_MS: i64 = 60_000;
const LAST_SEEN_PERSIST_MS: i64 = 60_000;
const ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTVWXYZ23456789";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    /// "viewer" (read only) or "full".
    pub tier: String,
    pub token_hash: String,
    pub created_at: i64,
    pub last_seen: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<i64>,
}
impl Device {
    fn public(&self) -> Value {
        json!({"id": self.id, "name": self.name, "tier": self.tier, "createdAt": self.created_at, "lastSeen": self.last_seen, "revoked": self.revoked_at.is_some()})
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requester { Local, Device(String) }

#[derive(Default, Serialize, Deserialize)]
struct File { devices: Vec<Device> }
struct Pending { hash: String, tier: String, expires_at: i64 }
#[derive(Default)]
struct State { pending: Vec<Pending>, bad_codes: u32, locked_until: i64, auth_fail: HashMap<String, (u32, i64)>, persisted_seen: HashMap<String, i64> }

pub struct DeviceAuthStore {
    file: PathBuf,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    st: Mutex<State>,
    /// `sha256:<hex>` of the TLS SubjectPublicKeyInfo, shown in the pairing payload; None for loopback/tunnel modes.
    pin: Mutex<Option<String>>,
}

fn sha(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |x, (p, q)| x | (p ^ q)) == 0
}
fn rand_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::rngs::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn rand_code() -> String {
    let mut b = [0u8; 10];
    rand::rngs::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| ALPHABET[*x as usize % ALPHABET.len()] as char).collect()
}
fn norm_code(c: &str) -> String { c.trim().to_uppercase().replace(['-', ' '], "") }
fn e<T>(code: &str) -> ServiceResult<T> { Err(ServiceError::Project(code.to_string())) }
fn now_real() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|x| x.into_inner()) }

impl DeviceAuthStore {
    pub fn open(file: PathBuf) -> Self { Self::with_clock(file, Box::new(now_real)) }
    pub fn with_clock(file: PathBuf, now: Box<dyn Fn() -> i64 + Send + Sync>) -> Self {
        Self { file, now, st: Mutex::new(State::default()), pin: Mutex::new(None) }
    }
    pub fn set_pin(&self, spki_sha256_hex: Option<String>) { *lock(&self.pin) = spki_sha256_hex.map(|h| format!("sha256:{h}")); }

    fn read(&self) -> ServiceResult<File> {
        match std::fs::read_to_string(&self.file) {
            Ok(s) => serde_json::from_str(&s).map_err(|_| ServiceError::Corrupt("devices.json".into())),
            Err(x) if x.kind() == std::io::ErrorKind::NotFound => Ok(File::default()),
            Err(x) => Err(x.into()),
        }
    }
    fn modify<T>(&self, f: impl FnOnce(&mut File) -> ServiceResult<T>) -> ServiceResult<T> {
        with_file_lock(&self.file, || {
            let mut file = self.read()?;
            let r = f(&mut file)?;
            atomic_write(&self.file, serde_json::to_string_pretty(&file)?.as_bytes(), true)?;
            Ok(r)
        })
    }
    fn active<'a>(f: &'a File, id: &str) -> Option<&'a Device> { f.devices.iter().find(|d| d.id == id && d.revoked_at.is_none()) }

    /// Who may start a pairing: a paired full device, or the local owner while nothing is paired yet.
    fn authorize(&self, who: &Requester) -> ServiceResult<()> {
        let f = self.read()?;
        match who {
            Requester::Local if !f.devices.iter().any(|d| d.revoked_at.is_none()) => Ok(()),
            Requester::Device(id) if Self::active(&f, id).is_some_and(|d| d.tier == "full") => Ok(()),
            _ => e("pairing.notApproved"),
        }
    }
    /// Start pairing. Returns the one-time code (display as QR/short code), its expiry and the TLS pin if set.
    pub fn create_code(&self, who: &Requester, tier: &str) -> ServiceResult<Value> {
        if !matches!(tier, "viewer" | "full") { return Err(ServiceError::Invalid("tier must be viewer or full".into())); }
        self.authorize(who)?;
        let now = (self.now)();
        let mut s = lock(&self.st);
        if s.locked_until > now { return e("pairing.locked"); }
        s.pending.retain(|p| p.expires_at > now);
        let code = rand_code();
        let expires_at = now + CODE_TTL_MS;
        s.pending.push(Pending { hash: sha(&code), tier: tier.into(), expires_at });
        Ok(json!({"code": code, "expiresAt": expires_at, "tier": tier, "pin": lock(&self.pin).clone()}))
    }
    /// Redeem once. Wrong, replayed and expired codes are indistinguishable; N bad codes lock pairing.
    pub fn redeem(&self, code: &str, device_name: &str) -> ServiceResult<Value> {
        let name = device_name.trim();
        if name.is_empty() || name.chars().count() > 80 { return Err(ServiceError::ui("reev.error.DEVICE_NAME_LENGTH", "device name must be 1-80 characters")); }
        let now = (self.now)();
        let tier = {
            let mut s = lock(&self.st);
            if s.locked_until > now { return e("pairing.locked"); }
            s.pending.retain(|p| p.expires_at > now);
            let h = sha(&norm_code(code));
            match s.pending.iter().position(|p| ct_eq(&p.hash, &h)) {
                Some(i) => { s.bad_codes = 0; s.pending.remove(i).tier }
                None => {
                    s.bad_codes += 1;
                    if s.bad_codes >= MAX_BAD_CODES { s.locked_until = now + LOCK_MS; s.bad_codes = 0; s.pending.clear(); }
                    return e("pairing.invalidCode");
                }
            }
        };
        let (id, token) = (format!("dev-{}", rand_hex(8)), rand_hex(32));
        let dev = Device { id: id.clone(), name: name.into(), tier: tier.clone(), token_hash: sha(&token), created_at: now, last_seen: now, revoked_at: None };
        self.modify(|f| { f.devices.push(dev); Ok(()) })?;
        Ok(json!({"deviceId": id, "token": token, "tier": tier}))
    }
    /// Check a bearer token. Rate limits failures per `peer`; updates last-seen (persisted at most once a minute).
    pub fn authenticate(&self, token: &str, peer: &str) -> ServiceResult<Device> {
        let now = (self.now)();
        {
            let s = lock(&self.st);
            if let Some((n, since)) = s.auth_fail.get(peer) {
                if *n >= MAX_AUTH_FAILURES && now - *since < AUTH_WINDOW_MS { return e("auth.rateLimited"); }
            }
        }
        let h = sha(token);
        let f = self.read()?;
        // compare against every stored hash so timing does not reveal which device matched
        let mut hit: Option<&Device> = None;
        for d in &f.devices { if ct_eq(&d.token_hash, &h) && d.revoked_at.is_none() { hit = Some(d); } }
        let mut s = lock(&self.st);
        let Some(d) = hit else {
            let ent = s.auth_fail.entry(peer.to_string()).or_insert((0, now));
            if now - ent.1 >= AUTH_WINDOW_MS { *ent = (0, now); }
            ent.0 += 1;
            return e("auth.invalidToken");
        };
        s.auth_fail.remove(peer);
        let last = s.persisted_seen.get(&d.id).copied().unwrap_or(d.last_seen);
        let (id, mut dev) = (d.id.clone(), d.clone());
        dev.last_seen = now;
        if now - last >= LAST_SEEN_PERSIST_MS {
            s.persisted_seen.insert(id.clone(), now);
            drop(s);
            self.modify(|f| { if let Some(x) = f.devices.iter_mut().find(|x| x.id == id) { x.last_seen = now; } Ok(()) })?;
        }
        Ok(dev)
    }
    pub fn list(&self) -> ServiceResult<Value> {
        Ok(Value::Array(self.read()?.devices.iter().filter(|d| d.revoked_at.is_none()).map(Device::public).collect()))
    }
    pub fn revoke(&self, id: &str) -> ServiceResult<()> {
        let now = (self.now)();
        self.modify(|f| match f.devices.iter_mut().find(|d| d.id == id && d.revoked_at.is_none()) {
            Some(d) => { d.revoked_at = Some(now); Ok(()) }
            None => Err(ServiceError::NotFound(id.into())),
        })
    }
    /// New token for the same device; the old one stops working immediately.
    pub fn rotate(&self, id: &str) -> ServiceResult<Value> {
        let token = rand_hex(32);
        let h = sha(&token);
        self.modify(|f| match f.devices.iter_mut().find(|d| d.id == id && d.revoked_at.is_none()) {
            Some(d) => { d.token_hash = h; Ok(()) }
            None => Err(ServiceError::NotFound(id.into())),
        })?;
        Ok(json!({"deviceId": id, "token": token}))
    }
    pub fn revoke_all(&self) -> ServiceResult<usize> {
        let now = (self.now)();
        let n = self.modify(|f| {
            let mut n = 0;
            for d in f.devices.iter_mut().filter(|d| d.revoked_at.is_none()) { d.revoked_at = Some(now); n += 1; }
            Ok(n)
        })?;
        lock(&self.st).pending.clear();
        Ok(n)
    }
    pub fn set_tier(&self, id: &str, tier: &str) -> ServiceResult<()> {
        if !matches!(tier, "viewer" | "full") { return Err(ServiceError::Invalid("tier must be viewer or full".into())); }
        self.modify(|f| match f.devices.iter_mut().find(|d| d.id == id && d.revoked_at.is_none()) {
            Some(d) => { d.tier = tier.into(); Ok(()) }
            None => Err(ServiceError::NotFound(id.into())),
        })
    }

    /// Management channel for an already authenticated caller. `caller` = the authenticated device, or
    /// `Local` for the hub's own UI. Viewer devices cannot manage anything.
    pub fn call(&self, who: &Requester, cmd: &str, a: &[Value]) -> ServiceResult<Value> {
        let s = |i: usize| a.get(i).and_then(Value::as_str).ok_or_else(|| ServiceError::Invalid(format!("argument {i} must be a string")));
        if let Requester::Device(id) = who {
            if !Self::active(&self.read()?, id).is_some_and(|d| d.tier == "full") { return e("auth.forbidden"); }
        }
        match cmd {
            "createCode" => self.create_code(who, a.first().and_then(Value::as_str).unwrap_or("full")),
            "list" => self.list(),
            "revoke" => self.revoke(s(0)?).map(|_| Value::Null),
            "rotate" => self.rotate(s(0)?),
            "revokeAll" => self.revoke_all().map(|n| json!({"revoked": n})),
            "setTier" => self.set_tier(s(0)?, s(1)?).map(|_| Value::Null),
            "pinInfo" => Ok(json!({"pin": lock(&self.pin).clone()})),
            m => Err(ServiceError::UnknownMethod(format!("pairing.{m}"))),
        }
    }
}
pub type SharedDeviceAuth = Arc<DeviceAuthStore>;
