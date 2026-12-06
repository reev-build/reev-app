//! Usage / cost / latency store and RPC backend (usage dashboard spec).
//!
//! * `UsageStore`: append-only SQLite store (events per model call, per tool call, per connection), price
//!   snapshots, daily rollups, 90-day raw retention, wipe, CSV/JSON export. No prompt text, paths or URLs are stored.
//! * `UsageStore::call(method, args)`: `usage.session`, `usage.summary`, `usage.export`, `usage.budget.get`,
//!   `usage.budget.set`, `usage.budget.approve`, `usage.wipe`, `usage.purge` (the WS lane only registers these).
//! * `RecordingClient`: wraps any `ModelClient`, records one event per call (with TTFT, bytes, cost) and enforces
//!   per-session / per-day budgets (soft warning at 80%, hard stop until the user approves).
//! * Token semantics are normalized by the decoders: `input_tokens` is uncached input, `cache_read` and
//!   `cache_creation` are separate (OpenAI/DeepSeek/Kimi cached subsets are subtracted from the prompt), so
//!   `hit_rate = cache_read / (cache_read + cache_creation + input)` for every provider.
use crate::core_adapter::to_wire_messages;
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::Cancel;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const DAY_MS: i64 = 86_400_000;
pub const RETENTION_DAYS: i64 = 90;

pub fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }

#[derive(Debug, Clone, PartialEq, Default)]
pub struct UsageEvent {
    pub ts: i64,
    pub session_id: String,
    pub run_id: String,
    pub turn: i64,
    pub provider_id: String,
    pub model_id: String,
    pub protocol: String,
    /// `api_key` or `oauth_plan` (plan providers have no per-token price).
    pub auth_kind: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_creation_tokens: i64,
    pub reasoning_tokens: i64,
    pub ttft_ms: Option<i64>,
    pub total_ms: i64,
    /// `ok`, `error`, `retry`, `cancelled`.
    pub status: String,
    pub error_class: String,
    pub retries: i64,
    pub bytes_up: i64,
    pub bytes_down: i64,
    pub price_snapshot: Option<String>,
    /// Tokens are an estimate (provider omitted usage on error / cancel).
    pub estimated: bool,
    pub cost_usd: Option<f64>,
}
impl UsageEvent {
    pub fn total_tokens(&self) -> i64 { self.input_tokens + self.output_tokens + self.cache_read_tokens + self.cache_creation_tokens }
    pub fn hit_rate(&self) -> f64 { hit_rate(self.cache_read_tokens, self.cache_creation_tokens, self.input_tokens) }
    pub fn to_json(&self) -> Value {
        json!({"ts":self.ts,"sessionId":self.session_id,"runId":self.run_id,"turn":self.turn,"providerId":self.provider_id,"modelId":self.model_id,
            "protocol":self.protocol,"authKind":self.auth_kind,"inputTokens":self.input_tokens,"outputTokens":self.output_tokens,
            "cacheReadTokens":self.cache_read_tokens,"cacheCreationTokens":self.cache_creation_tokens,"reasoningTokens":self.reasoning_tokens,
            "ttftMs":self.ttft_ms,"totalMs":self.total_ms,"status":self.status,"errorClass":self.error_class,"retries":self.retries,
            "bytesUp":self.bytes_up,"bytesDown":self.bytes_down,"priceSnapshotId":self.price_snapshot,"estimated":self.estimated,"costUsd":self.cost_usd,
            "cacheHitRate":self.hit_rate()})
    }
}

pub fn hit_rate(cache_read: i64, cache_creation: i64, input: i64) -> f64 {
    let d = cache_read + cache_creation + input;
    if d <= 0 { 0.0 } else { cache_read as f64 / d as f64 }
}

// ---------------------------------------------------------------- pricing

/// USD per million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Price { pub input: f64, pub output: f64, pub cache_read: f64, pub cache_write: f64 }
impl Price {
    #[cfg(feature = "cscontext")]
    /// Prices for the context cost gate (`reev_context::cscontext`): cache read and write as multiples of the
    /// input price. A missing cache price means no discount (read) or no premium (write). `None` when the model
    /// is unpriced (input price 0), so the caller keeps the default and says so.
    pub fn gate_pricing(&self) -> Option<reev_context::cscontext::Pricing> {
        if !(self.input.is_finite() && self.input > 0.0) {
            return None;
        }
        let read = if self.cache_read > 0.0 { self.cache_read / self.input } else { 1.0 };
        let write = if self.cache_write > 0.0 { self.cache_write / self.input } else { 1.0 };
        Some(reev_context::cscontext::Pricing::from_multipliers(read.min(write), write))
    }
    #[cfg(feature = "cscontext")]
    /// Gate configuration for this model's prices, or the default when the model is unpriced.
    pub fn gate_cfg(&self) -> reev_context::cscontext::CostAwareCfg {
        let mut c = reev_context::cscontext::CostAwareCfg::default();
        if let Some(p) = self.gate_pricing() {
            c.pricing = p;
        }
        c
    }
    pub fn cost(&self, input: i64, output: i64, cache_read: i64, cache_write: i64) -> f64 {
        (input as f64 * self.input + output as f64 * self.output + cache_read as f64 * self.cache_read + cache_write as f64 * self.cache_write) / 1e6
    }
}

#[derive(Debug, Clone, Default)]
pub struct PriceTable {
    pub snapshot_id: String,
    /// Keys: `provider/model` and bare `model`.
    pub prices: HashMap<String, Price>,
}
impl PriceTable {
    /// Build from a models.dev-shaped catalog: `{providerId:{models:{modelId:{cost:{input,output,cache_read,cache_write}}}}}`.
    /// Models without a `cost` object stay unpriced (tokens only).
    pub fn from_catalog(catalog: &Value, snapshot_id: &str) -> Self {
        let mut prices = HashMap::new();
        if let Some(provs) = catalog.as_object() {
            for (pid, p) in provs {
                let Some(models) = p["models"].as_object() else { continue };
                for (mid, m) in models {
                    let c = &m["cost"];
                    if !c.is_object() { continue; }
                    let g = |k: &str| c[k].as_f64().unwrap_or(0.0);
                    let price = Price { input: g("input"), output: g("output"), cache_read: g("cache_read"), cache_write: g("cache_write") };
                    prices.insert(format!("{pid}/{mid}"), price);
                    prices.entry(mid.clone()).or_insert(price);
                }
            }
        }
        Self { snapshot_id: snapshot_id.into(), prices }
    }
    pub fn get(&self, provider: &str, model: &str) -> Option<Price> {
        self.prices.get(&format!("{provider}/{model}")).or_else(|| self.prices.get(model)).copied()
    }
    pub fn to_json(&self) -> Value {
        let m: serde_json::Map<String, Value> = self.prices.iter().map(|(k, p)| (k.clone(), json!({"input":p.input,"output":p.output,"cache_read":p.cache_read,"cache_write":p.cache_write}))).collect();
        json!({"snapshotId":self.snapshot_id,"prices":m})
    }
    pub fn from_json(v: &Value) -> Self {
        let mut t = Self { snapshot_id: v["snapshotId"].as_str().unwrap_or("").into(), prices: HashMap::new() };
        if let Some(o) = v["prices"].as_object() {
            for (k, p) in o {
                let g = |n: &str| p[n].as_f64().unwrap_or(0.0);
                t.prices.insert(k.clone(), Price { input: g("input"), output: g("output"), cache_read: g("cache_read"), cache_write: g("cache_write") });
            }
        }
        t
    }
}

// ---------------------------------------------------------------- aggregation

fn pct(v: &mut [i64], p: f64) -> Option<i64> {
    if v.is_empty() { return None; }
    v.sort_unstable();
    let idx = ((v.len() as f64 * p).ceil() as usize).clamp(1, v.len()) - 1;
    Some(v[idx])
}

#[derive(Debug, Clone, Default)]
pub struct Agg {
    pub calls: i64, pub ok: i64, pub errors: i64, pub cancelled: i64,
    pub input: i64, pub output: i64, pub cache_read: i64, pub cache_creation: i64, pub reasoning: i64,
    pub cost: f64, pub priced_calls: i64, pub plan_calls: i64, pub unpriced_calls: i64, pub estimated_calls: i64,
    pub lat: Vec<i64>, pub ttft: Vec<i64>, pub bytes_up: i64, pub bytes_down: i64, pub retries: i64,
}
impl Agg {
    pub fn add(&mut self, e: &UsageEvent) {
        self.calls += 1;
        match e.status.as_str() { "ok" => self.ok += 1, "cancelled" => self.cancelled += 1, "error" => self.errors += 1, _ => {} }
        self.input += e.input_tokens; self.output += e.output_tokens; self.cache_read += e.cache_read_tokens;
        self.cache_creation += e.cache_creation_tokens; self.reasoning += e.reasoning_tokens;
        if e.auth_kind == "oauth_plan" { self.plan_calls += 1; } else if let Some(c) = e.cost_usd { self.cost += c; self.priced_calls += 1; } else { self.unpriced_calls += 1; }
        if e.estimated { self.estimated_calls += 1; }
        if e.status == "ok" { self.lat.push(e.total_ms); if let Some(t) = e.ttft_ms { self.ttft.push(t); } }
        self.bytes_up += e.bytes_up; self.bytes_down += e.bytes_down; self.retries += e.retries;
    }
    pub fn total_tokens(&self) -> i64 { self.input + self.output + self.cache_read + self.cache_creation }
    pub fn to_json(&self) -> Value {
        let (mut l, mut t) = (self.lat.clone(), self.ttft.clone());
        let avg = |v: &Vec<i64>| if v.is_empty() { Value::Null } else { json!(v.iter().sum::<i64>() / v.len() as i64) };
        json!({"calls":self.calls,"okCalls":self.ok,"errorCalls":self.errors,"cancelledCalls":self.cancelled,
            "inputTokens":self.input,"outputTokens":self.output,"cacheReadTokens":self.cache_read,"cacheCreationTokens":self.cache_creation,
            "reasoningTokens":self.reasoning,"totalTokens":self.total_tokens(),
            "cacheHitRate":hit_rate(self.cache_read, self.cache_creation, self.input),
            "errorRate": if self.calls == 0 { 0.0 } else { self.errors as f64 / self.calls as f64 },
            "costUsd":self.cost,"costEstimated":true,"pricedCalls":self.priced_calls,"planCalls":self.plan_calls,"unpricedCalls":self.unpriced_calls,
            "estimatedCalls":self.estimated_calls,
            "latencyAvgMs":avg(&self.lat),"latencyP50Ms":pct(&mut l,0.5),"latencyP95Ms":pct(&mut l,0.95),
            "ttftAvgMs":avg(&self.ttft),"ttftP95Ms":pct(&mut t,0.95),
            "bytesUp":self.bytes_up,"bytesDown":self.bytes_down,"retries":self.retries})
    }
}

// ---------------------------------------------------------------- budget

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Level { #[default] Ok, Warn, Exceeded }
impl Level { pub fn as_str(&self) -> &'static str { match self { Level::Ok => "ok", Level::Warn => "warn", Level::Exceeded => "exceeded" } } }

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetStatus {
    /// `session` or `daily`.
    pub scope: String,
    pub key: String,
    /// `tokens` or `usd`.
    pub unit: String,
    pub used: f64,
    pub limit: f64,
    pub ratio: f64,
    pub level: Level,
    pub approved: bool,
}
impl BudgetStatus {
    pub fn to_json(&self) -> Value {
        json!({"scope":self.scope,"key":self.key,"unit":self.unit,"used":self.used,"limit":self.limit,"ratio":self.ratio,"level":self.level.as_str(),"approved":self.approved})
    }
}

// ---------------------------------------------------------------- store

pub struct UsageStore {
    db: Mutex<Connection>,
    prices: Mutex<PriceTable>,
    approved: Mutex<HashSet<String>>,
    listeners: Mutex<Vec<Box<dyn Fn(&UsageEvent) + Send + Sync>>>,
    quota: Mutex<HashMap<String, crate::quota::QuotaNotice>>,
    /// Device UTC offset (minutes east of UTC) for the daily rollover. The shell publishes it at
    /// `.zcode/tz_offset.json`; this crate has no tz database, so the wiring supplies the reader.
    tz: Mutex<Option<Arc<dyn Fn() -> Result<i64, String> + Send + Sync>>>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn s(e: rusqlite::Error) -> String { e.to_string() }

const COLS: &str = "ts,session_id,run_id,turn,provider_id,model_id,protocol,auth_kind,input_tokens,output_tokens,cache_read,cache_creation,reasoning,ttft_ms,total_ms,status,error_class,retries,bytes_up,bytes_down,price_snapshot,estimated,cost_usd";

fn row_to_event(r: &rusqlite::Row) -> rusqlite::Result<UsageEvent> {
    Ok(UsageEvent {
        ts: r.get(0)?, session_id: r.get(1)?, run_id: r.get(2)?, turn: r.get(3)?, provider_id: r.get(4)?, model_id: r.get(5)?, protocol: r.get(6)?,
        auth_kind: r.get(7)?, input_tokens: r.get(8)?, output_tokens: r.get(9)?, cache_read_tokens: r.get(10)?, cache_creation_tokens: r.get(11)?,
        reasoning_tokens: r.get(12)?, ttft_ms: r.get(13)?, total_ms: r.get(14)?, status: r.get(15)?, error_class: r.get(16)?, retries: r.get(17)?,
        bytes_up: r.get(18)?, bytes_down: r.get(19)?, price_snapshot: r.get(20)?, estimated: r.get::<_, i64>(21)? != 0, cost_usd: r.get(22)?,
    })
}

impl UsageStore {
    pub fn open(path: &str) -> Result<Self, String> {
        let c = Connection::open(path).map_err(s)?;
        let _ = c.pragma_update(None, "journal_mode", "WAL");
        Self::init(c)
    }
    pub fn in_memory() -> Result<Self, String> { Self::init(Connection::open_in_memory().map_err(s)?) }
    fn init(c: Connection) -> Result<Self, String> {
        c.execute_batch(&format!("
            CREATE TABLE IF NOT EXISTS usage_events(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, session_id TEXT NOT NULL, run_id TEXT NOT NULL, turn INTEGER NOT NULL,
              provider_id TEXT NOT NULL, model_id TEXT NOT NULL, protocol TEXT NOT NULL, auth_kind TEXT NOT NULL, input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL,
              cache_read INTEGER NOT NULL, cache_creation INTEGER NOT NULL, reasoning INTEGER NOT NULL, ttft_ms INTEGER, total_ms INTEGER NOT NULL, status TEXT NOT NULL,
              error_class TEXT NOT NULL, retries INTEGER NOT NULL, bytes_up INTEGER NOT NULL, bytes_down INTEGER NOT NULL, price_snapshot TEXT, estimated INTEGER NOT NULL, cost_usd REAL);
            CREATE INDEX IF NOT EXISTS usage_events_ts ON usage_events(ts);
            CREATE INDEX IF NOT EXISTS usage_events_session ON usage_events(session_id, ts);
            CREATE TABLE IF NOT EXISTS usage_tools(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, session_id TEXT NOT NULL, tool TEXT NOT NULL, duration_ms INTEGER NOT NULL,
              bytes_out INTEGER NOT NULL, truncated INTEGER NOT NULL, approval TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS usage_tools_session ON usage_tools(session_id);
            CREATE TABLE IF NOT EXISTS usage_conns(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, session_id TEXT NOT NULL, ws_up INTEGER NOT NULL, ws_down INTEGER NOT NULL,
              reconnects INTEGER NOT NULL, resumes INTEGER NOT NULL, snapshots INTEGER NOT NULL);
            CREATE INDEX IF NOT EXISTS usage_conns_session ON usage_conns(session_id);
            CREATE TABLE IF NOT EXISTS usage_prices(snapshot_id TEXT PRIMARY KEY, json TEXT NOT NULL, ts INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS usage_rollups(day INTEGER NOT NULL, provider_id TEXT NOT NULL, model_id TEXT NOT NULL, calls INTEGER NOT NULL, errors INTEGER NOT NULL,
              input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL, cache_read INTEGER NOT NULL, cache_creation INTEGER NOT NULL, reasoning INTEGER NOT NULL,
              cost_usd REAL NOT NULL, PRIMARY KEY(day, provider_id, model_id));
            CREATE TABLE IF NOT EXISTS usage_meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);
            -- {COLS}
        ")).map_err(s)?;
        let me = Self { db: Mutex::new(c), prices: Default::default(), approved: Default::default(), listeners: Default::default(), quota: Default::default(), tz: Default::default() };
        // restore the newest price snapshot
        let last: Option<String> = lock(&me.db).query_row("SELECT json FROM usage_prices ORDER BY ts DESC, rowid DESC LIMIT 1", [], |r| r.get(0)).ok();
        if let Some(j) = last.and_then(|j| serde_json::from_str::<Value>(&j).ok()) { *lock(&me.prices) = PriceTable::from_json(&j); }
        Ok(me)
    }

    /// Live updates: the host publishes each event on the `usage` topic.
    pub fn on_event(&self, f: impl Fn(&UsageEvent) + Send + Sync + 'static) { lock(&self.listeners).push(Box::new(f)); }

    /// Install a new price table. Stored with its snapshot id; events keep the snapshot they were priced with.
    pub fn set_prices(&self, t: PriceTable) -> Result<(), String> {
        lock(&self.db).execute("INSERT OR REPLACE INTO usage_prices(snapshot_id,json,ts) VALUES(?,?,?)", params![t.snapshot_id, t.to_json().to_string(), now_ms()]).map_err(s)?;
        *lock(&self.prices) = t;
        Ok(())
    }
    /// Current price of a model (`provider/model`, falling back to the bare model id).
    pub fn price_for(&self, provider: &str, model: &str) -> Option<Price> { lock(&self.prices).get(provider, model) }
    pub fn price_snapshot_id(&self) -> String { lock(&self.prices).snapshot_id.clone() }

    /// Price (if possible) and append one event. Plan auth and unknown prices get no cost.
    pub fn record(&self, mut e: UsageEvent) -> Result<(), String> {
        if e.cost_usd.is_none() && e.auth_kind != "oauth_plan" {
            let t = lock(&self.prices);
            if let Some(p) = t.get(&e.provider_id, &e.model_id) {
                e.cost_usd = Some(p.cost(e.input_tokens, e.output_tokens, e.cache_read_tokens, e.cache_creation_tokens));
                e.price_snapshot = Some(t.snapshot_id.clone());
            }
        }
        lock(&self.db).execute(
            &format!("INSERT INTO usage_events({COLS}) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"),
            params![e.ts, e.session_id, e.run_id, e.turn, e.provider_id, e.model_id, e.protocol, e.auth_kind, e.input_tokens, e.output_tokens, e.cache_read_tokens,
                e.cache_creation_tokens, e.reasoning_tokens, e.ttft_ms, e.total_ms, e.status, e.error_class, e.retries, e.bytes_up, e.bytes_down, e.price_snapshot,
                e.estimated as i64, e.cost_usd],
        ).map_err(s)?;
        for l in lock(&self.listeners).iter() { l(&e); }
        Ok(())
    }
    pub fn record_tool(&self, session_id: &str, tool: &str, duration_ms: i64, bytes_out: i64, truncated: bool, approval: &str) -> Result<(), String> {
        lock(&self.db).execute("INSERT INTO usage_tools(ts,session_id,tool,duration_ms,bytes_out,truncated,approval) VALUES(?,?,?,?,?,?,?)",
            params![now_ms(), session_id, tool, duration_ms, bytes_out, truncated as i64, approval]).map_err(s)?;
        Ok(())
    }
    pub fn record_conn(&self, session_id: &str, ws_up: i64, ws_down: i64, reconnects: i64, resumes: i64, snapshots: i64) -> Result<(), String> {
        lock(&self.db).execute("INSERT INTO usage_conns(ts,session_id,ws_up,ws_down,reconnects,resumes,snapshots) VALUES(?,?,?,?,?,?,?)",
            params![now_ms(), session_id, ws_up, ws_down, reconnects, resumes, snapshots]).map_err(s)?;
        Ok(())
    }

    pub fn events(&self, session: Option<&str>, from: i64, to: i64) -> Result<Vec<UsageEvent>, String> {
        let db = lock(&self.db);
        let sql = format!("SELECT {COLS} FROM usage_events WHERE ts >= ?1 AND ts < ?2 AND (?3 IS NULL OR session_id = ?3) ORDER BY ts, id");
        let mut st = db.prepare(&sql).map_err(s)?;
        let rows = st.query_map(params![from, to, session], row_to_event).map_err(s)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(s)
    }

    // ------------------------------------------------------------ quota banner
    pub fn note_quota(&self, n: crate::quota::QuotaNotice) { lock(&self.quota).insert(n.provider_id.clone(), n); }
    pub fn clear_quota(&self, provider_id: &str) { lock(&self.quota).remove(provider_id); }
    /// Active plan / balance notices (expired resets are dropped).
    pub fn quota_notices(&self, now: i64) -> Vec<Value> {
        let mut g = lock(&self.quota);
        g.retain(|_, n| n.resets_at_ms.is_none_or(|r| r > now));
        let mut v: Vec<_> = g.values().cloned().collect();
        v.sort_by(|a, b| a.provider_id.cmp(&b.provider_id));
        v.iter().map(|n| n.to_json()).collect()
    }

    // ------------------------------------------------------------ budget
    pub fn budget(&self) -> Value {
        lock(&self.db).query_row("SELECT v FROM usage_meta WHERE k='budget'", [], |r| r.get::<_, String>(0)).ok()
            .and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_else(|| json!({"session":{},"daily":{},"tzOffsetMinutes":0,"warnAt":0.8}))
    }
    pub fn set_budget(&self, patch: &Value) -> Result<Value, String> {
        let mut b = self.budget();
        for scope in ["session", "daily"] {
            if let Some(p) = patch.get(scope) {
                if p.is_null() { b[scope] = json!({}); continue; }
                let mut cur = b[scope].as_object().cloned().unwrap_or_default();
                for unit in ["tokens", "usd"] {
                    match p.get(unit) {
                        Some(Value::Null) => { cur.remove(unit); }
                        Some(v) if v.as_f64().is_some_and(|x| x > 0.0) => { cur.insert(unit.into(), v.clone()); }
                        Some(_) => return Err(format!("budget {scope}.{unit} must be a positive number or null")),
                        None => {}
                    }
                }
                b[scope] = Value::Object(cur);
            }
        }
        match patch.get("tzOffsetMinutes").and_then(|v| v.as_i64()) {
            Some(t) => b["tzOffsetMinutes"] = json!(t.clamp(-840, 840)),
            // No offset in this save: keep what was stored, and keep it ABSENT when it never was, so
            // the device default still applies instead of being frozen to the 0 in the default doc.
            None => match self.stored_tz_offset() {
                Some(t) => b["tzOffsetMinutes"] = json!(t),
                None => {
                    if let Some(o) = b.as_object_mut() {
                        o.remove("tzOffsetMinutes");
                    }
                }
            },
        }
        if let Some(w) = patch.get("warnAt").and_then(|v| v.as_f64()) { b["warnAt"] = json!(w.clamp(0.1, 0.99)); }
        lock(&self.db).execute("INSERT OR REPLACE INTO usage_meta(k,v) VALUES('budget',?)", params![b.to_string()]).map_err(s)?;
        lock(&self.approved).clear(); // new limits need fresh approval
        Ok(b)
    }
    /// Device wiring: where the daily rollover's UTC offset comes from. An offset the budget stores
    /// always wins; this is only the default, so a client that never sends one still rolls over at
    /// local midnight instead of 00:00 UTC.
    pub fn set_tz_offset_provider(&self, f: Arc<dyn Fn() -> Result<i64, String> + Send + Sync>) {
        *lock(&self.tz) = Some(f);
    }

    /// The offset the user's budget actually stores, or None when the key was never set. The default
    /// document in `budget()` carries `tzOffsetMinutes: 0`, so reading that would make every device
    /// look like UTC - which is the bug this exists to avoid.
    fn stored_tz_offset(&self) -> Option<i64> {
        lock(&self.db)
            .query_row("SELECT v FROM usage_meta WHERE k='budget'", [], |r| r.get::<_, String>(0))
            .ok()
            .and_then(|v| serde_json::from_str::<Value>(&v).ok())
            .and_then(|v| v["tzOffsetMinutes"].as_i64())
    }

    /// Minutes east of UTC for the daily rollover: an offset the budget actually stores, else the
    /// device offset, else 0 with a loud log line (never silently UTC without saying so).
    fn tz_offset_minutes(&self) -> i64 {
        if let Some(t) = self.stored_tz_offset() {
            return t;
        }
        match lock(&self.tz).as_ref().map(|f| f()) {
            Some(Ok(v)) => v,
            Some(Err(e)) => {
                log::warn!("REEV_USAGE_TZ fallback_utc: {e}");
                0
            }
            None => {
                log::warn!("REEV_USAGE_TZ fallback_utc: no tz offset provider registered; daily budget rolls over at 00:00 UTC");
                0
            }
        }
    }

    fn day_start(&self, now: i64) -> (i64, i64) {
        let tz = self.tz_offset_minutes() * 60_000;
        let start = ((now + tz).div_euclid(DAY_MS)) * DAY_MS - tz;
        (start, start.div_euclid(DAY_MS) + 1)
    }
    /// Evaluate the session and daily budgets as of `now`. Only configured limits appear.
    pub fn budget_status(&self, session_id: &str, now: i64) -> Result<Vec<BudgetStatus>, String> {
        let b = self.budget();
        let warn = b["warnAt"].as_f64().unwrap_or(0.8);
        let mut out = vec![];
        let (dstart, dkey) = self.day_start(now);
        for (scope, key, from) in [("session", session_id.to_string(), 0i64), ("daily", dkey.to_string(), dstart)] {
            let lim = &b[scope];
            if lim.as_object().is_none_or(|o| o.is_empty()) { continue; }
            let evs = self.events(if scope == "session" { Some(session_id) } else { None }, from, i64::MAX)?;
            let mut a = Agg::default();
            evs.iter().for_each(|e| a.add(e));
            for (unit, used) in [("tokens", a.total_tokens() as f64), ("usd", a.cost)] {
                let Some(limit) = lim[unit].as_f64() else { continue };
                let ratio = used / limit;
                let approved = lock(&self.approved).contains(&format!("{scope}:{key}:{unit}"));
                let level = if ratio >= 1.0 { Level::Exceeded } else if ratio >= warn { Level::Warn } else { Level::Ok };
                out.push(BudgetStatus { scope: scope.into(), key: key.clone(), unit: unit.into(), used, limit, ratio, level, approved });
            }
        }
        Ok(out)
    }
    /// The user approved going over a limit: lifts the hard stop for that scope until limits change.
    pub fn approve_overrun(&self, session_id: &str, now: i64) -> Result<usize, String> {
        let st = self.budget_status(session_id, now)?;
        let mut n = 0;
        for b in st.iter().filter(|b| b.level == Level::Exceeded) { lock(&self.approved).insert(format!("{}:{}:{}", b.scope, b.key, b.unit)); n += 1; }
        Ok(n)
    }

    // ------------------------------------------------------------ retention
    /// Roll raw events older than `days` into daily rollups, then delete them. Returns deleted raw rows.
    pub fn purge(&self, now: i64, days: i64) -> Result<usize, String> {
        let cutoff = now - days * DAY_MS;
        let old = self.events(None, 0, cutoff)?;
        let mut groups: HashMap<(i64, String, String), Agg> = HashMap::new();
        for e in &old { groups.entry((e.ts.div_euclid(DAY_MS), e.provider_id.clone(), e.model_id.clone())).or_default().add(e); }
        let db = lock(&self.db);
        // One transaction: the rollup add and the delete must land together. A process kill between them
        // (the phone can do that any time) would otherwise count the same events twice on the next purge.
        db.execute_batch("BEGIN IMMEDIATE").map_err(s)?;
        let run = || -> Result<usize, String> {
            for ((day, p, m), a) in &groups {
                db.execute("INSERT INTO usage_rollups(day,provider_id,model_id,calls,errors,input_tokens,output_tokens,cache_read,cache_creation,reasoning,cost_usd) VALUES(?,?,?,?,?,?,?,?,?,?,?)
                    ON CONFLICT(day,provider_id,model_id) DO UPDATE SET calls=calls+excluded.calls, errors=errors+excluded.errors, input_tokens=input_tokens+excluded.input_tokens,
                    output_tokens=output_tokens+excluded.output_tokens, cache_read=cache_read+excluded.cache_read, cache_creation=cache_creation+excluded.cache_creation,
                    reasoning=reasoning+excluded.reasoning, cost_usd=cost_usd+excluded.cost_usd",
                    params![day, p, m, a.calls, a.errors, a.input, a.output, a.cache_read, a.cache_creation, a.reasoning, a.cost]).map_err(s)?;
            }
            let n = db.execute("DELETE FROM usage_events WHERE ts < ?", params![cutoff]).map_err(s)?;
            db.execute("DELETE FROM usage_tools WHERE ts < ?", params![cutoff]).map_err(s)?;
            db.execute("DELETE FROM usage_conns WHERE ts < ?", params![cutoff]).map_err(s)?;
            Ok(n)
        };
        match run() {
            Ok(n) => { db.execute_batch("COMMIT").map_err(s)?; Ok(n) }
            Err(e) => { let _ = db.execute_batch("ROLLBACK"); Err(e) }
        }
    }
    /// Boot-time retention: roll raw rows older than `RETENTION_DAYS` into daily rollups and delete them.
    /// Never fails the caller (accounting must not stop the agent): errors are logged and 0 is returned.
    pub fn enforce_retention(&self, now: i64) -> usize {
        match self.purge(now, RETENTION_DAYS) {
            Ok(n) => { log::info!("REEV_USAGE retention purged={n} days={RETENTION_DAYS}"); n }
            Err(e) => { log::warn!("REEV_USAGE retention failed reason={e}"); 0 }
        }
    }
    /// User wipe: removes everything (events, rollups, tool and connection rows). Price snapshots and budget stay.
    pub fn wipe(&self) -> Result<(), String> {
        lock(&self.db).execute_batch("DELETE FROM usage_events; DELETE FROM usage_tools; DELETE FROM usage_conns; DELETE FROM usage_rollups;").map_err(s)
    }

    // ------------------------------------------------------------ views
    pub fn session_view(&self, session_id: &str, now: i64) -> Result<Value, String> {
        let evs = self.events(Some(session_id), 0, i64::MAX)?;
        let mut a = Agg::default();
        evs.iter().for_each(|e| a.add(e));
        let (tool_calls, tool_ms, tool_bytes, truncated, auto, asked, denied): (i64, i64, i64, i64, i64, i64, i64) = lock(&self.db).query_row(
            "SELECT count(*), coalesce(sum(duration_ms),0), coalesce(sum(bytes_out),0), coalesce(sum(truncated),0),
                    coalesce(sum(approval='auto'),0), coalesce(sum(approval='asked'),0), coalesce(sum(approval='denied'),0) FROM usage_tools WHERE session_id=?",
            params![session_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))).map_err(s)?;
        let (up, down, rec, res, snap): (i64, i64, i64, i64, i64) = lock(&self.db).query_row(
            "SELECT coalesce(sum(ws_up),0), coalesce(sum(ws_down),0), coalesce(sum(reconnects),0), coalesce(sum(resumes),0), coalesce(sum(snapshots),0) FROM usage_conns WHERE session_id=?",
            params![session_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).map_err(s)?;
        let wall = match (evs.first(), evs.last()) { (Some(f), Some(l)) => (l.ts + l.total_ms - f.ts).max(0), _ => 0 };
        let turns: Vec<Value> = evs.iter().map(|e| json!({"turn":e.turn,"model":e.model_id,"input":e.input_tokens,"cached":e.cache_read_tokens,"written":e.cache_creation_tokens,
            "output":e.output_tokens,"hitRate":e.hit_rate(),"ttftMs":e.ttft_ms,"totalMs":e.total_ms,"status":e.status})).collect();
        let mut v = a.to_json();
        v["sessionId"] = json!(session_id);
        v["wallMs"] = json!(wall);
        v["toolCalls"] = json!(tool_calls);
        v["toolMs"] = json!(tool_ms);
        v["toolBytesOut"] = json!(tool_bytes);
        v["toolTruncated"] = json!(truncated);
        v["toolApprovals"] = json!({"auto":auto,"asked":asked,"denied":denied});
        v["connection"] = json!({"bytesWsUp":up,"bytesWsDown":down,"reconnects":rec,"resumes":res,"snapshots":snap});
        v["turns"] = json!(turns);
        v["alerts"] = json!(self.session_alerts(&evs));
        v["budget"] = json!(self.budget_status(session_id, now)?.iter().map(|b| b.to_json()).collect::<Vec<_>>());
        Ok(v)
    }

    fn session_alerts(&self, evs: &[UsageEvent]) -> Vec<Value> {
        let mut out = vec![];
        // cache hit rate collapsed on a long session (usually a prefix bug)
        let ok: Vec<&UsageEvent> = evs.iter().filter(|e| e.status == "ok" && !e.estimated).collect();
        if let Some(last) = ok.last() {
            if ok.len() >= 3 && last.turn >= 3 && last.total_tokens() > 0 && last.hit_rate() < 0.30 {
                out.push(json!({"kind":"low_cache_hit","message":"Cache hit rate dropped below 30%: the prompt prefix probably changed.","hitRate":last.hit_rate(),"turn":last.turn}));
            }
        }
        let n = evs.len() as f64;
        let errs = evs.iter().filter(|e| e.status == "error").count() as f64;
        if evs.len() >= 10 && errs / n > 0.10 { out.push(json!({"kind":"high_error_rate","message":"More than 10% of model calls failed.","errorRate":errs / n})); }
        out
    }

    /// Global alerts: error rate > 10% (24h), p95 latency doubled vs the median of the previous 7 days.
    pub fn global_alerts(&self, now: i64) -> Result<Vec<Value>, String> {
        let mut out = vec![];
        let day = self.events(None, now - DAY_MS, i64::MAX)?;
        let prev = self.events(None, now - 8 * DAY_MS, now - DAY_MS)?;
        if day.len() >= 10 {
            let errs = day.iter().filter(|e| e.status == "error").count() as f64 / day.len() as f64;
            if errs > 0.10 { out.push(json!({"kind":"high_error_rate","message":"More than 10% of model calls failed in the last 24 hours.","errorRate":errs})); }
        }
        let mut today: Vec<i64> = day.iter().filter(|e| e.status == "ok").map(|e| e.total_ms).collect();
        let mut base: Vec<i64> = prev.iter().filter(|e| e.status == "ok").map(|e| e.total_ms).collect();
        if today.len() >= 5 && base.len() >= 10 {
            let (p95, med) = (pct(&mut today, 0.95).unwrap_or(0), pct(&mut base, 0.5).unwrap_or(0));
            if med > 0 && p95 >= 2 * med { out.push(json!({"kind":"slow_responses","message":"p95 latency is at least double the 7-day median.","p95Ms":p95,"medianMs":med})); }
        }
        Ok(out)
    }

    fn range(&self, args: &Value, now: i64) -> (i64, i64) {
        if let Some(o) = args["range"].as_object() {
            return (o.get("from").and_then(|v| v.as_i64()).unwrap_or(0), o.get("to").and_then(|v| v.as_i64()).unwrap_or(i64::MAX));
        }
        match args["range"].as_str().unwrap_or("day") {
            "week" => (now - 7 * DAY_MS, i64::MAX),
            "month" => (now - 30 * DAY_MS, i64::MAX),
            "all" => (0, i64::MAX),
            _ => (now - DAY_MS, i64::MAX),
        }
    }

    pub fn summary_view(&self, args: &Value, now: i64) -> Result<Value, String> {
        let (from, to) = self.range(args, now);
        let group = args["groupBy"].as_str().unwrap_or("model");
        if !["model", "provider", "day"].contains(&group) { return Err(format!("groupBy must be model, provider or day, got {group}")); }
        let tz = self.budget()["tzOffsetMinutes"].as_i64().unwrap_or(0) * 60_000;
        let evs = self.events(None, from, to)?;
        let mut total = Agg::default();
        let mut groups: std::collections::BTreeMap<String, Agg> = Default::default();
        let mut sessions: HashMap<String, Agg> = HashMap::new();
        for e in &evs {
            total.add(e);
            let k = match group { "model" => format!("{}/{}", e.provider_id, e.model_id), "provider" => e.provider_id.clone(),
                _ => day_label((e.ts + tz).div_euclid(DAY_MS)) };
            groups.entry(k).or_default().add(e);
            sessions.entry(e.session_id.clone()).or_default().add(e);
        }
        let mut rows: Vec<Value> = groups.iter().map(|(k, a)| { let mut j = a.to_json(); j["key"] = json!(k); j }).collect();
        // days older than raw retention come from rollups (tokens and cost only)
        let oldest_raw: Option<i64> = lock(&self.db).query_row("SELECT min(ts) FROM usage_events", [], |r| r.get(0)).ok().flatten();
        let mut rolled = vec![];
        {
            let db = lock(&self.db);
            let mut st = db.prepare("SELECT day,provider_id,model_id,calls,errors,input_tokens,output_tokens,cache_read,cache_creation,reasoning,cost_usd FROM usage_rollups WHERE day >= ?1 AND day < ?2 ORDER BY day").map_err(s)?;
            let lo = from.div_euclid(DAY_MS);
            let hi = if to == i64::MAX { i64::MAX } else { to.div_euclid(DAY_MS) + 1 };
            let it = st.query_map(params![lo, hi], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?, r.get::<_, i64>(6)?, r.get::<_, i64>(7)?, r.get::<_, i64>(8)?, r.get::<_, i64>(9)?, r.get::<_, f64>(10)?))).map_err(s)?;
            for r in it.flatten() {
                if oldest_raw.is_some_and(|o| r.0 * DAY_MS >= o.div_euclid(DAY_MS) * DAY_MS + DAY_MS) { continue; }
                rolled.push(json!({"key": match group { "model" => format!("{}/{}", r.1, r.2), "provider" => r.1.clone(), _ => day_label(r.0) },
                    "calls":r.3,"errorCalls":r.4,"inputTokens":r.5,"outputTokens":r.6,"cacheReadTokens":r.7,"cacheCreationTokens":r.8,"reasoningTokens":r.9,"costUsd":r.10,
                    "cacheHitRate":hit_rate(r.7, r.8, r.5),"rollup":true}));
            }
        }
        rows.extend(rolled);
        // top expensive sessions with reasons
        let mut top: Vec<(String, Agg)> = sessions.into_iter().collect();
        top.sort_by(|a, b| b.1.cost.partial_cmp(&a.1.cost).unwrap_or(std::cmp::Ordering::Equal).then(b.1.total_tokens().cmp(&a.1.total_tokens())));
        let top: Vec<Value> = top.into_iter().take(5).map(|(id, a)| {
            let mut why = vec![];
            if a.calls >= 3 && hit_rate(a.cache_read, a.cache_creation, a.input) < 0.30 { why.push("low cache hit rate"); }
            if a.retries > 0 || (a.calls > 0 && a.errors * 10 > a.calls) { why.push("retry or error loops"); }
            if a.calls > 0 && a.input / a.calls > 100_000 { why.push("very large prompts (big tool outputs?)"); }
            let mut j = a.to_json(); j["sessionId"] = json!(id); j["why"] = json!(why); j
        }).collect();
        Ok(json!({"range":args["range"],"groupBy":group,"total":total.to_json(),"groups":rows,"topSessions":top,"alerts":self.global_alerts(now)?,"priceSnapshotId":self.price_snapshot_id()}))
    }

    pub fn export(&self, args: &Value, now: i64) -> Result<Value, String> {
        let (from, to) = self.range(args, now);
        let evs = self.events(args["sessionId"].as_str(), from, to)?;
        match args["format"].as_str().unwrap_or("json") {
            "json" => Ok(json!({"format":"json","filename":"usage.json","count":evs.len(),"data":Value::Array(evs.iter().map(|e| e.to_json()).collect()).to_string()})),
            "csv" => {
                let head = "ts,session_id,run_id,turn,provider_id,model_id,protocol,auth_kind,input_tokens,output_tokens,cache_read_tokens,cache_creation_tokens,reasoning_tokens,ttft_ms,total_ms,status,error_class,retries,bytes_up,bytes_down,price_snapshot,estimated,cost_usd";
                let mut out = String::from(head);
                out.push('\n');
                for e in &evs {
                    let f = [e.ts.to_string(), csv(&e.session_id), csv(&e.run_id), e.turn.to_string(), csv(&e.provider_id), csv(&e.model_id), csv(&e.protocol), csv(&e.auth_kind),
                        e.input_tokens.to_string(), e.output_tokens.to_string(), e.cache_read_tokens.to_string(), e.cache_creation_tokens.to_string(), e.reasoning_tokens.to_string(),
                        e.ttft_ms.map(|v| v.to_string()).unwrap_or_default(), e.total_ms.to_string(), csv(&e.status), csv(&e.error_class), e.retries.to_string(),
                        e.bytes_up.to_string(), e.bytes_down.to_string(), csv(e.price_snapshot.as_deref().unwrap_or("")), (e.estimated as i32).to_string(),
                        e.cost_usd.map(|v| format!("{v:.6}")).unwrap_or_default()];
                    out.push_str(&f.join(","));
                    out.push('\n');
                }
                Ok(json!({"format":"csv","filename":"usage.csv","count":evs.len(),"data":out}))
            }
            o => Err(format!("format must be csv or json, got {o}")),
        }
    }

    /// RPC entry: `usage.session`, `usage.summary`, `usage.export`, `usage.budget.get`, `usage.budget.set`,
    /// `usage.budget.approve`, `usage.alerts`, `usage.wipe`, `usage.purge`. Only the budget methods and wipe/purge mutate.
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        self.call_at(method, args, now_ms())
    }
    pub fn call_at(&self, method: &str, args: &Value, now: i64) -> Result<Value, String> {
        match method {
            "usage.session" => self.session_view(args["sessionId"].as_str().ok_or("sessionId is required")?, now),
            "usage.summary" => self.summary_view(args, now),
            "usage.export" => self.export(args, now),
            "usage.quota" => Ok(json!({"notices":self.quota_notices(now)})),
            "usage.alerts" => Ok(json!({"alerts":self.global_alerts(now)?})),
            "usage.budget.get" => {
                let sid = args["sessionId"].as_str().unwrap_or("");
                Ok(json!({"budget":self.budget(),"status":self.budget_status(sid, now)?.iter().map(|b| b.to_json()).collect::<Vec<_>>()}))
            }
            "usage.budget.set" => Ok(json!({"budget":self.set_budget(args)?})),
            "usage.budget.approve" => Ok(json!({"approved":self.approve_overrun(args["sessionId"].as_str().ok_or("sessionId is required")?, now)?})),
            "usage.purge" => Ok(json!({"deleted":self.purge(now, args["days"].as_i64().unwrap_or(RETENTION_DAYS))?})),
            "usage.wipe" => { self.wipe()?; Ok(json!({"wiped":true})) }
            m => Err(format!("unknown usage method {m}")),
        }
    }
}

fn csv(v: &str) -> String {
    let v = v.replace(['\r', '\n'], " ");
    // CSV formula injection guard for spreadsheet apps
    let v = if v.starts_with(['=', '+', '-', '@']) { format!("'{v}") } else { v };
    if v.contains([',', '"']) { format!("\"{}\"", v.replace('"', "\"\"")) } else { v }
}
fn day_label(day: i64) -> String {
    // civil-from-days (Howard Hinnant)
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------------------------------------------------------------- recording client

#[derive(Debug, Clone, Default)]
pub struct CallCtx {
    pub session_id: String,
    pub run_id: String,
    pub turn: i64,
    pub provider_id: String,
    pub model_id: String,
    pub protocol: String,
    pub auth_kind: String,
}
pub type CtxFn = Arc<dyn Fn(&ModelRequest) -> CallCtx + Send + Sync>;

/// Default context: session = the request's own `session_id` (the first message id is only a last
/// resort for callers that do not know it), turn = number of assistant messages + 1, provider/model
/// from the selection.
///
/// The fallback is not a session key: the first message id changes when compaction replaces the head
/// of the view, so a session budget keyed on it silently reset mid-session.
pub fn default_ctx(req: &ModelRequest) -> CallCtx {
    use reev_agent_core::types::Role;
    let sel = req.model_selection.as_ref();
    CallCtx {
        session_id: req
            .session_id
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(|| req.messages.first().map(|m| m.id.clone()))
            .unwrap_or_default(),
        run_id: req.messages.iter().rev().find(|m| m.role == Role::User).and_then(|m| m.turn_id.clone()).unwrap_or_default(),
        turn: req.messages.iter().filter(|m| m.role == Role::User).count() as i64,
        provider_id: sel.and_then(|v| v["providerId"].as_str()).unwrap_or("").into(),
        model_id: sel.and_then(|v| v["modelId"].as_str()).map(String::from).or_else(|| req.model.clone()).unwrap_or_default(),
        protocol: String::new(),
        auth_kind: "api_key".into(),
    }
}

pub struct RecordingClient {
    inner: Arc<dyn ModelClient>,
    store: Arc<UsageStore>,
    ctx: CtxFn,
    enforce_budget: bool,
    on_budget: Mutex<Vec<Box<dyn Fn(&BudgetStatus) + Send + Sync>>>,
    last_level: Mutex<HashMap<String, Level>>,
}
impl RecordingClient {
    pub fn new(inner: Arc<dyn ModelClient>, store: Arc<UsageStore>) -> Self {
        Self { inner, store, ctx: Arc::new(default_ctx), enforce_budget: true, on_budget: Default::default(), last_level: Default::default() }
    }
    pub fn with_ctx(mut self, f: impl Fn(&ModelRequest) -> CallCtx + Send + Sync + 'static) -> Self { self.ctx = Arc::new(f); self }
    pub fn enforce_budget(mut self, on: bool) -> Self { self.enforce_budget = on; self }
    /// Called when a budget crosses into `warn` or `exceeded` (once per level change).
    pub fn on_budget(&self, f: impl Fn(&BudgetStatus) + Send + Sync + 'static) { lock(&self.on_budget).push(Box::new(f)); }

    fn check_budget(&self, session: &str) -> Result<(), ModelError> {
        let st = match self.store.budget_status(session, now_ms()) { Ok(s) => s, Err(_) => return Ok(()) };
        let mut stop: Option<&BudgetStatus> = None;
        for b in &st {
            let k = format!("{}:{}:{}", b.scope, b.key, b.unit);
            let prev = lock(&self.last_level).insert(k, b.level).unwrap_or(Level::Ok);
            if b.level != Level::Ok && prev != b.level { for f in lock(&self.on_budget).iter() { f(b); } }
            if b.level == Level::Exceeded && !b.approved && stop.is_none() { stop = Some(b); }
        }
        match stop {
            Some(b) => Err(ModelError { kind: "budget_exceeded".into(), retryable: false,
                message: format!("{} {} budget reached ({:.2} of {:.2}); approve to continue", b.scope, b.unit, b.used, b.limit) }),
            None => Ok(()),
        }
    }
}

fn estimate_tokens(bytes: usize) -> i64 { (bytes as i64 + 3) / 4 }

impl ModelClient for RecordingClient {
    fn stream_timeout_ms(&self) -> Option<u64> { self.inner.stream_timeout_ms() }
    fn last_call_timings(&self) -> Option<(u64, u64)> { self.inner.last_call_timings() }
    fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { self.inner.context_window(model, selection) }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let ctx = (self.ctx)(req);
        if self.enforce_budget { self.check_budget(&ctx.session_id)?; }
        let up = serde_json::to_vec(&json!({"s":req.system,"m":to_wire_messages(&req.messages),"t":req.tools.iter().map(|t| json!({"n":t.name,"d":t.description,"i":t.input_schema})).collect::<Vec<_>>()})).map(|v| v.len()).unwrap_or(0);
        let start = Instant::now();
        let ts = now_ms();
        let (mut ttft, mut usage, mut down, mut reasoning_chars) = (None::<i64>, None, 0usize, 0usize);
        let res = self.inner.stream(req, cancel, &mut |ev| {
            if ttft.is_none() && matches!(ev, ModelEvent::Text(_) | ModelEvent::Reasoning(_) | ModelEvent::ToolCall(_)) { ttft = Some(start.elapsed().as_millis() as i64); }
            match &ev {
                ModelEvent::Usage(u) => usage = Some(u.clone()),
                ModelEvent::Text(t) => down += t.len(),
                ModelEvent::Reasoning(t) => { down += t.len(); reasoning_chars += t.chars().count(); }
                ModelEvent::ToolCall(c) => down += serde_json::to_string(&c.input).map(|s| s.len()).unwrap_or(0) + c.name.len(),
                #[allow(unreachable_patterns)]
                _ => {}
            }
            emit(ev);
        });
        let (status, error_class) = match &res {
            Ok(StopReason::Cancelled) => ("cancelled", String::new()),
            Ok(_) => if cancel.load(Ordering::SeqCst) { ("cancelled", String::new()) } else { ("ok", String::new()) },
            Err(e) => ("error", e.kind.clone()),
        };
        let mut ev = UsageEvent {
            ts, session_id: ctx.session_id, run_id: ctx.run_id, turn: ctx.turn, provider_id: ctx.provider_id, model_id: ctx.model_id, protocol: ctx.protocol, auth_kind: ctx.auth_kind,
            ttft_ms: ttft, total_ms: start.elapsed().as_millis() as i64, status: status.into(), error_class, bytes_up: up as i64, bytes_down: down as i64, ..Default::default()
        };
        match usage {
            Some(u) => {
                ev.input_tokens = u.input_tokens as i64; ev.output_tokens = u.output_tokens as i64; ev.cache_read_tokens = u.cache_read_tokens as i64;
                // Cache writes are billed at 1.25x and they are the denominator's other half: dropping them made the
                // column always 0, the hit rate too high (0.9 where 0.59 is true), the token total too low and the
                // budget undercount.
                ev.cache_creation_tokens = u.cache_creation as i64;
                ev.reasoning_tokens = u.reasoning_tokens as i64;
            }
            None => { ev.estimated = true; ev.input_tokens = estimate_tokens(up); ev.output_tokens = estimate_tokens(down); }
        }
        if ev.reasoning_tokens == 0 && reasoning_chars > 0 { ev.reasoning_tokens = estimate_tokens(reasoning_chars); }
        match &res {
            Err(e) => { if let Some(n) = crate::quota::classify(&ev.provider_id, &e.kind, &e.message, ev.ts) { self.store.note_quota(n); } }
            Ok(_) if ev.status == "ok" => self.store.clear_quota(&ev.provider_id),
            _ => {}
        }
        let _ = self.store.record(ev); // accounting must never fail a model call
        res
    }
}

#[cfg(all(test, feature = "cscontext"))]
mod gate_price_tests {
    use super::*;

    #[test]
    fn price_maps_to_gate_multipliers() {
        // an Anthropic-style price: read 0.1x, write 1.25x
        let p = Price { input: 3.0, output: 15.0, cache_read: 0.3, cache_write: 3.75 };
        let g = p.gate_pricing().unwrap();
        assert!((g.cache_read - 0.1).abs() < 1e-9 && (g.cache_write - 1.25).abs() < 1e-9);
        // a cheaper-read model
        let p2 = Price { input: 5.0, output: 25.0, cache_read: 0.125, cache_write: 6.25 };
        assert!((p2.gate_pricing().unwrap().cache_read - 0.025).abs() < 1e-9);
        // a model with no cache prices: no discount, no premium
        let p3 = Price { input: 1.0, output: 4.0, cache_read: 0.0, cache_write: 0.0 };
        let g3 = p3.gate_pricing().unwrap();
        assert_eq!((g3.cache_read, g3.cache_write), (1.0, 1.0));
        // unpriced model keeps the default config
        let none = Price::default();
        assert!(none.gate_pricing().is_none());
        assert_eq!(none.gate_cfg().pricing.cache_read, reev_context::cscontext::Pricing::default().cache_read);
        assert_eq!(p2.gate_cfg().pricing.cache_read, g_read(&p2));
    }
    fn g_read(p: &Price) -> f64 { p.gate_pricing().unwrap().cache_read }

    #[test]
    fn table_lookup_feeds_the_gate() {
        let cat = serde_json::json!({"prov":{"models":{"m1":{"cost":{"input":3.0,"output":15.0,"cache_read":0.3,"cache_write":3.75}}}}});
        let t = PriceTable::from_catalog(&cat, "snap");
        let cfg = t.get("prov", "m1").unwrap().gate_cfg();
        assert!((cfg.pricing.cache_read - 0.1).abs() < 1e-9);
        assert!(t.get("prov", "unknown").is_none());
    }
}
