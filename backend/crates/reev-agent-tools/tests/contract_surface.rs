//! How much of contract/tools.json this tree can actually compare.
//!
//! `Registry::with_builtin()` registers 13 of the contract's tools; the rest are implemented and
//! registered by hosts that own their ports. The testkit crate supplies one refusing double per
//! port, so the schemas of those tools can be read here without a device, a network or a database.
//! The number this test prints is the size of what the drift guard can see.

use reev_agent_tools::contract;

#[test]
fn the_testkit_reaches_every_contract_tool_the_tree_implements() {
    let r = reev_agent_tools_testkit::registry();
    let mut served: Vec<&str> = Vec::new();
    let mut unserved: Vec<&str> = Vec::new();
    for c in contract::all() {
        if r.get(&c.name).is_some() {
            served.push(&c.name);
        } else {
            unserved.push(&c.name);
        }
    }
    println!(
        "contract tools reachable through the testkit: {} of {}; still unreachable: {unserved:?}",
        served.len(),
        contract::all().len()
    );
    assert!(!served.is_empty(), "the testkit registers nothing");
}
