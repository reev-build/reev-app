//! Remote model catalog (models.dev format) with conditional refresh and an on-disk cache, plus live `/models`
//! discovery. Model lists and endpoints therefore update without code changes: the catalog supplies provider
//! base URLs, limits and capabilities; the provider's own `/models` endpoint supplies what the account can use.
use crate::error::{AuthError, Result};
use crate::http::{Body, Http};
use crate::providers::Protocol;
use crate::util::{truncate, unix_now};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

pub const MODELS_DEV_URL: &str = "https://models.dev/api.json";

/// One model as REEV needs it. Used for static, catalog and live sources alike.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub context: Option<u64>,
    pub max_output: Option<u64>,
    pub reasoning: bool,
    pub tool_call: bool,
    pub vision: bool,
    pub free: bool,
    /// Wire protocol this model must use, when the provider serves several (e.g. OpenCode Zen).
    pub protocol: Option<Protocol>,
    pub deprecated: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CatalogModel {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub reasoning: bool,
    #[serde(default)]
    pub tool_call: bool,
    #[serde(default)]
    pub limit: Option<Value>,
    #[serde(default)]
    pub modalities: Option<Value>,
    #[serde(default)]
    pub cost: Option<Value>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CatalogProvider {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub api: Option<String>,
    #[serde(default)]
    pub env: Vec<String>,
    #[serde(default)]
    pub npm: Option<String>,
    #[serde(default)]
    pub models: BTreeMap<String, CatalogModel>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Catalog {
    pub providers: BTreeMap<String, CatalogProvider>,
}

impl CatalogModel {
    pub fn to_entry(&self) -> ModelEntry {
        let lim = |k: &str| self.limit.as_ref().and_then(|l| l.get(k)).and_then(|v| v.as_u64());
        let vision = self
            .modalities
            .as_ref()
            .and_then(|m| m.get("input"))
            .and_then(|i| i.as_array())
            .map(|a| a.iter().any(|x| x.as_str() == Some("image")))
            .unwrap_or(false);
        let free = self.cost.as_ref().map(|c| c.get("input").and_then(|v| v.as_f64()) == Some(0.0) && c.get("output").and_then(|v| v.as_f64()) == Some(0.0)).unwrap_or(false);
        ModelEntry {
            id: self.id.clone(),
            name: if self.name.is_empty() { self.id.clone() } else { self.name.clone() },
            context: lim("context"),
            max_output: lim("output"),
            reasoning: self.reasoning,
            tool_call: self.tool_call,
            vision,
            free,
            protocol: None,
            deprecated: self.status.as_deref() == Some("deprecated"),
        }
    }
}

impl Catalog {
    pub fn provider(&self, id: &str) -> Option<&CatalogProvider> {
        self.providers.get(id)
    }
    pub fn models_of(&self, id: &str) -> Vec<ModelEntry> {
        self.providers
            .get(id)
            .map(|p| {
                let mut v: Vec<ModelEntry> = p.models.iter().map(|(k, m)| { let mut e = m.to_entry(); if e.id.is_empty() { e.id = k.clone(); } e }).collect();
                v.retain(|m| !m.deprecated);
                v
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshOutcome {
    Updated,
    NotModified,
    /// Cache still fresh, no request made.
    Fresh,
    /// Network/parse failure: the previous (possibly empty) catalog stays in use.
    Failed(String),
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct Meta {
    etag: Option<String>,
    fetched_at: u64,
}

pub struct CatalogStore {
    pub url: String,
    dir: PathBuf,
    pub ttl_secs: u64,
    current: RwLock<Arc<Catalog>>,
    meta: RwLock<Meta>,
}

impl CatalogStore {
    /// Loads the cached copy (if any) so the app works offline.
    pub fn open(url: &str, dir: impl Into<PathBuf>, ttl_secs: u64) -> Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(|e| AuthError::Storage(e.to_string()))?;
        let s = CatalogStore { url: url.into(), dir, ttl_secs, current: RwLock::new(Arc::new(Catalog::default())), meta: RwLock::new(Meta::default()) };
        if let Ok(body) = std::fs::read_to_string(s.body_path()) {
            if let Ok(c) = serde_json::from_str::<Catalog>(&body) {
                *s.current.write().unwrap() = Arc::new(c);
                if let Ok(m) = std::fs::read_to_string(s.meta_path()).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Meta>(&t).map_err(|e| e.to_string())) {
                    *s.meta.write().unwrap() = m;
                }
            }
        }
        Ok(s)
    }
    fn body_path(&self) -> PathBuf {
        self.dir.join("catalog.json")
    }
    fn meta_path(&self) -> PathBuf {
        self.dir.join("catalog.meta.json")
    }
    pub fn get(&self) -> Arc<Catalog> {
        self.current.read().unwrap().clone()
    }

    pub fn refresh(&self, http: &Http, force: bool) -> RefreshOutcome {
        let meta = self.meta.read().unwrap().clone();
        if !force && meta.fetched_at != 0 && unix_now() < meta.fetched_at + self.ttl_secs && !self.get().providers.is_empty() {
            return RefreshOutcome::Fresh;
        }
        let mut headers: Vec<(&str, &str)> = vec![("Accept", "application/json")];
        let inm;
        if let (Some(e), false) = (&meta.etag, self.get().providers.is_empty()) {
            inm = e.clone();
            headers.push(("If-None-Match", &inm));
        }
        let r = match http.request("GET", &self.url, &headers, Body::None) {
            Ok(r) => r,
            Err(e) => return RefreshOutcome::Failed(e.to_string()),
        };
        match r.status {
            304 => {
                self.save_meta(Meta { etag: meta.etag, fetched_at: unix_now() });
                RefreshOutcome::NotModified
            }
            200 => match serde_json::from_str::<Catalog>(&r.body) {
                // Never replace a good catalog with an empty/garbage one.
                Ok(c) if !c.providers.is_empty() => {
                    if let Err(e) = atomic_write(&self.body_path(), r.body.as_bytes()) {
                        return RefreshOutcome::Failed(e.to_string());
                    }
                    *self.current.write().unwrap() = Arc::new(c);
                    self.save_meta(Meta { etag: r.etag, fetched_at: unix_now() });
                    RefreshOutcome::Updated
                }
                Ok(_) => RefreshOutcome::Failed("catalog was empty".into()),
                Err(e) => RefreshOutcome::Failed(format!("catalog parse: {e}")),
            },
            s => RefreshOutcome::Failed(format!("http {s}: {}", truncate(&r.body, 120))),
        }
    }

    fn save_meta(&self, m: Meta) {
        let _ = atomic_write(&self.meta_path(), serde_json::to_string(&m).unwrap_or_default().as_bytes());
        *self.meta.write().unwrap() = m;
    }
}

pub fn atomic_write(path: &std::path::Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).map_err(|e| AuthError::Storage(e.to_string()))?;
    f.write_all(data).and_then(|_| f.sync_all()).map_err(|e| AuthError::Storage(e.to_string()))?;
    std::fs::rename(&tmp, path).map_err(|e| AuthError::Storage(e.to_string()))
}

fn protocol_of(s: &str) -> Option<Protocol> {
    match s {
        "chat-completions" | "chat_completions" | "openai" => Some(Protocol::OpenAiChat),
        "messages" | "anthropic" => Some(Protocol::AnthropicMessages),
        "responses" => Some(Protocol::OpenAiResponses),
        _ => None,
    }
}

/// Parse a provider's `/models` response. Handles OpenAI style (`data[]`), OpenCode Zen (`data[]` with
/// `recommended_api`, `type`), and ChatGPT style (`models[]` with `slug`/`visibility`).
pub fn parse_live_models(v: &Value) -> Vec<ModelEntry> {
    let arr = v.get("data").or_else(|| v.get("models")).and_then(|d| d.as_array()).cloned().unwrap_or_default();
    arr.iter()
        .filter(|m| m.get("visibility").map(|x| x.as_str() == Some("list")).unwrap_or(true))
        .filter(|m| m.get("type").map(|t| matches!(t.as_str(), Some("chat") | Some("language"))).unwrap_or(true))
        .filter_map(|m| {
            let id = m.get("id").or_else(|| m.get("slug"))?.as_str()?.to_string();
            let name = m.get("name").or_else(|| m.get("display_name")).and_then(|x| x.as_str()).unwrap_or(&id).to_string();
            let lim = |k: &str| m.pointer(&format!("/limit/{k}")).and_then(|x| x.as_u64()).or_else(|| if k == "context" { m.get("context_window").and_then(|x| x.as_u64()) } else { None });
            let vision = m
                .pointer("/modalities/input")
                .or_else(|| m.get("input_modalities"))
                .and_then(|a| a.as_array())
                .map(|a| a.iter().any(|x| x.as_str() == Some("image")))
                .unwrap_or(false);
            let price = |dir: &str| m.pointer(&format!("/cost/text/{dir}/price")).and_then(|x| x.as_f64()).or_else(|| m.pointer(&format!("/cost/{dir}")).and_then(|x| x.as_f64()));
            Some(ModelEntry {
                id,
                name,
                context: lim("context"),
                max_output: lim("output"),
                reasoning: m.get("reasoning").and_then(|x| x.as_bool()).unwrap_or(false) || m.get("supported_reasoning_levels").is_some(),
                tool_call: m.get("tool_call").and_then(|x| x.as_bool()).unwrap_or(true),
                vision,
                free: price("input") == Some(0.0) && price("output") == Some(0.0),
                protocol: m.get("recommended_api").and_then(|x| x.as_str()).and_then(protocol_of),
                deprecated: m.get("status").and_then(|x| x.as_str()) == Some("deprecated"),
            })
        })
        .collect()
}

pub fn fetch_live_models(http: &Http, url: &str, auth_header: Option<(&str, &str)>) -> Result<Vec<ModelEntry>> {
    let mut h: Vec<(&str, &str)> = vec![("Accept", "application/json")];
    if let Some(a) = auth_header {
        h.push(a);
    }
    let v = http.json("GET", url, &h, Body::None)?;
    let m = parse_live_models(&v);
    if m.is_empty() {
        return Err(AuthError::Protocol("provider returned no models".into()));
    }
    Ok(m)
}

/// Live list is authoritative for availability and protocol; catalog fills in limits/capabilities it lacks.
pub fn merge_models(live: Vec<ModelEntry>, catalog: &[ModelEntry]) -> Vec<ModelEntry> {
    live.into_iter()
        .map(|mut m| {
            if let Some(c) = catalog.iter().find(|c| c.id == m.id) {
                m.context = m.context.or(c.context);
                m.max_output = m.max_output.or(c.max_output);
                m.reasoning |= c.reasoning;
                m.vision |= c.vision;
                m.tool_call |= c.tool_call;
            }
            m
        })
        .collect()
}
