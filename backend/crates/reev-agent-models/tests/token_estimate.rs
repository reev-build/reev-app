//! Token estimator accuracy, Arabic vs English: the estimator must stay within its advertised error bound
//! (25% uncalibrated, a few percent calibrated) against a synthetic tokenizer with a known Arabic factor.
use reev_agent_models::arabic::{arabic_share, TokenFactors, DEFAULT_AR_FACTOR};

/// Synthetic "true" tokenizer: ~4 chars per English token, Arabic chars `f` times denser.
fn true_tokens(text: &str, f: f64) -> u64 {
    let chars = text.chars().count() as f64;
    (chars / 4.0 * (1.0 + arabic_share(text) * (f - 1.0))).round() as u64
}
fn arabic(n: usize) -> String { "اقرأ الملف ثم اشرح الدالة وشغّل الاختبارات وأخبرني بالنتيجة بوضوح تام ".repeat(n) }
fn english(n: usize) -> String { "Read the file then explain the function and run the tests and report back clearly ".repeat(n) }
fn mixed(n: usize) -> String { format!("{}{}", english(n), arabic(n)) }

#[test]
fn pure_english_is_four_chars_per_token() {
    let f = TokenFactors::new();
    for n in [1, 3, 10] {
        let t = english(n);
        assert_eq!(arabic_share(&t), 0.0);
        assert_eq!(f.estimate("any", &t), (t.chars().count() as f64 / 4.0).ceil() as usize);
    }
}

#[test]
fn probe_texts_are_stable_and_mostly_arabic_vs_mostly_english() {
    let (ar, en) = TokenFactors::probe_texts();
    assert!(arabic_share(ar) > 0.9, "{}", arabic_share(ar));
    assert!(arabic_share(en) < 0.05, "{}", arabic_share(en));
    assert_eq!(ar, "اقرأ الملف ثم اشرح لي الدالة الرئيسية وبعدين شغّل الاختبارات وقولي أي اختبار فشل وليه");
    assert_eq!(en, "Read the file, explain the main function to me, then run the tests and tell me which test failed and why");
}

#[test]
fn uncalibrated_estimate_stays_within_the_advertised_25_percent() {
    for f_true in [1.3, 1.5, 1.8] {
        let f = TokenFactors::new(); // default factor 1.5
        for text in [arabic(3), english(3), mixed(3)] {
            let truth = true_tokens(&text, f_true) as f64;
            let est = f.estimate("m", &text) as f64;
            let err = (est - truth).abs() / truth;
            assert!(err <= 0.25, "f={f_true} share={:.2} est={est} truth={truth} err={err:.2}", arabic_share(&text));
        }
    }
}

#[test]
fn record_probe_recovers_the_factor_and_estimate_gets_accurate() {
    for f_true in [1.3, 1.5, 1.8] {
        let f = TokenFactors::new();
        let (ar, en) = TokenFactors::probe_texts();
        let got = f.record_probe("m", true_tokens(ar, f_true), ar.chars().count(), true_tokens(en, f_true), en.chars().count()).unwrap();
        assert!((got - f_true).abs() < 0.02, "f={f_true} got={got}");
        for text in [arabic(5), mixed(5)] {
            let truth = true_tokens(&text, f_true) as f64;
            let err = (f.estimate("m", &text) as f64 - truth).abs() / truth;
            assert!(err < 0.05, "f={f_true} err={err}");
        }
        assert!(f.is_calibrated("m"));
    }
    let f = TokenFactors::new();
    assert_eq!(f.record_probe("m", 0, 10, 5, 10), None, "zero tokens are rejected");
}

#[test]
fn observe_learns_from_real_calls_and_smooths() {
    let f = TokenFactors::new();
    let text = arabic(4);
    let truth = true_tokens(&text, 1.7);
    let learned = f.observe("m", &text, truth).unwrap();
    assert!((learned - 1.7).abs() < 0.05, "{learned}");
    // one wild observation only moves the smoothed value halfway
    let after = f.observe("m", &text, truth * 3).unwrap();
    assert!(after > learned && after <= (learned + 4.0) / 2.0 + 1e-9, "{after}");
    // mostly-English calls cannot teach the Arabic factor
    assert_eq!(f.observe("m", &english(4), 100), None);
    assert_eq!(f.observe("m", "قصير", 10), None, "too short");
}

#[test]
fn factors_clamp_and_default_is_documented() {
    assert_eq!(DEFAULT_AR_FACTOR, 1.5);
    let f = TokenFactors::new();
    f.set("m", 99.0);
    assert_eq!(f.factor("m"), 4.0);
    f.set("m", 0.01);
    assert_eq!(f.factor("m"), 0.5);
    assert_eq!(f.factor("unknown"), 1.5);
}
