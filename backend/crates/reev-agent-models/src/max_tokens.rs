//! Adaptive `max_output_tokens` (OFF by default).
//!
//! Learns, per provider+model, how long answers really are and clamps the request cap to
//! `max(floor, factor * p95)`, never above the configured cap and never above the room left in the context
//! window. A cap-hit (stop = max_tokens) is recorded at the cap itself, so the estimate grows by itself. When a
//! clamped call stops on the cap before emitting anything, the adapter retries once at the full cap.
//! Cheap providers bill output only for what is produced, so the saving is mostly headroom hygiene (less
//! runaway output, less context pressure); it is shipped disabled until measured.
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Debug, Clone)]
pub struct MaxTokensConfig { pub window: usize, pub min_samples: usize, pub factor: f64, pub floor: u64 }
impl Default for MaxTokensConfig { fn default() -> Self { Self { window: 50, min_samples: 8, factor: 3.0, floor: 4096 } } }

#[derive(Default)]
struct Hist { out: VecDeque<u64>, last_input: u64 }

pub struct MaxTokensAdvisor { enabled: AtomicBool, cfg: MaxTokensConfig, m: Mutex<HashMap<String, Hist>>, retries: Mutex<u64>, clamps: Mutex<u64> }
impl Default for MaxTokensAdvisor { fn default() -> Self { Self::with_config(MaxTokensConfig::default()) } }

impl MaxTokensAdvisor {
    pub fn with_config(cfg: MaxTokensConfig) -> Self { Self { enabled: AtomicBool::new(false), cfg, m: Default::default(), retries: Default::default(), clamps: Default::default() } }
    pub fn set_enabled(&self, on: bool) { self.enabled.store(on, Ordering::SeqCst) }
    pub fn enabled(&self) -> bool { self.enabled.load(Ordering::SeqCst) }
    fn key(provider: &str, model: &str) -> String { format!("{provider}\u{1f}{model}") }

    /// Record one finished call. `hit_cap` means it stopped on the cap (recorded as the cap, a lower bound).
    pub fn observe(&self, provider: &str, model: &str, input_tokens: u64, output_tokens: u64, hit_cap: bool, cap: u64) {
        let mut m = self.m.lock().unwrap_or_else(|e| e.into_inner());
        let h = m.entry(Self::key(provider, model)).or_default();
        h.last_input = input_tokens;
        h.out.push_back(if hit_cap { cap.max(output_tokens) } else { output_tokens });
        while h.out.len() > self.cfg.window { h.out.pop_front(); }
    }

    /// The cap to send. Returns `cap` unchanged when disabled or with too little history.
    pub fn advise(&self, provider: &str, model: &str, cap: u64, context_window: u64) -> u64 {
        if !self.enabled() { return cap; }
        let m = self.m.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = cap;
        if let Some(h) = m.get(&Self::key(provider, model)) {
            if h.out.len() >= self.cfg.min_samples {
                let mut s: Vec<u64> = h.out.iter().copied().collect();
                s.sort_unstable();
                let p95 = s[((s.len() as f64 * 0.95).ceil() as usize).clamp(1, s.len()) - 1];
                out = out.min(((p95 as f64 * self.cfg.factor) as u64).max(self.cfg.floor));
            }
            if context_window > 0 && h.last_input > 0 {
                // room left, keeping the floor so reasoning models are never starved to nothing
                out = out.min(context_window.saturating_sub(h.last_input).max(self.cfg.floor.min(1024)));
            }
        }
        let out = out.max(1);
        if out < cap { *self.clamps.lock().unwrap_or_else(|e| e.into_inner()) += 1; }
        out
    }
    pub fn note_retry(&self) { *self.retries.lock().unwrap_or_else(|e| e.into_inner()) += 1; }
    pub fn snapshot(&self) -> serde_json::Value {
        let m = self.m.lock().unwrap_or_else(|e| e.into_inner());
        let mut models: Vec<_> = m.iter().map(|(k, h)| serde_json::json!({"key": k.replace('\u{1f}', "/"), "samples": h.out.len(), "max": h.out.iter().max()})).collect();
        models.sort_by_key(|v| v["key"].to_string());
        serde_json::json!({"enabled": self.enabled(), "clamps": *self.clamps.lock().unwrap_or_else(|e| e.into_inner()), "retries": *self.retries.lock().unwrap_or_else(|e| e.into_inner()), "models": models})
    }
}

impl MaxTokensAdvisor {
    /// RPCs: `provider.maxTokens` (snapshot), `provider.maxTokens.enable` ({enabled:bool}).
    pub fn call(&self, method: &str, params: &serde_json::Value) -> Result<serde_json::Value, String> {
        match method {
            "provider.maxTokens" => Ok(self.snapshot()),
            "provider.maxTokens.enable" => { self.set_enabled(params["enabled"].as_bool().ok_or("enabled must be a bool")?); Ok(self.snapshot()) }
            _ => Err(format!("unknown method {method}")),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off_by_default_and_learns() {
        let a = MaxTokensAdvisor::default();
        for _ in 0..10 { a.observe("p", "m", 1000, 300, false, 32000); }
        assert_eq!(a.advise("p", "m", 32000, 200_000), 32000, "disabled = unchanged");
        a.set_enabled(true);
        assert_eq!(a.advise("p", "m", 32000, 200_000), 4096, "3*300 below floor");
        assert_eq!(a.advise("other", "m", 32000, 200_000), 32000, "no history");
        for _ in 0..10 { a.observe("p", "m", 1000, 6000, false, 32000); }
        assert_eq!(a.advise("p", "m", 32000, 200_000), 18000);
        a.observe("q", "m", 199_000, 10, false, 32000);
        for _ in 0..8 { a.observe("q", "m", 199_000, 10, false, 32000); }
        assert_eq!(a.advise("q", "m", 32000, 200_000), 1024, "context room clamp");
    }
    #[test]
    fn cap_hit_grows_estimate() {
        let a = MaxTokensAdvisor::default(); a.set_enabled(true);
        for _ in 0..10 { a.observe("p", "m", 10, 100, true, 4096); }
        assert_eq!(a.advise("p", "m", 32000, 0), 12288);
    }
}
