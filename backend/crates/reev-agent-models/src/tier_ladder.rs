//! The "retry with stronger model" ladder: an ordered weakest -> strongest list of the user's usable models.
//!
//! Ordering, from the router's own signals (not the advisory T0..T3 lists, which stay empty):
//! 1. If the routing policy names `cheap_model` and `hard_model`, those two are the ladder (cheap then hard).
//! 2. Otherwise the user's usable catalog models (connected account / saved key / keyless), ordered by output price
//!    ascending when a price is known. Models without a price go after priced ones, in catalog order (strength unknown,
//!    never guessed).
//! Rung order for one press: same model with the next higher reasoning level first, then (at the model's top level)
//! the next model rung at the ladder's own entry level. A current model that is not on the ladder
//! gets `None` (the host disables the button) rather than a guess. Returns a protocol `modelSelection`:
//! `{providerId, modelId, options:{reasoningLevel}?}` with the target's entry level.
//!
//! The entry level is one below the model's highest declared level (`ladder_entry_level`), not the catalog's
//! `defaultLevel`: the catalog default is the highest declared value (reference `completeNewModelSelection`,
//! `values.at(-1)`), and entering a rung there would leave nothing to step up to inside that model.
use crate::directory::ProviderDirectory;
use crate::routing::RoutePolicy;
use crate::usage::UsageStore;
use serde_json::{json, Value};
use std::sync::Arc;

pub type TierLadderFn = Arc<dyn Fn(&Value) -> Option<Value> + Send + Sync>;

pub struct TierLadder { dir: Arc<ProviderDirectory>, usage: Option<Arc<UsageStore>>, policy: Option<RoutePolicy> }
impl TierLadder {
    pub fn new(dir: Arc<ProviderDirectory>) -> Self { Self { dir, usage: None, policy: None } }
    pub fn with_prices(mut self, usage: Arc<UsageStore>) -> Self { self.usage = Some(usage); self }
    pub fn with_routing(mut self, policy: RoutePolicy) -> Self { self.policy = Some(policy); self }

    /// Weakest -> strongest selections, recomputed each call (providers and prices change at runtime).
    pub fn ladder(&self) -> Vec<Value> {
        let rules = self.dir.rules();
        let catalog = self.dir.usable_catalog(&rules);
        let sel_of = |pid: &str, mid: &str| -> Option<Value> {
            let e = catalog.iter().find(|e| e["ref"]["providerId"] == pid && e["ref"]["modelId"] == mid)?;
            let mut s = json!({"providerId": pid, "modelId": mid});
            if let Some(l) = ladder_entry_level(e) { s["options"] = json!({"reasoningLevel": l}); }
            Some(s)
        };
        if let Some(p) = &self.policy {
            if let (Some(c), Some(h)) = (&p.cheap_model, &p.hard_model) {
                let split = |m: &str| m.split_once('/').map(|(a, b)| (a.to_string(), b.to_string()));
                if let (Some((cp, cm)), Some((hp, hm))) = (split(c), split(h)) {
                    let v: Vec<Value> = [sel_of(&cp, &cm), sel_of(&hp, &hm)].into_iter().flatten().collect();
                    if v.len() == 2 { return v; }
                }
            }
        }
        let mut rows: Vec<(Option<f64>, usize, Value)> = catalog.iter().enumerate().filter_map(|(i, e)| {
            let (pid, mid) = (e["ref"]["providerId"].as_str()?, e["ref"]["modelId"].as_str()?);
            let price = self.usage.as_ref().and_then(|u| u.price_for(pid, mid)).map(|p| p.output);
            Some((price, i, sel_of(pid, mid)?))
        }).collect();
        rows.sort_by(|a, b| match (a.0, b.0) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.1.cmp(&b.1),
        });
        rows.into_iter().map(|r| r.2).collect()
    }
    /// Next stronger selection for `current` (`{providerId, modelId, options:{reasoningLevel}?}`):
    /// 1. same model, next higher reasoning level (cheapest upgrade: same prompt cache, same provider);
    /// 2. when the model is at its top level, the next model rung at that model's entry level;
    /// 3. `None` at the top of the ladder, or for a model that is not usable / not on the ladder (no guess).
    /// A missing current level counts as the model's entry level.
    pub fn next_stronger(&self, current: &Value) -> Option<Value> {
        let rules = self.dir.rules();
        let catalog = self.dir.usable_catalog(&rules);
        let e = catalog.iter().find(|e| e["ref"]["providerId"] == current["providerId"] && e["ref"]["modelId"] == current["modelId"])?;
        let levels = ordered_levels(e);
        if !levels.is_empty() {
            let cur = current["options"]["reasoningLevel"].as_str().map(String::from).or_else(|| ladder_entry_level(e)).unwrap_or_default();
            let cur = cur.as_str();
            if let Some(i) = levels.iter().position(|l| l == cur) {
                if let Some(next) = levels.get(i + 1) {
                    return Some(json!({"providerId": current["providerId"], "modelId": current["modelId"], "options": {"reasoningLevel": next}}));
                }
            }
        }
        let l = self.ladder();
        let i = l.iter().position(|s| s["providerId"] == current["providerId"] && s["modelId"] == current["modelId"])?;
        l.get(i + 1).cloned()
    }
    /// Closure for `EngineConfig.tier_ladder`.
    pub fn into_fn(self) -> TierLadderFn { let me = Arc::new(self); Arc::new(move |cur| me.next_stronger(cur)) }
}

/// The level the ladder enters a model at: one below its highest declared level when it declares more than one,
/// so a press can step up inside the model (which is the ladder's point). A single declared level is the entry;
/// a model that declares none gets no level.
fn ladder_entry_level(entry: &Value) -> Option<String> {
    let levels = ordered_levels(entry);
    match levels.len() {
        0 => None,
        1 => levels.into_iter().next(),
        n => levels.into_iter().nth(n - 2),
    }
}

/// Reasoning levels weakest -> strongest. Known names are ranked; if any name is unknown the declared order is kept.
fn ordered_levels(entry: &Value) -> Vec<String> {
    let declared: Vec<String> = entry["reasoning"]["levels"].as_array().map(|a| a.iter().filter_map(|x| x["value"].as_str().map(String::from)).collect()).unwrap_or_default();
    let rank = |l: &str| ["disabled", "none", "off", "minimal", "low", "enabled", "medium", "high", "xhigh", "max"].iter().position(|k| *k == l);
    if declared.iter().all(|l| rank(l).is_some()) { let mut v = declared; v.sort_by_key(|l| rank(l)); v } else { declared }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn entry_level_is_one_below_the_top() {
        let e = |levels: Value| json!({"reasoning": {"levels": levels}});
        assert_eq!(ladder_entry_level(&e(json!([{"value":"low"},{"value":"high"},{"value":"max"}]))), Some("high".into()));
        assert_eq!(ladder_entry_level(&e(json!([{"value":"disabled"},{"value":"enabled"}]))), Some("disabled".into()), "disabled/enabled enters at disabled");
        assert_eq!(ladder_entry_level(&e(json!([{"value":"only"}]))), Some("only".into()), "a single level is the entry");
        assert_eq!(ladder_entry_level(&e(json!([]))), None);
    }
}
