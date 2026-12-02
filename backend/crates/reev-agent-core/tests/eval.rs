use reev_agent_core::eval::*;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;

fn usage(i: u64, o: u64, r: u64, cc: u64) -> ModelEvent {
    ModelEvent::Usage(Usage { input_tokens: i, output_tokens: o, cache_read_tokens: 0, reasoning_tokens: r, cache_creation: cc })
}
fn call(id: &str, name: &str) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) })
}
// plan -> echo (explore) -> write (edit) -> Bash would be verify; FakeTools has echo/write/Bash
fn script() -> Arc<ScriptedModel> {
    Arc::new(ScriptedModel::new(vec![
        vec![call("1", "echo"), usage(100, 50, 30, 10)],
        vec![call("2", "write"), usage(200, 40, 10, 0)],
        vec![call("3", "Bash"), usage(300, 20, 5, 0)],
        vec![ModelEvent::Text("done".into()), usage(400, 10, 0, 0)],
    ]))
}
fn task(ok: bool) -> EvalTask {
    EvalTask { id: "t1".into(), prompts: vec!["do it".into()], check: Arc::new(move |_, _| ok) }
}
fn build(m: Arc<RoutedModel>) -> EngineConfig {
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    c.default_model = None;
    c
}
fn prices() -> Prices {
    Prices { input: 3.0, cache_read: 0.3, cache_write: 3.75, output: 15.0 }
}

#[test]
fn step_typing_and_helpers() {
    assert_eq!(classify_step(None), StepType::Plan);
    assert_eq!(classify_step(Some(("Read", true))), StepType::Debug);
    assert_eq!(classify_step(Some(("Edit", false))), StepType::Edit);
    assert_eq!(classify_step(Some(("Bash", false))), StepType::Verify);
    assert_eq!(classify_step(Some(("Grep", false))), StepType::Explore);
    let (lo, hi) = wilson(27, 30);
    assert!(lo < 0.9 && hi > 0.9 && lo > 0.7 && hi < 0.98, "{lo} {hi}");
    assert_eq!(wilson(0, 0), (0.0, 1.0));
}

#[test]
fn routed_arm_types_each_step_and_records_usage() {
    let h = Harness::new(prices());
    let arm = Arm::routed("routed");
    let r = h.run(&arm, script(), &task(true), 0, &build);
    assert!(r.success);
    let seen: Vec<(StepType, String)> = r.steps.iter().map(|s| (s.step_type.unwrap(), s.effort.clone().unwrap())).collect();
    assert_eq!(seen, [(StepType::Plan, "high".into()), (StepType::Explore, "low".into()), (StepType::Edit, "medium".into()), (StepType::Verify, "low".into())]);
    let rep = Report::build(&[r], &prices());
    let a = rep.arm("routed").unwrap();
    assert_eq!((a.steps, a.input, a.output, a.reasoning, a.cache_creation), (4, 1000, 120, 45, 10));
    assert!((a.step_fractions["plan"] - 0.25).abs() < 1e-9);
    let want = (1000.0 * 3.0 + 10.0 * 3.75 + 120.0 * 15.0) / 1e6;
    assert!((a.total_cost - want).abs() < 1e-12);
    assert_eq!(a.reasoning_per_effort["low"], (2, 5.0));
}

#[test]
fn once_per_turn_holds_one_level_and_adoption_follows_the_spec_rule() {
    let h = Harness::new(prices());
    let held = Arm { name: "once".into(), policy: EffortPolicy::OncePerTurn(Arc::new(|t: &str| if t.contains("do") { "medium".into() } else { "low".into() })) };
    let r = h.run(&held, script(), &task(true), 0, &build);
    assert!(r.steps.iter().all(|s| s.effort.as_deref() == Some("medium")));
    // adoption: 30 tasks each; cheap-and-equal wins, cheap-but-worse loses, too few tasks is an error
    let mk = |arm: &str, n: u32, solved: u32, out: u64| -> Vec<RunResult> {
        (0..n).map(|i| RunResult { task: format!("t{i}"), arm: arm.into(), run: 0, success: i < solved, wall_ms: 1, steps: vec![StepRecord { usage: Usage { input_tokens: 0, output_tokens: out, ..Default::default() }, ..Default::default() }] }).collect()
    };
    let mut all = mk("high", 30, 27, 1000);
    all.extend(mk("good", 30, 27, 600));
    all.extend(mk("worse", 30, 24, 100));
    all.extend(mk("few", 5, 5, 100));
    let rep = Report::build(&all, &prices());
    assert_eq!(rep.adopt("good", "high", 30), Ok(true));
    assert_eq!(rep.adopt("worse", "high", 30), Ok(false), "10 point drop");
    assert!(rep.adopt("few", "high", 30).is_err());
    let j = rep.to_json(Some("high"));
    assert!(j[1]["costVsBaseline"].as_f64().unwrap() < 1.0);
    assert!(rep.to_markdown(Some("high")).contains("| good |"));
}
