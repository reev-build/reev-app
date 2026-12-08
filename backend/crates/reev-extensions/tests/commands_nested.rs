//! Command discovery walks subdirectories, the way the reference does
//! (discoverPluginCommandsRecursive, packages/services/src/commands/commandsService.ts:801). A flat read_dir could not see
//! `<root>/commands/ops/restart.md`, so a nested command was drawn by the UI and loaded by nothing.
use reev_extensions::commands;
use std::collections::HashSet;
use std::fs;

#[test]
fn list_commands_reads_nested_directories_and_skips_dot_entries() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    fs::create_dir_all(root.join("ops")).unwrap();
    fs::create_dir_all(root.join(".hidden")).unwrap();
    fs::write(root.join("deploy.md"), "---\ndescription: ships it\n---\nrun").unwrap();
    fs::write(root.join("ops/restart.md"), "---\ndescription: restarts\n---\nrun").unwrap();
    // Extension match is case-insensitive, as in the reference walk.
    fs::write(root.join("ops/UPPER.MD"), "---\ndescription: upper\n---\nrun").unwrap();
    // A dot-directory is not walked.
    fs::write(root.join(".hidden/secret.md"), "---\ndescription: no\n---\nrun").unwrap();

    let out = commands::list_commands(root, &HashSet::new());
    let names: Vec<String> = out
        .iter()
        .filter_map(|c| c["name"].as_str().map(String::from))
        .collect();
    assert!(names.contains(&"/deploy".to_string()), "{names:?}");
    assert!(names.contains(&"/restart".to_string()), "{names:?}");
    assert!(names.contains(&"/UPPER".to_string()), "{names:?}");
    assert!(!names.contains(&"/secret".to_string()), "{names:?}");
    assert_eq!(out.len(), 3, "{names:?}");
}
