//! A saved model that the account's current catalog no longer lists is treated as unset.
//!
//! ChatGPT plan models come from the account's own live catalog (no hardcoded ids), so an id saved earlier (for example
//! `gpt-5-codex` from before the catalog was live) can be one the account refuses. Sending it earns a 400. The engine must
//! not send it and must not silently pick another model: it stops with a clear "choose a model" error.
//!
//! Scope: only account providers whose catalog is authoritative (`account:chatgpt*`). Key-based and custom providers keep
//! free model choice (an id typed by hand, or one Discover has not listed, is still sent as the user asked).
use crate::types::ModelError;
use serde_json::Value;

/// True for providers whose model list is the account's own catalog, so "not in the list" means "not available".
pub fn catalog_is_authoritative(rule: &Value) -> bool {
    rule["providerId"].as_str().is_some_and(|p| p.starts_with("account:chatgpt"))
}

fn lists(rule: &Value, model_id: &str) -> bool {
    ["builtinModelIds", "personalModelIds"].iter().any(|k| {
        rule["config"][*k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| x.eq_ignore_ascii_case(model_id))))
    })
}

/// `Ok` unless `model_id` is missing from an authoritative catalog. Never substitutes another model.
pub fn check(rule: &Value, model_id: &str) -> Result<(), ModelError> {
    if !catalog_is_authoritative(rule) || lists(rule, model_id) { return Ok(()); }
    let name = rule["providerName"].as_str().or(rule["providerId"].as_str()).unwrap_or("this provider");
    let empty = !["builtinModelIds", "personalModelIds"].iter().any(|k| rule["config"][*k].as_array().is_some_and(|a| !a.is_empty()));
    let why = if empty { "its model list is empty (open Discover models to load it)" } else { "it is not in the account's current model list" };
    Err(ModelError::Config(format!(
        "Choose a model: the saved model {model_id:?} is not available for {name} because {why}. Nothing was sent. Pick a model from the provider's list in the model picker."
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directory::ProviderDirectory;
    use serde_json::json;

    fn chatgpt(ids: &[&str], personal: &[&str]) -> Value {
        json!({"providerId":"account:chatgpt-plan","providerName":"ChatGPT Plan","config":{"builtinModelIds":ids,"personalModelIds":personal,
            "api":{"type":"openai-responses","baseUrl":"https://chatgpt.com/backend-api/codex"},"access":{"type":"chatgpt-account","accountType":"chatgpt","entitled":true}}})
    }
    fn custom(ids: &[&str]) -> Value {
        json!({"providerId":"mine","providerName":"Mine","config":{"builtinModelIds":ids,"api":{"type":"openai-chat-completions","baseUrl":"https://api.example.com/v1"},"access":{"type":"api-key","apiKey":"k"}}})
    }
    fn sel(p: &str, m: &str) -> Value { json!({"providerId": p, "modelId": m}) }

    #[test]
    fn stale_saved_model_on_the_account_is_refused_with_a_choose_a_model_error() {
        let d = ProviderDirectory::fixed(vec![chatgpt(&["gpt-5.1"], &[])], None);
        let e = d.find_selection(&sel("account:chatgpt-plan", "gpt-5-codex")).unwrap_err();
        assert!(matches!(&e, ModelError::Config(m) if m.contains("Choose a model") && m.contains("gpt-5-codex") && m.contains("Nothing was sent")), "{e:?}");
        assert!(d.find_selection(&sel("account:chatgpt-plan", "gpt-5.1")).is_ok());
        assert!(d.find_selection(&sel("account:chatgpt-plan", "GPT-5.1")).is_ok(), "ids compare case-insensitively like the catalog lookup");
    }

    #[test]
    fn a_personally_added_id_counts_as_in_the_catalog() {
        let d = ProviderDirectory::fixed(vec![chatgpt(&["gpt-5.1"], &["my-own"])], None);
        assert!(d.find_selection(&sel("account:chatgpt-plan", "my-own")).is_ok());
    }

    #[test]
    fn an_empty_catalog_refuses_every_saved_model_and_says_how_to_load_it() {
        let d = ProviderDirectory::fixed(vec![chatgpt(&[], &[])], None);
        let e = d.find_selection(&sel("account:chatgpt-plan", "gpt-5-codex")).unwrap_err();
        assert!(matches!(&e, ModelError::Config(m) if m.contains("Discover models")), "{e:?}");
    }

    #[test]
    fn a_saved_default_that_is_stale_does_not_fall_back_to_another_model() {
        let rules = vec![chatgpt(&["gpt-5.1"], &[]), custom(&["other-model"])];
        let d = ProviderDirectory::fixed(rules, Some(sel("account:chatgpt-plan", "gpt-5-codex")));
        let e = d.find(None).unwrap_err();
        assert!(matches!(&e, ModelError::Config(m) if m.contains("Choose a model")), "no silent substitution: {e:?}");
        // a valid saved default still resolves
        let ok = ProviderDirectory::fixed(vec![chatgpt(&["gpt-5.1"], &[]), custom(&["other-model"])], Some(sel("account:chatgpt-plan", "gpt-5.1")));
        assert_eq!(ok.find(None).unwrap().model_id, "gpt-5.1");
    }

    #[test]
    fn custom_providers_keep_free_model_choice() {
        let d = ProviderDirectory::fixed(vec![custom(&["a"])], Some(sel("mine", "typed-by-hand")));
        assert_eq!(d.find_selection(&sel("mine", "typed-by-hand")).unwrap().model_id, "typed-by-hand");
        assert_eq!(d.find(None).unwrap().model_id, "typed-by-hand");
    }
}
