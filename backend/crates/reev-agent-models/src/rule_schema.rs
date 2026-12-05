//! Strict validators for the ZCode built-in provider and model config rules (port of `@zcode/provider`
//! `parseZCodeBuiltinProviderConfigRules` / `parseZCodeBuiltinModelConfigRules` and their data schemas).
//! Every object is strict (unknown keys reject). Errors read `invalid schema at <path> (<zod code>)`, and the original
//! custom messages are kept verbatim as `invalid schema at <path> (custom): <message>`.
use serde_json::{Map, Value};

pub type R<T> = Result<T, String>;
fn bad<T>(path: &str, code: &str) -> R<T> { Err(format!("invalid schema at {path} ({code})")) }
fn custom<T>(path: &str, msg: &str) -> R<T> { Err(format!("invalid schema at {path} (custom): {msg}")) }
fn j(path: &str, k: &str) -> String { if path.is_empty() { k.to_string() } else { format!("{path}.{k}") } }

fn strict<'a>(v: &'a Value, path: &str, allowed: &[&str]) -> R<&'a Map<String, Value>> {
    let o = v.as_object().ok_or_else(|| format!("invalid schema at {path} (invalid_type)"))?;
    if o.keys().any(|k| !allowed.contains(&k.as_str())) { return bad(path, "unrecognized_keys"); }
    Ok(o)
}
fn present<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a Value> { o.get(k).filter(|v| !v.is_null()) }
fn required<'a>(o: &'a Map<String, Value>, k: &str, path: &str) -> R<&'a Value> { o.get(k).ok_or_else(|| format!("invalid schema at {} (invalid_type)", j(path, k))) }
fn str_min1(v: &Value, path: &str) -> R<()> {
    match v.as_str() { None => bad(path, "invalid_type"), Some("") => bad(path, "too_small"), Some(_) => Ok(()) }
}
fn boolean(v: &Value, path: &str) -> R<()> { if v.is_boolean() { Ok(()) } else { bad(path, "invalid_type") } }
fn enum_of(v: &Value, path: &str, vals: &[&str]) -> R<()> {
    match v.as_str() { Some(s) if vals.contains(&s) => Ok(()), Some(_) => bad(path, "invalid_enum_value"), None => bad(path, "invalid_type") }
}
fn url(v: &Value, path: &str) -> R<()> {
    let s = v.as_str().ok_or_else(|| format!("invalid schema at {path} (invalid_type)"))?;
    let ok = s.split_once("://").is_some_and(|(sc, r)| !sc.is_empty() && sc.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && !r.is_empty()) && !s.chars().any(|c| c.is_whitespace());
    if ok { Ok(()) } else { bad(path, "invalid_string") }
}
fn opt<F: Fn(&Value, &str) -> R<()>>(o: &Map<String, Value>, k: &str, path: &str, f: F) -> R<()> {
    match present(o, k) { Some(v) => f(v, &j(path, k)), None => Ok(()) }
}
fn str_array_min1(v: &Value, path: &str) -> R<()> {
    let a = v.as_array().ok_or_else(|| format!("invalid schema at {path} (invalid_type)"))?;
    for (i, x) in a.iter().enumerate() { str_min1(x, &format!("{path}.{i}"))?; }
    Ok(())
}
fn array<'a>(v: &'a Value, path: &str) -> R<&'a Vec<Value>> { v.as_array().ok_or_else(|| format!("invalid schema at {path} (invalid_type)")) }

#[derive(Clone, Copy, PartialEq)]
pub enum Scope { Builtin, Template, Personal }

fn access(v: &Value, path: &str, scope: Scope) -> R<()> {
    let ty = v.get("type").and_then(Value::as_str);
    match ty {
        Some("api-key") | Some("zhipu-coding-plan-api-key") => {
            let allowed: &[&str] = if scope == Scope::Template { &["type", "apiKeyManagementUrl"] } else { &["type", "apiKey", "apiKeyManagementUrl"] };
            let o = strict(v, path, allowed)?;
            if scope != Scope::Template { opt(o, "apiKey", path, |x, p| if x.is_string() { Ok(()) } else { bad(p, "invalid_type") })?; }
            opt(o, "apiKeyManagementUrl", path, url)
        }
        Some("zhipu-account") if scope != Scope::Template => {
            let o = strict(v, path, &["type", "accountType", "mode", "entitled"])?;
            opt(o, "accountType", path, |x, p| enum_of(x, p, &["zai", "bigmodel"]))?;
            opt(o, "mode", path, |x, p| enum_of(x, p, &["start-plan", "individual-coding-plan", "team-coding-plan", "off-peak", "highspeed"]))?;
            opt(o, "entitled", path, boolean)
        }
        _ if v.is_object() => bad(&j(path, "type"), "invalid_union_discriminator"),
        _ => bad(path, "invalid_type"),
    }
}
fn api(v: &Value, path: &str) -> R<()> {
    let o = strict(v, path, &["type", "baseUrl", "headers", "audioTranscription"])?;
    opt(o, "audioTranscription", path, boolean)?;
    opt(o, "type", path, |x, p| enum_of(x, p, &["anthropic-messages", "openai-chat-completions", "openai-responses", "google-liveapi"]))?;
    opt(o, "baseUrl", path, url)?;
    opt(o, "headers", path, |x, p| {
        let h = x.as_object().ok_or_else(|| format!("invalid schema at {p} (invalid_type)"))?;
        for (k, val) in h { if !val.is_string() { return bad(&format!("{p}.{k}"), "invalid_type"); } }
        Ok(())
    })
}
fn provider_config(v: &Value, path: &str, scope: Scope) -> R<()> {
    let allowed: &[&str] = match scope {
        Scope::Builtin => &["group", "logo", "access", "api", "builtinModelIds", "visibility", "discovery"],
        Scope::Template => &["logo", "access", "api", "builtinModelIds"],
        Scope::Personal => &["group", "logo", "access", "api", "personalModelIds", "modelOrder", "visibility"],
    };
    let o = strict(v, path, allowed)?;
    opt(o, "group", path, |x, p| enum_of(x, p, if scope == Scope::Personal { &["standard-personal"] } else { &["zai-family", "bigmodel-family"] }))?;
    opt(o, "logo", path, |x, p| { let l = strict(x, p, &["type", "key"])?; enum_of(required(l, "type", p)?, &j(p, "type"), &["builtin"])?; str_min1(required(l, "key", p)?, &j(p, "key")) })?;
    opt(o, "access", path, |x, p| access(x, p, scope))?;
    opt(o, "api", path, api)?;
    for k in ["builtinModelIds", "personalModelIds", "modelOrder"] { opt(o, k, path, str_array_min1)?; }
    opt(o, "visibility", path, |x, p| enum_of(x, p, &["visible", "hidden"]))?;
    // `discovery`: the published outcome of a live catalog fetch on an account provider (`{state, code, message}`).
    opt(o, "discovery", path, |x, p| {
        let d = strict(x, p, &["state", "code", "message"])?;
        enum_of(required(d, "state", p)?, &j(p, "state"), &["ok", "failed"])?;
        opt(d, "code", p, str_min1)?;
        opt(d, "message", p, str_min1)
    })
}

/// providerRules / templateRules of a built-in release. Returns (provider ids, template ids).
pub fn builtin_provider_rules(v: &Value, path: &str) -> R<(Vec<String>, Vec<String>)> {
    let o = strict(v, path, &["templateRules", "providerRules"])?;
    let (tp, pp) = (j(path, "templateRules"), j(path, "providerRules"));
    let templates = array(required(o, "templateRules", path)?, &tp)?;
    let providers = array(required(o, "providerRules", path)?, &pp)?;
    for (i, t) in templates.iter().enumerate() {
        let p = format!("{tp}.{i}");
        let r = strict(t, &p, &["templateId", "templateNameMap", "config"])?;
        str_min1(required(r, "templateId", &p)?, &j(&p, "templateId"))?;
        let nm = required(r, "templateNameMap", &p)?;
        let n = strict(nm, &j(&p, "templateNameMap"), &["en-US"])?;
        opt(n, "en-US", &j(&p, "templateNameMap"), str_min1)?;
        provider_config(required(r, "config", &p)?, &j(&p, "config"), Scope::Template)?;
    }
    for (i, t) in providers.iter().enumerate() {
        let p = format!("{pp}.{i}");
        let r = strict(t, &p, &["providerId", "templateId", "providerName", "enabled", "config"])?;
        str_min1(required(r, "providerId", &p)?, &j(&p, "providerId"))?;
        opt(r, "templateId", &p, str_min1)?;
        opt(r, "providerName", &p, str_min1)?;
        opt(r, "enabled", &p, boolean)?;
        provider_config(required(r, "config", &p)?, &j(&p, "config"), Scope::Builtin)?;
    }
    let mut ids: Vec<&str> = vec![];
    for (i, t) in templates.iter().enumerate() {
        let id = t["templateId"].as_str().unwrap_or("");
        if ids.contains(&id) { return custom(&format!("{tp}.{i}.templateId"), &format!("重复 templateId: {id}")); }
        ids.push(id);
    }
    let mut ids: Vec<&str> = vec![];
    for (i, t) in providers.iter().enumerate() {
        let id = t["providerId"].as_str().unwrap_or("");
        if ids.contains(&id) { return custom(&format!("{pp}.{i}.providerId"), &format!("重复 providerId: {id}")); }
        ids.push(id);
    }
    Ok((providers.iter().map(|p| p["providerId"].as_str().unwrap_or("").to_string()).collect(), templates.iter().map(|p| p["templateId"].as_str().unwrap_or("").to_string()).collect()))
}

fn pattern(v: &Value, path: &str) -> R<()> {
    str_min1(v, path)?;
    // the original compiles `^(?:pattern)$`; fancy-regex is the closest engine to JS here
    match fancy_regex::Regex::new(&format!("^(?:{})$", v.as_str().unwrap())) { Ok(_) => Ok(()), Err(_) => custom(path, "无效匹配正则") }
}
fn bool_map(v: &Value, path: &str, keys: &[&str]) -> R<()> {
    let o = strict(v, path, keys)?;
    for k in keys { opt(o, k, path, boolean)?; }
    Ok(())
}
/// `modelConfigDataSchema` (sparse).
pub fn model_config(v: &Value, path: &str) -> R<()> {
    let o = strict(v, path, &["enabled", "properties", "optionSpecs"])?;
    opt(o, "enabled", path, boolean)?;
    opt(o, "properties", path, |x, p| {
        let pr = strict(x, p, &["supportsText", "supportsImage", "supportsVideo", "supportsAudio", "supportsPdf", "requiresMfjsToolSchema", "contextWindow", "inputFormat", "outputFormat", "supportsToolCall", "supportsJsonSchemaOutput", "supportsNativeWebSearch", "supportsMidConversationSystem"])?;
        for k in ["supportsText", "supportsImage", "supportsVideo", "supportsAudio", "supportsPdf", "requiresMfjsToolSchema", "supportsToolCall", "supportsJsonSchemaOutput", "supportsNativeWebSearch", "supportsMidConversationSystem"] { opt(pr, k, p, boolean)?; }
        opt(pr, "contextWindow", p, |c, cp| match c.as_u64() { Some(n) if n > 0 => Ok(()), Some(_) => bad(cp, "too_small"), None => bad(cp, "invalid_type") })?;
        for k in ["inputFormat", "outputFormat"] { opt(pr, k, p, |f, fp| bool_map(f, fp, &["supportsText", "supportsImage", "supportsVideo", "supportsAudio", "supportsPdf"]))?; }
        Ok(())
    })?;
    // optionSpecs: the enum/limit spec internals (values, option map) were not extracted: shape only.
    opt(o, "optionSpecs", path, |x, p| {
        let s = strict(x, p, &["reasoningLevel", "maxOutputTokens"])?;
        for k in ["reasoningLevel", "maxOutputTokens"] { opt(s, k, p, |y, yp| if y.is_object() { Ok(()) } else { bad(yp, "invalid_type") })?; }
        if let Some(m) = present(s, "maxOutputTokens").and_then(|m| m.get("max")) { if m.as_u64().is_none_or(|n| n == 0) { return bad(&format!("{p}.maxOutputTokens.max"), "too_small"); } }
        Ok(())
    })
}

/// `builtinModelConfigRulesSchema`: five strict arrays. Returns the rules as one list, in the original order, each with
/// a `type` tag (model, model-api, provider-site, template-model, provider-model).
pub fn builtin_model_rules(v: &Value, path: &str) -> R<Vec<Value>> {
    let groups: [(&str, &str, &[&str]); 5] = [
        ("modelRules", "model", &["modelMatch", "config"]),
        ("modelApiRules", "model-api", &["modelMatch", "apiTypeMatch", "config"]),
        ("providerSiteRules", "provider-site", &["modelMatch", "baseUrlMatch", "apiTypeMatch", "config"]),
        ("templateModelRules", "template-model", &["templateId", "modelId", "config"]),
        ("builtinProviderModelRules", "provider-model", &["providerId", "modelId", "config"]),
    ];
    let o = strict(v, path, &groups.map(|g| g.0))?;
    let mut out = vec![];
    for (key, tag, allowed) in groups {
        let gp = j(path, key);
        let arr = array(required(o, key, path)?, &gp)?;
        for (i, r) in arr.iter().enumerate() {
            let p = format!("{gp}.{i}");
            let ro = strict(r, &p, allowed)?;
            for k in ["modelMatch", "apiTypeMatch", "baseUrlMatch"] {
                if allowed.contains(&k) {
                    let optional = k == "apiTypeMatch" && key == "providerSiteRules";
                    if optional { opt(ro, k, &p, pattern)?; } else { pattern(required(ro, k, &p)?, &j(&p, k))?; }
                }
            }
            for k in ["templateId", "modelId", "providerId"] { if allowed.contains(&k) { str_min1(required(ro, k, &p)?, &j(&p, k))?; } }
            model_config(required(ro, "config", &p)?, &j(&p, "config"))?;
            let mut t = r.clone();
            t["type"] = Value::String(tag.into());
            out.push(t);
        }
    }
    Ok(out)
}

/// `personalModelConfigRules`: strict `{providerModelRules, manualProviderModelRules}`; a providerId+modelId pair may not
/// appear in both lists.
pub fn personal_model_rules(v: &Value, path: &str) -> R<()> {
    let o = strict(v, path, &["providerModelRules", "manualProviderModelRules"])?;
    let mut seen: Vec<(String, String)> = vec![];
    for key in ["providerModelRules", "manualProviderModelRules"] {
        let gp = j(path, key);
        for (i, r) in array(required(o, key, path)?, &gp)?.iter().enumerate() {
            let p = format!("{gp}.{i}");
            let ro = strict(r, &p, &["providerId", "modelId", "config"])?;
            str_min1(required(ro, "providerId", &p)?, &j(&p, "providerId"))?;
            str_min1(required(ro, "modelId", &p)?, &j(&p, "modelId"))?;
            model_config(required(ro, "config", &p)?, &j(&p, "config"))?;
            let id = (r["providerId"].as_str().unwrap().to_string(), r["modelId"].as_str().unwrap().to_string());
            if key == "providerModelRules" { seen.push(id); } else if seen.contains(&id) { return custom(&p, "同一 Provider/Model 不能同时声明智能和手动配置"); }
        }
    }
    Ok(())
}

/// `personalProviderConfigRulesSchema`: strict `{providerRules}`, unique ids, and an `account:` provider may not declare `access`.
pub fn personal_provider_rules(v: &Value, path: &str) -> R<()> {
    let o = strict(v, path, &["providerRules"])?;
    let pp = j(path, "providerRules");
    let mut ids: Vec<String> = vec![];
    for (i, t) in array(required(o, "providerRules", path)?, &pp)?.iter().enumerate() {
        let p = format!("{pp}.{i}");
        let r = strict(t, &p, &["providerId", "templateId", "providerName", "enabled", "config"])?;
        str_min1(required(r, "providerId", &p)?, &j(&p, "providerId"))?;
        opt(r, "templateId", &p, str_min1)?;
        opt(r, "providerName", &p, str_min1)?;
        opt(r, "enabled", &p, boolean)?;
        let cfg = required(r, "config", &p)?;
        // personal config: api.baseUrl may be any string (in-progress endpoints), so only the key set is checked there
        let mut c = cfg.clone();
        if let Some(a) = c.get_mut("api").and_then(Value::as_object_mut) { a.remove("baseUrl"); }
        provider_config(&c, &j(&p, "config"), Scope::Personal)?;
        let id = r["providerId"].as_str().unwrap().to_string();
        if ids.contains(&id) { return custom(&j(&p, "providerId"), &format!("重复 providerId: {id}")); }
        if id.starts_with("account:") && present(cfg.as_object().unwrap(), "access").is_some() { return custom(&j(&j(&p, "config"), "access"), "固定 Account Provider 的 Access 只能由 ZCode Built-in Config 声明"); }
        ids.push(id);
    }
    Ok(())
}
