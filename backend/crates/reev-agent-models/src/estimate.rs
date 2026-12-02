//! Pre-flight cost estimate for a turn, Arabic aware. Token counts come from `TokenFactors` (calibrated per model by a
//! probe or by `observe` on real calls); prices come from the price table. Plan providers have no per-token price.
use crate::arabic::{arabic_share, TokenFactors};
use crate::usage::Price;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct CostEstimate {
    pub input_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    /// `None` for plan providers and unpriced models (tokens only).
    pub usd: Option<f64>,
    pub arabic_share: f64,
    /// True while the model's Arabic factor is the default, not measured. Error bound is about 25% then.
    pub default_factor: bool,
}
impl CostEstimate {
    pub fn to_json(&self) -> Value {
        json!({"inputTokens":self.input_tokens,"cachedTokens":self.cached_tokens,"outputTokens":self.output_tokens,"costUsd":self.usd,
               "arabicShare":self.arabic_share,"estimated":true,"defaultFactor":self.default_factor})
    }
}

/// `prefix` is the cache-stable part already cached by the provider (read at the cache-read price), `fresh` is the new
/// input, `expected_output` is the output token budget the caller expects (not a limit).
pub fn estimate_cost(factors: &TokenFactors, price: Option<Price>, model: &str, prefix: &str, fresh: &str, expected_output: u64) -> CostEstimate {
    let cached = factors.estimate(model, prefix) as u64;
    let input = factors.estimate(model, fresh) as u64;
    let usd = price.filter(|p| p.input > 0.0).map(|p| p.cost(input as i64, expected_output as i64, cached as i64, 0));
    let all = format!("{prefix}{fresh}");
    CostEstimate { input_tokens: input, cached_tokens: cached, output_tokens: expected_output, usd, arabic_share: arabic_share(&all), default_factor: !factors.is_calibrated(model) }
}
