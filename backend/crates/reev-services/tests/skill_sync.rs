use reev_services::skill_sync::*;
use std::fs;
use std::path::Path;

fn home() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn write_skill(root: &Path, dir: &str, name: &str, description: &str) {
    let skill_dir = root.join(dir);
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {description}\n---\n\n# Body\n"),
    )
    .unwrap();
    fs::write(skill_dir.join("helper.txt"), "payload").unwrap();
}

#[test]
fn relative_path_normalization_rejects_traversal() {
    assert_eq!(normalize_skill_sync_relative_path("a/b/c").unwrap(), "a/b/c");
    assert_eq!(normalize_skill_sync_relative_path("a/b/").unwrap(), "a/b");
    assert!(normalize_skill_sync_relative_path("/a/b/").is_err(), "leading slash is absolute");
    assert!(normalize_skill_sync_relative_path("").is_err());
    assert!(normalize_skill_sync_relative_path("a/../b").is_err());
    assert!(normalize_skill_sync_relative_path("a//b").is_err());
    assert!(normalize_skill_sync_relative_path("a\\b").is_err());
    assert!(normalize_skill_sync_relative_path("C:/x").is_err());
    let err = normalize_skill_sync_relative_path("../escape").unwrap_err();
    assert!(err.to_string().starts_with("unsafe skill sync path: ../escape"));
}

#[test]
fn resolve_within_stays_inside_root() {
    let root = Path::new("/tmp/root");
    assert_eq!(resolve_skill_sync_path_within(root, "a/b").unwrap(), Path::new("/tmp/root/a/b"));
    assert!(resolve_skill_sync_path_within(root, "..").is_err());
}

#[test]
fn archive_roundtrip_restores_tree() {
    let tmp = home();
    let source = tmp.path().join("src/my-skill");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("SKILL.md"), "---\nname: My Skill\n---\n").unwrap();
    fs::write(source.join("data.bin"), vec![7u8; 1000]).unwrap();
    let archive = create_skill_sync_archive(&[SkillSyncArchiveEntry {
        source_path: source.clone(),
        archive_path: "my-skill".to_string(),
    }])
    .unwrap();
    let target = tmp.path().join("out");
    extract_skill_sync_archive(&archive, &target, None).unwrap();
    assert_eq!(fs::read_to_string(target.join("my-skill/SKILL.md")).unwrap(), "---\nname: My Skill\n---\n");
    assert_eq!(fs::read(target.join("my-skill/data.bin")).unwrap(), vec![7u8; 1000]);
}

#[test]
fn extract_enforces_size_limit_with_stable_code() {
    let tmp = home();
    let source = tmp.path().join("src/big");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("blob"), vec![1u8; 2048]).unwrap();
    let archive = create_skill_sync_archive(&[SkillSyncArchiveEntry { source_path: source, archive_path: "big".to_string() }]).unwrap();
    let err = extract_skill_sync_archive(&archive, &tmp.path().join("out"), Some(100)).unwrap_err();
    match &err {
        SkillSyncError::SizeLimit { actual_bytes, max_bytes, phase } => {
            assert_eq!(*actual_bytes, 2048);
            assert_eq!(*max_bytes, 100);
            assert_eq!(phase, "extracted-content");
        }
        other => panic!("expected size limit error, got {other}"),
    }
    assert_eq!(err.code(), Some(SKILL_SYNC_SIZE_LIMIT_ERROR_CODE));
    assert_eq!(err.to_string(), "skill sync size limit exceeded: 2048/100 (extracted-content)");
}

#[test]
fn candidates_merge_roots_with_zcode_precedence() {
    let tmp = home();
    let zcode = tmp.path().join(".zcode/skills");
    let agents = tmp.path().join(".agents/skills");
    write_skill(&zcode, "alpha", "Alpha", "from zcode");
    write_skill(&agents, "beta", "Beta", "from agents");
    write_skill(&agents, "alpha", "Alpha Copy", "duplicate name loses");
    let service = SkillSyncService::new(tmp.path().to_path_buf());
    let result = service.list_local_user_skill_candidates().unwrap();
    assert_eq!(result.max_archive_bytes, DEFAULT_MAX_ARCHIVE_BYTES);
    let names: Vec<(&str, &str)> = result.candidates.iter().map(|c| (c.directory_name.as_str(), c.description.as_str())).collect();
    assert_eq!(names, vec![("alpha", "from zcode"), ("beta", "from agents")]);
    assert!(result.candidates.iter().all(|c| c.id.len() == 64 && c.size_bytes > 0));
}

#[test]
fn walk_respects_exclusions_and_depth() {
    let tmp = home();
    let root = tmp.path().join("skills");
    write_skill(&root, "visible", "Visible", "");
    write_skill(&root, "node_modules/hidden", "Hidden", "");
    write_skill(&root, ".cache/hidden2", "Hidden2", "");
    write_skill(&root, ".system/allowed", "Allowed", "");
    let mut found: Vec<String> = walk_skill_markdown_paths(&root)
        .into_iter()
        .map(|p| p.parent().unwrap().strip_prefix(&root).unwrap().to_string_lossy().to_string())
        .collect();
    found.sort();
    assert_eq!(found, vec![".system/allowed", "visible"]);
}

#[test]
fn export_and_import_roundtrip_skips_existing() {
    let tmp = home();
    let zcode = tmp.path().join(".zcode/skills");
    write_skill(&zcode, "gamma", "Gamma", "g");
    let service = SkillSyncService::new(tmp.path().to_path_buf());
    let candidates = service.list_local_user_skill_candidates().unwrap().candidates;
    let export = service.export_skills_archive(&[candidates[0].id.clone()]).unwrap();
    assert_eq!(export.archive_bytes as usize, export.archive.len());
    assert_eq!(export.skills[0].name, "Gamma");

    // Import into a fresh home: synced.
    let other = home();
    let service2 = SkillSyncService::new(other.path().to_path_buf());
    let imported = service2.import_skills_archive(&export.archive).unwrap();
    assert_eq!(imported.results.len(), 1);
    assert_eq!(imported.results[0].status, "synced");
    assert_eq!(imported.results[0].name, "Gamma");
    assert!(other.path().join(".zcode/skills/gamma/SKILL.md").exists());

    // Importing again skips the existing directory.
    let again = service2.import_skills_archive(&export.archive).unwrap();
    assert_eq!(again.results[0].status, "skipped");
}

#[test]
fn import_skips_same_name_in_agents_root() {
    let tmp = home();
    let zcode = tmp.path().join(".zcode/skills");
    write_skill(&zcode, "delta", "Delta", "d");
    let service = SkillSyncService::new(tmp.path().to_path_buf());
    let candidates = service.list_local_user_skill_candidates().unwrap().candidates;
    let export = service.export_skills_archive(&[candidates[0].id.clone()]).unwrap();

    let other = home();
    write_skill(&other.path().join(".agents/skills"), "delta-other-dir", "Delta", "same name elsewhere");
    let service2 = SkillSyncService::new(other.path().to_path_buf());
    let imported = service2.import_skills_archive(&export.archive).unwrap();
    assert_eq!(imported.results[0].status, "skipped", "same skill name in the compat root wins");
    assert!(!other.path().join(".zcode/skills/delta").exists());
}

#[test]
fn export_size_limit_uses_selected_content_phase() {
    let tmp = home();
    let zcode = tmp.path().join(".zcode/skills");
    write_skill(&zcode, "epsilon", "Epsilon", "e");
    let service = SkillSyncService::with_max_archive_bytes(tmp.path().to_path_buf(), 1);
    let candidates = service.list_local_user_skill_candidates().unwrap().candidates;
    let err = service.export_skills_archive(&[candidates[0].id.clone()]).unwrap_err();
    match err {
        SkillSyncError::SizeLimit { phase, .. } => assert_eq!(phase, "selected-content"),
        other => panic!("expected size limit, got {other}"),
    }
}

#[test]
fn remote_status_validates_directory_names() {
    let tmp = home();
    let zcode = tmp.path().join(".zcode/skills");
    write_skill(&zcode, "zeta", "Zeta", "z");
    let service = SkillSyncService::new(tmp.path().to_path_buf());
    let result = service.list_remote_user_skill_statuses(&["zeta".to_string(), "missing".to_string()], &[]).unwrap();
    assert_eq!(result.statuses[0].exists, true);
    assert!(result.statuses[0].path.as_deref().unwrap().ends_with("zeta"));
    assert_eq!(result.statuses[1].exists, false);
    assert!(service.list_remote_user_skill_statuses(&["../evil".to_string()], &[]).is_err());
    // A missing directory can still exist under a different directory with the same skill name.
    let renamed = service
        .list_remote_user_skill_statuses(&["renamed".to_string()], &[("renamed".to_string(), "Zeta".to_string())])
        .unwrap();
    assert!(renamed.statuses[0].exists, "name lookup maps to the existing directory");
}

#[test]
fn write_access_preflight_roundtrip() {
    let tmp = home();
    let service = SkillSyncService::new(tmp.path().to_path_buf());
    let result = service.check_remote_user_skill_write_access();
    assert!(result.ok);
    assert!(result.path.ends_with(".zcode/skills"));
    let leftover = fs::read_dir(tmp.path().join(".zcode/skills")).unwrap().count();
    assert_eq!(leftover, 0, "the marker file is removed");
}

#[test]
fn metadata_frontmatter_fallbacks() {
    let (name, description) = parse_skill_metadata("---\nname: Foo\ndescription: Bar\n---\nbody", "fallback");
    assert_eq!((name.as_str(), description.as_str()), ("Foo", "Bar"));
    let (name, description) = parse_skill_metadata("no frontmatter", "dir-name");
    assert_eq!((name.as_str(), description.as_str()), ("dir-name", ""));
    let (name, _) = parse_skill_metadata("---\nname: \"Quoted\"\n---\n", "fallback");
    assert_eq!(name, "Quoted");
}
