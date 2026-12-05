//! Legacy reasoning-level recovery (port of provider-node/src/legacy-reasoning-level.ts).
//!
//! Selections saved before the reasoning-level values were renamed carry "off" / "nothink". Validation rejects them
//! (reasoning-level-not-supported), which would brick every old saved selection. The reference recovers them at
//! effective-selection time: when the model's CURRENT builtin rule offers "disabled" and the model historically
//! offered the old level (per the one-time rename table below, matched exactly like the builtin matchers), the level
//! becomes "disabled". Personal configs are never migrated and validation is not loosened for any other value.

/// (original builtin modelMatch, simplified modelMatch, old level). Verbatim port of
/// legacy-reasoning-level-renames.ts; matchers must stay exact, no guessing by model name.
const RENAMES: &[(&str, &str, &str)] = &[
    (".*glm-5(?:[.\\-:/\\[].*)?", ".*glm-5.*", "off"),
    (".*GLM-5\\.2(?:[.\\-:/\\[].*)?", ".*GLM-5\\.2.*", "nothink"),
    (".*GLM-5-Turbo(?:[.\\-:/\\[].*)?", ".*GLM-5-Turbo.*", "off"),
    (".*glm-5\\.1(?:[.\\-:/\\[].*)?", ".*glm-5\\.1.*", "off"),
    (".*glm-5\\.1-highspeed(?:[.\\-:/\\[].*)?", ".*glm-5\\.1-highspeed.*", "off"),
    (".*glm-5v-turbo(?:[.\\-:/\\[].*)?", ".*glm-5v-turbo.*", "off"),
    (".*glm-4\\.7(?:[.\\-:/\\[].*)?", ".*glm-4\\.7.*", "off"),
    (".*glm-4\\.7-flashx(?:[.\\-:/\\[].*)?", ".*glm-4\\.7-flashx.*", "off"),
    (".*glm-4\\.7-flash(?:[.\\-:/\\[].*)?", ".*glm-4\\.7-flash.*", "off"),
    (".*glm-4\\.6(?:[.\\-:/\\[].*)?", ".*glm-4\\.6.*", "off"),
    (".*glm-4\\.5(?:[.\\-:/\\[].*)?", ".*glm-4\\.5.*", "off"),
    (".*glm-4\\.5-air(?:[.\\-:/\\[].*)?", ".*glm-4\\.5-air.*", "off"),
    (".*kimi-k2\\.7-code(?:[.\\-:/\\[].*)?", ".*kimi-k2\\.7-code.*", "off"),
    (".*kimi-k2\\.6(?:[.\\-:/\\[].*)?", ".*kimi-k2\\.6.*", "off"),
    (".*kimi-k2\\.5(?:[.\\-:/\\[].*)?", ".*kimi-k2\\.5.*", "off"),
    (".*deepseek-v4-flash(?:[.\\-:/\\[].*)?", ".*deepseek-v4-flash.*", "off"),
    (".*deepseek-v4-pro(?:[.\\-:/\\[].*)?", ".*deepseek-v4-pro.*", "off"),
    (".*qwen3\\.5-plus(?:[.\\-:/\\[].*)?", ".*qwen3\\.5-plus.*", "off"),
    (".*qwen3\\.5-flash(?:[.\\-:/\\[].*)?", ".*qwen3\\.5-flash.*", "off"),
    (".*qwen-plus(?:[.\\-:/\\[].*)?", ".*qwen-plus.*", "off"),
    (".*qwen-flash(?:[.\\-:/\\[].*)?", ".*qwen-flash.*", "off"),
    (".*qwen3-vl-plus(?:[.\\-:/\\[].*)?", ".*qwen3-vl-plus.*", "off"),
    (".*mimo-v2\\.5(?:[.\\-:/\\[].*)?", ".*mimo-v2\\.5.*", "off"),
    (".*mimo-v2\\.5-pro(?:[.\\-:/\\[].*)?", ".*mimo-v2\\.5-pro.*", "off"),
    (".*mimo-v2-flash(?:[.\\-:/\\[].*)?", ".*mimo-v2-flash.*", "off"),
];

/// `Some("disabled")` when `requested` is a known legacy level the model historically offered and its resolved
/// current levels include "disabled". `current_levels` is the rule resolution for this model (already includes any
/// personal overrides: a personal rule that replaced the values removes "disabled" and blocks recovery, matching the
/// reference's personal-config exclusion).
pub fn recover(model_id: &str, requested: &str, current_levels: &[String]) -> Option<String> {
    if requested != "off" && requested != "nothink" { return None; }
    if !current_levels.iter().any(|l| l == "disabled") { return None; }
    let rules = crate::rules::ModelRules::builtin();
    // Old value domains: builtin model rules whose matcher is in the rename table, with "disabled" renamed back to
    // the historical level. Resolution then runs through the same engine (case-insensitive full match, later rules
    // win), so prefix/suffix and override behavior is identical to normal resolution.
    let mut old_levels: Vec<String> = vec![];
    for r in &rules.model_rules {
        let m = r["modelMatch"].as_str().unwrap_or("");
        let Some((_, _, old)) = RENAMES.iter().find(|(mm, sm, _)| *mm == m || *sm == m) else { continue };
        if !crate::rules::matches_model(m, model_id) { continue; }
        if let Some(vals) = r["config"]["optionSpecs"]["reasoningLevel"]["values"].as_array() {
            old_levels = vals.iter().filter_map(|v| v.as_str().map(|v| if v == "disabled" { old.to_string() } else { v.to_string() })).collect();
        }
    }
    if old_levels.iter().any(|l| l == requested) { Some("disabled".into()) } else { None }
}

#[cfg(test)]
mod tests {
    #[test]
    fn glm5_off_recovers_to_disabled() {
        assert_eq!(super::recover("GLM-5", "off", &["disabled".into(), "enabled".into()]).as_deref(), Some("disabled"));
        assert_eq!(super::recover("glm-4.6", "off", &["disabled".into(), "enabled".into()]).as_deref(), Some("disabled"));
        assert_eq!(super::recover("GLM-5.2", "nothink", &["disabled".into(), "high".into(), "max".into()]).as_deref(), Some("disabled"));
    }
    #[test]
    fn no_recovery_without_disabled_or_for_other_levels() {
        // glm-5.3's current levels are low/high/max (no disabled): the old "off" stays rejected.
        assert_eq!(super::recover("GLM-5.3", "off", &["low".into(), "high".into(), "max".into()]), None);
        assert_eq!(super::recover("GLM-5", "high", &["disabled".into(), "enabled".into()]), None);
        assert_eq!(super::recover("GLM-5", "off", &["enabled".into()]), None);
        assert_eq!(super::recover("gpt-6-astra", "off", &["low".into()]), None);
    }
}
