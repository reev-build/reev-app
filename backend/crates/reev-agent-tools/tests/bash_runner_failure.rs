//! A shell that will not start and a command that ran and failed must not read the same.
//!
//! This is the difference the phone report turned on: `Failed` covered both "nothing ran, every
//! shell tool is dead" and "the shell worked and your command exited non-zero", so nobody could
//! tell whether the terminal was broken or the command was. The runner's own label is now in the
//! failure text, and the two failures say different things.

use std::path::PathBuf;
use std::sync::Arc;

use reev_agent_tools::exec_route::{install, ExecRoute};
use reev_agent_tools::perm::{DenyAsker, Permissions};
use reev_agent_tools::{Registry, ToolCtx};
use serde_json::json;

/// A route the host would only install after seeing the binaries - pointed at a path that is not
/// there, which is what a proot that never got staged looks like to `Command::spawn`.
fn route_that_cannot_start(workspace: PathBuf) -> ExecRoute {
    ExecRoute {
        program: PathBuf::from("/nonexistent-nativeLibraryDir/libproot.so"),
        prefix: vec!["-r".into(), "/nonexistent/debian-rootfs".into(), "-0".into()],
        env: vec![("PROOT_LOADER".into(), "/nonexistent/libprootloader.so".into())],
        host_home: workspace,
        guest_home: PathBuf::from("/root/Reev"),
        label: "Debian (proot)".into(),
    }
}

#[test]
fn a_runner_that_will_not_start_does_not_read_like_a_command_that_failed() {
    let dir = std::env::temp_dir().join("bash-runner-failure-test");
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = ToolCtx::new(dir.clone(), Permissions::yolo(vec![dir.clone()]), Arc::new(DenyAsker));
    let r = Registry::with_builtin();

    // 1. A route is installed and its program is not there: nothing runs, and the text has to say so.
    install(Some(route_that_cannot_start(dir.clone())));
    let dead = r.execute(&ctx, "Bash", json!({"command": "echo ok"}));
    install(None);

    // 2. No route: the app's own shell runs the command, and the command exits 3.
    let failed = r.execute(&ctx, "Bash", json!({"command": "exit 3"}));

    assert!(dead.is_error, "a runner that will not start is a failure: {}", dead.text);
    assert!(failed.is_error, "a non-zero exit is a failure: {}", failed.text);

    assert!(dead.text.contains("could not start the local-debian runner"), "the text names the runner that failed: {}", dead.text);
    assert!(dead.text.contains("switch the execution profile to `local`"), "and names the way back to a working shell: {}", dead.text);
    assert!(dead.text.contains("never ran"), "the text says nothing ran: {}", dead.text);
    assert!(!dead.text.contains("[exit code"), "a runner that never started has no exit status to report: {}", dead.text);

    assert!(failed.text.contains("[exit code 3]"), "a command that ran reports its exit status: {}", failed.text);
    assert!(!failed.text.contains("could not start"), "a command that ran is not a runner failure: {}", failed.text);

    assert_ne!(dead.text, failed.text, "the two failures must not read the same");
}
