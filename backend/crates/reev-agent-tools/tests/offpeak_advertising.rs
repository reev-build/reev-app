//! A tool the model can see and cannot use is worse than one that is not there: it teaches the model to
//! try, fail and try again, and the user reads the refusal as the app being broken. On 2026-12-06 a
//! phone answered "OffPeakPort is not configured for OffPeakList" because the two idle-time tools were
//! advertised with the placeholder port behind them, so this keeps the rule in one place and checks it.
use reev_agent_tools::ports::{OffPeakCreateOutcome, OffPeakPort, UnconfiguredOffPeak};
use reev_agent_tools::runtime::AgentTools;
use reev_agent_tools::Registry;
use std::collections::BTreeSet;
use std::sync::Arc;

fn advertised(reg: &Registry) -> BTreeSet<String> {
    reg.model_definitions()
        .iter()
        .filter_map(|d| d.get("name").and_then(|n| n.as_str()).map(str::to_string))
        .collect()
}

/// A service that exists. `configured()` is the only thing that differs from the placeholder, which is
/// the point: the gate is the port's own answer, not a second list someone has to keep in step.
struct Configured;
impl OffPeakPort for Configured {
    fn create(&self, _input: serde_json::Value, _session_id: &str) -> Result<OffPeakCreateOutcome, String> {
        Err("not called by this test".into())
    }
    fn list(&self) -> Result<Vec<serde_json::Value>, String> {
        Ok(Vec::new())
    }
}

/// The general form: whatever the gate table says is off must be off the wire, and whatever it says is
/// on must be on it. A future port-backed tool is covered by adding it to that table, not by writing
/// another test - and the two sides are compared against each other so they cannot drift.
#[test]
fn no_tool_is_advertised_without_the_port_behind_it() {
    let mut bare = Registry::new();
    let gates = AgentTools::register_offpeak(&mut bare, Arc::new(UnconfiguredOffPeak));
    assert!(!gates.is_empty(), "positive control: there are port-gated tools to check");
    assert!(gates.iter().all(|(_, on)| !*on), "the placeholder is not a service: {gates:?}");
    let without = advertised(&bare);
    for (name, _) in gates {
        assert!(
            !without.contains(name),
            "{name} is advertised with nothing behind it; a model that can see it will call it and be \
             refused. advertised: {without:?}"
        );
    }

    let mut served = Registry::new();
    let gates = AgentTools::register_offpeak(&mut served, Arc::new(Configured));
    assert!(gates.iter().all(|(_, on)| *on), "a configured port advertises its tools: {gates:?}");
    let with = advertised(&served);
    for (name, _) in gates {
        assert!(with.contains(name), "{name} must be advertised once a service is behind it: {with:?}");
    }
    let added: Vec<&String> = with.difference(&without).collect();
    assert_eq!(
        added.len(),
        gates.len(),
        "the gate table and what registration actually adds must agree; added {added:?}, table {gates:?}"
    );
}

/// The boot path goes through the same gate. If `AgentTools::new` ever registers the two tools
/// directly again, the registry test above still passes while the device advertises them, so the
/// constructor is read and checked for the call and for the absence of a direct registration.
#[test]
fn the_runtime_constructor_uses_the_gate_rather_than_registering_directly() {
    let src = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/runtime.rs"),
    )
    .expect("runtime source readable");
    assert!(src.len() > 50_000, "positive control: source read whole, got {} bytes", src.len());
    assert!(src.contains("Self::register_offpeak(&mut registry, Arc::new(crate::ports::UnconfiguredOffPeak))"),
        "the constructor must register the idle-time tools through the gate");
    assert!(!src.contains("registry.register(Arc::new(crate::automation::OffPeakCreateTool"),
        "a direct registration in the constructor would advertise the tools with no service behind them");
    assert!(src.contains("pub fn register_offpeak("), "positive control: the gate this test looks for exists");
}
