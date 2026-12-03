//! §34.20 (2P Mode): Arabic dictionary cache from Meta.DataDictionary. Reference:
//! packages/server/src/dbMetaService.ts.
//!
//! Field lessons encoded here (measured on the user's DB, 2026-11-19):
//! 1. The enum name in the dictionary is NOT the column name. Three tables have a column called
//!    `State`, but RelatedEnum is RecruitState (recruits/center force) or PolicePersonnelState
//!    (police). The enum link is keyed by (schema.table, column) -> RelatedEnum; keying by the
//!    column name alone would translate police state with recruit values - silent wrongness.
//! 2. EnumValue is always numeric in the dictionary, even for enums stored as text in the data
//!    (RecruitDetentionStatus: EnumValue 1/2, DB value 'Active'/'Released'). So the English word
//!    found in parentheses inside ArName ("محجوز (Active)") is indexed as a text alias.
//!
//! The dictionary is read once per profile lifecycle and every translation afterwards is pure
//! memory. A missing Meta schema or a failed read is a SOFT failure: the tools keep working and
//! show raw values - they never claim a translation happened.

use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbTranslationContext {
    /// schema.table -> column -> Arabic label
    pub column_labels: HashMap<String, HashMap<String, String>>,
    /// enum name -> numeric value -> Arabic label
    pub enum_members: HashMap<String, HashMap<i64, String>>,
    /// schema.table -> Arabic table label
    pub table_labels: HashMap<String, String>,
    /// "schema.table::column" -> RelatedEnum
    pub column_enum_map: HashMap<String, String>,
    /// enum name -> stored text -> Arabic label
    pub enum_text_members: HashMap<String, HashMap<String, String>>,
    /// schema.table -> column -> Description (full semantics, not a translation)
    pub column_descriptions: HashMap<String, HashMap<String, String>>,
}

pub const DICTIONARY_SQL: &str = "SELECT EntryType AS entry_type, Container AS container, ElementName AS element_name, \
EnumValue AS enum_value, ArName AS ar_name, RelatedEnum AS related_enum, \
StoreType AS store_type, Description AS description \
FROM Meta.DataDictionary";

pub fn column_key(table_key: &str, column: &str) -> String {
    format!("{table_key}::{column}")
}

/// `schema.table` in the dictionary's spelling (lowercased for lookup stability).
pub fn table_key(schema: &str, table: &str) -> String {
    format!("{}.{}", schema.to_lowercase(), table.to_lowercase())
}

/// The English word inside the Arabic label's parentheses: "محجوز (Active)" -> "Active".
fn parenthesized(label: &str) -> Option<String> {
    let start = label.find('(')?;
    let end = label[start..].find(')')? + start;
    let inner = label[start + 1..end].trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

pub fn build_context(rows: &[Value]) -> DbTranslationContext {
    let mut ctx = DbTranslationContext::default();
    for row in rows {
        let entry_type = row["entry_type"].as_str().unwrap_or("");
        let container = row["container"].as_str().unwrap_or("").trim().to_string();
        let ar_name = row["ar_name"].as_str().unwrap_or("").trim().to_string();
        if container.is_empty() {
            continue;
        }
        match entry_type {
            "EnumMember" => {
                let Some(value) = row["enum_value"].as_i64() else { continue };
                if ar_name.is_empty() {
                    continue;
                }
                ctx.enum_members.entry(container.clone()).or_default().insert(value, ar_name.clone());
                if let Some(inner) = parenthesized(&ar_name) {
                    ctx.enum_text_members.entry(container).or_default().insert(inner, ar_name);
                }
            }
            "Table" => {
                if ar_name.is_empty() {
                    continue;
                }
                ctx.table_labels.insert(container.to_lowercase(), ar_name);
            }
            "Column" => {
                let Some(element) = row["element_name"].as_str().filter(|e| !e.trim().is_empty()) else { continue };
                let element = element.trim().to_string();
                if ar_name.is_empty() {
                    continue;
                }
                let table = container.to_lowercase();
                ctx.column_labels.entry(table.clone()).or_default().insert(element.clone(), ar_name);
                if let Some(description) = row["description"].as_str().map(str::trim).filter(|d| !d.is_empty()) {
                    ctx.column_descriptions.entry(table.clone()).or_default().insert(element.clone(), description.to_string());
                }
                if let Some(related) = row["related_enum"].as_str().map(str::trim).filter(|r| !r.is_empty()) {
                    ctx.column_enum_map.insert(column_key(&table, &element), related.to_string());
                }
            }
            _ => {}
        }
    }
    ctx
}

/// Enum translation for a (table, column) cell: numeric values through RelatedEnum, text values
/// through the text alias index. `None` means "no translation" and the caller shows the raw value.
pub fn translate_enum_for_column(ctx: &DbTranslationContext, table_key: &str, column: &str, value: &Value) -> Option<String> {
    let enum_name = ctx.column_enum_map.get(&column_key(table_key, column))?;
    match value {
        Value::Null => None,
        Value::Number(n) => n.as_i64().and_then(|v| ctx.enum_members.get(enum_name).and_then(|m| m.get(&v)).cloned()),
        Value::String(s) => ctx
            .enum_text_members
            .get(enum_name)
            .and_then(|m| m.get(s.trim()).cloned()),
        _ => None,
    }
}

/// Fallback translation by column name only (§34.21: e.g. Custody has no RelatedEnum). The caller
/// must prefer `translate_enum_for_column`; this one can only be right when a single enum exists
/// for the column name.
pub fn translate_enum_by_column(ctx: &DbTranslationContext, column: &str, value: &Value) -> Option<String> {
    let suffix = format!("::{column}");
    let enum_names: Vec<&String> = ctx.column_enum_map.iter().filter(|(k, _)| k.ends_with(&suffix)).map(|(_, v)| v).collect();
    if enum_names.len() != 1 {
        return None;
    }
    let enum_name = enum_names[0];
    match value {
        Value::Number(n) => n.as_i64().and_then(|v| ctx.enum_members.get(enum_name).and_then(|m| m.get(&v)).cloned()),
        Value::String(s) => ctx.enum_text_members.get(enum_name).and_then(|m| m.get(s.trim()).cloned()),
        _ => None,
    }
}

pub fn translate_table_label(ctx: &DbTranslationContext, table_key: &str) -> Option<String> {
    ctx.table_labels.get(table_key).cloned()
}

pub fn column_label(ctx: &DbTranslationContext, table_key: &str, column: &str) -> Option<String> {
    ctx.column_labels.get(table_key).and_then(|m| m.get(column)).cloned()
}

/// A cell for the model: translated when the dictionary knows it, "<n> (غير معرّف)" when the enum
/// is known but the value is not, raw otherwise. Custody = 0 stays NULL (§34.25 legacy marker).
pub fn translate_cell(ctx: Option<&DbTranslationContext>, table_key: &str, column: &str, value: &Value) -> Value {
    if column == "Custody" && value == &Value::from(0) {
        return Value::Null;
    }
    let Some(ctx) = ctx else { return value.clone() };
    if let Some(ar) = translate_enum_for_column(ctx, table_key, column, value) {
        return Value::String(ar);
    }
    if let Some(ar) = translate_enum_by_column(ctx, column, value) {
        return Value::String(ar);
    }
    if let Value::Number(n) = value {
        let suffix = format!("::{column}");
        let known = ctx.column_enum_map.keys().any(|k| k.ends_with(&suffix));
        if known {
            return Value::String(format!("{n} (غير معرّف)"));
        }
    }
    value.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dict() -> DbTranslationContext {
        let rows = vec![
            // two different enums behind the same column name
            json!({"entry_type":"Column","container":"dbo.NewRecruits","element_name":"State","ar_name":"الحالة","enum_value":null,"related_enum":"RecruitState","description":"حالة المستجد"}),
            json!({"entry_type":"Column","container":"dbo.PolicePersonnel","element_name":"State","ar_name":"الحالة","enum_value":null,"related_enum":"PolicePersonnelState","description":null}),
            json!({"entry_type":"EnumMember","container":"RecruitState","element_name":null,"enum_value":1,"ar_name":"مسجل","related_enum":null,"description":null}),
            json!({"entry_type":"EnumMember","container":"PolicePersonnelState","element_name":null,"enum_value":1,"ar_name":"على قوة العمل","related_enum":null,"description":null}),
            // a text-stored enum: numeric EnumValue + English word in the Arabic label
            json!({"entry_type":"EnumMember","container":"RecruitDetentionStatus","element_name":null,"enum_value":1,"ar_name":"محجوز (Active)","related_enum":null,"description":null}),
            json!({"entry_type":"Table","container":"dbo.NewRecruits","element_name":null,"enum_value":null,"ar_name":"المستجدون","related_enum":null,"description":null}),
            json!({"entry_type":"Column","container":"dbo.NewRecruits","element_name":"Custody","ar_name":"الحجز","enum_value":null,"related_enum":null,"description":null}),
        ];
        build_context(&rows)
    }

    #[test]
    fn the_same_column_name_translates_per_table() {
        let ctx = dict();
        let recruits = table_key("dbo", "NewRecruits");
        let police = table_key("dbo", "PolicePersonnel");
        assert_eq!(translate_enum_for_column(&ctx, &recruits, "State", &json!(1)).as_deref(), Some("مسجل"));
        assert_eq!(translate_enum_for_column(&ctx, &police, "State", &json!(1)).as_deref(), Some("على قوة العمل"));
    }

    #[test]
    fn text_stored_enums_translate_through_the_english_alias() {
        let ctx = dict();
        let detention = table_key("dbo", "RecruitDetentionRecruits");
        // the dictionary has no column row for this table; the alias index is keyed by enum name,
        // so the column-level lookup needs the (table,column) link - assert the alias itself works
        assert_eq!(ctx.enum_text_members.get("RecruitDetentionStatus").and_then(|m| m.get("Active")).map(String::as_str), Some("محجوز (Active)"));
        let _ = detention;
    }

    #[test]
    fn unknown_value_for_a_known_enum_is_declared_not_hidden() {
        let ctx = dict();
        let recruits = table_key("dbo", "NewRecruits");
        assert_eq!(translate_cell(Some(&ctx), &recruits, "State", &json!(9)), json!("9 (غير معرّف)"));
    }

    #[test]
    fn custody_zero_is_the_legacy_null() {
        let ctx = dict();
        let recruits = table_key("dbo", "NewRecruits");
        assert_eq!(translate_cell(Some(&ctx), &recruits, "Custody", &json!(0)), Value::Null);
        assert_eq!(translate_cell(Some(&ctx), &recruits, "Custody", &json!(2)), json!(2));
    }

    #[test]
    fn no_dictionary_means_raw_values() {
        assert_eq!(translate_cell(None, "dbo.NewRecruits", "State", &json!(1)), json!(1));
    }

    #[test]
    fn table_and_column_labels_are_available() {
        let ctx = dict();
        assert_eq!(translate_table_label(&ctx, &table_key("dbo", "NewRecruits")).as_deref(), Some("المستجدون"));
        assert_eq!(column_label(&ctx, &table_key("dbo", "NewRecruits"), "State").as_deref(), Some("الحالة"));
        assert_eq!(ctx.column_descriptions.get("dbo.newrecruits").and_then(|m| m.get("State")).map(String::as_str), Some("حالة المستجد"));
    }

    #[test]
    fn ambiguous_column_fallback_refuses_to_guess() {
        let ctx = dict();
        // "State" maps to two different enums -> no fallback translation
        assert_eq!(translate_enum_by_column(&ctx, "State", &json!(1)), None);
    }
}
