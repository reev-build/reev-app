//! §34.19-§34.22 (2P Mode): normalized entity search and full-record profile, as pure SQL
//! builders. Reference: packages/server/src/dbSearchService.ts.
//!
//! Every identifier comes from the sys catalogs and is bracket-quoted; every user-supplied
//! value travels as a bound parameter. Arabic literals never appear in the SQL text (the driver
//! mangles them - reference §34.21) and the collation is forced to binary before the
//! normalization chain (otherwise REPLACE rewrites the wrong letters).
//!
//! The row cap never hides the true size: the total is a separate COUNT_BIG query, so the model
//! always knows whether it is seeing everything.

use crate::db_arabic::{build_search_key, build_tsql_search_key_expression};
use crate::db_domain::{qualified_name, quote_identifier, DbDomainLookup, DbDomainProfile, DbDomainTable};

/// Bound parameter value. Integers cover ids and TOP limits; strings carry every Arabic literal.
#[derive(Debug, Clone, PartialEq)]
pub enum PParam {
    Str(String),
    Int(i64),
}

pub const MAX_SEARCH_ROWS: i64 = 50;
pub const DEFAULT_SEARCH_ROWS: i64 = 15;
pub const MAX_CHILD_ROWS: i64 = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct SqlPlan {
    pub sql: String,
    pub params: Vec<PParam>,
    /// Searchable columns actually used (diagnostics shown to the model on an empty result).
    pub searched_columns: Vec<String>,
}

fn pk_of(table: &DbDomainTable) -> String {
    table
        .columns
        .iter()
        .find(|c| c.is_primary_key)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Id".to_string())
}

fn all_columns(table: &DbDomainTable, alias: &str) -> String {
    table
        .columns
        .iter()
        .map(|c| format!("{alias}.{} AS {}", quote_identifier(&c.name), quote_identifier(&c.name)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Left joins for the reference lookups of the CHOSEN entity (§34.21: the top entity's lookups
/// can name columns the chosen entity does not have).
fn lookup_selects_and_joins(lookups: &[(String, DbDomainLookup)]) -> (String, String) {
    let mut selects: Vec<String> = vec![];
    let mut joins: Vec<String> = vec![];
    for (index, (fk_column, lookup)) in lookups.iter().enumerate() {
        let alias = format!("lk{index}");
        selects.push(format!(
            "{alias}.{} AS {}",
            quote_identifier(&lookup.label_column),
            quote_identifier(&format!("__label_{fk_column}"))
        ));
        joins.push(format!(
            "LEFT JOIN {} AS {alias} ON {alias}.{} = e.{}",
            qualified_name(&lookup.table.schema, &lookup.table.name),
            quote_identifier(&pk_of(&lookup.table)),
            quote_identifier(fk_column)
        ));
    }
    (selects.join(", "), joins.join(" "))
}

/// The OR-joined normalized match clause. The needle is a single parameter (`needle_index`);
/// the replacement pairs start at `first_pair` and are emitted in this exact order.
fn match_clause(columns: &[String], needle_index: usize, first_pair: usize) -> (String, Vec<PParam>) {
    let mut params: Vec<PParam> = vec![];
    let mut clauses: Vec<String> = vec![];
    let mut next = first_pair;
    for column in columns {
        let (expr, values) = build_tsql_search_key_expression(&format!("e.{}", quote_identifier(column)), next);
        next += values.len();
        params.extend(values.into_iter().map(PParam::Str));
        clauses.push(format!("{expr} LIKE @P{needle_index}"));
    }
    (clauses.join(" OR "), params)
}

/// COUNT_BIG total for the same match clause - never affected by the row cap.
pub fn build_count_sql(entity: &DbDomainTable, searchable: &[String], query: &str) -> SqlPlan {
    // @P1 = needle, replacements from @P2.
    let (clause, pairs) = match_clause(searchable, 1, 2);
    let mut params = vec![PParam::Str(format!("%{}%", build_search_key(query)))];
    params.extend(pairs);
    SqlPlan {
        sql: format!(
            "SELECT COUNT_BIG(*) AS total FROM {} AS e WHERE {clause}",
            qualified_name(&entity.schema, &entity.name)
        ),
        params,
        searched_columns: searchable.to_vec(),
    }
}

/// TOP(@limit) rows with lookup labels, ordered by the entity key.
pub fn build_search_sql(
    entity: &DbDomainTable,
    lookups: &[(String, DbDomainLookup)],
    searchable: &[String],
    query: &str,
    limit: i64,
) -> SqlPlan {
    let limit = limit.clamp(1, MAX_SEARCH_ROWS);
    // @P1 = limit, @P2 = needle, replacements from @P3.
    let (clause, pairs) = match_clause(searchable, 2, 3);
    let mut params = vec![PParam::Int(limit), PParam::Str(format!("%{}%", build_search_key(query)))];
    params.extend(pairs);
    let (lookup_selects, lookup_joins) = lookup_selects_and_joins(lookups);
    let select_columns = all_columns(entity, "e");
    let extra = if lookup_selects.is_empty() { String::new() } else { format!(", {lookup_selects}") };
    SqlPlan {
        sql: format!(
            "SELECT TOP (@P1) {select_columns}{extra} FROM {} AS e {lookup_joins} WHERE {clause} ORDER BY e.{}",
            qualified_name(&entity.schema, &entity.name),
            quote_identifier(&pk_of(entity))
        ),
        params,
        searched_columns: searchable.to_vec(),
    }
}

/// One entity row plus its lookup labels.
pub fn build_profile_sql(entity: &DbDomainTable, lookups: &[(String, DbDomainLookup)], entity_id: i64) -> SqlPlan {
    let (lookup_selects, lookup_joins) = lookup_selects_and_joins(lookups);
    let select_columns = all_columns(entity, "e");
    let extra = if lookup_selects.is_empty() { String::new() } else { format!(", {lookup_selects}") };
    SqlPlan {
        sql: format!(
            "SELECT {select_columns}{extra} FROM {} AS e {lookup_joins} WHERE e.{} = @P1",
            qualified_name(&entity.schema, &entity.name),
            quote_identifier(&pk_of(entity))
        ),
        params: vec![PParam::Int(entity_id)],
        searched_columns: vec![],
    }
}

/// Child rows for one related table: newest first by its date column, else by key.
/// §34.25: a composite PK table has no `Id` column - the first real PK column is used.
pub fn build_child_sql(child: &DbDomainTable, fk_column: &str, entity_id: i64, limit: i64) -> SqlPlan {
    let pk = pk_of(child);
    let date_column = child
        .columns
        .iter()
        .find(|c| matches!(c.data_type.as_str(), "datetime2" | "datetime" | "date"))
        .map(|c| c.name.clone());
    let order_by = match date_column {
        Some(date) => format!("{} DESC", quote_identifier(&date)),
        None => format!("{} DESC", quote_identifier(&pk)),
    };
    let columns = child.columns.iter().map(|c| quote_identifier(&c.name)).collect::<Vec<_>>().join(", ");
    SqlPlan {
        sql: format!(
            "SELECT TOP (@P1) {columns} FROM {} WHERE {} = @P2 ORDER BY {order_by}",
            qualified_name(&child.schema, &child.name),
            quote_identifier(fk_column)
        ),
        params: vec![PParam::Int(limit.clamp(1, MAX_CHILD_ROWS)), PParam::Int(entity_id)],
        searched_columns: vec![],
    }
}

/// Lookups of the chosen entity: its own FK columns joined to label tables (§34.21).
pub fn lookups_for_entity(entity: &DbDomainTable, all: &[DbDomainTable], profile: &DbDomainProfile) -> Vec<(String, DbDomainLookup)> {
    let by_key: std::collections::HashMap<String, &DbDomainTable> =
        all.iter().map(|t| (format!("{}.{}", t.schema.to_lowercase(), t.name.to_lowercase()), t)).collect();
    let mut out: Vec<(String, DbDomainLookup)> = vec![];
    for column in &entity.columns {
        let Some(r) = &column.references else { continue };
        let Some(target) = by_key.get(&format!("{}.{}", r.schema.to_lowercase(), r.table.to_lowercase())) else { continue };
        if target.schema == entity.schema && target.name == entity.name {
            continue;
        }
        let known = profile.lookups.iter().find(|l| l.table.schema == target.schema && l.table.name == target.name);
        let label = known
            .map(|l| l.label_column.clone())
            .filter(|l| !l.is_empty())
            .or_else(|| crate::db_domain::pick_label_column(target))
            .unwrap_or_default();
        if label.is_empty() {
            continue;
        }
        out.push((
            column.name.clone(),
            DbDomainLookup { table: (*target).clone(), fk_column: column.name.clone(), label_column: label },
        ));
    }
    out
}

/// Derive the entity type from a normalized query fragment (reference §34.20).
pub fn derive_entity_type_from_query(query: &str) -> Option<&'static str> {
    let q = crate::db_arabic::normalize_arabic_text(query).to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| q.contains(n));
    if has(&["قوه اساس", "قوة اساس", "قوه الاساس", "mainforce", "center force", "centerforce"]) {
        return Some("centerforce");
    }
    if has(&["ضابط", "ضباط"]) {
        return Some("officer");
    }
    if has(&["فرد", "افراد", "شرطي", "شرطى", "police", "personnel"]) {
        return Some("police");
    }
    if has(&["مؤقت", "مءقت", "ماموري", "مأموري", "temporary"]) {
        return Some("temporary");
    }
    if has(&["مجند", "مستجد", "recruit"]) {
        return Some("recruit");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db_domain::{build_catalog, detect_domain};
    use serde_json::json;

    fn catalog() -> (Vec<DbDomainTable>, DbDomainProfile) {
        let rows = vec![
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"Id","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":1,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"Name","data_type":"nvarchar","max_length":200,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"PoliceNumber","data_type":"nvarchar","max_length":40,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"NewRecruits","column_name":"GovernorateId","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":0,"ref_schema":"dbo","ref_table":"Governorates","ref_column":"Id"}),
            json!({"schema_name":"dbo","table_name":"Governorates","column_name":"Id","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":1,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"Governorates","column_name":"Name","data_type":"nvarchar","max_length":100,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"RecruitStateHistories","column_name":"Id","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":1,"ref_schema":null,"ref_table":null,"ref_column":null}),
            json!({"schema_name":"dbo","table_name":"RecruitStateHistories","column_name":"RecruitId","data_type":"int","max_length":4,"is_nullable":false,"is_primary_key":0,"ref_schema":"dbo","ref_table":"NewRecruits","ref_column":"Id"}),
            json!({"schema_name":"dbo","table_name":"RecruitStateHistories","column_name":"StartDate","data_type":"datetime2","max_length":8,"is_nullable":false,"is_primary_key":0,"ref_schema":null,"ref_table":null,"ref_column":null}),
        ];
        let tables = build_catalog(&rows, &[]).0;
        let profile = detect_domain(&tables, "fp").unwrap();
        (tables, profile)
    }

    #[test]
    fn search_sql_is_parameterized_and_binary_collated() {
        let (tables, profile) = catalog();
        let lookups = lookups_for_entity(&profile.entity, &tables, &profile);
        let plan = build_search_sql(&profile.entity, &lookups, &profile.searchable_columns, "أحمد", 15);
        assert!(plan.sql.contains("SELECT TOP (@P1)"));
        assert!(plan.sql.contains("COLLATE Latin1_General_100_BIN2"));
        assert!(plan.sql.contains("LIKE @P2"));
        assert!(plan.sql.contains("LEFT JOIN [dbo].[Governorates] AS lk0"));
        assert!(plan.sql.contains("ORDER BY e.[Id]"));
        assert!(!plan.sql.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)), "no Arabic literal in SQL: {}", plan.sql);
        assert_eq!(plan.params[0], PParam::Int(15));
        assert_eq!(plan.params[1], PParam::Str("%احمد%".into()));
        // the rest are the replacement pairs, one set per searchable column
        assert_eq!(plan.params.len(), 2 + crate::db_arabic::ARABIC_REPLACEMENTS.len() * 2 * plan.searched_columns.len() + plan.searched_columns.len());
    }

    #[test]
    fn search_key_is_normalized_and_space_free() {
        let (_, profile) = catalog();
        let plan = build_count_sql(&profile.entity, &profile.searchable_columns, "أحمد محمد");
        assert_eq!(plan.params[0], PParam::Str("%احمدمحمد%".into()));
        assert!(plan.sql.starts_with("SELECT COUNT_BIG(*) AS total"));
    }

    #[test]
    fn limit_is_clamped_to_the_reference_ceiling() {
        let (tables, profile) = catalog();
        let lookups = lookups_for_entity(&profile.entity, &tables, &profile);
        let plan = build_search_sql(&profile.entity, &lookups, &profile.searchable_columns, "x", 500);
        assert_eq!(plan.params[0], PParam::Int(MAX_SEARCH_ROWS));
        let plan = build_search_sql(&profile.entity, &lookups, &profile.searchable_columns, "x", 0);
        assert_eq!(plan.params[0], PParam::Int(1));
    }

    #[test]
    fn profile_sql_binds_the_id_and_joins_labels() {
        let (tables, profile) = catalog();
        let lookups = lookups_for_entity(&profile.entity, &tables, &profile);
        let plan = build_profile_sql(&profile.entity, &lookups, 116);
        assert!(plan.sql.contains("WHERE e.[Id] = @P1"));
        assert!(plan.sql.contains("__label_GovernorateId"));
        assert_eq!(plan.params, vec![PParam::Int(116)]);
    }

    #[test]
    fn child_sql_orders_newest_first_and_caps_rows() {
        let (tables, _) = catalog();
        let child = tables.iter().find(|t| t.name == "RecruitStateHistories").unwrap();
        let plan = build_child_sql(child, "RecruitId", 116, 999);
        assert!(plan.sql.contains("SELECT TOP (@P1)"));
        assert!(plan.sql.contains("WHERE [RecruitId] = @P2"));
        assert!(plan.sql.contains("ORDER BY [StartDate] DESC"));
        assert_eq!(plan.params, vec![PParam::Int(MAX_CHILD_ROWS), PParam::Int(116)]);
    }

    #[test]
    fn entity_type_derivation_matches_the_reference_vocabulary() {
        assert_eq!(derive_entity_type_from_query("ضابط اسمه محمد"), Some("officer"));
        assert_eq!(derive_entity_type_from_query("قوة أساسية"), Some("centerforce"));
        assert_eq!(derive_entity_type_from_query("مستجد جديد"), Some("recruit"));
        assert_eq!(derive_entity_type_from_query("فرد شرطة"), Some("police"));
        assert_eq!(derive_entity_type_from_query("قوة مؤقتة"), Some("temporary"));
        assert_eq!(derive_entity_type_from_query("احمد"), None);
    }
}
