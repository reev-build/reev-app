#[path = "../examples/rewind_flow.rs"]
mod flow;

#[test]
fn reference_rewind_flow_runs() {
    flow::main();
}
