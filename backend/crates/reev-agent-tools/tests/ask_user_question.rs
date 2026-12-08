//! AskUserQuestion: the question channel, and the two facts that must never be merged.
//!
//! The provider-visible input is the reference's questions-only array (`contract/tools.json`, entry
//! `AskUserQuestion`). The answer comes back through the engine's input broker. Three results are
//! distinct and each has one test here:
//!
//! * answered - the person's answers, reported back as the reference's sentence;
//! * unanswered - an accept carrying no answers (what the auto-resolution deadline produces), which is
//!   NOT consent: the tool reports the zero-answer sentence and assumes nothing;
//! * not configured - no broker attached, which is a refusal that says so, not an answer.

use std::sync::Arc;

use reev_agent_core::traits::{InputBroker, UserInputRequest, UserInputResponse};
use reev_agent_tools::ask_user::{ANSWERED, NAME, NO_ANSWER, PARTIAL};
use reev_agent_tools::perm::{DenyAsker, Mode, Permissions};
use reev_agent_tools::{contract, Registry, ToolCtx};
use serde_json::{json, Value};

fn ctx() -> ToolCtx {
    let dir = std::env::temp_dir().join("ask-user-question-test");
    std::fs::create_dir_all(&dir).expect("temp dir");
    ToolCtx::new(dir, Permissions::new(Mode::Build, vec![]), Arc::new(DenyAsker))
}

/// Wire a broker that records the request it saw and answers with `resp`.
fn with_broker(c: &ToolCtx, resp: UserInputResponse) -> Arc<std::sync::Mutex<Vec<UserInputRequest>>> {
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let rec = seen.clone();
    *c.input.lock().unwrap_or_else(|e| e.into_inner()) = Some(InputBroker(Arc::new(move |req: UserInputRequest| {
        rec.lock().unwrap_or_else(|e| e.into_inner()).push(req);
        resp.clone()
    })));
    seen
}

fn questions() -> Value {
    json!([{
        "question": "Which database should the migration target?",
        "header": "Database",
        "options": [
            {"label": "Postgres", "description": "Keep the current engine."},
            {"label": "SQLite", "description": "One file, no server."}
        ],
        "multiSelect": false
    }])
}

fn accept(content: Value) -> UserInputResponse {
    UserInputResponse { action: "accept".into(), content: Some(content), reason: None }
}

#[test]
fn the_questions_array_is_the_whole_input_and_the_answer_is_reported_back() {
    let c = ctx();
    let seen = with_broker(&c, accept(json!({"answers": {"Which database should the migration target?": "Postgres"}})));
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"questions": questions()}));
    assert!(!out.is_error, "canonical input must be accepted, got: {}", out.text);

    let seen = seen.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(seen.len(), 1, "the broker must be asked exactly once");
    assert_eq!(seen[0].questions.as_ref(), Some(&questions()), "questions pass through verbatim");
    assert_eq!(seen[0].tool_name.as_deref(), Some(NAME));

    assert_eq!(
        out.text,
        ANSWERED.replace("{answers}", "\"Which database should the migration target?\"=\"Postgres\""),
        "the answer half is the reference's rendering: quoted question, =, quoted answer"
    );
    assert_eq!(out.meta["answers"]["Which database should the migration target?"], json!("Postgres"));
}

#[test]
fn an_arabic_question_and_its_option_labels_survive_the_questions_only_schema() {
    // 6e903f18 moved AskUserQuestion onto the contract's questions-only array and deleted the
    // adapter test that fed an Arabic question and Arabic labels through it (`ask_one_question_arabic`
    // in simple.rs), so nothing at HEAD asked whether the schema carries Arabic at all. This is that
    // assertion against the new shape: the Arabic reaches the host unchanged, and the answer comes
    // back keyed by the Arabic question with the Arabic label as its value.
    let c = ctx();
    let arabic = json!([{
        "question": "تحب نستخدم أنهي مكتبة للتواريخ؟",
        "header": "مكتبة",
        "options": [
            {"label": "كرونو", "description": "الأشهر في رست."},
            {"label": "تايم", "description": "مكتبة معيارية."}
        ],
        "multiSelect": false
    }]);
    let seen = with_broker(&c, accept(json!({"answers": {"تحب نستخدم أنهي مكتبة للتواريخ؟": "كرونو"}})));
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"questions": arabic}));
    assert!(!out.is_error, "the schema must accept Arabic, not only ASCII: {}", out.text);

    let seen = seen.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(seen.len(), 1, "the broker must be asked exactly once");
    assert_eq!(
        seen[0].questions.as_ref(),
        Some(&arabic),
        "the Arabic question and its labels reach the host unchanged"
    );
    let labels: Vec<&str> = seen[0]
        .questions
        .as_ref()
        .expect("questions")
        .as_array()
        .expect("array")[0]["options"]
        .as_array()
        .expect("options")
        .iter()
        .map(|o| o["label"].as_str().expect("label"))
        .collect();
    assert_eq!(labels, vec!["كرونو", "تايم"], "each label keeps its own Arabic, in order");

    assert_eq!(out.meta["answers"]["تحب نستخدم أنهي مكتبة للتواريخ؟"], json!("كرونو"));
    assert_eq!(
        out.text,
        ANSWERED.replace("{answers}", "\"تحب نستخدم أنهي مكتبة للتواريخ؟\"=\"كرونو\""),
        "the reported answer is the Arabic question and the Arabic label, quoted as the reference quotes"
    );
    assert!(!out.text.contains('\u{FFFD}'), "no replacement character anywhere: {}", out.text);
}

#[test]
fn a_question_with_an_unknown_key_is_refused_and_names_the_key_and_its_path() {
    // 6e903f18 deleted the adapter test that held these arrays to their item schemas
    // (`pass_through_arrays_are_held_to_their_item_schemas`), so at HEAD nothing fed a question with
    // a foreign key to this tool. The refusal is real - `parse_input(Self::contract(), &input)` at
    // ask_user.rs:105 against `additionalProperties: false` in the contract row - and it was
    // asserted nowhere, so the next edit to that row could drop it and the tree would stay green.
    let c = ctx();
    let seen = with_broker(&c, accept(json!({"answers": {}})));
    let r = Registry::with_builtin();
    let out = r.execute(
        &c,
        NAME,
        json!({"questions": [{
            "question": "Which library should we use for date formatting?",
            "header": "Library",
            "options": [{"label": "chrono", "description": "d"}, {"label": "time", "description": "d"}],
            "multiSelect": false,
            "zzz": 1
        }]}),
    );
    assert!(out.is_error, "a foreign key inside a question must be refused, not carried to the host: {}", out.text);
    assert!(out.text.contains("zzz"), "the refusal names the key it did not expect: {}", out.text);
    // The path, not just the name: the refusal says which question carried it.
    assert!(
        out.text.contains("questions.0.zzz"),
        "the refusal locates the key at questions.0.zzz: {}",
        out.text
    );
    assert!(
        seen.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "a refused call never reaches the person"
    );
}

#[test]
fn an_option_without_a_description_is_refused() {
    // The contract requires `label` and `description` on every option (required: [label,
    // description]). An option that omits the description is refused rather than shown as a bare
    // label, and nothing is sent to the host.
    let c = ctx();
    let seen = with_broker(&c, accept(json!({"answers": {}})));
    let r = Registry::with_builtin();
    let out = r.execute(
        &c,
        NAME,
        json!({"questions": [{
            "question": "Which library should we use for date formatting?",
            "header": "Library",
            "options": [{"label": "chrono"}, {"label": "time", "description": "d"}],
            "multiSelect": false
        }]}),
    );
    assert!(out.is_error, "an option without a description must be refused: {}", out.text);
    assert!(out.text.contains("description"), "the refusal names the missing field: {}", out.text);
    assert!(
        seen.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "a refused call never reaches the person"
    );
}

#[test]
fn a_partly_answered_question_reports_what_was_answered_and_that_something_was_skipped() {
    // ask_user.rs:125 is the only reader of PARTIAL, and nothing reached it: the answered test
    // answers every question and the unanswered ones answer none, so the branch between them - two
    // questions asked, one answered - was asserted nowhere in the module or in this file.
    let c = ctx();
    let _ = with_broker(
        &c,
        accept(json!({"answers": {"Which database should the migration target?": "Postgres"}})),
    );
    let r = Registry::with_builtin();
    let two = json!([
        {"question": "Which database should the migration target?", "header": "Database",
         "options": [{"label": "Postgres", "description": "d"}, {"label": "SQLite", "description": "d"}], "multiSelect": false},
        {"question": "Which environment runs it first?", "header": "Env",
         "options": [{"label": "Staging", "description": "d"}, {"label": "Production", "description": "d"}], "multiSelect": false}
    ]);
    let out = r.execute(&c, NAME, json!({"questions": two}));
    assert!(!out.is_error, "{}", out.text);
    let expected = PARTIAL
        .replace("{skipped}", "1")
        .replace("{answers}", "\"Which database should the migration target?\"=\"Postgres\"");
    assert_eq!(out.text, expected, "one of two answered is the partial sentence, with the count and the answer");
    assert_eq!(out.meta["answers"]["Which database should the migration target?"], json!("Postgres"));
    assert!(
        out.meta["answers"].get("Which environment runs it first?").is_none(),
        "the question nobody answered is not filled in: {}",
        out.meta
    );
}

#[test]
fn a_selected_preview_and_a_user_note_ride_along_with_the_answer() {
    // answers_text (ask_user.rs:144) appends the annotations an answer may carry, and nothing in
    // this file or the module ever passed one, so both halves - the preview and the note - were
    // unexercised while being the only reason those fields exist.
    let c = ctx();
    let _ = with_broker(
        &c,
        accept(json!({
            "answers": {"Which database should the migration target?": "Postgres"},
            "annotations": {"Which database should the migration target?": {
                "preview": "CREATE TABLE t (id int);",
                "notes": "keep the existing schema"
            }}
        })),
    );
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"questions": questions()}));
    assert!(!out.is_error, "{}", out.text);
    assert!(out.text.contains("\"Which database should the migration target?\"=\"Postgres\""), "{}", out.text);
    assert!(
        out.text.contains(" selected preview:\nCREATE TABLE t (id int);"),
        "the preview follows the answer, verbatim and on its own line: {}",
        out.text
    );
    assert!(
        out.text.contains(" user notes: keep the existing schema"),
        "and the note follows it: {}",
        out.text
    );
}

#[test]
fn a_flat_snake_case_question_is_refused() {
    let c = ctx();
    let _ = with_broker(&c, accept(json!({"answers": {}})));
    let r = Registry::with_builtin();
    // The old adapter's flat shape: one question at the top level.
    let out = r.execute(&c, NAME, json!({"question": "Pick one", "options": [{"label": "a"}, {"label": "b"}]}));
    assert!(out.is_error, "the flat adapter shape is not the contract's input, got: {}", out.text);
    assert!(out.text.contains("questions"), "the refusal names the missing key, got: {}", out.text);
}

#[test]
fn a_flat_camel_case_question_is_refused_too() {
    // Held to the same strength as the snake-case refusal above: the reason names the key the
    // contract requires, and nothing reached the person. With only `is_error` asserted, a call that
    // errored for an unrelated reason passed this test.
    let c = ctx();
    let seen = with_broker(&c, accept(json!({"answers": {}})));
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"question": "Pick one", "multiSelect": false, "options": [{"label": "a"}, {"label": "b"}]}));
    assert!(out.is_error, "a top-level question is not the contract's input, got: {}", out.text);
    assert!(out.text.contains("questions"), "the refusal names the key the contract requires: {}", out.text);
    assert!(
        seen.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "and a refused call never reaches the person"
    );
}

#[test]
fn an_accept_with_no_answers_is_unanswered_not_consent() {
    let c = ctx();
    // Exactly what the auto-resolution deadline produces (auto_resolution.rs:13-16).
    let _ = with_broker(&c, accept(json!({"answers": {}})));
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"questions": questions()}));
    assert!(!out.is_error, "an unanswered question is a success, not a failure: {}", out.text);
    assert_eq!(out.text, NO_ANSWER, "the zero-answer sentence is the reference's, verbatim");
    assert_eq!(out.meta["answers"], json!({}), "no answer is invented");
    assert!(out.meta.get("action").is_some(), "the result says what the host actually did");
}

#[test]
fn answers_render_quoted_and_comma_joined_in_the_order_they_arrived() {
    let c = ctx();
    // Two questions answered: the reference joins them with ", " and quotes each side of the "=".
    let seen = with_broker(&c, accept(json!({"answers": {
        "Which database should the migration target?": "Postgres",
        "Which environment runs it first?": "Staging"
    }})));
    let r = Registry::with_builtin();
    let two = json!([
        {"question": "Which database should the migration target?", "header": "Database",
         "options": [{"label": "Postgres", "description": "d"}, {"label": "SQLite", "description": "d"}], "multiSelect": false},
        {"question": "Which environment runs it first?", "header": "Env",
         "options": [{"label": "Staging", "description": "d"}, {"label": "Production", "description": "d"}], "multiSelect": false}
    ]);
    let out = r.execute(&c, NAME, json!({"questions": two}));
    assert!(!out.is_error, "{}", out.text);
    let expected = "\"Which database should the migration target?\"=\"Postgres\", \"Which environment runs it first?\"=\"Staging\"";
    assert_eq!(out.text, ANSWERED.replace("{answers}", expected));
    assert_eq!(seen.lock().unwrap_or_else(|e| e.into_inner()).len(), 1);
}

#[test]
fn a_decline_is_unanswered_and_says_so() {
    let c = ctx();
    let _ = with_broker(&c, UserInputResponse { action: "decline".into(), content: None, reason: None });
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"questions": questions()}));
    assert!(!out.is_error);
    assert_eq!(out.text, NO_ANSWER);
    assert_eq!(out.meta["answers"], json!({}));
}

#[test]
fn no_broker_is_a_named_configuration_refusal() {
    let c = ctx(); // no broker attached
    let r = Registry::with_builtin();
    let out = r.execute(&c, NAME, json!({"questions": questions()}));
    assert!(out.is_error, "without a host there is nobody to ask: {}", out.text);
    assert!(out.text.contains(NAME), "the refusal names the tool: {}", out.text);
    assert!(out.text.contains("not configured"), "the refusal says it is a configuration gap: {}", out.text);
    assert!(out.text.contains("Nothing was sent"), "the refusal says nothing was assumed: {}", out.text);
}

#[test]
fn the_contract_row_is_the_questions_only_array() {
    let row = contract::get(NAME).expect("contract/tools.json carries AskUserQuestion");
    let schema = &row.input_schema;
    let props = &schema["properties"];
    assert_eq!(props.as_object().map(|o| o.len()), Some(1), "one property: questions");
    assert!(props.get("questions").is_some());
    for foreign in ["answers", "annotations", "metadata"] {
        assert!(props.get(foreign).is_none(), "{foreign} is the permission export's field, never provider input");
    }
    let item = &props["questions"]["items"];
    let mut required: Vec<&str> = item["required"].as_array().unwrap().iter().filter_map(|v| v.as_str()).collect();
    required.sort_unstable();
    assert_eq!(required, vec!["header", "multiSelect", "options", "question"]);
    assert_eq!(item["additionalProperties"], json!(false));
    assert_eq!(row.timeout["defaultMs"], json!(30000));
    assert_eq!(row.timeout["maxMs"], json!(30000));
    assert_eq!(row.timeout["allowCallOverride"], json!(false));
}
