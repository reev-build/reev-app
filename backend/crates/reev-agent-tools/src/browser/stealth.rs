//! Named, individually switchable anti-detection overrides.
//!
//! Why this is a registry and not a blob of injected JavaScript:
//!
//! * one override = one id, one property, one test. When a site breaks in three weeks the
//!   question has to be "which override", not "the stealth";
//! * every override records *why* it exists, so a future reader can decide whether the reason
//!   still holds instead of keeping it because it was there;
//! * [`NOT_SPOOFED`] records what we deliberately leave alone. A fingerprint that contradicts
//!   itself is more detectable than an honest one, and inconsistent lies are how stealth
//!   layers get caught;
//! * the mechanism is part of the override ([`Kind`]): a native one is applied by the host
//!   through `WebSettings` before the first load, a document-start one is page script.
//!
//! The Android host mirrors the ids and defaults in
//! `app/android/app/src/main/kotlin/ai/reev/runtime/StealthOverrides.kt`; this module owns the
//! registry, that file owns the native application. Both are tested against the same vectors.

/// Override id: the user agent string. Native (`WebSettings.userAgentString`).
pub const UA: &str = "ua";

/// How an override is applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Applied by the host before the first navigation (no page script involved).
    Native,
    /// Injected into the page before any page script runs.
    DocumentStart,
}

/// One named override.
#[derive(Debug, Clone, Copy)]
pub struct StealthOverride {
    pub id: &'static str,
    pub title: &'static str,
    pub kind: Kind,
    /// On unless the user or a caller turns it off.
    pub default_enabled: bool,
    /// Why this exists, in one sentence, and what it would take to retire it.
    pub why: &'static str,
}

/// Every override the browser knows about.
pub const OVERRIDES: &[StealthOverride] = &[StealthOverride {
    id: UA,
    title: "user agent",
    kind: Kind::Native,
    default_enabled: true,
    why: "The system WebView user agent carries `; wv` and `Version/4.0` - the two tokens that \
          announce an embedded WebView to every bot check that reads the UA first. Replaced with \
          the string Chrome itself sends on Android, keeping the device's real Chromium major \
          version so the UA does not contradict `Sec-CH-UA`.",
}];

/// Properties we deliberately do NOT spoof, with the reason. Reported to the user on request
/// and kept here so the next person does not "fix" the gap by lying inconsistently.
pub const NOT_SPOOFED: &[(&str, &str)] = &[
    (
        "Sec-CH-UA request headers",
        "WebView puts an `Android WebView` brand in Sec-CH-UA, and only request rewriting (CDP \
         Fetch) or a bundled engine can change a header. Overriding navigator.userAgentData in \
         the page while the header still says WebView would make the page contradict the wire - \
         strictly more detectable than the header alone.",
    ),
    (
        "canvas / WebGL / audio fingerprints",
        "Randomised noise changes on every load, and a fingerprint that changes between two \
         visits from the same device is itself a signal. The real device values are already \
         consistent with the rest of the fingerprint.",
    ),
    (
        "timezone, locale, screen size, hardwareConcurrency, deviceMemory",
        "The device reports its real values and they already agree with each other. Overriding \
         one of them is what creates the contradiction.",
    ),
    (
        "fonts",
        "Android ships Roboto/Noto and the real list is consistent with an Android Chrome UA. \
         Synthesising a desktop font list would contradict the platform claim.",
    ),
    (
        "navigator.webdriver",
        "Android WebView does not set it. Adding a `false` override would create a property real \
         Chrome-on-Android does have (false), so this one is a check, not a spoof: the host \
         asserts it stays undefined/false and nothing else touches it.",
    ),
];

/// Chrome-on-Android's own user agent, derived from the WebView UA the device reports.
///
/// Chrome reduced its Android UA in v110: the model and build are gone and the Android version
/// is frozen at `10; K`, while the Chromium version stays real. So the honest Chrome UA for a
/// device running WebView 120 is `Chrome/120.0.0.0`, not a hand-written constant and not the
/// WebView string with tokens shaved off.
///
/// Returns `None` when the input is not a WebView user agent (already Chrome, empty, or
/// unrecognisable): leaving the UA alone is the right failure, because a UA we cannot derive
/// faithfully is a new tell rather than a fix.
pub fn chrome_user_agent(webview_ua: &str) -> Option<String> {
    let ua = webview_ua.trim();
    if ua.is_empty() || !ua.contains("Chrome/") {
        return None;
    }
    // Only a WebView UA is ours to rewrite: `wv` is the token that makes it one. An already
    // Chrome UA (no `wv`) is left alone so a second application cannot double-transform it.
    if !ua.contains("; wv") && !ua.contains(";wv") {
        return None;
    }
    let major = chromium_major(ua)?;
    let mobile = if ua.contains(" Mobile ") { " Mobile" } else { "" };
    Some(format!(
        "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) \
         Chrome/{major}.0.0.0{mobile} Safari/537.36"
    ))
}

/// `Chrome/131.0.6778.135` -> `131`.
fn chromium_major(ua: &str) -> Option<&str> {
    let rest = ua.split("Chrome/").nth(1)?;
    let major = rest.split('.').next()?;
    if major.is_empty() || !major.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(major)
}

/// The ids that are on by default.
pub fn default_enabled() -> Vec<&'static str> {
    OVERRIDES
        .iter()
        .filter(|o| o.default_enabled)
        .map(|o| o.id)
        .collect()
}

/// The overrides a caller asked for, keeping only ids the registry knows. An unknown id is
/// dropped rather than treated as an error: a setting saved by a newer build must not make an
/// older one refuse to browse.
pub fn resolve(enabled: &[String]) -> Vec<&'static StealthOverride> {
    OVERRIDES
        .iter()
        .filter(|o| enabled.iter().any(|id| id == o.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real Android 13 WebView UA (Chromium 120), and what Chrome itself sends on that device.
    const WEBVIEW_13_120: &str = "Mozilla/5.0 (Linux; Android 13; SM-S918B Build/TP1A.220624.014; wv) \
         AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/120.0.6099.144 Mobile Safari/537.36";
    const CHROME_13_120: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) \
         Chrome/120.0.0.0 Mobile Safari/537.36";

    /// Android 14 WebView (Chromium 131) on a Pixel.
    const WEBVIEW_14_131: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UQ1A.240105.002; wv) \
         AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.135 Mobile Safari/537.36";
    const CHROME_14_131: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) \
         Chrome/131.0.0.0 Mobile Safari/537.36";

    fn norm(s: &str) -> String {
        // The literals above are wrapped for readability; compare single-spaced text.
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn ua_replaces_webview_tokens_with_chromes_reduced_form() {
        assert_eq!(chrome_user_agent(WEBVIEW_13_120).unwrap(), norm(CHROME_13_120));
        assert_eq!(chrome_user_agent(WEBVIEW_14_131).unwrap(), norm(CHROME_14_131));
    }

    #[test]
    fn ua_keeps_the_devices_real_chromium_major_version() {
        // The version must come from the device, not from a constant: a UA claiming 120 on a
        // WebView 131 contradicts Sec-CH-UA on the same request.
        assert!(chrome_user_agent(WEBVIEW_13_120).unwrap().contains("Chrome/120.0.0.0"));
        assert!(chrome_user_agent(WEBVIEW_14_131).unwrap().contains("Chrome/131.0.0.0"));
    }

    #[test]
    fn ua_carries_no_webview_tokens() {
        let out = chrome_user_agent(WEBVIEW_13_120).unwrap();
        assert!(!out.contains("wv"), "wv token survived: {out}");
        assert!(!out.contains("Version/4.0"), "Version/4.0 survived: {out}");
        assert!(!out.contains("Build/"), "build id survived: {out}");
    }

    #[test]
    fn ua_keeps_the_tablet_form_without_mobile() {
        let tablet = "Mozilla/5.0 (Linux; Android 14; SM-X710 Build/UP1A.231005.007; wv) \
             AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.135 Safari/537.36";
        let out = chrome_user_agent(tablet).unwrap();
        assert!(!out.contains(" Mobile"), "tablet UA grew a Mobile token: {out}");
        assert!(out.ends_with("Chrome/131.0.0.0 Safari/537.36"));
    }

    #[test]
    fn ua_is_left_alone_when_it_is_not_a_webview_ua() {
        // Already Chrome: a second transform would be a lie about which browser this is.
        assert_eq!(chrome_user_agent(CHROME_13_120), None);
        // Garbage and empty input are not ours to rewrite.
        assert_eq!(chrome_user_agent(""), None);
        assert_eq!(chrome_user_agent("curl/8.0"), None);
        // A Chrome token with no numeric major is not usable.
        assert_eq!(chrome_user_agent("Mozilla/5.0 (Linux; Android 13; wv) Chrome/"), None);
    }

    #[test]
    fn ua_transform_is_idempotent() {
        let once = chrome_user_agent(WEBVIEW_13_120).unwrap();
        assert_eq!(chrome_user_agent(&once), None, "transform applied twice: {once}");
    }

    #[test]
    fn registry_ids_are_unique_and_every_entry_explains_itself() {
        let mut seen = std::collections::HashSet::new();
        for o in OVERRIDES {
            assert!(seen.insert(o.id), "duplicate override id: {}", o.id);
            assert!(!o.title.trim().is_empty(), "{} has no title", o.id);
            assert!(o.why.len() > 40, "{} needs a real reason, not a placeholder", o.id);
        }
    }

    #[test]
    fn ua_is_on_by_default_and_native() {
        let ua = OVERRIDES.iter().find(|o| o.id == UA).expect("ua override missing");
        assert!(ua.default_enabled);
        assert_eq!(ua.kind, Kind::Native, "the UA is a WebSettings value, not page script");
        assert_eq!(default_enabled(), vec![UA]);
    }

    #[test]
    fn not_spoofed_entries_all_carry_a_reason() {
        assert!(!NOT_SPOOFED.is_empty());
        for (property, why) in NOT_SPOOFED {
            assert!(!property.trim().is_empty());
            assert!(why.len() > 40, "{property} needs a real reason");
        }
        // The header case is the one a reader is most likely to think is a bug; it must be here.
        assert!(NOT_SPOOFED.iter().any(|(p, _)| p.contains("Sec-CH-UA")));
    }

    #[test]
    fn resolve_drops_unknown_ids_and_keeps_known_ones() {
        let enabled = vec!["ua".to_string(), "no-such-override".to_string()];
        let got: Vec<_> = resolve(&enabled).iter().map(|o| o.id).collect();
        assert_eq!(got, vec![UA]);
        assert!(resolve(&[]).is_empty());
    }
}
