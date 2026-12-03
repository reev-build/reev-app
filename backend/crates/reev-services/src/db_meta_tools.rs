//! §34.20 (2P Mode): DbRules + DbLookup + DbRelation + DbStatus, the meta/read-only services on
//! top of the pooled connection. References: packages/server/src/dbRulesService.ts,
//! dbQueryService.ts (lookupDbEntities), dbRelationService.ts, dbStatusService.ts.
//!
//! The pure builders and renderers live here (no connection, unit-tested); the `DbProfileService`
//! methods at the bottom bind them to the pooled parameterized query path. Every user value -
//! Arabic text above all - travels as a bound parameter; every identifier comes from the catalog.

use serde_json::{json, Value};
use std::time::Instant;

use crate::db_arabic::{build_search_key, build_tsql_search_key_expression, normalize_arabic_text};
use crate::db_domain::{pick_label_column, qualified_name, quote_identifier, DbDomainTable, DB_ENTITY_TABLE_MAP};
use crate::db_meta::translate_enum_for_column;
use crate::db_profile::DbProfileService;
use crate::db_search::PParam;

// ──────────────────────────────────────────────────────────────────── DbRules

/// Reference RULES_CHAR_BUDGET: the rendered rules text is capped at 60KB, and the cap is
/// declared in the tool's header - never a silent cut.
pub const RULES_CHAR_BUDGET: usize = 60_000;

/// Reference read order: Readme, BusinessRule, DataGotcha, GoldenQuery, then anything else.
pub const RULES_SQL: &str = "SELECT Category AS category, Title AS title, Description AS description, \
SqlExample AS sql_example, AppliesTo AS applies_to, SortOrder AS sort_order \
FROM Meta.BusinessRules \
ORDER BY CASE Category WHEN 'Readme' THEN 0 WHEN 'BusinessRule' THEN 1 WHEN 'DataGotcha' THEN 2 \
WHEN 'GoldenQuery' THEN 3 ELSE 4 END, SortOrder";

pub fn category_heading(category: &str) -> &str {
    match category {
        "Readme" => "قراءة أولاً",
        "BusinessRule" => "قواعد العمل",
        "DataGotcha" => "فخاخ البيانات",
        "GoldenQuery" => "استعلامات جاهزة (Golden Queries)",
        other => other,
    }
}

/// §34.23 GQ3: the golden query referenced `h.RecruitId`, which does not exist on
/// CenterMainForceRecruitStateHistories - the real column is `CenterMainForceRecruitId`.
/// Applied to every SqlExample so a ready-made query is not shipped broken.
pub fn apply_known_fixes(sql: &str) -> String {
    sql.replace("h.RecruitId", "h.CenterMainForceRecruitId")
}

/// Rows -> (rendered markdown, truncated, ruleCount). Category headings appear once, in the
/// order the SQL returned; a rule whose block would push the text past the budget stops the
/// render and sets `truncated` (the reference checks the running total before each row).
pub fn render_rules(rows: &[Value]) -> (String, bool, i64) {
    let mut lines: Vec<String> = Vec::new();
    let mut truncated = false;
    let mut chars = 0usize;
    let mut rule_count = 0i64;
    let mut current = String::new();
    for row in rows {
        if chars > RULES_CHAR_BUDGET {
            truncated = true;
            break;
        }
        rule_count += 1;
        let category = row["category"].as_str().unwrap_or("");
        if category != current {
            current = category.to_string();
            lines.push(format!("\n## {}", category_heading(category)));
        }
        let mut block: Vec<String> = vec![format!("### {}", row["title"].as_str().unwrap_or(""))];
        if let Some(applies) = row["applies_to"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            block.push(format!("_الجداول: {applies}_"));
        }
        if let Some(desc) = row["description"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            block.push(desc.to_string());
        }
        if let Some(sql) = row["sql_example"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            block.push(format!("\n```sql\n{}\n```", apply_known_fixes(sql)));
        }
        let joined = block.join("\n");
        chars += joined.len();
        lines.push(joined);
    }
    (lines.join("\n"), truncated, rule_count)
}

// ──────────────────────────────────────────────────────────────────── DbLookup

pub const ARABIC_MONTHS: [&str; 12] = [
    "يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر",
];

/// §34.23: IntakeMonth is an enum in the data (1=يناير, 2=أبريل, 3=يوليو, 4=أكتوبر). The other
/// months have no rows at all, so they map to None - a wrong enum value would return someone
/// else's intake instead of an honest empty result.
pub const INTAKE_MONTH_MAP: [(&str, Option<i64>); 12] = [
    ("يناير", Some(1)),
    ("فبراير", None),
    ("مارس", None),
    ("أبريل", Some(2)),
    ("مايو", None),
    ("يونيو", None),
    ("يوليو", Some(3)),
    ("أغسطس", None),
    ("سبتمبر", None),
    ("أكتوبر", Some(4)),
    ("نوفمبر", None),
    ("ديسمبر", None),
];

/// Month name or number -> month number, Arabic-normalized on both sides so "ابريل" matches
/// "أبريل". `for_intake_month` returns the enum value the intake tables actually store.
pub fn parse_month_value(value: &str, for_intake_month: bool) -> Option<i64> {
    let trimmed = value.trim();
    if !trimmed.is_empty() && trimmed.len() <= 2 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        let n: i64 = trimmed.parse().ok()?;
        return if (1..=12).contains(&n) { Some(n) } else { None };
    }
    let normalized = normalize_arabic_text(trimmed).to_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let index = ARABIC_MONTHS.iter().position(|month| {
        let candidate = normalize_arabic_text(month).to_lowercase();
        candidate == normalized || candidate.contains(&normalized) || normalized.contains(&candidate)
    })?;
    let name = ARABIC_MONTHS[index];
    if for_intake_month {
        INTAKE_MONTH_MAP.iter().find(|(month, _)| *month == name).and_then(|(_, value)| *value)
    } else {
        Some(index as i64 + 1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LookupCandidate {
    pub table: DbDomainTable,
    /// None = the table has no label column (batches: searched by month instead).
    pub label_column: Option<String>,
}

pub fn pk_of(table: &DbDomainTable) -> String {
    table
        .columns
        .iter()
        .find(|c| c.is_primary_key)
        .map(|c| c.name.clone())
        .unwrap_or_else(|| "Id".to_string())
}

/// §34.20: lookup scope comes from the requested entity's key graph, never from a global table
/// list. Searching an id across every table returned "دمياط" (Governorates.Id=1) for an officer
/// question (OfficerStates.Id=1) - the first table that matched the number won. Scope:
/// the entity's own references, its child tables' references, and M:N junction references.
pub fn build_lookup_candidates(tables: &[DbDomainTable], entity_type: &str) -> Vec<LookupCandidate> {
    fn add_refs(targets: &mut Vec<String>, table: &DbDomainTable) {
        for column in &table.columns {
            let Some(r) = &column.references else { continue };
            if r.table.eq_ignore_ascii_case(&table.name) {
                continue;
            }
            let key = format!("{}.{}", r.schema.to_lowercase(), r.table.to_lowercase());
            if !targets.contains(&key) {
                targets.push(key);
            }
        }
    }
    let Some(entity_name) = DB_ENTITY_TABLE_MAP.iter().find(|(k, _)| *k == entity_type).map(|(_, v)| *v) else {
        return vec![];
    };
    let Some(entity) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(entity_name)) else {
        return vec![];
    };
    let by_key: std::collections::HashMap<String, &DbDomainTable> = tables
        .iter()
        .map(|t| (format!("{}.{}", t.schema.to_lowercase(), t.name.to_lowercase()), t))
        .collect();
    let mut targets: Vec<String> = Vec::new();
    // 1) the entity's own references
    add_refs(&mut targets, entity);
    // 2) references of the tables that point at the entity (histories and link tables)
    for table in tables {
        if table.schema == entity.schema && table.name == entity.name {
            continue;
        }
        let points_to_entity = table
            .columns
            .iter()
            .any(|c| c.references.as_ref().map(|r| r.schema == entity.schema && r.table == entity.name).unwrap_or(false));
        if points_to_entity {
            add_refs(&mut targets, table);
        }
    }
    // 3) M:N junctions: every reference of a table that points at the entity
    for table in tables {
        if table.schema == entity.schema && table.name == entity.name {
            continue;
        }
        let refs: Vec<&crate::db_domain::DbColumnRef> = table.columns.iter().filter_map(|c| c.references.as_ref()).collect();
        if !refs.iter().any(|r| r.table == entity.name && r.schema == entity.schema) {
            continue;
        }
        for r in refs {
            let key = format!("{}.{}", r.schema.to_lowercase(), r.table.to_lowercase());
            if !targets.contains(&key) {
                targets.push(key);
            }
        }
    }
    let mut out: Vec<LookupCandidate> = Vec::new();
    for key in targets {
        let Some(table) = by_key.get(&key) else { continue };
        // An entity table is never a reference: translating one entity's name with another's
        // table is misleading (the entity itself is added as the last fallback by the caller).
        if DB_ENTITY_TABLE_MAP.iter().any(|(_, n)| n.eq_ignore_ascii_case(&table.name)) {
            continue;
        }
        out.push(LookupCandidate { table: (*table).clone(), label_column: pick_label_column(table) });
    }
    out
}

/// Direct FK from child -> parent: the first column of `child` that references `parent`.
pub fn find_direct_fk(child: &DbDomainTable, parent: &DbDomainTable) -> Option<(String, String)> {
    for column in &child.columns {
        let Some(r) = &column.references else { continue };
        if r.schema == parent.schema && r.table == parent.name {
            return Some((column.name.clone(), r.column.clone()));
        }
    }
    None
}

/// Id -> display name in one table: @P1 is the id.
pub fn lookup_id_sql(table: &DbDomainTable, label: Option<&str>) -> String {
    let pk = quote_identifier(&pk_of(table));
    let target = qualified_name(&table.schema, &table.name);
    match label {
        Some(label) => format!(
            "SELECT TOP (1) {pk} AS id, {} AS display FROM {target} WHERE {pk} = @P1",
            quote_identifier(label)
        ),
        None => format!("SELECT TOP (1) {pk} AS id, CONVERT(nvarchar(400), {pk}) AS display FROM {target} WHERE {pk} = @P1"),
    }
}

/// Name fragment -> matches in one labelled table. @P1 = limit, @P2 = needle, @P3.. = the
/// normalization replacement pairs (Arabic literals never appear in the SQL text).
pub fn lookup_value_sql(table: &DbDomainTable, label: &str, value: &str, limit: i64) -> (String, Vec<PParam>) {
    let pk = quote_identifier(&pk_of(table));
    let label = quote_identifier(label);
    let (expr, values) = build_tsql_search_key_expression(&label, 3);
    let mut params = vec![PParam::Int(limit.clamp(1, 50)), PParam::Str(format!("%{}%", build_search_key(value)))];
    params.extend(values.into_iter().map(PParam::Str));
    let sql = format!(
        "SELECT TOP (@P1) {pk} AS id, {label} AS display FROM {} WHERE {expr} LIKE @P2 ORDER BY {label}",
        qualified_name(&table.schema, &table.name)
    );
    (sql, params)
}

/// Batches and other label-less tables: search by Arabic month (IntakeMonth is an enum) and show
/// "أبريل 2026" instead of the raw number. The month names are bound parameters (@P3..@P6), not
/// SQL literals - an Arabic literal inside the statement text is mangled by the driver (§34.21).
/// @P1 = limit, @P2 = the enum month.
pub fn lookup_month_sql(table: &DbDomainTable, month_column: &str, year_column: Option<&str>) -> (String, Vec<PParam>) {
    let pk = quote_identifier(&pk_of(table));
    let month = quote_identifier(month_column);
    let month_label = format!(
        "CASE {month} WHEN 1 THEN @P3 WHEN 2 THEN @P4 WHEN 3 THEN @P5 WHEN 4 THEN @P6 \
         ELSE CONVERT(nvarchar(10), {month}) END"
    );
    let display = match year_column {
        Some(year) => format!("{month_label} + N' ' + CONVERT(nvarchar(10), {})", quote_identifier(year)),
        None => month_label,
    };
    let order = match year_column {
        Some(year) => format!("{} DESC", quote_identifier(year)),
        None => format!("{pk} DESC"),
    };
    let sql = format!(
        "SELECT TOP (@P1) {pk} AS id, {display} AS display FROM {} WHERE {month} = @P2 ORDER BY {order}",
        qualified_name(&table.schema, &table.name)
    );
    let labels = ["يناير", "أبريل", "يوليو", "أكتوبر"].into_iter().map(|m| PParam::Str(m.to_string()));
    (sql, labels.collect())
}

// ──────────────────────────────────────────────────────────────────── DbRelation

#[derive(Debug, Clone, PartialEq)]
pub enum RelationPath {
    Direct { path: String, join_columns: Vec<String> },
    /// A via-table path is only offered after `verify` returns a row (§34.23 C1): a junction
    /// whose rows are exclusive (Module=1 XOR Module=2) joins to zero rows forever.
    Via { path: String, verify: String, via_table: String, join_columns: Vec<String> },
}

fn has_column(table: &DbDomainTable, column: &str) -> bool {
    table.columns.iter().any(|c| c.name == column)
}

fn join_selects(from: &DbDomainTable, to: &DbDomainTable, joins: &str) -> (String, String) {
    let base = format!("{} AS a\n{joins}", qualified_name(&from.schema, &from.name));
    let _ = to;
    (format!("SELECT * FROM {base};"), format!("SELECT TOP 1 1 FROM {base};"))
}

/// §34.22: only real directed paths are generated, and every column used is checked against its
/// own table. The "star" shape (from->mid and to->mid on the same dimension) is not a path and
/// would emit a JOIN with the column on the wrong table - invalid SQL that looks ready to run.
/// Candidates are returned in reference order: direct FK, reverse FK, then per via-table
/// (junction first, directed chain second). The caller verifies each Via before using it.
pub fn build_relation_paths(from: &DbDomainTable, to: &DbDomainTable, tables: &[DbDomainTable]) -> Vec<RelationPath> {
    if let Some((from_col, to_pk)) = find_direct_fk(from, to) {
        let joins = format!(
            "JOIN {} AS b ON b.{} = a.{}",
            qualified_name(&to.schema, &to.name),
            quote_identifier(&to_pk),
            quote_identifier(&from_col)
        );
        let (path, _) = join_selects(from, to, &joins);
        return vec![RelationPath::Direct { path, join_columns: vec![from_col, to_pk] }];
    }
    if let Some((from_col, to_pk)) = find_direct_fk(to, from) {
        let joins = format!(
            "JOIN {} AS b ON b.{} = a.{}",
            qualified_name(&to.schema, &to.name),
            quote_identifier(&from_col),
            quote_identifier(&to_pk)
        );
        let (path, _) = join_selects(from, to, &joins);
        return vec![RelationPath::Direct { path, join_columns: vec![from_col, to_pk] }];
    }
    let mut out: Vec<RelationPath> = Vec::new();
    for mid in tables {
        if mid.schema == from.schema && mid.name == from.name {
            continue;
        }
        if mid.schema == to.schema && mid.name == to.name {
            continue;
        }
        let mid_name = qualified_name(&mid.schema, &mid.name);
        // (a) junction: mid -> from and mid -> to
        if let (Some((mf, mfp)), Some((mt, mtp))) = (find_direct_fk(mid, from), find_direct_fk(mid, to)) {
            if has_column(mid, &mf) && has_column(mid, &mt) {
                let joins = format!(
                    "JOIN {mid_name} AS m ON m.{} = a.{}\nJOIN {} AS b ON b.{} = m.{}",
                    quote_identifier(&mf),
                    quote_identifier(&mfp),
                    qualified_name(&to.schema, &to.name),
                    quote_identifier(&mtp),
                    quote_identifier(&mt)
                );
                let (path, verify) = join_selects(from, to, &joins);
                out.push(RelationPath::Via {
                    path,
                    verify,
                    via_table: format!("{}.{}", mid.schema, mid.name),
                    join_columns: vec![mf, mfp, mt, mtp],
                });
            }
        }
        // (b) directed chain: from -> mid -> to
        if let (Some((ff, ffp)), Some((mf, mtp))) = (find_direct_fk(from, mid), find_direct_fk(mid, to)) {
            if has_column(from, &ff) && has_column(mid, &ffp) && has_column(mid, &mf) && has_column(to, &mtp) {
                let joins = format!(
                    "JOIN {mid_name} AS m ON a.{} = m.{}\nJOIN {} AS b ON m.{} = b.{}",
                    quote_identifier(&ff),
                    quote_identifier(&ffp),
                    qualified_name(&to.schema, &to.name),
                    quote_identifier(&mf),
                    quote_identifier(&mtp)
                );
                let (path, verify) = join_selects(from, to, &joins);
                out.push(RelationPath::Via {
                    path,
                    verify,
                    via_table: format!("{}.{}", mid.schema, mid.name),
                    join_columns: vec![ff, ffp, mf, mtp],
                });
            }
        }
    }
    out
}

// ──────────────────────────────────────────────────────────────────── DbStatus

/// §34.20.12: one call answers "what is the status of these people today?".
pub const MAX_STATUSES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StatusKind {
    /// Recruits / center force: open period, end-date-as-return. "موجود" = no history row.
    Period,
    /// Police / officers: daily point-in-time records.
    Point,
}

pub fn status_kind(entity_type: &str) -> StatusKind {
    match entity_type {
        "police" | "officer" => StatusKind::Point,
        _ => StatusKind::Period,
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StatusColumns {
    pub pk: String,
    pub display: String,
    pub state: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub date: Option<String>,
    pub expected_end: Option<String>,
}

fn column_matching(table: &DbDomainTable, pattern: &dyn Fn(&str) -> bool) -> Option<String> {
    table.columns.iter().find(|c| pattern(&c.name.to_lowercase())).map(|c| c.name.clone())
}

/// The state column is not always called `State`: OfficerStateHistories uses `OfficerStateId`
/// (FK -> OfficerStates). A `/^state$/` test returned "0 entities" for officers in the field.
fn state_column(table: &DbDomainTable) -> Option<String> {
    column_matching(table, &|n| n == "state")
        .or_else(|| table.columns.iter().find(|c| c.references.as_ref().map(|r| r.table.to_lowercase().ends_with("states")).unwrap_or(false)).map(|c| c.name.clone()))
}

/// `None` kind = the entity table itself (pk + display only).
pub fn resolve_status_columns(table: &DbDomainTable, kind: Option<StatusKind>) -> Option<StatusColumns> {
    let pk = table.columns.iter().find(|c| c.is_primary_key).map(|c| c.name.clone())?;
    let display = column_matching(table, &|n| n == "name" || n == "fullname" || n == "full_name").unwrap_or_else(|| pk.clone());
    let Some(kind) = kind else {
        return Some(StatusColumns { pk, display, ..Default::default() });
    };
    let state = state_column(table)?;
    match kind {
        StatusKind::Period => {
            let start = column_matching(table, &|n| n == "startdate")?;
            Some(StatusColumns {
                pk,
                display,
                state: Some(state),
                start: Some(start),
                end: column_matching(table, &|n| n == "enddate"),
                date: None,
                expected_end: column_matching(table, &|n| n == "expectedenddate"),
            })
        }
        StatusKind::Point => {
            let date = column_matching(table, &|n| n == "statedate")?;
            Some(StatusColumns { pk, display, state: Some(state), start: None, end: None, date: Some(date), expected_end: None })
        }
    }
}

/// The history table of an entity: period tables carry EndDate, point tables carry StateDate.
pub fn find_history_table<'a>(tables: &'a [DbDomainTable], entity: &DbDomainTable, kind: StatusKind) -> Option<&'a DbDomainTable> {
    let candidates: Vec<&DbDomainTable> = tables
        .iter()
        .filter(|t| !(t.schema == entity.schema && t.name == entity.name))
        .filter(|t| t.columns.iter().any(|c| c.references.as_ref().map(|r| r.table == entity.name).unwrap_or(false)))
        .filter(|t| match kind {
            StatusKind::Period => t.columns.iter().any(|c| c.name.eq_ignore_ascii_case("EndDate")),
            StatusKind::Point => t.columns.iter().any(|c| c.name.eq_ignore_ascii_case("StateDate")),
        })
        .collect();
    candidates
        .iter()
        .find(|t| state_column(t).is_some())
        .copied()
        .or_else(|| candidates.first().copied())
}

/// Duration columns on the entity itself (TemporaryForces / CenterMainForceRecruits have no
/// history table at all).
pub fn resolve_entity_period(entity: &DbDomainTable) -> Option<(String, Option<String>)> {
    let start = column_matching(entity, &|n| n == "startdate")?;
    Some((start, column_matching(entity, &|n| n == "enddate")))
}

/// §34.24: future reports let an open period run to ExpectedEndDate; otherwise the period is
/// active while `start <= D < end`.
pub fn status_condition(kind: StatusKind, cols: &StatusColumns, covers_expected_end: bool) -> String {
    match kind {
        StatusKind::Period => {
            let start = quote_identifier(cols.start.as_deref().unwrap_or("StartDate"));
            let end = quote_identifier(cols.end.as_deref().unwrap_or("EndDate"));
            if covers_expected_end {
                if let Some(expected) = cols.expected_end.as_deref() {
                    let expected = quote_identifier(expected);
                    return format!("({start} <= @P1) AND (@P1 < {end} OR ({end} IS NULL AND ({expected} IS NULL OR @P1 < {expected})))");
                }
            }
            format!("({start} <= @P1) AND ({end} IS NULL OR @P1 < {end})")
        }
        StatusKind::Point => format!("CAST({} AS date) <= @P1", quote_identifier(cols.date.as_deref().unwrap_or("StateDate"))),
    }
}

/// `yyyy-mm-dd` from a serialized cell (our date columns arrive as strings).
pub fn iso_day(value: &Value) -> Option<String> {
    let s = value.as_str()?;
    if s.len() >= 10 {
        Some(s[..10].to_string())
    } else {
        None
    }
}

// ──────────────────────────────────────────────────────────────────── service methods

impl DbProfileService {
    /// Meta.BusinessRules rendered for the model. The 60KB budget and a capped read both set
    /// `truncated`, so the tool header never claims a complete rule set it did not get.
    pub fn read_rules(&self) -> Result<Value, (String, String)> {
        let started = Instant::now();
        let v = self.meta_query(RULES_SQL)?;
        let rows = v["rows"].as_array().cloned().unwrap_or_default();
        let (rules, budget_truncated, rule_count) = render_rules(&rows);
        let truncated = budget_truncated || v["truncated"] == true;
        Ok(json!({
            "rules": rules,
            "truncated": truncated,
            "ruleCount": rule_count,
            "elapsedMs": started.elapsed().as_millis() as u64,
        }))
    }

    /// Id <-> reference name inside the entity's key-graph scope.
    pub fn lookup_entities(&self, entity_type: &str, id: Option<i64>, value: Option<&str>, limit: Option<i64>) -> Result<Value, (String, String)> {
        let started = Instant::now();
        if !DB_ENTITY_TABLE_MAP.iter().any(|(k, _)| *k == entity_type) {
            return Err(("query_failed".into(), format!("unknown entityType \"{entity_type}\"")));
        }
        let needle_text = value.map(str::trim).unwrap_or("");
        if id.is_none() && needle_text.is_empty() {
            return Err(("query_failed".into(), "either id or value is required for lookup".into()));
        }
        let (tables, _) = self.domain_catalog()?;
        let mut candidates = build_lookup_candidates(&tables, entity_type);
        // §34.21: the entity's own table is the LAST fallback. An officer id=1 stays
        // OfficerStates (a state translation) and is not hijacked by the officer row.
        let entity_name = DB_ENTITY_TABLE_MAP.iter().find(|(k, _)| *k == entity_type).map(|(_, v)| *v).unwrap_or("");
        if let Some(table) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(entity_name)) {
            candidates.push(LookupCandidate { table: table.clone(), label_column: pick_label_column(table) });
        }
        if candidates.is_empty() {
            return Ok(json!({"matches": [], "searchedTable": Value::Null, "truncated": false, "elapsedMs": started.elapsed().as_millis() as u64}));
        }
        let limit = limit.unwrap_or(20).clamp(1, 50);
        let dictionary = self.dictionary();
        let mut matches: Vec<Value> = Vec::new();
        let mut truncated = false;
        let mut searched_table: Option<String> = None;
        if let Some(id) = id {
            for candidate in &candidates {
                let sql = lookup_id_sql(&candidate.table, candidate.label_column.as_deref());
                // A table with a different shape is skipped, not fatal (reference behaviour).
                let Ok(v) = self.pquery(&sql, vec![PParam::Int(id)]) else { continue };
                let Some(row) = v["rows"].as_array().and_then(|r| r.first()).cloned() else { continue };
                let table = qualified_name(&candidate.table.schema, &candidate.table.name);
                searched_table = Some(table.clone());
                matches.push(json!({"id": row["id"], "display": row["display"], "table": table}));
                break;
            }
        } else {
            for candidate in &candidates {
                if matches.len() >= limit as usize {
                    truncated = true;
                    break;
                }
                let remaining = limit - matches.len() as i64;
                let table_name = qualified_name(&candidate.table.schema, &candidate.table.name);
                let Some(label) = candidate.label_column.clone() else {
                    if let Some(hit) = self.lookup_unlabelled(candidate, needle_text, remaining, dictionary.as_ref()) {
                        for row in hit {
                            if matches.len() >= limit as usize {
                                truncated = true;
                                break;
                            }
                            searched_table = Some(table_name.clone());
                            matches.push(row);
                        }
                    }
                    continue;
                };
                let (sql, params) = lookup_value_sql(&candidate.table, &label, needle_text, remaining);
                let Ok(v) = self.pquery(&sql, params) else { continue };
                for row in v["rows"].as_array().cloned().unwrap_or_default() {
                    if matches.len() >= limit as usize {
                        truncated = true;
                        break;
                    }
                    searched_table = Some(table_name.clone());
                    matches.push(json!({"id": row["id"], "display": row["display"], "table": table_name}));
                }
            }
        }
        Ok(json!({
            "matches": matches,
            "searchedTable": searched_table,
            "truncated": truncated,
            "elapsedMs": started.elapsed().as_millis() as u64,
        }))
    }

    /// §34.21/§34.24: a table without a label column (intake batches) is searched by Arabic month
    /// or by the dictionary's text alias for its enum column. Returns the rows it found, or None
    /// when the table has no searchable text form at all.
    fn lookup_unlabelled(
        &self,
        candidate: &LookupCandidate,
        needle: &str,
        limit: i64,
        dictionary: Option<&crate::db_meta::DbTranslationContext>,
    ) -> Option<Vec<Value>> {
        let table = &candidate.table;
        let pk = quote_identifier(&pk_of(table));
        let target = qualified_name(&table.schema, &table.name);
        // Batches: IntakeMonth is an enum (1/2/3/4) - search by the month name.
        if let Some(month_column) = table.columns.iter().find(|c| c.name.eq_ignore_ascii_case("IntakeMonth")).map(|c| c.name.clone()) {
            if let Some(month) = parse_month_value(needle, true) {
                let year = table.columns.iter().find(|c| c.name.eq_ignore_ascii_case("IntakeYear")).map(|c| c.name.clone());
                let (sql, mut params) = lookup_month_sql(table, &month_column, year.as_deref());
                params.insert(0, PParam::Int(limit));
                params.insert(1, PParam::Int(month));
                let v = self.pquery(&sql, params).ok()?;
                return Some(v["rows"].as_array().cloned().unwrap_or_default());
            }
        }
        // Text-stored enums: match the dictionary alias, then query by the stored key.
        let enum_column = table
            .columns
            .iter()
            .find(|c| c.references.as_ref().map(|r| r.table.to_lowercase().ends_with("states")).unwrap_or(false))
            .map(|c| c.name.clone())?;
        let dictionary = dictionary?;
        let key = crate::db_meta::column_key(&crate::db_meta::table_key(&table.schema, &table.name), &enum_column);
        let enum_name = dictionary.column_enum_map.get(&key)?;
        let members = dictionary.enum_text_members.get(enum_name)?;
        let wanted = build_search_key(needle);
        if wanted.is_empty() {
            return None;
        }
        let stored = members.iter().find(|(text, _)| {
            let candidate_key = build_search_key(text);
            !candidate_key.is_empty() && (candidate_key.contains(&wanted) || wanted.contains(&candidate_key))
        })?;
        let sql = format!(
            "SELECT TOP (@P1) {pk} AS id, CONVERT(nvarchar(400), {pk}) AS display FROM {target} WHERE {} = @P2 ORDER BY {pk} DESC",
            quote_identifier(&enum_column)
        );
        let v = self.pquery(&sql, vec![PParam::Int(limit), PParam::Str(stored.0.clone())]).ok()?;
        Some(v["rows"].as_array().cloned().unwrap_or_default())
    }
}

impl DbProfileService {
    /// Ready JOIN path between two tables from the real FK graph. A via-table candidate is only
    /// offered after a TOP 1 probe returns a row (§34.23 C1).
    pub fn read_relation(&self, from_table: &str, to_table: &str) -> Result<Value, (String, String)> {
        let started = Instant::now();
        let normalize = |n: &str| n.trim().to_lowercase().rsplit('.').next().unwrap_or("").to_string();
        let (from_name, to_name) = (normalize(from_table), normalize(to_table));
        let (tables, _) = self.domain_catalog()?;
        if tables.is_empty() {
            return Err(("domain_not_configured".into(), "no tables with a detectable key graph".into()));
        }
        let find = |name: &str| {
            tables.iter().find(|t| {
                t.name.to_lowercase() == name || format!("{}.{}", t.schema, t.name).to_lowercase() == name
            })
        };
        let (Some(from), Some(to)) = (find(&from_name), find(&to_name)) else {
            let known = tables.iter().take(25).map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ");
            let more = if tables.len() > 25 { ", …" } else { "" };
            return Err(("query_failed".into(), format!("relation: unknown table (known: {known}{more})")));
        };
        if from.schema == to.schema && from.name == to.name {
            return Err(("query_failed".into(), "relation: fromTable and toTable are the same".into()));
        }
        for candidate in build_relation_paths(from, to, &tables) {
            match candidate {
                RelationPath::Direct { path, join_columns } => {
                    return Ok(json!({
                        "path": path,
                        "viaTable": Value::Null,
                        "joinColumns": join_columns,
                        "elapsedMs": started.elapsed().as_millis() as u64,
                    }));
                }
                RelationPath::Via { path, verify, via_table, join_columns } => {
                    // A junction whose rows are exclusive joins to zero rows forever - probe first.
                    let Ok(v) = self.pquery(&verify, vec![]) else { continue };
                    if v["rows"].as_array().map(|r| r.is_empty()).unwrap_or(true) {
                        continue;
                    }
                    return Ok(json!({
                        "path": path,
                        "viaTable": via_table,
                        "joinColumns": join_columns,
                        "elapsedMs": started.elapsed().as_millis() as u64,
                    }));
                }
            }
        }
        Err(("query_failed".into(), format!("relation: no FK path between {} and {}", from.name, to.name)))
    }

    /// §34.20.12: status of many entities in one call. Periods (recruits/center force) and daily
    /// points (police/officers) are different philosophies and are encoded once here, so the model
    /// never hand-writes "start <= D and (end is null or D < end)" again.
    pub fn read_entity_statuses(&self, entity_type: Option<&str>, entity_ids: Option<&[i64]>) -> Result<Value, (String, String)> {
        let started = Instant::now();
        let report_date = crate::db_profile::iso_now()[..10].to_string();
        let (tables, _) = self.domain_catalog()?;
        let entity_type = entity_type.unwrap_or("recruit");
        let Some(entity_name) = DB_ENTITY_TABLE_MAP.iter().find(|(k, _)| *k == entity_type).map(|(_, v)| *v) else {
            return Err(("query_failed".into(), format!("unknown entityType \"{entity_type}\"")));
        };
        let Some(entity) = tables.iter().find(|t| t.name.eq_ignore_ascii_case(entity_name)) else {
            return Err(("query_failed".into(), format!("entity table {entity_name} not found")));
        };
        let kind = status_kind(entity_type);
        let ids: Vec<i64> = entity_ids.unwrap_or(&[]).iter().copied().take(MAX_STATUSES).collect();
        let history = find_history_table(&tables, entity, kind);
        let history_columns = history.and_then(|h| resolve_status_columns(h, Some(kind)));
        let entity_period = if history_columns.is_some() { None } else { resolve_entity_period(entity) };
        let Some(entity_columns) = resolve_status_columns(entity, None) else {
            return Err(("query_failed".into(), format!("cannot resolve columns for {entity_name}")));
        };
        let dictionary = self.dictionary();
        // §34.21: the entity's own state FK (Officers.CurrentStateId) is the last known state for
        // an officer with no record on the report date.
        let entity_state_fk = entity
            .columns
            .iter()
            .find(|c| c.references.as_ref().map(|r| r.table.to_lowercase().ends_with("states")).unwrap_or(false))
            .cloned();
        let entity_state_table = entity_state_fk
            .as_ref()
            .and_then(|c| c.references.as_ref())
            .and_then(|r| tables.iter().find(|t| t.schema == r.schema && t.name == r.table));
        let state_label = entity_state_table.and_then(pick_label_column);

        let mut params: Vec<PParam> = Vec::new();
        let mut where_parts: Vec<String> = Vec::new();
        if !ids.is_empty() {
            let mut holders: Vec<String> = Vec::new();
            for id in &ids {
                params.push(PParam::Int(*id));
                holders.push(format!("@P{}", params.len()));
            }
            where_parts.push(format!("{} IN ({})", quote_identifier(&entity_columns.pk), holders.join(", ")));
        }
        if let Some(departure) = entity
            .columns
            .iter()
            .find(|c| c.name.to_lowercase().contains("departure") && c.references.is_some())
        {
            where_parts.push(format!("{} IS NULL", quote_identifier(&departure.name)));
        }
        let mut selects = vec![
            format!("{} AS entity_id", quote_identifier(&entity_columns.pk)),
            format!("{} AS display", quote_identifier(&entity_columns.display)),
        ];
        if let Some(fk) = &entity_state_fk {
            selects.push(format!("{} AS state_id", quote_identifier(&fk.name)));
        }
        if let Some((start, end)) = &entity_period {
            selects.push(format!("{} AS start_date", quote_identifier(start)));
            if let Some(end) = end {
                selects.push(format!("{} AS end_date", quote_identifier(end)));
            }
        }
        let where_sql = if where_parts.is_empty() { String::new() } else { format!("WHERE {}", where_parts.join(" AND ")) };
        let entity_sql = format!(
            "SELECT {} FROM {} {where_sql} ORDER BY {}",
            selects.join(", "),
            qualified_name(&entity.schema, &entity.name),
            quote_identifier(&entity_columns.display)
        );
        let raw = self.pquery(&entity_sql, params)?;
        let all_entities = raw["rows"].as_array().cloned().unwrap_or_default();
        let truncated = all_entities.len() > MAX_STATUSES;
        let entities: Vec<Value> = all_entities.into_iter().take(MAX_STATUSES).collect();
        if entities.is_empty() {
            return Ok(json!({
                "date": report_date,
                "rows": [],
                "truncated": truncated,
                "elapsedMs": started.elapsed().as_millis() as u64,
            }));
        }

        // State names for the entity's own state FK, one query for all rows.
        let mut entity_state_names: std::collections::HashMap<i64, String> = Default::default();
        if let (Some(state_table), Some(label)) = (entity_state_table, state_label.as_deref()) {
            let state_ids: Vec<i64> = entities
                .iter()
                .filter_map(|e| e["state_id"].as_i64())
                .filter(|n| *n > 0)
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .take(MAX_STATUSES)
                .collect();
            if !state_ids.is_empty() {
                let state_pk = quote_identifier(&pk_of(state_table));
                let mut state_params: Vec<PParam> = Vec::new();
                let holders: Vec<String> = state_ids
                    .iter()
                    .map(|id| {
                        state_params.push(PParam::Int(*id));
                        format!("@P{}", state_params.len())
                    })
                    .collect();
                let sql = format!(
                    "SELECT {state_pk} AS id, {} AS label FROM {} WHERE {state_pk} IN ({})",
                    quote_identifier(label),
                    qualified_name(&state_table.schema, &state_table.name),
                    holders.join(", ")
                );
                if let Ok(v) = self.pquery(&sql, state_params) {
                    for row in v["rows"].as_array().cloned().unwrap_or_default() {
                        if let Some(id) = row["id"].as_i64() {
                            entity_state_names.insert(id, row["label"].as_str().unwrap_or("").to_string());
                        }
                    }
                }
            }
        }

        let mut rows: Vec<Value> = Vec::new();
        if let (Some(history), Some(columns)) = (history, history_columns.as_ref()) {
            let fk = history
                .columns
                .iter()
                .find(|c| c.references.as_ref().map(|r| r.table == entity.name).unwrap_or(false))
                .map(|c| c.name.clone());
            if let Some(fk) = fk {
                let since_column = match kind {
                    StatusKind::Period => columns.start.clone().unwrap_or_default(),
                    StatusKind::Point => columns.date.clone().unwrap_or_default(),
                };
                let mut status_params: Vec<PParam> = vec![PParam::Str(report_date.clone())];
                let mut holders: Vec<String> = Vec::new();
                for e in &entities {
                    status_params.push(PParam::Int(e["entity_id"].as_i64().unwrap_or(0)));
                    holders.push(format!("@P{}", status_params.len()));
                }
                let fk_quoted = quote_identifier(&fk);
                let since_quoted = quote_identifier(&since_column);
                let end_select = columns
                    .end
                    .as_deref()
                    .map(|e| format!("{} AS end_date, ", quote_identifier(e)))
                    .unwrap_or_default();
                let condition = status_condition(kind, columns, false);
                let sql = format!(
                    "SELECT {fk_quoted} AS entity_id, {} AS state_value, {since_quoted} AS since, \
                     {end_select}ROW_NUMBER() OVER (PARTITION BY {fk_quoted} ORDER BY {since_quoted} DESC) AS rn \
                     FROM {} WHERE {fk_quoted} IN ({}) AND {condition}",
                    quote_identifier(columns.state.as_deref().unwrap_or("State")),
                    qualified_name(&history.schema, &history.name),
                    holders.join(", ")
                );
                let mut status_map: std::collections::HashMap<i64, (Value, Option<String>, Option<String>)> = Default::default();
                if let Ok(v) = self.pquery(&sql, status_params) {
                    for row in v["rows"].as_array().cloned().unwrap_or_default() {
                        if row["rn"].as_i64() != Some(1) {
                            continue;
                        }
                        if let Some(id) = row["entity_id"].as_i64() {
                            status_map.insert(id, (row["state_value"].clone(), iso_day(&row["since"]), iso_day(&row["end_date"])));
                        }
                    }
                }
                // A state column that is an FK to a *States table has no dictionary entry - the
                // reference table is the label source.
                let history_state_fk = history
                    .columns
                    .iter()
                    .find(|c| {
                        Some(&c.name) == columns.state.as_ref()
                            && c.references.as_ref().map(|r| r.table.to_lowercase().ends_with("states")).unwrap_or(false)
                    })
                    .cloned();
                let mut history_state_names: std::collections::HashMap<i64, String> = Default::default();
                if let Some(r) = history_state_fk.as_ref().and_then(|c| c.references.as_ref()) {
                    if let Some(states_table) = tables.iter().find(|t| t.schema == r.schema && t.name == r.table) {
                        if let Some(label) = pick_label_column(states_table) {
                            let state_ids: Vec<i64> = status_map
                                .values()
                                .filter_map(|(state, _, _)| state.as_i64())
                                .filter(|n| *n > 0)
                                .collect::<std::collections::BTreeSet<_>>()
                                .into_iter()
                                .collect();
                            if !state_ids.is_empty() {
                                let state_pk = quote_identifier(&pk_of(states_table));
                                let mut state_params: Vec<PParam> = Vec::new();
                                let holders: Vec<String> = state_ids
                                    .iter()
                                    .map(|id| {
                                        state_params.push(PParam::Int(*id));
                                        format!("@P{}", state_params.len())
                                    })
                                    .collect();
                                let sql = format!(
                                    "SELECT {state_pk} AS id, {} AS label FROM {} WHERE {state_pk} IN ({})",
                                    quote_identifier(&label),
                                    qualified_name(&states_table.schema, &states_table.name),
                                    holders.join(", ")
                                );
                                if let Ok(v) = self.pquery(&sql, state_params) {
                                    for row in v["rows"].as_array().cloned().unwrap_or_default() {
                                        if let Some(id) = row["id"].as_i64() {
                                            history_state_names.insert(id, row["label"].as_str().unwrap_or("").to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let history_key = crate::db_meta::table_key(&history.schema, &history.name);
                let state_column = columns.state.as_deref().unwrap_or("State");
                for e in &entities {
                    let entity_id = e["entity_id"].as_i64().unwrap_or(0);
                    let display = display_text(&e["display"]);
                    if let Some((state, since, end_date)) = status_map.get(&entity_id) {
                        let via_fk = state.as_i64().and_then(|n| history_state_names.get(&n).cloned());
                        let translated = dictionary
                            .as_ref()
                            .and_then(|ctx| translate_enum_for_column(ctx, &history_key, state_column, state));
                        let status = via_fk
                            .or(translated)
                            .unwrap_or_else(|| if state.is_null() { "—".to_string() } else { display_text(state) });
                        rows.push(json!({
                            "entityType": entity_type,
                            "entityId": entity_id,
                            "display": display,
                            "status": status,
                            "since": since,
                            "endDate": end_date,
                        }));
                        continue;
                    }
                    // Point-in-time with no record on the report date: the entity's last known
                    // state is better than an empty dash, and it is labelled as such by `since`.
                    if let Some(name) = e["state_id"].as_i64().and_then(|n| entity_state_names.get(&n).cloned()) {
                        rows.push(json!({
                            "entityType": entity_type,
                            "entityId": entity_id,
                            "display": display,
                            "status": name,
                            "since": Value::Null,
                            "endDate": Value::Null,
                        }));
                        continue;
                    }
                    // Nothing at all: "موجود" for a period entity (the row IS the presence), an
                    // honest dash for a daily point with no record.
                    rows.push(json!({
                        "entityType": entity_type,
                        "entityId": entity_id,
                        "display": display,
                        "status": if kind == StatusKind::Period { "موجود" } else { "—" },
                        "since": Value::Null,
                        "endDate": Value::Null,
                    }));
                }
            }
        } else if let Some((start_column, end_column)) = &entity_period {
            let _ = start_column;
            let _ = end_column;
            for e in &entities {
                let start = iso_day(&e["start_date"]);
                let end = iso_day(&e["end_date"]);
                let status = match &start {
                    None => "—".to_string(),
                    Some(start) if start > &report_date => "لم يبدأ".to_string(),
                    Some(_) if end.as_ref().map(|end| &report_date >= end).unwrap_or(false) => "منتهي".to_string(),
                    Some(_) => "ساري".to_string(),
                };
                // TemporaryForces: finished tours drop out of the report entirely.
                if entity_type == "temporary" && status == "منتهي" {
                    continue;
                }
                rows.push(json!({
                    "entityType": entity_type,
                    "entityId": e["entity_id"],
                    "display": display_text(&e["display"]),
                    "status": status,
                    "since": start,
                    "endDate": end,
                }));
            }
        } else {
            for e in &entities {
                rows.push(json!({
                    "entityType": entity_type,
                    "entityId": e["entity_id"],
                    "display": display_text(&e["display"]),
                    "status": "—",
                    "since": Value::Null,
                    "endDate": Value::Null,
                }));
            }
        }
        Ok(json!({
            "date": report_date,
            "rows": rows,
            "truncated": truncated,
            "elapsedMs": started.elapsed().as_millis() as u64,
        }))
    }
}

fn display_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db_domain::{DbColumnRef, DbDomainColumn};

    fn col(name: &str, pk: bool, refs: Option<(&str, &str, &str)>, ty: &str) -> DbDomainColumn {
        DbDomainColumn {
            name: name.into(),
            data_type: ty.into(),
            max_length: None,
            is_nullable: true,
            is_primary_key: pk,
            references: refs.map(|(s, t, c)| DbColumnRef { schema: s.into(), table: t.into(), column: c.into() }),
        }
    }

    fn table(name: &str, columns: Vec<DbDomainColumn>) -> DbDomainTable {
        DbDomainTable { schema: "dbo".into(), name: name.into(), columns, approx_rows: 10, inbound_refs: 0 }
    }

    #[test]
    fn rules_render_with_arabic_headings_and_the_gq3_fix() {
        let rows = vec![
            json!({"category":"Readme","title":"اقرأ أولاً","description":"نظرة عامة","sql_example":null,"applies_to":null,"sort_order":1}),
            json!({"category":"GoldenQuery","title":"GQ3 حالات القوة المركزية","description":"آخر حالة","sql_example":"SELECT * FROM CenterMainForceRecruitStateHistories h WHERE h.RecruitId = 5","applies_to":"CenterMainForceRecruitStateHistories","sort_order":3}),
        ];
        let (text, truncated, count) = render_rules(&rows);
        assert!(!truncated);
        assert_eq!(count, 2);
        assert!(text.contains("## قراءة أولاً"), "{text}");
        assert!(text.contains("## استعلامات جاهزة (Golden Queries)"), "{text}");
        assert!(text.contains("_الجداول: CenterMainForceRecruitStateHistories_"), "{text}");
        assert!(text.contains("h.CenterMainForceRecruitId = 5"), "GQ3 column fix applied: {text}");
        assert!(!text.contains("h.RecruitId ="), "the broken column must not survive: {text}");
        assert!(text.contains("```sql"), "a golden query is a runnable fence: {text}");
    }

    #[test]
    fn rules_over_the_budget_are_declared_not_silently_cut() {
        let big = "x".repeat(RULES_CHAR_BUDGET + 10);
        let rows = vec![
            json!({"category":"BusinessRule","title":"a","description":big,"sql_example":null,"applies_to":null}),
            json!({"category":"BusinessRule","title":"b","description":"second","sql_example":null,"applies_to":null}),
        ];
        let (text, truncated, count) = render_rules(&rows);
        assert!(truncated, "the caller must be able to say the rule set is incomplete");
        assert_eq!(count, 1, "the row that would overflow is not counted as read");
        assert!(!text.contains("### b"), "{text}");
    }

    #[test]
    fn month_names_parse_including_spelling_variants() {
        assert_eq!(parse_month_value("أبريل", false), Some(4));
        assert_eq!(parse_month_value("ابريل", false), Some(4));
        assert_eq!(parse_month_value("7", false), Some(7));
        assert_eq!(parse_month_value("13", false), None);
        assert_eq!(parse_month_value("شهر", false), None);
        // IntakeMonth is an enum with only four populated values
        assert_eq!(parse_month_value("يناير", true), Some(1));
        assert_eq!(parse_month_value("أبريل", true), Some(2));
        assert_eq!(parse_month_value("فبراير", true), None);
    }

    #[test]
    fn lookup_scope_comes_from_the_entity_key_graph() {
        let officers = table("Officers", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar"), col("CurrentStateId", false, Some(("dbo", "OfficerStates", "Id")), "int")]);
        let officer_states = table("OfficerStates", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let officer_history = table("OfficerStateHistories", vec![col("Id", true, None, "int"), col("OfficerId", false, Some(("dbo", "Officers", "Id")), "int"), col("OfficerStateId", false, Some(("dbo", "OfficerStates", "Id")), "int")]);
        let recruits = table("NewRecruits", vec![col("Id", true, None, "int"), col("GovernorateId", false, Some(("dbo", "Governorates", "Id")), "int")]);
        let governorates = table("Governorates", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let tables = vec![officers, officer_states, officer_history, recruits, governorates];
        let candidates = build_lookup_candidates(&tables, "officer");
        let names: Vec<&str> = candidates.iter().map(|c| c.table.name.as_str()).collect();
        assert!(names.contains(&"OfficerStates"), "an officer's state table is in scope: {names:?}");
        assert!(!names.contains(&"Governorates"), "another entity's reference is out of scope: {names:?}");
        assert!(!names.contains(&"Officers"), "the entity table itself is never a lookup candidate: {names:?}");
    }

    #[test]
    fn lookup_value_sql_binds_arabic_and_never_inlines_it() {
        let gov = table("Governorates", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let (sql, params) = lookup_value_sql(&gov, "Name", "دمياط", 5);
        assert!(sql.contains("TOP (@P1)") && sql.contains("LIKE @P2"), "{sql}");
        assert!(!sql.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)), "no Arabic literal in the statement: {sql}");
        assert_eq!(params[0], PParam::Int(5));
        assert_eq!(params[1], PParam::Str("%دمياط%".into()));
        assert!(params.len() > 2, "the normalization replacement pairs are bound too");
    }

    #[test]
    fn relation_prefers_a_direct_fk_and_reports_its_columns() {
        let recruits = table("NewRecruits", vec![col("Id", true, None, "int"), col("GovernorateId", false, Some(("dbo", "Governorates", "Id")), "int")]);
        let govs = table("Governorates", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let tables = vec![recruits.clone(), govs.clone()];
        let paths = build_relation_paths(&recruits, &govs, &tables);
        match paths.first() {
            Some(RelationPath::Direct { path, join_columns }) => {
                assert!(path.contains("JOIN [dbo].[Governorates] AS b ON b.[Id] = a.[GovernorateId]"), "{path}");
                assert_eq!(join_columns, &vec!["GovernorateId".to_string(), "Id".to_string()]);
            }
            other => panic!("expected a direct FK path, got {other:?}"),
        }
    }

    #[test]
    fn relation_rejects_the_star_shape_and_offers_a_verified_junction() {
        // AcademicQualifications is a shared dimension: from -> mid and to -> mid is NOT a path.
        let a = table("Recruits", vec![col("Id", true, None, "int"), col("QualificationId", false, Some(("dbo", "AcademicQualifications", "Id")), "int")]);
        let b = table("Officers", vec![col("Id", true, None, "int"), col("QualificationId", false, Some(("dbo", "AcademicQualifications", "Id")), "int")]);
        let shared = table("AcademicQualifications", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let paths = build_relation_paths(&a, &b, &[a.clone(), b.clone(), shared]);
        assert!(paths.is_empty(), "a shared dimension is not a path between the two: {paths:?}");

        // A real junction: mid -> both sides, with the FK columns present on mid.
        let recruits = table("NewRecruits", vec![col("Id", true, None, "int")]);
        let units = table("Units", vec![col("Id", true, None, "int")]);
        let link = table("RecruitUnits", vec![
            col("Id", true, None, "int"),
            col("RecruitId", false, Some(("dbo", "NewRecruits", "Id")), "int"),
            col("UnitId", false, Some(("dbo", "Units", "Id")), "int"),
        ]);
        let paths = build_relation_paths(&recruits, &units, &[recruits.clone(), units.clone(), link]);
        let via = paths.iter().find_map(|p| match p {
            RelationPath::Via { path, verify, via_table, .. } => Some((path.clone(), verify.clone(), via_table.clone())),
            _ => None,
        });
        let (path, verify, via_table) = via.expect("a junction path is offered");
        assert_eq!(via_table, "dbo.RecruitUnits");
        assert!(verify.starts_with("SELECT TOP 1 1 FROM"), "a via path is probed before it is offered: {verify}");
        assert!(path.contains("m.[RecruitId] = a.[Id]") && path.contains("b.[Id] = m.[UnitId]"), "{path}");
    }

    #[test]
    fn status_columns_fall_back_to_the_states_fk() {
        // OfficerStateHistories has OfficerStateId, not State - a /^state$/ test returned zero.
        let history = table("OfficerStateHistories", vec![
            col("Id", true, None, "int"),
            col("OfficerId", false, Some(("dbo", "Officers", "Id")), "int"),
            col("OfficerStateId", false, Some(("dbo", "OfficerStates", "Id")), "int"),
            col("StateDate", false, None, "date"),
        ]);
        let columns = resolve_status_columns(&history, Some(StatusKind::Point)).expect("columns resolve through the FK");
        assert_eq!(columns.state.as_deref(), Some("OfficerStateId"));
        assert_eq!(columns.date.as_deref(), Some("StateDate"));
        assert!(status_condition(StatusKind::Point, &columns, false).contains("CAST([StateDate] AS date) <= @P1"));
    }

    #[test]
    fn period_condition_covers_the_open_row_and_the_expected_end() {
        let history = table("RecruitStateHistories", vec![
            col("Id", true, None, "int"),
            col("RecruitId", false, Some(("dbo", "NewRecruits", "Id")), "int"),
            col("State", false, None, "int"),
            col("StartDate", false, None, "date"),
            col("EndDate", false, None, "date"),
            col("ExpectedEndDate", false, None, "date"),
        ]);
        let columns = resolve_status_columns(&history, Some(StatusKind::Period)).expect("period columns");
        let plain = status_condition(StatusKind::Period, &columns, false);
        assert!(plain.contains("[StartDate] <= @P1") && plain.contains("[EndDate] IS NULL"), "{plain}");
        assert!(!plain.contains("ExpectedEndDate"), "{plain}");
        let future = status_condition(StatusKind::Period, &columns, true);
        assert!(future.contains("ExpectedEndDate"), "a future report lets an open row run to its expected end: {future}");
    }

    #[test]
    fn history_table_pick_respects_the_entity_relationship() {
        let recruits = table("NewRecruits", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let histories = table("RecruitStateHistories", vec![
            col("Id", true, None, "int"),
            col("RecruitId", false, Some(("dbo", "NewRecruits", "Id")), "int"),
            col("State", false, None, "int"),
            col("StartDate", false, None, "date"),
            col("EndDate", false, None, "date"),
        ]);
        let unrelated = table("Governorates", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar")]);
        let tables = vec![recruits.clone(), histories, unrelated];
        let picked = find_history_table(&tables, &recruits, StatusKind::Period).expect("a period history table");
        assert_eq!(picked.name, "RecruitStateHistories");
    }

    #[test]
    fn entity_period_dates_drive_temporary_force_states() {
        let temp = table("TemporaryForces", vec![col("Id", true, None, "int"), col("Name", false, None, "nvarchar"), col("StartDate", false, None, "date"), col("EndDate", false, None, "date")]);
        let (start, end) = resolve_entity_period(&temp).expect("duration columns on the entity");
        assert_eq!(start, "StartDate");
        assert_eq!(end.as_deref(), Some("EndDate"));
        assert_eq!(iso_day(&json!("2026-11-12 00:00:00")), Some("2026-11-12".into()));
        assert_eq!(iso_day(&Value::Null), None);
    }
}
