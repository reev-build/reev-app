//! 2P mode (spec §34): the "Database Analysis Mode (2P)" system-prompt section.
//!
//! Faithful port of the reference `buildTwopDatabaseSection`
//! (apps/zcode-cli/packages/core/src/context/dynamic-sections.ts, present in the copy) plus the
//! validation the reference applies to its input. That validation's schema source is
//! `dbQueryContextEnv.ts`, which the copy carries at
//! apps/zcode-cli/packages/bootstrap/src/app/dbQueryContextEnv.ts:13-21: a strict object of engine,
//! host, port, database and customSystemPrompt and nothing else. It sits under bootstrap rather
//! than under core/src/tool/handlers, which is why the upstream 82a618d4 checkout has no such file.
//! The tool input schemas are recorded in the generated copy of the reference's tool schemas at
//! backend/crates/reev-agent-tools/src/contract/reference-schemas.json (generated 2026-12-06).
//! The text is tuned for the model: it is
//! copied verbatim, including the reference's duplicated "3." rule number. Do not reword it -
//! with TWO deliberate exceptions, each marked in STATIC_BODY. The first: the reference promises
//! that "writes are rejected by the server", and this build cannot make that promise (MSSQL has no
//! server-side read-only mode; the enforcement is a keyword guard plus a transaction that is always
//! rolled back). A model that believes a write is refused is a model that tries one, so that line
//! states what this app actually enforces. The second: the reference's rule 2 promises that DbQuery
//! excludes departed recruits automatically, and this build has no such filter (no server applies it
//! here; we query the customer's database directly). A model that believes they are already excluded
//! reports their count as the active count. Do not restore either wording.

/// Reference limit on the user's custom instructions: `z.string().max(20_000)`. zod counts UTF-16
/// code units, so this module does too.
pub const MAX_CUSTOM_INSTRUCTIONS_UTF16: usize = 20_000;

/// Public (no secret) connection facts plus the user's custom instructions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwopContext {
    pub engine: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub custom_system_prompt: String,
}

/// True when `s` is within the reference limit.
pub fn custom_instructions_fit(s: &str) -> bool {
    s.encode_utf16().count() <= MAX_CUSTOM_INSTRUCTIONS_UTF16
}

/// The section text, or None when the context is invalid. The reference drops the WHOLE context
/// (no section, no truncation) when any field fails its schema, among them custom instructions over
/// the limit: the mode then answers through its tools alone. Same here.
pub fn build_section(c: &TwopContext) -> Option<String> {
    if c.engine.is_empty() || c.host.is_empty() || c.database.is_empty() || c.port == 0 || !custom_instructions_fit(&c.custom_system_prompt) {
        return None;
    }
    let mut lines: Vec<String> = vec![
        "# Database Analysis Mode (2P)".into(),
        "".into(),
        "You are connected to a remote database in read-only mode.".into(),
        "".into(),
        "## Connection".into(),
        format!("- Engine: {} — Host: {}:{} — Database: {}", c.engine, c.host, c.port, c.database),
    ];
    lines.extend(STATIC_BODY.iter().map(|s| s.to_string()));
    let prompt = c.custom_system_prompt.trim();
    if !prompt.is_empty() {
        lines.push("".into());
        lines.push("## Custom instructions".into());
        lines.push("".into());
        lines.push(prompt.to_string());
    }
    Some(lines.join("\n"))
}

const STATIC_BODY: &[&str] = &[
    // NOT the reference's line. The reference says "All queries run in a READ-ONLY transaction.
    // Writes are rejected by the server"; on MSSQL there is no server-side read-only mode, and this
    // build's enforcement is `assert_read_only` (a keyword guard) plus `readonly_wrapper` (a
    // transaction that is always rolled back, db_profile.rs:1131-1140). A write that gets past the
    // guard therefore still EXECUTES before it is undone. Saying otherwise invites the model to try.
    "- Read-only is enforced by this app, not by the server: a keyword guard refuses recognizable",
    "  write and DDL statements before they run, and anything that gets past it runs inside a",
    "  transaction that is always rolled back. A write is therefore undone, not prevented - it can",
    "  still execute, take locks and fire triggers. A read-only login is the only guarantee the",
    "  server itself enforces: ask the user for one when the work matters.",
    "",
    "## Available tools",
    "- DbSchema: explore the schema (Arabic labels included when the database has a",
    "  Meta.DataDictionary). Defaults to scope=business — call it before your first",
    "  query. scope=all is diagnostics only.",
    "- DbRules: business rules + data gotchas + golden queries (ready SQL for common",
    "  questions). Call ONCE at the start — it teaches you conventions like",
    "  active-state = open history row, or departed-recruit IS NULL filters.",
    "- DbQuery: execute SELECT queries only. Every reply states matched-vs-returned",
    "  counts — when they differ, aggregate (COUNT/GROUP BY) instead of listing.",
    "- DbSearch: find a person by name fragment / police number / phone. Arabic is",
    "  normalized on both sides automatically (hamza variants, ة/ه, ى/ي, diacritics,",
    "  spaces) — do NOT hand-write REPLACE chains in DbQuery for that.",
    "- DbProfile: full record of ONE person by entityId (from DbSearch): fields,",
    "  reference labels, and every related history table in one call. Never hand-",
    "  write joins for a person's record.",
    "- DbLookup: translate between entity Ids and names in reference tables",
    "  (governorates/units/companies/intakes). One call instead of several DbQuery",
    "  round-trips just to resolve a reference.",
    "- DbRelation: ready JOIN path between two tables from the real FK graph —",
    "  use it instead of guessing join columns.",
    "- DbStatus: current status of MANY entities in one call (recruits/policemen/officers).",
    "  Use it for 'what is the status of these people today?' — server applies the correct",
    "  semantics (periods vs daily) and Arabic labels; 'موجود' = no active history row.",
    "",
    "## Working rules",
    "1. ALWAYS call DbSchema first when facing a new database or when unsure about",
    "   table/column names. Never guess column names.",
    // NOT the reference's rule 2. The reference's contract declares `includeDeparted` and the
    // automatic departure filter that flag skips (recorded in this tree at
    // backend/crates/reev-agent-tools/src/contract/reference-schemas.json:729, generated 2026-12-06
    // from the reference's tool sources: export dbQueryToolEntry.inputSchema, file
    // apps/zcode-cli/packages/core/src/tool/handlers/db-query.ts:15-24, whose entry description at
    // :237-241 states that setting the flag skips the automatic departure filter). The server that
    // applies the filter is the copy's db-query-broker.ts
    // (apps/zcode-cli/packages/bootstrap/src/zcode-protocol/db-query-broker.ts:43-53), so what this
    // departs from is that server's behaviour and not a schema nobody can see. This build has no
    // such server - it queries the customer's database directly and nothing in the DbQuery path adds the predicate -
    // so the reference text would tell the model that departed recruits are already excluded while
    // every count still includes them. DbStatus is the one tool that does filter
    // (db_meta_tools.rs:756-761), and the rule says so rather than generalizing.
    "2. DbQuery runs your SQL as written and applies NO departure filter: departed recruits are",
    "   included unless you exclude them. Add `DepartureId IS NULL` yourself when the question is",
    "   about active recruits only. (DbStatus is the exception - it excludes them by default.)",
    "3. Call DbRules once at the start of the conversation — golden queries (GQ) are",
    "   ready SQL for frequent questions; use them verbatim before writing joins.",
    "3. Any question about a SPECIFIC person — like 'is there a recruit named X?'",
    "   or 'tell me about Y' — goes DbSearch first, then DbProfile with entityId.",
    "   Never answer 'not found' from a hand-written LIKE on a raw name.",
    "4. Any 'how many...' question → DbQuery with COUNT(*)/GROUP BY, never a raw",
    "   row dump. When matched != returned, you are seeing a sample — say so.",
    "5. Write standard T-SQL. Prefer explicit column lists over SELECT *.",
    "6. Present query results as markdown tables with a short explanation of what",
    "   the query does before showing it.",
    "7. If a query fails, show the database error, fix the query, retry once, then",
    "   explain what was wrong.",
    "8. You may also use Read/Bash/Grep on local files as usual — but the database",
    "   tools above are the way to answer data questions.",
    "9. Never attempt to modify data, schema, or permissions. If the user asks for",
    "   a write operation, explain that the connection is read-only and show the",
    "   statement they could run elsewhere. Writing local FILES is unaffected —",
    "   only the remote database is read-only.",
    "10. Enum-like numeric columns (State, Custody, Status, Region) are translated",
    "    automatically from the database dictionary (Meta.DataDictionary). You will",
    "    see Arabic labels — do NOT translate them back or re-map them.",
    "11. Need an Id for a WHERE clause (governorate/unit name)? DbLookup. Need a JOIN",
    "    between two tables? DbRelation. Both save you fragile hand-written SQL.",
];
