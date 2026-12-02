//! Cost estimate accuracy with Arabic text. A fake tokenizer per provider family stands in for the real one: it
//! charges `chars/4 * (1 + arabic_share * (f - 1))` tokens with a family-specific factor f plus noise, and the
//! estimator has to land close after calibration, and stay within a known bound before it.
use reev_agent_models::arabic::{arabic_share, TokenFactors, DEFAULT_AR_FACTOR};
use reev_agent_models::estimate::estimate_cost;
use reev_agent_models::usage::Price;

const AR: &str = "اقرأ الملف ثم اشرح لي الدالة الرئيسية وبعدين شغّل الاختبارات وقولي أي اختبار فشل وليه، وبعد كده لخّص التغييرات في نقطتين. ";
const EN: &str = "Read the file, explain the main function, run the tests and tell me which one failed and why. ";

/// Provider families with different Arabic tokenization cost (tokens per Arabic char relative to English).
const FAMILIES: [(&str, f64); 4] = [("GLM-5.3", 1.3), ("claude-sonnet", 1.5), ("gpt-5", 1.8), ("gemini-pro", 1.4)];

fn true_tokens(text: &str, f: f64) -> u64 { (text.chars().count() as f64 / 4.0 * (1.0 + arabic_share(text) * (f - 1.0))).round() as u64 }
fn err(est: u64, truth: u64) -> f64 { (est as f64 - truth as f64).abs() / truth as f64 }

#[test]
fn uncalibrated_error_is_bounded_across_providers_for_arabic_and_mixed_text() {
    let f = TokenFactors::new();
    for (model, fam) in FAMILIES {
        for text in [AR.repeat(20), format!("{}{}", AR.repeat(10), EN.repeat(10)), EN.repeat(20)] {
            let e = err(f.estimate(model, &text) as u64, true_tokens(&text, fam));
            assert!(e < 0.25, "{model}: {e:.3} over the 25% default bound ({DEFAULT_AR_FACTOR} vs {fam})");
        }
    }
}

#[test]
fn english_is_never_scaled() {
    let f = TokenFactors::new();
    f.set("m", 3.0);
    let t = EN.repeat(10);
    assert_eq!(f.estimate("m", &t), (t.chars().count() as f64 / 4.0).ceil() as usize);
}

#[test]
fn observing_real_calls_calibrates_each_model_to_within_five_percent() {
    let f = TokenFactors::new();
    for (model, fam) in FAMILIES {
        for n in [6, 9, 12] { // a few real calls with different mixes and a little noise
            let text = format!("{}{}", AR.repeat(n), EN.repeat(2));
            let noisy = (true_tokens(&text, fam) as f64 * if n == 9 { 1.04 } else { 0.98 }) as u64;
            f.observe(model, &text, noisy).unwrap();
        }
        let text = AR.repeat(30);
        let e = err(f.estimate(model, &text) as u64, true_tokens(&text, fam));
        assert!(e < 0.05, "{model}: {e:.3}");
        assert!(f.is_calibrated(model));
    }
    assert!(!f.is_calibrated("never-seen"));
}

#[test]
fn observe_ignores_samples_that_cannot_identify_the_factor() {
    let f = TokenFactors::new();
    assert!(f.observe("m", &EN.repeat(10), 500).is_none(), "english only");
    assert!(f.observe("m", "مرحبا", 4).is_none(), "too short");
    assert!(f.observe("m", &AR.repeat(5), 0).is_none(), "no usage reported");
    assert!(!f.is_calibrated("m"));
}

#[test]
fn dollar_estimate_tracks_the_real_cost_and_prices_the_cached_prefix_at_the_read_rate() {
    let f = TokenFactors::new();
    f.set("claude-sonnet", 1.5);
    let price = Price { input: 3.0, output: 15.0, cache_read: 0.3, cache_write: 3.75 };
    let prefix = AR.repeat(200);
    let fresh = AR.repeat(10);
    let e = estimate_cost(&f, Some(price), "claude-sonnet", &prefix, &fresh, 800);
    let (tp, tf) = (true_tokens(&prefix, 1.5), true_tokens(&fresh, 1.5));
    let truth = price.cost(tf as i64, 800, tp as i64, 0);
    assert!((e.usd.unwrap() - truth).abs() / truth < 0.03, "{} vs {truth}", e.usd.unwrap());
    assert!(!e.default_factor && e.arabic_share > 0.7);
    // the same prefix billed as fresh input would cost far more: the cache discount is visible
    let uncached = estimate_cost(&f, Some(price), "claude-sonnet", "", &format!("{prefix}{fresh}"), 800);
    assert!(uncached.usd.unwrap() > e.usd.unwrap() * 2.0);
}

#[test]
fn plan_and_unpriced_models_report_tokens_only_and_flag_the_default_factor() {
    let f = TokenFactors::new();
    let e = estimate_cost(&f, None, "GLM-5.3", "", AR, 100);
    assert!(e.usd.is_none() && e.default_factor && e.input_tokens > 0);
    let zero = estimate_cost(&f, Some(Price::default()), "x", "", AR, 100);
    assert!(zero.usd.is_none());
    assert_eq!(e.to_json()["estimated"], true);
}
