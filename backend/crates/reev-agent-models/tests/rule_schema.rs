//! Parity of the strict provider / model rule validators with the original @zcode/provider schemas.
use reev_agent_models::builtin_release::decode_zcode_builtin_release;
use reev_agent_models::rule_schema::*;
use serde_json::{json, Value};

fn builtin() -> Value { serde_json::from_str(include_str!("../src/builtin_providers.json")).unwrap() }
fn models() -> Value { serde_json::from_str(include_str!("../src/builtin_model_rules.json")).unwrap() }
fn err(r: Result<impl std::fmt::Debug, String>) -> String { r.unwrap_err() }

#[test]
fn the_shipped_builtin_rules_pass_their_own_schema() {
    let b = builtin();
    let providers: Vec<Value> = b["providerRules"].as_array().unwrap().iter().filter(|p| p["config"]["group"] != "standard-personal" && p["providerId"] != "account:chatgpt-plan").cloned().collect();
    let pcr = json!({"templateRules": b["templateRules"], "providerRules": providers});
    let (p, t) = builtin_provider_rules(&pcr, "p").unwrap_or_else(|e| panic!("{e}"));
    assert!(p.len() > 10 && !t.is_empty());
    let m = models();
    let mcr = json!({"modelRules": m["modelRules"], "modelApiRules": m["modelApiRules"], "providerSiteRules": m["providerSiteRules"], "templateModelRules": [], "builtinProviderModelRules": []});
    let rules = builtin_model_rules(&mcr, "m").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(rules[0]["type"], "model");
    let tags: Vec<&str> = rules.iter().map(|r| r["type"].as_str().unwrap()).collect();
    let mut sorted = tags.clone(); sorted.dedup();
    assert_eq!(sorted, ["model", "model-api", "provider-site"], "concatenated in the original group order");
}

fn pr(p: Value) -> Value { json!({"templateRules": [], "providerRules": [p]}) }
#[test]
fn provider_rules_are_strict_with_verbatim_custom_messages() {
    let ok = json!({"providerId":"a","config":{"group":"zai-family","builtinModelIds":["m"],"api":{"type":"openai-responses","baseUrl":"https://x.example/v1"},"access":{"type":"zhipu-account","accountType":"zai","mode":"highspeed"}}});
    assert!(builtin_provider_rules(&pr(ok.clone()), "p").is_ok());
    let mut live = ok.clone(); live["config"]["api"]["type"] = json!("google-liveapi");
    assert!(builtin_provider_rules(&pr(live), "p").is_ok());
    let with = |f: &dyn Fn(&mut Value)| { let mut v = ok.clone(); f(&mut v); err(builtin_provider_rules(&pr(v), "p")) };
    assert!(with(&|v| v["config"]["personalModelIds"] = json!(["x"])).contains("providerRules.0.config (unrecognized_keys)"), "builtin omits personalModelIds");
    assert!(with(&|v| v["config"]["modelOrder"] = json!(["x"])).contains("unrecognized_keys"));
    assert!(with(&|v| v["config"]["group"] = json!("standard-personal")).contains("config.group (invalid_enum_value)"));
    assert!(with(&|v| v["extra"] = json!(1)).contains("providerRules.0 (unrecognized_keys)"));
    assert!(with(&|v| v["providerId"] = json!("")).contains("providerId (too_small)"));
    assert!(with(&|v| v["config"]["api"]["baseUrl"] = json!("nope")).contains("api.baseUrl (invalid_string)"));
    assert!(with(&|v| v["config"]["api"]["type"] = json!("grpc")).contains("api.type (invalid_enum_value)"));
    assert!(with(&|v| v["config"]["access"]["mode"] = json!("weekly")).contains("access.mode (invalid_enum_value)"));
    assert!(with(&|v| v["config"]["access"]["type"] = json!("magic")).contains("access.type (invalid_union_discriminator)"));
    assert!(with(&|v| v["config"]["builtinModelIds"] = json!(["ok", ""])).contains("builtinModelIds.1 (too_small)"));
    assert!(with(&|v| v["config"]["api"]["headers"] = json!({"a": 1})).contains("headers.a (invalid_type)"));
    assert!(with(&|v| v["config"]["logo"] = json!({"type":"url","key":"k"})).contains("logo.type (invalid_enum_value)"));
    // nullables count as absent
    assert!(builtin_provider_rules(&pr(json!({"providerId":"a","templateId":null,"providerName":null,"config":{"api":null,"access":null,"group":null}})), "p").is_ok());
    // duplicates
    let dup = json!({"templateRules":[], "providerRules":[{"providerId":"a","config":{}},{"providerId":"a","config":{}}]});
    assert_eq!(err(builtin_provider_rules(&dup, "p")), "invalid schema at p.providerRules.1.providerId (custom): 重复 providerId: a");
    let dupt = json!({"templateRules":[{"templateId":"t","templateNameMap":{},"config":{}},{"templateId":"t","templateNameMap":{"en-US":"T"},"config":{}}], "providerRules":[]});
    assert_eq!(err(builtin_provider_rules(&dupt, "p")), "invalid schema at p.templateRules.1.templateId (custom): 重复 templateId: t");
}

#[test]
fn templates_never_carry_a_key_or_account_access() {
    let t = |c: Value| json!({"templateRules":[{"templateId":"t","templateNameMap":{"en-US":"T"},"config":c}],"providerRules":[]});
    assert!(builtin_provider_rules(&t(json!({"access":{"type":"api-key","apiKeyManagementUrl":"https://k.example/x"},"api":{"type":"openai-chat-completions","baseUrl":"https://a.example"},"builtinModelIds":["m"],"logo":{"type":"builtin","key":"k"}})), "p").is_ok());
    assert!(err(builtin_provider_rules(&t(json!({"access":{"type":"api-key","apiKey":"secret"}})), "p")).contains("access (unrecognized_keys)"));
    assert!(err(builtin_provider_rules(&t(json!({"access":{"type":"zhipu-account"}})), "p")).contains("invalid_union_discriminator"));
    assert!(err(builtin_provider_rules(&t(json!({"group":"zai-family"})), "p")).contains("config (unrecognized_keys)"), "pick(logo, access, api, builtinModelIds)");
    assert!(err(builtin_provider_rules(&json!({"templateRules":[{"templateId":"t","templateNameMap":{"fr":"x"},"config":{}}],"providerRules":[]}), "p")).contains("templateNameMap (unrecognized_keys)"));
}

fn mr(group: &str, rule: Value) -> Value {
    let mut v = json!({"modelRules":[],"modelApiRules":[],"providerSiteRules":[],"templateModelRules":[],"builtinProviderModelRules":[]});
    v[group] = json!([rule]);
    v
}
#[test]
fn model_rules_need_five_strict_groups_and_valid_patterns() {
    assert!(err(builtin_model_rules(&json!({"modelRules":[]}), "m")).contains("modelApiRules (invalid_type)"));
    let mut extra = mr("modelRules", json!({"modelMatch":"x","config":{}})); extra["more"] = json!([]);
    assert!(err(builtin_model_rules(&extra, "m")).contains("m (unrecognized_keys)"));
    assert!(builtin_model_rules(&mr("modelRules", json!({"modelMatch":"gpt-.*","config":{"enabled":true}})), "m").is_ok());
    assert_eq!(err(builtin_model_rules(&mr("modelRules", json!({"modelMatch":"(unclosed","config":{}})), "m")), "invalid schema at m.modelRules.0.modelMatch (custom): 无效匹配正则");
    assert!(err(builtin_model_rules(&mr("modelRules", json!({"modelMatch":"","config":{}})), "m")).contains("modelMatch (too_small)"));
    assert!(err(builtin_model_rules(&mr("modelApiRules", json!({"modelMatch":"x","config":{}})), "m")).contains("apiTypeMatch (invalid_type)"));
    assert!(builtin_model_rules(&mr("providerSiteRules", json!({"modelMatch":"x","baseUrlMatch":"https://a\\.b/.*","config":{}})), "m").is_ok(), "apiTypeMatch optional there");
    assert!(err(builtin_model_rules(&mr("providerSiteRules", json!({"modelMatch":"x","config":{}})), "m")).contains("baseUrlMatch (invalid_type)"));
    assert!(builtin_model_rules(&mr("templateModelRules", json!({"templateId":"t","modelId":"m","config":{}})), "m").is_ok());
    assert!(err(builtin_model_rules(&mr("templateModelRules", json!({"modelId":"m","config":{}})), "m")).contains("templateId (invalid_type)"));
    assert!(builtin_model_rules(&mr("builtinProviderModelRules", json!({"providerId":"p","modelId":"m","config":{}})), "m").is_ok());
    assert!(err(builtin_model_rules(&mr("builtinProviderModelRules", json!({"templateId":"t","providerId":"p","modelId":"m","config":{}})), "m")).contains("unrecognized_keys"));
    // tags and order
    let mut v = mr("builtinProviderModelRules", json!({"providerId":"p","modelId":"m","config":{}}));
    v["modelRules"] = json!([{"modelMatch":"a","config":{}}]);
    v["templateModelRules"] = json!([{"templateId":"t","modelId":"m","config":{}}]);
    let tags: Vec<String> = builtin_model_rules(&v, "m").unwrap().iter().map(|r| r["type"].as_str().unwrap().to_string()).collect();
    assert_eq!(tags, ["model", "template-model", "provider-model"]);
}
#[test]
fn model_config_data_is_strict_and_sparse() {
    let c = |c: Value| builtin_model_rules(&mr("modelRules", json!({"modelMatch":"x","config":c})), "m");
    assert!(c(json!({"properties":{"contextWindow":200000,"inputFormat":{"supportsText":true,"supportsImage":false},"supportsToolCall":true},"optionSpecs":{"maxOutputTokens":{"max":8192}}})).is_ok());
    assert!(err(c(json!({"properties":{"contextWindow":0}}))).contains("contextWindow (too_small)"));
    assert!(err(c(json!({"properties":{"contextWindow":1.5}}))).contains("contextWindow (invalid_type)"));
    assert!(err(c(json!({"properties":{"supportsText":"yes"}}))).contains("supportsText (invalid_type)"));
    assert!(err(c(json!({"properties":{"inputFormat":{"supportsText":true,"extra":1}}}))).contains("inputFormat (unrecognized_keys)"));
    assert!(err(c(json!({"properties":{"bogus":true}}))).contains("properties (unrecognized_keys)"));
    assert!(err(c(json!({"optionSpecs":{"temperature":{}}}))).contains("optionSpecs (unrecognized_keys)"));
    assert!(err(c(json!({"optionSpecs":{"maxOutputTokens":{"max":0}}}))).contains("maxOutputTokens.max (too_small)"));
    assert!(err(c(json!({"enabled":"x"}))).contains("enabled (invalid_type)"));
    assert!(c(json!({"properties":null,"optionSpecs":null})).is_ok());
}

#[test]
fn personal_rules_reject_account_access_and_double_declared_models() {
    let ok = json!({"providerRules":[{"providerId":"mine","config":{"group":"standard-personal","api":{"baseUrl":"https://half-typed","type":"openai-chat-completions"},"personalModelIds":["m"],"modelOrder":["m"]}}]});
    assert!(personal_provider_rules(&ok, "p").is_ok(), "in-progress base URLs are allowed in personal config");
    let acct = json!({"providerRules":[{"providerId":"account:zai-x","config":{"access":{"type":"zhipu-account"}}}]});
    assert_eq!(err(personal_provider_rules(&acct, "p")), "invalid schema at p.providerRules.0.config.access (custom): 固定 Account Provider 的 Access 只能由 ZCode Built-in Config 声明");
    assert!(personal_provider_rules(&json!({"providerRules":[{"providerId":"account:zai-x","config":{"visibility":"hidden"}}]}), "p").is_ok());
    assert!(err(personal_provider_rules(&json!({"providerRules":[{"providerId":"x","config":{"builtinModelIds":["m"]}}]}), "p")).contains("config (unrecognized_keys)"));
    assert!(err(personal_provider_rules(&json!({"providerRules":[{"providerId":"x","config":{"group":"zai-family"}}]}), "p")).contains("group (invalid_enum_value)"));
    let both = json!({"providerModelRules":[{"providerId":"p","modelId":"m","config":{}}],"manualProviderModelRules":[{"providerId":"p","modelId":"m","config":{}}]});
    assert_eq!(err(personal_model_rules(&both, "m")), "invalid schema at m.manualProviderModelRules.0 (custom): 同一 Provider/Model 不能同时声明智能和手动配置");
    let fine = json!({"providerModelRules":[{"providerId":"p","modelId":"m","config":{}}],"manualProviderModelRules":[{"providerId":"p","modelId":"other","config":{}}]});
    assert!(personal_model_rules(&fine, "m").is_ok());
}

#[test]
fn release_decode_uses_the_strict_rules_and_keeps_the_zapi_veto_first() {
    let rel = |p: Value, m: Value| json!({"schemaVersion":1,"revision":1,"config":{"providerConfigRules":p,"modelConfigRules":m}});
    let empty = json!({"modelRules":[],"modelApiRules":[],"providerSiteRules":[],"templateModelRules":[],"builtinProviderModelRules":[]});
    assert!(decode_zcode_builtin_release(rel(json!({"templateRules":[],"providerRules":[]}), empty.clone())).is_ok());
    assert!(decode_zcode_builtin_release(rel(json!({"providerRules":[]}), empty.clone())).unwrap_err().contains("templateRules (invalid_type)"));
    // an invalid model section is never parsed when the veto fires
    let e = decode_zcode_builtin_release(rel(json!({"templateRules":[],"providerRules":[{"providerId":"builtin:zapi","config":{}}]}), json!("junk"))).unwrap_err();
    assert_eq!(e, "Built-in release contains a retired provider: builtin:zapi");
    // but an invalid provider section is reported before the veto
    let e = decode_zcode_builtin_release(rel(json!({"templateRules":[],"providerRules":[{"providerId":"builtin:zapi","config":{"x":1}}]}), empty)).unwrap_err();
    assert!(e.contains("config (unrecognized_keys)"), "{e}");
}
