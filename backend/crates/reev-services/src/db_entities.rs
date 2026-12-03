//! §34.19-§34.25 (2P Mode): row shaping for DbSearch and DbProfile. Reference:
//! packages/server/src/dbSearchService.ts (the classification of a row into
//! identifiers / attributes / labels / dates, and the child-table profile model).
//!
//! Kept pure so the classification rules are testable without a database. Enum/table label
//! translation from Meta.DataDictionary is applied by the caller when the dictionary is
//! available (soft: a failed dictionary read must never fail the tool).

use crate::db_domain::{DbDomainProfile, DbDomainTable};
use crate::db_meta::{table_key, translate_cell, DbTranslationContext};
use serde_json::{json, Map, Value};

/// Columns that identify a person (police number / code / serial) - what tells two people with
/// the same name apart.
pub fn is_identifier_column(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["number", "code", "serial"].iter().any(|n| lower.contains(n)) || lower.ends_with("no")
}

pub fn is_date_type(data_type: &str) -> bool {
    let lower = data_type.to_ascii_lowercase();
    lower.contains("date") || lower.contains("time")
}

/// Cell for display: null -> "—", booleans -> Arabic yes/no, empty -> "—".
pub fn format_cell(value: &Value) -> String {
    match value {
        Value::Null => "—".to_string(),
        Value::Bool(true) => "نعم".to_string(),
        Value::Bool(false) => "لا".to_string(),
        Value::String(s) if s.is_empty() => "—".to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `Name`/`FullName` wins over the structural display pick (reference: explicit name column).
pub fn display_column_of(entity: &DbDomainTable, profile: &DbDomainProfile) -> String {
    entity
        .columns
        .iter()
        .find(|c| {
            let lower = c.name.to_ascii_lowercase();
            lower == "name" || lower == "fullname" || lower == "full_name"
        })
        .map(|c| c.name.clone())
        .unwrap_or_else(|| profile.display_column.clone())
}

/// One search row -> {entityId, display, identifiers, attributes, labels, dates, entityType?}.
/// `lookup_columns` maps the `__label_<fk>` keys back to their fk column name.
pub fn shape_search_row(
    row: &Map<String, Value>,
    entity: &DbDomainTable,
    profile: &DbDomainProfile,
    lookup_columns: &[(String, String)],
    entity_type: Option<&str>,
    ctx: Option<&DbTranslationContext>,
) -> Value {
    let pk = entity
        .columns
        .iter()
        .find(|c| c.is_primary_key)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Id".to_string());
    let display_column = display_column_of(entity, profile);
    let mut identifiers = Map::new();
    let mut attributes = Map::new();
    let mut labels = Map::new();
    let mut dates = Map::new();
    for (key, value) in row {
        if let Some(fk) = key.strip_prefix("__label_") {
            if !value.is_null() && !format_cell(value).is_empty() {
                labels.insert(fk.to_string(), value.clone());
            }
            continue;
        }
        if *key == pk {
            continue;
        }
        let column = entity.columns.iter().find(|c| &c.name == key);
        if is_identifier_column(key) {
            identifiers.insert(key.clone(), value.clone());
        } else if column.map(|c| is_date_type(&c.data_type)).unwrap_or(false) {
            if !value.is_null() {
                dates.insert(key.clone(), value.clone());
            }
        } else {
            // §34.25: Custody = 0 is the legacy marker - null, not a raw zero. Every other
            // enum cell is translated through the dictionary when one was read (soft: no
            // dictionary means the raw value, never a guessed label).
            attributes.insert(key.clone(), translate_cell(ctx, &table_key(&entity.schema, &entity.name), key, value));
        }
    }
    let _ = lookup_columns;
    let mut out = json!({
        "entityId": row.get(&pk).cloned().unwrap_or(Value::Null),
        "display": row.get(&display_column).map(|v| if v.is_null() { String::new() } else { format_cell(v) }).unwrap_or_default(),
        "identifiers": identifiers,
        "attributes": attributes,
        "labels": labels,
        "dates": dates,
    });
    if let Some(t) = entity_type {
        out["entityType"] = json!(t);
    }
    out
}

/// Entity row -> {entityId, display, fields, labels}; `__label_*` keys split out as labels.
pub fn shape_profile_row(
    row: &Map<String, Value>,
    entity: &DbDomainTable,
    profile: &DbDomainProfile,
    ctx: Option<&DbTranslationContext>,
) -> Value {
    let pk = entity
        .columns
        .iter()
        .find(|c| c.is_primary_key)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Id".to_string());
    let display_column = display_column_of(entity, profile);
    let mut fields = Map::new();
    let mut labels = Map::new();
    for (key, value) in row {
        if let Some(fk) = key.strip_prefix("__label_") {
            if !value.is_null() && !format_cell(value).is_empty() {
                labels.insert(fk.to_string(), value.clone());
            }
            continue;
        }
        fields.insert(
            key.clone(),
            translate_cell(ctx, &table_key(&entity.schema, &entity.name), key, value),
        );
    }
    json!({
        "entityId": row.get(&pk).cloned().unwrap_or(Value::Null),
        "display": row.get(&display_column).map(|v| if v.is_null() { String::new() } else { format_cell(v) }).unwrap_or_default(),
        "fields": fields,
        "labels": labels,
    })
}

/// Child-table rows: open rows (EndDate null) first, then newest by the first date-like key.
/// The ordering is applied in the tool's presentation, mirroring the reference's CLI layer.
pub fn order_child_rows(rows: &mut [Value]) {
    let has_end = rows.iter().any(|r| r.get("EndDate").is_some());
    let date_key = rows
        .first()
        .and_then(|r| r.as_object())
        .and_then(|o| {
            o.keys()
                .find(|k| k.ends_with("StartDate") || k.ends_with("Date") || k.ends_with("At"))
                .cloned()
        });
    rows.sort_by(|a, b| {
        if has_end {
            let a_open = a.get("EndDate").map(|v| v.is_null()).unwrap_or(true);
            let b_open = b.get("EndDate").map(|v| v.is_null()).unwrap_or(true);
            if a_open != b_open {
                return if a_open { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
            }
        }
        match &date_key {
            Some(key) => {
                let a_date = a.get(key).and_then(Value::as_str).unwrap_or("");
                let b_date = b.get(key).and_then(Value::as_str).unwrap_or("");
                b_date.cmp(a_date)
            }
            None => std::cmp::Ordering::Equal,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db_domain::build_catalog;

    fn catalog() -> (Vec<DbDomainTable>, DbDomainProfile) {
        let rows = vec![
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"Id","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":1,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"Name","data_type":"nvarchar","max_length":200,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"PoliceNumber","data_type":"nvarchar","max_length":40,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"ArrivalDate","data_type":"datetime2","max_length":8,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"Custody","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"GovernorateId","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":0,"ref_schema":"dbo","ref_table":"Governorates","ref_column":"Id"}),
            json!({"schema_name":"dbo","table_name":"Governorates","column_name":"Id","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":1,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"Governorates","column_name":"Name","data_type":"nvarchar","max_length":100,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
        ];
        let tables = build_catalog(&rows, &[]).0;
        let profile = crate::db_domain::detect_domain(&tables, "fp").unwrap();
        (tables, profile)
    }

    #[test]
    fn search_row_splits_identifiers_dates_labels_and_attributes() {
        let (tables, profile) = catalog();
        let entity = tables.iter().find(|t| t.name == "NewRecruits").unwrap();
        let mut row = Map::new();
        row.insert("Id".into(), json!(7));
        row.insert("Name".into(), json!("أحمد محمد"));
        row.insert("PoliceNumber".into(), json!("12345"));
        row.insert("ArrivalDate".into(), json!("2026-01-02T00:00:00"));
        row.insert("Custody".into(), json!(0));
        row.insert("__label_GovernorateId".into(), json!("الجيزة"));
        let shaped = shape_search_row(&row, entity, &profile, &[], None, None);
        assert_eq!(shaped["entityId"], json!(7));
        assert_eq!(shaped["display"], json!("أحمد محمد"));
        assert_eq!(shaped["identifiers"]["PoliceNumber"], json!("12345"));
        assert_eq!(shaped["dates"]["ArrivalDate"], json!("2026-01-02T00:00:00"));
        assert_eq!(shaped["labels"]["GovernorateId"], json!("الجيزة"));
        assert_eq!(shaped["attributes"]["Custody"], Value::Null, "Custody=0 is the legacy marker -> null");
        assert!(shaped.get("entityType").is_none());
    }

    #[test]
    fn search_row_carries_the_entity_type_badge_when_given() {
        let (tables, profile) = catalog();
        let entity = tables.iter().find(|t| t.name == "NewRecruits").unwrap();
        let mut row = Map::new();
        row.insert("Id".into(), json!(1));
        row.insert("Name".into(), json!("x"));
        let shaped = shape_search_row(&row, entity, &profile, &[], Some("officer"), None);
        assert_eq!(shaped["entityType"], json!("officer"));
    }

    #[test]
    fn profile_row_separates_fields_from_labels() {
        let (tables, profile) = catalog();
        let entity = tables.iter().find(|t| t.name == "NewRecruits").unwrap();
        let mut row = Map::new();
        row.insert("Id".into(), json!(116));
        row.insert("Name".into(), json!("محمد"));
        row.insert("Custody".into(), json!(0));
        row.insert("__label_GovernorateId".into(), json!("القاهرة"));
        let shaped = shape_profile_row(&row, entity, &profile, None);
        assert_eq!(shaped["entityId"], json!(116));
        assert_eq!(shaped["fields"]["Name"], json!("محمد"));
        assert_eq!(shaped["fields"]["Custody"], Value::Null);
        assert_eq!(shaped["labels"]["GovernorateId"], json!("القاهرة"));
    }

    #[test]
    fn child_rows_put_the_open_row_first_then_newest() {
        let mut rows = vec![
            json!({"Id": 1, "StartDate": "2020-01-01", "EndDate": "2021-01-01"}),
            json!({"Id": 2, "StartDate": "2024-01-01", "EndDate": null}),
            json!({"Id": 3, "StartDate": "2019-01-01", "EndDate": "2019-06-01"}),
        ];
        order_child_rows(&mut rows);
        assert_eq!(rows[0]["Id"], json!(2), "the open row (EndDate null) comes first");
        assert_eq!(rows[1]["Id"], json!(1));
        assert_eq!(rows[2]["Id"], json!(3));
    }

    #[test]
    fn cell_formatting_uses_dashes_and_arabic_booleans() {
        assert_eq!(format_cell(&Value::Null), "—");
        assert_eq!(format_cell(&json!(true)), "نعم");
        assert_eq!(format_cell(&json!(false)), "لا");
        assert_eq!(format_cell(&json!("")), "—");
        assert_eq!(format_cell(&json!(12)), "12");
    }
}
