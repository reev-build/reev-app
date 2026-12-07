//! Boot is the only caller of `OffPeakHost::arm`, and a service nothing starts is the exact defect this
//! row is: the app offers idle-time tasks, nothing ever runs them, and the failure is silent by
//! construction - the user finds out when the thing he scheduled did not happen.
//!
//! So the proof is a registry built the way the device builds it, and a read of the boot source that
//! keeps the call from moving out of that path. The first is behavioural: remove the `arm` call and no
//! host exists afterwards. The second is the maintenance-loop shape, because "somebody else probably
//! starts it" is how a loop ends up with no caller in production.
use reev_hub::{build_registry, Bootstrap};
use reev_services::cipher::Cipher;

fn boot(t: &tempfile::TempDir) -> reev_protocol::services::ServiceRegistry {
    build_registry(Bootstrap {
        home: t.path().join("home"),
        data_dir: t.path().join("data"),
        cipher: Cipher::from_secret("test-secret"),
        oauth_adapters: vec![],
        runtime: None,
        agent: None,
        search: None,
    })
}

/// Built the way the device builds it, the registry must leave an idle-time host behind, over a real
/// repository. Remove the `OffPeakHost::arm` call from the boot path and this test fails at `shared()`.
#[test]
fn building_the_registry_arms_the_idle_time_host() {
    let t = tempfile::tempdir().unwrap();
    assert!(
        reev_hub::offpeak_host::OffPeakHost::shared().is_none(),
        "positive control: nothing may be armed before the boot path runs, or this test proves nothing"
    );
    let _r = boot(&t);
    let host = reev_hub::offpeak_host::OffPeakHost::shared().expect(
        "the registry the device builds must arm the idle-time host; without it no idle-time task can ever run",
    );
    // Not just an object: the repo is open at the documented path, with the table the service reads.
    let db = t.path().join("data").join(".zcode").join("v2").join("offpeak.db");
    assert!(db.exists(), "the host opened its repo at {}; a host with no repo answers every call with a configuration error", db.display());
    assert!(host.service().list().expect("the task table answers").is_empty(), "a fresh repo lists nothing");
}

/// The call lives in the boot path and nowhere else. Positive controls keep this from passing on a file
/// that moved, shrank, or no longer contains the helper it names.
#[test]
fn the_boot_path_is_where_the_host_is_armed() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = std::fs::read_to_string(manifest.join("src/lib.rs")).expect("boot source readable");
    assert!(src.len() > 20_000, "positive control: boot source read whole, got {} bytes", src.len());
    assert!(
        src.contains("offpeak_host::OffPeakHost::arm("),
        "the registry build must arm the idle-time host; without it the service has no caller in production"
    );
    let host_src = std::fs::read_to_string(manifest.join("src/offpeak_host.rs")).expect("host source readable");
    assert!(host_src.contains("pub fn arm("), "positive control: the helper this test looks for exists");
    assert!(host_src.contains("pub fn start("), "positive control: the constructor behind it exists");
}
