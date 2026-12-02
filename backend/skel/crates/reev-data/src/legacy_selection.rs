//! Port of `provider-selection-v2.ts` (frozen 0002 transformation). Never guesses a model:
//! undecidable explicit legacy intent becomes SQL NULL.
use crate::error::Result;
use crate::migrate::js_trim;
use rusqlite::{params, Connection};

fn provider_name(p: &str) -> Option<&'static str> {
    Some(match p {
        "builtin:bigmodel" => "bigmodel-api",
        "builtin:zai" => "zai-api",
        "builtin:bigmodel-start-plan" => "account:bigmodel-start-plan",
        "builtin:zai-start-plan" => "account:zai-start-plan",
        "builtin:bigmodel-coding-plan" => "account:bigmodel-individual-coding-plan",
        "builtin:zai-coding-plan" => "account:zai-individual-coding-plan",
        _ => return None,
    })
}

/// JS `decodeURIComponent` with the original's catch-and-return-input behaviour.
pub fn decode_component(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = |x: u8| (x as char).to_digit(16);
            if i + 2 < b.len() {
                if let (Some(a), Some(c)) = (h(b[i + 1]), h(b[i + 2])) {
                    out.push((a * 16 + c) as u8);
                    i += 3;
                    continue;
                }
            }
            return v.to_string();
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| v.to_string())
}

struct Row {
    id: String,
    model: Option<String>,
    provider: Option<String>,
    thought: Option<String>,
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn decode(row: &Row) -> Option<String> {
    let value = js_trim(row.model.as_deref()?);
    if value.is_empty() {
        return None;
    }
    let mut provider = js_trim(row.provider.as_deref().unwrap_or("")).to_string();
    let mut model = value.to_string();
    let mut level: Option<String> = row.thought.as_deref().map(|s| js_trim(s).to_string());
    if let Some(body) = value.strip_prefix("custom:") {
        let sep = body.find(':')?;
        let parts: Vec<&str> = body.split(':').collect();
        if parts.len() >= 3 && parts[0] == "builtin" {
            provider = format!("builtin:{}", parts[1]);
            model = decode_component(&parts[2..].join(":"));
        } else {
            provider = decode_component(&body[..sep]);
            model = decode_component(&body[sep + 1..]);
        }
    } else if let Some(sep) = value.find('/') {
        provider = value[..sep].to_string();
        model = value[sep + 1..].to_string();
        if let Some(ls) = model.find('$') {
            let pos16 = utf16_len(&model[..ls]);
            if pos16 > 0 && pos16 < utf16_len(&model) - 1 {
                let l = js_trim(&model[ls + 1..]).to_string();
                if l.is_empty() {
                    return None;
                }
                level = Some(l);
                model.truncate(ls);
            }
        }
    } else if provider == "glm" || provider == "zcode" {
        return None;
    }
    let provider = js_trim(&provider).to_string();
    let model = js_trim(&model).to_string();
    if provider.is_empty() || model.is_empty() {
        return None;
    }
    let provider_id = if provider.starts_with("builtin:") { provider_name(&provider)?.to_string() } else { provider };
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let mut out = format!("{{\"providerId\":{},\"modelId\":{}", q(&provider_id), q(&model));
    if let Some(l) = level.filter(|l| !l.is_empty()) {
        out.push_str(&format!(",\"options\":{{\"reasoningLevel\":{}}}", q(&l)));
    }
    out.push('}');
    Some(out)
}

pub fn import_legacy_automation_selections(db: &Connection) -> Result<()> {
    let rows: Vec<Row> = {
        let mut st = db.prepare("SELECT automation_id, model, provider, thought_level FROM automations WHERE model IS NOT NULL")?;
        let v = st
            .query_map([], |r| Ok(Row { id: r.get(0)?, model: r.get(1)?, provider: r.get(2)?, thought: r.get(3)? }))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        v
    };
    for row in rows {
        match decode(&row) {
            None => {
                if row.model.as_deref().map(|m| !js_trim(m).is_empty()).unwrap_or(false) {
                    db.execute("UPDATE automations SET model_selection=NULL WHERE automation_id=?1", [&row.id])?;
                }
            }
            Some(json) => {
                db.execute(
                    "UPDATE automations SET model_selection = ?1 WHERE automation_id = ?2 AND model IS ?3 AND provider IS ?4 AND thought_level IS ?5",
                    params![json, row.id, row.model, row.provider, row.thought],
                )?;
            }
        }
    }
    db.execute_batch("UPDATE automations SET model_selection='null' WHERE model_selection IS NULL AND (model IS NULL OR trim(model)='')")?;
    Ok(())
}
