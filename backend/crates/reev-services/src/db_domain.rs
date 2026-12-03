//! §34.19/§34.20 (2P Mode): domain discovery from the foreign-key graph. Reference:
//! packages/server/src/dbDomainProfile.ts.
//!
//! Field root cause (reference, measured on the user's DB): 28 tables, 13 of them noise
//! (AspNet*, Logging, Security, sysdiagrams, __EFMigrationsHistory) - half the context with no
//! business value. The scope is therefore derived from STRUCTURE, not from a name list: the
//! entity is the most-referenced, widest table, and the scope is the two-direction FK closure
//! from it (depth 2). No customer naming appears here.
//!
//! The catalog read is split from the detection: `build_catalog` and `detect_domain` are pure
//! functions over the sys-catalog rows, so the ranking and label heuristics are unit-testable
//! without a database.

use serde_json::Value;

/// entityType -> real table name (contract: the user's DB table names).
pub const DB_ENTITY_TABLE_MAP: [(&str, &str); 5] = [
    ("recruit", "NewRecruits"),
    ("centerforce", "CenterMainForceRecruits"),
    ("police", "PolicePersonnel"),
    ("officer", "Officers"),
    ("temporary", "TemporaryForces"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct DbColumnRef {
    pub schema: String,
    pub table: String,
    pub column: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbDomainColumn {
    pub name: String,
    pub data_type: String,
    pub max_length: Option<i64>,
    pub is_nullable: bool,
    pub is_primary_key: bool,
    pub references: Option<DbColumnRef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbDomainTable {
    pub schema: String,
    pub name: String,
    pub columns: Vec<DbDomainColumn>,
    /// Approximate rows from sys.partitions (no full scan).
    pub approx_rows: i64,
    /// Inbound FK count from other tables - what identifies the entity.
    pub inbound_refs: i64,
}

impl DbDomainTable {
    pub fn key(&self) -> String {
        format!("{}.{}", self.schema, self.name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbDomainChildTable {
    pub table: DbDomainTable,
    /// The child column pointing at the entity.
    pub fk_column: String,
    /// The entity column it points at.
    pub entity_column: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbDomainLookup {
    pub table: DbDomainTable,
    pub fk_column: String,
    /// Empty when the lookup table has no text label column (month/year or date tables).
    pub label_column: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DbDomainProfile {
    pub entity: DbDomainTable,
    pub lookups: Vec<DbDomainLookup>,
    pub children: Vec<DbDomainChildTable>,
    pub searchable_columns: Vec<String>,
    pub display_column: String,
    pub identifier_columns: Vec<String>,
    pub enum_columns: Vec<String>,
    pub date_columns: Vec<String>,
    pub fingerprint: String,
}

/// T-SQL identifier quoting. Every identifier comes from the sys catalogs, never from user text.
pub fn quote_identifier(identifier: &str) -> String {
    format!("[{}]", identifier.replace(']', "]]"))
}

pub fn qualified_name(schema: &str, name: &str) -> String {
    format!("{}.{}", quote_identifier(schema), quote_identifier(name))
}

/// Columns + foreign keys + primary keys for every user table, plus approximate row counts.
/// Two statements, exactly as the reference reads them.
pub const CATALOG_COLUMNS_SQL: &str = "SELECT s.name AS schema_name, t.name AS table_name, c.name AS column_name, \
ty.name AS data_type, c.max_length, c.is_nullable, \
CASE WHEN pk.column_id IS NOT NULL THEN 1 ELSE 0 END AS is_primary_key, \
rs.name AS ref_schema, rt.name AS ref_table, rc.name AS ref_column \
FROM sys.tables t \
JOIN sys.schemas s ON s.schema_id = t.schema_id \
JOIN sys.columns c ON c.object_id = t.object_id \
JOIN sys.types ty ON ty.user_type_id = c.user_type_id \
LEFT JOIN (SELECT ic.object_id, ic.column_id FROM sys.indexes i JOIN sys.index_columns ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id WHERE i.is_primary_key = 1) pk \
ON pk.object_id = c.object_id AND pk.column_id = c.column_id \
LEFT JOIN sys.foreign_key_columns fkc ON fkc.parent_object_id = c.object_id AND fkc.parent_column_id = c.column_id \
LEFT JOIN sys.tables rt ON rt.object_id = fkc.referenced_object_id \
LEFT JOIN sys.schemas rs ON rs.schema_id = rt.schema_id \
LEFT JOIN sys.columns rc ON rc.object_id = fkc.referenced_object_id AND rc.column_id = fkc.referenced_column_id \
WHERE t.is_ms_shipped = 0 \
ORDER BY s.name, t.name, c.column_id";

pub const CATALOG_ROWS_SQL: &str = "SELECT s.name AS schema_name, t.name AS table_name, SUM(p.rows) AS approx_rows \
FROM sys.tables t \
JOIN sys.schemas s ON s.schema_id = t.schema_id \
JOIN sys.partitions p ON p.object_id = t.object_id AND p.index_id IN (0, 1) \
WHERE t.is_ms_shipped = 0 \
GROUP BY s.name, t.name";

fn s(row: &Value, key: &str) -> Option<String> {
    row.get(key).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string)
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().map(|i| i != 0).unwrap_or(false),
        Some(Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// Build the catalog model from the two catalog result sets.
pub fn build_catalog(column_rows: &[Value], row_counts: &[Value]) -> (Vec<DbDomainTable>, String) {
    let mut rows_by_table: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for row in row_counts {
        let (Some(schema), Some(table)) = (s(row, "schema_name"), s(row, "table_name")) else { continue };
        let count = row.get("approx_rows").and_then(|v| v.as_i64()).or_else(|| row.get("approx_rows").and_then(|v| v.as_str()).and_then(|v| v.parse().ok())).unwrap_or(0);
        rows_by_table.insert(format!("{schema}.{table}"), count);
    }
    let mut by_table: Vec<DbDomainTable> = vec![];
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for row in column_rows {
        let (Some(schema), Some(table), Some(column)) = (s(row, "schema_name"), s(row, "table_name"), s(row, "column_name")) else { continue };
        let key = format!("{schema}.{table}");
        let idx = match index.get(&key) {
            Some(i) => *i,
            None => {
                by_table.push(DbDomainTable {
                    schema: schema.clone(),
                    name: table.clone(),
                    columns: vec![],
                    approx_rows: rows_by_table.get(&key).copied().unwrap_or(0),
                    inbound_refs: 0,
                });
                index.insert(key.clone(), by_table.len() - 1);
                by_table.len() - 1
            }
        };
        let references = match (s(row, "ref_schema"), s(row, "ref_table"), s(row, "ref_column")) {
            (Some(rs), Some(rt), Some(rc)) => Some(DbColumnRef { schema: rs, table: rt, column: rc }),
            _ => None,
        };
        by_table[idx].columns.push(DbDomainColumn {
            name: column,
            data_type: s(row, "data_type").unwrap_or_default(),
            max_length: row.get("max_length").and_then(|v| v.as_i64()),
            is_nullable: truthy(row.get("is_nullable")),
            is_primary_key: truthy(row.get("is_primary_key")),
            references,
        });
    }
    // Count inbound references per table - this is what distinguishes the entity.
    let mut inbound: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    for table in &by_table {
        for column in &table.columns {
            if let Some(r) = &column.references {
                *inbound.entry(format!("{}.{}", r.schema, r.table)).or_insert(0) += 1;
            }
        }
    }
    for table in by_table.iter_mut() {
        table.inbound_refs = inbound.get(&table.key()).copied().unwrap_or(0);
    }
    let fingerprint = by_table
        .iter()
        .map(|t| format!("{}.{}:{}", t.schema, t.name, t.columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(",")))
        .collect::<Vec<_>>()
        .join("|");
    (by_table, fingerprint)
}

fn is_text(t: &DbDomainColumn) -> bool {
    matches!(t.data_type.as_str(), "nvarchar" | "varchar" | "nchar")
}

/// Short text columns = search filters (long note columns excluded).
pub fn pick_searchable_columns(table: &DbDomainTable) -> Vec<String> {
    table
        .columns
        .iter()
        .filter(|c| is_text(c) && matches!(c.max_length, Some(len) if (20..=400).contains(&len)))
        .map(|c| c.name.clone())
        .collect()
}

fn has_any(hay: &str, needles: &[&str]) -> bool {
    let lower = hay.to_ascii_lowercase();
    needles.iter().any(|n| lower.contains(n))
}

/// Display column: the longest short text column that is not an identifier.
pub fn pick_display_column(table: &DbDomainTable, searchable: &[String]) -> String {
    let mut candidates: Vec<&DbDomainColumn> = table
        .columns
        .iter()
        .filter(|c| searchable.contains(&c.name) && !has_any(&c.name, &["number", "code", "phone", "mobile", "email"]))
        .collect();
    candidates.sort_by_key(|c| std::cmp::Reverse(c.max_length.unwrap_or(0)));
    if let Some(first) = candidates.first() {
        return first.name.clone();
    }
    searchable
        .first()
        .cloned()
        .or_else(|| table.columns.iter().find(|c| c.is_primary_key).map(|c| c.name.clone()))
        .unwrap_or_else(|| "Id".to_string())
}

/// Label column of a lookup table: the first short text column (usually Name).
pub fn pick_label_column(table: &DbDomainTable) -> Option<String> {
    table
        .columns
        .iter()
        .find(|c| is_text(c) && !has_any(&c.name, &["note", "notes", "description", "remark"]))
        .map(|c| c.name.clone())
}

fn key_of(table: &DbDomainTable) -> String {
    format!("{}.{}", table.schema.to_lowercase(), table.name.to_lowercase())
}

/// Domain detection: the entity is the highest (inbound refs, then columns, then rows); the
/// scope is the two-direction FK closure.
pub fn detect_domain(tables: &[DbDomainTable], fingerprint: &str) -> Option<DbDomainProfile> {
    if tables.is_empty() {
        return None;
    }
    let mut ranked: Vec<&DbDomainTable> = tables.iter().collect();
    ranked.sort_by(|a, b| {
        b.inbound_refs
            .cmp(&a.inbound_refs)
            .then(b.columns.len().cmp(&a.columns.len()))
            .then(b.approx_rows.cmp(&a.approx_rows))
    });
    let entity = ranked[0].clone();
    let by_key: std::collections::HashMap<String, &DbDomainTable> = tables.iter().map(|t| (key_of(t), t)).collect();

    let mut lookups: Vec<DbDomainLookup> = vec![];
    for column in &entity.columns {
        let Some(r) = &column.references else { continue };
        let Some(target) = by_key.get(&format!("{}.{}", r.schema.to_lowercase(), r.table.to_lowercase())) else { continue };
        if target.schema == entity.schema && target.name == entity.name {
            continue;
        }
        if lookups.iter().any(|l| l.table.schema == target.schema && l.table.name == target.name) {
            continue;
        }
        // §34.19: a lookup table is kept even without a text label - month/year and date tables
        // carry time filtering, and dropping them hid "October batch" style questions.
        lookups.push(DbDomainLookup {
            table: (*target).clone(),
            fk_column: column.name.clone(),
            label_column: pick_label_column(target).unwrap_or_default(),
        });
    }

    let mut children: Vec<DbDomainChildTable> = vec![];
    for table in tables {
        if table.schema == entity.schema && table.name == entity.name {
            continue;
        }
        for column in &table.columns {
            if let Some(r) = &column.references {
                if r.schema == entity.schema && r.table == entity.name {
                    children.push(DbDomainChildTable {
                        table: table.clone(),
                        fk_column: column.name.clone(),
                        entity_column: r.column.clone(),
                    });
                    break;
                }
            }
        }
    }

    let searchable = pick_searchable_columns(&entity);
    let display_column = pick_display_column(&entity, &searchable);
    let identifier_columns: Vec<String> = searchable
        .iter()
        .filter(|n| has_any(n, &["number", "code", "serial"]) || n.to_ascii_lowercase().ends_with("no"))
        .cloned()
        .collect();
    let enum_columns: Vec<String> = entity
        .columns
        .iter()
        .filter(|c| {
            c.references.is_none()
                && !c.is_primary_key
                && matches!(c.data_type.as_str(), "int" | "smallint" | "tinyint" | "bit")
        })
        .map(|c| c.name.clone())
        .collect();
    let date_columns: Vec<String> = entity
        .columns
        .iter()
        .filter(|c| matches!(c.data_type.as_str(), "datetime2" | "datetime" | "date"))
        .map(|c| c.name.clone())
        .collect();

    Some(DbDomainProfile {
        entity,
        lookups,
        children,
        searchable_columns: searchable,
        display_column,
        identifier_columns,
        enum_columns,
        date_columns,
        fingerprint: fingerprint.to_string(),
    })
}

/// Tables covered by scope=business: the entity, its lookups, its children, and the depth-2
/// closure through their outgoing keys (governorate -> battalion, departure -> unit).
pub fn business_tables(profile: &DbDomainProfile) -> Vec<DbDomainTable> {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out: Vec<DbDomainTable> = vec![];
    let mut push = |table: &DbDomainTable, seen: &mut std::collections::HashSet<String>, out: &mut Vec<DbDomainTable>| {
        if seen.insert(table.key()) {
            out.push(table.clone());
        }
    };
    push(&profile.entity, &mut seen, &mut out);
    let mut frontier: Vec<&DbDomainTable> = vec![];
    for lookup in &profile.lookups {
        frontier.push(&lookup.table);
    }
    for child in &profile.children {
        frontier.push(&child.table);
    }
    let by_key: std::collections::HashMap<String, &DbDomainTable> = frontier.iter().map(|t| (t.key(), *t)).collect();
    for table in &frontier {
        push(table, &mut seen, &mut out);
        for column in &table.columns {
            if let Some(r) = &column.references {
                if let Some(target) = by_key.get(&format!("{}.{}", r.schema, r.table)) {
                    push(target, &mut seen, &mut out);
                }
            }
        }
    }
    for child in &profile.children {
        push(&child.table, &mut seen, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn col_row(schema: &str, table: &str, column: &str, ty: &str, len: Option<i64>, pk: bool, reference: Option<(&str, &str, &str)>) -> Value {
        json!({
            "schema_name": schema, "table_name": table, "column_name": column, "data_type": ty,
            "max_length": len, "is_nullable": false, "is_primary_key": if pk {1} else {0},
            "ref_schema": reference.map(|r| r.0), "ref_table": reference.map(|r| r.1), "ref_column": reference.map(|r| r.2)
        })
    }

    /// A miniature of the user's shape: one person table referenced by a history child and
    /// pointing at a governorate lookup, plus a noise table nobody references.
    fn catalog() -> Vec<DbDomainTable> {
        let rows = vec![
            col_row("dbo", "NewRecruits", "Id", "int", Some(4), true, None),
            col_row("dbo", "NewRecruits", "Name", "nvarchar", Some(200), false, None),
            col_row("dbo", "NewRecruits", "PoliceNumber", "nvarchar", Some(40), false, None),
            col_row("dbo", "NewRecruits", "GovernorateId", "int", Some(4), false, Some(("dbo", "Governorates", "Id"))),
            col_row("dbo", "NewRecruits", "State", "int", Some(4), false, None),
            col_row("dbo", "NewRecruits", "ArrivalDate", "datetime2", Some(8), false, None),
            col_row("dbo", "Governorates", "Id", "int", Some(4), true, None),
            col_row("dbo", "Governorates", "Name", "nvarchar", Some(100), false, None),
            col_row("dbo", "RecruitStateHistories", "Id", "int", Some(4), true, None),
            col_row("dbo", "RecruitStateHistories", "RecruitId", "int", Some(4), false, Some(("dbo", "NewRecruits", "Id"))),
            col_row("dbo", "RecruitStateHistories", "StartDate", "datetime2", Some(8), false, None),
            col_row("dbo", "RecruitStateHistories", "EndDate", "datetime2", Some(8), false, None),
            col_row("dbo", "AspNetUsers", "Id", "nvarchar", Some(900), true, None),
        ];
        let counts = vec![
            json!({"schema_name": "dbo", "table_name": "NewRecruits", "approx_rows": 5000}),
            json!({"schema_name": "dbo", "table_name": "Governorates", "approx_rows": 27}),
            json!({"schema_name": "dbo", "table_name": "RecruitStateHistories", "approx_rows": 20000}),
            json!({"schema_name": "dbo", "table_name": "AspNetUsers", "approx_rows": 12}),
        ];
        build_catalog(&rows, &counts).0
    }

    #[test]
    fn entity_is_the_most_referenced_table() {
        let tables = catalog();
        let profile = detect_domain(&tables, "fp").expect("profile");
        assert_eq!(profile.entity.name, "NewRecruits");
    }

    #[test]
    fn lookups_and_children_are_derived_from_keys() {
        let tables = catalog();
        let profile = detect_domain(&tables, "fp").unwrap();
        assert_eq!(profile.lookups.len(), 1);
        assert_eq!(profile.lookups[0].table.name, "Governorates");
        assert_eq!(profile.lookups[0].fk_column, "GovernorateId");
        assert_eq!(profile.lookups[0].label_column, "Name");
        assert_eq!(profile.children.len(), 1);
        assert_eq!(profile.children[0].table.name, "RecruitStateHistories");
        assert_eq!(profile.children[0].fk_column, "RecruitId");
        assert_eq!(profile.children[0].entity_column, "Id");
    }

    #[test]
    fn searchable_display_identifier_and_date_columns_follow_the_reference_heuristics() {
        let tables = catalog();
        let profile = detect_domain(&tables, "fp").unwrap();
        assert!(profile.searchable_columns.contains(&"Name".to_string()));
        assert!(profile.searchable_columns.contains(&"PoliceNumber".to_string()));
        assert_eq!(profile.display_column, "Name");
        assert_eq!(profile.identifier_columns, vec!["PoliceNumber".to_string()]);
        assert_eq!(profile.date_columns, vec!["ArrivalDate".to_string()]);
        // int non-FK non-PK columns are enum candidates (State)
        assert_eq!(profile.enum_columns, vec!["State".to_string()]);
    }

    #[test]
    fn noise_tables_stay_out_of_business_scope() {
        let tables = catalog();
        let profile = detect_domain(&tables, "fp").unwrap();
        let names: Vec<String> = business_tables(&profile).into_iter().map(|t| t.name).collect();
        assert!(names.contains(&"NewRecruits".to_string()));
        assert!(names.contains(&"Governorates".to_string()));
        assert!(names.contains(&"RecruitStateHistories".to_string()));
        assert!(!names.contains(&"AspNetUsers".to_string()), "unreferenced noise must not enter the scope: {names:?}");
    }

    #[test]
    fn identifiers_are_quoted_safely() {
        assert_eq!(quote_identifier("Name"), "[Name]");
        assert_eq!(quote_identifier("we]rd"), "[we]]rd]");
        assert_eq!(qualified_name("dbo", "NewRecruits"), "[dbo].[NewRecruits]");
    }

    #[test]
    fn empty_catalog_yields_no_profile() {
        assert!(detect_domain(&[], "fp").is_none());
    }

    #[test]
    fn label_column_skips_note_columns() {
        let rows = vec![
            col_row("dbo", "Units", "Id", "int", Some(4), true, None),
            col_row("dbo", "Units", "Notes", "nvarchar", Some(200), false, None),
            col_row("dbo", "Units", "Name", "nvarchar", Some(100), false, None),
        ];
        let tables = build_catalog(&rows, &[]).0;
        assert_eq!(pick_label_column(&tables[0]), Some("Name".to_string()));
    }
}
