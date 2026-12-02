//! Wiring for the cost-gated microcompact: model prices from the usage store -> gate config, and the Recall tool
//! over the shared [`RecallStore`]. An unpriced model gets no gate (capacity-only compaction stays on).
use reev_agent_core::microcompact::CfgFor;
use reev_agent_models::usage::{Price, UsageStore};
use reev_context::cscontext::{CostAwareCfg, Pricing};
use std::sync::Arc;

/// Persistent recall backend (reev-data SQLite, LRU-bounded). Errors read as failure so memory takes over.
pub struct SqliteRecall(pub reev_data::recall::RecallStore);
impl reev_agent_core::RecallBackend for SqliteRecall {
    fn put(&self, session_id: &str, id: &str, text: &str) -> bool {
        matches!(self.0.put(session_id, id, text), Ok(o) if o.stored)
    }
    fn get_by_id(&self, id: &str) -> Option<String> {
        self.0.get_by_id(id).ok().flatten()
    }
}

/// Recall store backed by `path`; falls back to memory only when the file cannot be opened.
pub fn recall_store(path: &std::path::Path) -> Arc<reev_agent_core::RecallStore> {
    match reev_data::recall::RecallStore::open(path, Default::default()) {
        Ok(s) => reev_agent_core::RecallStore::with_backend(Arc::new(SqliteRecall(s))),
        Err(e) => {
            eprintln!("reev: recall store unavailable ({e}), using memory");
            reev_agent_core::RecallStore::new()
        }
    }
}

/// Cache read/write prices as multiples of the input price; `None` when the model is unpriced.
pub fn gate_pricing(p: &Price) -> Option<Pricing> {
    if !(p.input.is_finite() && p.input > 0.0) {
        return None;
    }
    let read = if p.cache_read > 0.0 { p.cache_read / p.input } else { 1.0 };
    let write = if p.cache_write > 0.0 { p.cache_write / p.input } else { 1.0 };
    Some(Pricing::from_multipliers(read.min(write), write))
}

/// USD cost of `usage` for the session's model from the price table (per-million prices); `None` = unpriced.
pub fn automation_cost(usage: Arc<UsageStore>) -> reev_agent_core::automation::CostFn {
    Arc::new(move |sel, model, u| {
        let (prov, mid) = match sel {
            Some(s) => (s["providerId"].as_str().unwrap_or("").to_string(), s["modelId"].as_str().unwrap_or("").to_string()),
            None => (String::new(), model.unwrap_or("").to_string()),
        };
        let p = usage.price_for(&prov, &mid)?;
        Some(p.cost(u.input_tokens as i64, u.output_tokens as i64, u.cache_read_tokens as i64, u.cache_creation as i64))
    })
}

/// Scheduler store (reev-extensions) as the automation runner's port. `dir` = `<home>/.zcode/v2`, the same
/// directory the `scheduler/*` RPC channel uses.
pub struct SchedulerPort(pub reev_extensions::scheduler::Scheduler);
fn push_json(p: Option<reev_extensions::scheduler::Push>) -> Option<serde_json::Value> {
    p.map(|x| serde_json::json!({"kind": x.kind, "automationId": x.automation_id, "runId": x.run_id, "body": x.body}))
}
impl reev_agent_core::AutomationPort for SchedulerPort {
    fn recover(&self, now: i64) -> usize { self.0.recover(now).unwrap_or(0) }
    fn tick(&self, now: i64) -> Result<Vec<serde_json::Value>, String> { self.0.tick(now) }
    fn tick_with(&self, now: i64, off_peak: bool) -> Result<Vec<serde_json::Value>, String> { self.0.tick_with(now, off_peak) }
    fn budget_check(&self, run: &str, turns: u64, tokens: u64, usd: f64) -> Option<String> { self.0.budget_exceeded(run, turns, tokens, usd).map(String::from) }
    fn run_started(&self, r: &str, s: &str) { let _ = self.0.run_started(r, s); }
    fn needs_approval(&self, r: &str, w: &str, now: i64) -> Option<serde_json::Value> { push_json(self.0.run_needs_approval(r, w, now).ok().flatten()) }
    fn run_finished(&self, r: &str, st: &str, sum: &str, files: &[String], cost: f64, dur: i64, now: i64) -> Option<serde_json::Value> {
        push_json(self.0.run_finished(r, st, sum, files, cost, dur, now).ok().flatten())
    }
    fn run_status(&self, r: &str) -> Option<String> {
        self.0.runs(None, 1000).into_iter().find(|x| x["runId"] == r).and_then(|x| x["status"].as_str().map(String::from))
    }
}

pub fn cfg_for(usage: Arc<UsageStore>) -> CfgFor {
    Arc::new(move |sel, model| {
        let (prov, mid) = match sel {
            Some(s) => (s["providerId"].as_str().unwrap_or("").to_string(), s["modelId"].as_str().unwrap_or("").to_string()),
            None => (String::new(), model.unwrap_or("").to_string()),
        };
        let price = usage.price_for(&prov, &mid)?;
        Some(CostAwareCfg { pricing: gate_pricing(&price)?, ..Default::default() })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices_become_multipliers_and_unpriced_models_get_no_gate() {
        let p = Price { input: 3.0, output: 15.0, cache_read: 0.3, cache_write: 3.75 };
        let g = gate_pricing(&p).unwrap();
        assert!((g.cache_read - 0.1).abs() < 1e-9 && (g.cache_write - 1.25).abs() < 1e-9);
        let cheap_read = Price { input: 1.0, output: 4.0, cache_read: 0.025, cache_write: 1.25 };
        assert!((gate_pricing(&cheap_read).unwrap().cache_read - 0.025).abs() < 1e-9);
        assert!(gate_pricing(&Price::default()).is_none());
    }

    #[test]
    fn recall_survives_a_restart_and_falls_back_to_memory_when_the_file_is_unusable() {
        let dir = std::env::temp_dir().join(format!("recall-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("recall.sqlite");
        recall_store(&path).put("s1", "s1/c0", "الأصل".into());
        assert_eq!(recall_store(&path).get("s1/c0").as_deref(), Some("الأصل"), "second open = restart");
        let bad = recall_store(&dir); // a directory is not a database
        bad.put("s2", "s2/c1", "x".into());
        assert_eq!(bad.get("s2/c1").as_deref(), Some("x"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cfg_for_uses_the_selected_models_price() {
        let usage = Arc::new(UsageStore::in_memory().unwrap());
        let cat = serde_json::json!({"p": {"models": {"m": {"cost": {"input": 2.0, "output": 8.0, "cache_read": 0.05, "cache_write": 2.5}}}}});
        usage.set_prices(reev_agent_models::usage::PriceTable::from_catalog(&cat, "t")).unwrap();
        let f = cfg_for(usage);
        let c = f(Some(&serde_json::json!({"providerId": "p", "modelId": "m"})), None).unwrap();
        assert!((c.pricing.cache_read - 0.025).abs() < 1e-9);
        assert!(f(Some(&serde_json::json!({"providerId": "p", "modelId": "nope"})), None).is_none());
    }
}
