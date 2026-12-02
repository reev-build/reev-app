use reev_services::bots_types::{BotAllowedCommands, BotConfig, BotCurrentOptions};
use reev_services::bots_workspace::*;

fn wref(path: &str, identity: Option<&str>) -> BotWorkspaceRef {
    create_workspace_ref(path, identity)
}

fn bot(allowed: Vec<String>) -> BotConfig {
    BotConfig {
        id: "b1".into(),
        name: "bot".into(),
        provider: "telegram".into(),
        enabled: true,
        credential_ref: None,
        webhook_secret_ref: None,
        webhook_url: None,
        webhook_auth_header_name: None,
        feishu_app_id: None,
        provider_user_id: None,
        display_name: None,
        allowed_workspaces: allowed,
        allowed_commands: BotAllowedCommands {
            status: true, new: true, workspace: true, model: true, mode: None,
            thought_level: true, sandbox_mode: None, approval_policy: None, cli: None, reply: true,
        },
        current_options: BotCurrentOptions::default(),
        reply_mode: "auto".into(),
    }
}

#[test]
fn remote_identity_ssh_round_trip_with_port_and_default() {
    let id = build_remote_workspace_identity(
        "/opt/app",
        &RemoteTarget::Ssh { host: "EX.Example.com".into(), port: Some(2222), username: "dev".into() },
    )
    .unwrap();
    assert_eq!(id, "remote:ssh:ex.example.com:2222:dev:/opt/app");
    let p = parse_remote_workspace_identity(&id).unwrap();
    assert_eq!((p.kind.as_str(), p.workspace_path.as_str()), ("ssh", "/opt/app"));
    assert_eq!(p.source_server_id, None);
    let id2 = build_remote_workspace_identity(
        "srv",
        &RemoteTarget::Ssh { host: "h".into(), port: None, username: "u".into() },
    )
    .unwrap();
    assert_eq!(id2, "remote:ssh:h:22:u:/srv"); // path normalized, port defaulted
    assert!(is_remote_workspace_identity(&id2));
    assert!(!is_remote_workspace_identity("ssh:h:22:u:/srv"));
}

#[test]
fn remote_identity_wsl_legacy_and_user_round_trip() {
    let legacy = build_remote_workspace_identity("/home/x", &RemoteTarget::Wsl { distro: None, user: None }).unwrap();
    assert_eq!(legacy, "remote:wsl:default:/home/x");
    let p = parse_remote_workspace_identity(&legacy).unwrap();
    assert_eq!((p.kind.as_str(), p.workspace_path.as_str()), ("wsl", "/home/x"));
    let with_user =
        build_remote_workspace_identity("/w", &RemoteTarget::Wsl { distro: Some(" Ubuntu ".into()), user: Some("me".into()) })
            .unwrap();
    assert_eq!(with_user, "remote:wsl:Ubuntu:me:/w");
    let p2 = parse_remote_workspace_identity(&with_user).unwrap();
    assert_eq!(p2.workspace_path, "/w");
    // legacy three-segment form with a user-looking segment is not mis-split:
    let p3 = parse_remote_workspace_identity("remote:wsl:default:/a").unwrap();
    assert_eq!(p3.workspace_path, "/a");
}

#[test]
fn remote_identity_docker_server_and_colon_path() {
    let d = build_remote_workspace_identity("/code", &RemoteTarget::Docker { container: "c1".into() }).unwrap();
    assert_eq!(d, "remote:docker:c1:/code");
    let s = build_remote_workspace_identity(
        "/p",
        &RemoteTarget::Server { server_id: Some("srv-1".into()), name: None, url: "https://x".into() },
    )
    .unwrap();
    assert_eq!(s, "remote:server:srv-1:/p");
    let p = parse_remote_workspace_identity(&s).unwrap();
    assert_eq!(p.source_server_id.as_deref(), Some("srv-1"));
    // colon inside the workspace path must survive the round trip
    let weird = build_remote_workspace_identity("/a:b/c", &RemoteTarget::Docker { container: "c".into() }).unwrap();
    let pw = parse_remote_workspace_identity(&weird).unwrap();
    assert_eq!(pw.workspace_path, "/a:b/c");
    assert_eq!(remote_host_id_from_workspace_identity(&weird).as_deref(), Some("remote:docker:c"));
}

#[test]
fn remote_host_identity_build_and_errors() {
    assert_eq!(
        build_remote_host_workspace_identity("remote:ssh:h:22:u", "/x").unwrap(),
        "remote:ssh:h:22:u:/x"
    );
    assert!(build_remote_host_workspace_identity("not-a-host", "/x").is_err());
    assert_eq!(remote_host_id_from_workspace_identity("/plain/path"), None);
    assert_eq!(
        build_remote_workspace_identity("", &RemoteTarget::Docker { container: "c".into() }).unwrap(),
        "remote:docker:c:/"
    ); // empty path normalizes to "/", matching TS
}

#[test]
fn workspace_key_label_and_ref() {
    let r = wref("/home/dev/project", None);
    assert_eq!((r.id.as_str(), r.label.as_str()), ("/home/dev/project", "project"));
    let r2 = wref("C:\\work\\repo", Some("remote:ssh:h:22:u:/x"));
    assert_eq!(r2.id, "remote:ssh:h:22:u:/x");
    assert_eq!(r2.label, "repo");
    assert_eq!(get_workspace_key("/p", Some("  ")), "/p");
    assert_eq!(get_workspace_label("/"), "/");
}

#[test]
fn allowed_workspaces_normalize_and_filter() {
    assert_eq!(normalize_allowed_workspaces(&[]), vec![ALL_BOT_WORKSPACES.to_string()]);
    assert_eq!(
        normalize_allowed_workspaces(&[" a ".into(), "a".into(), "".into(), "b".into()]),
        vec!["a".to_string(), "b".to_string()]
    );
    let ws = vec![wref("/a", None), wref("/b", None)];
    assert_eq!(filter_allowed_workspaces(&ws, &[]).len(), 2);
    let f = filter_allowed_workspaces(&ws, &["/b".into()]);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].id, "/b");
    assert!(is_workspace_allowed("/anything", &[]));
    assert!(!is_workspace_allowed("/a", &["/b".into()]));
}

#[test]
fn normalize_configured_allowed_resolves_canonical_ids() {
    let mut by_identity = wref("/real/path", Some("remote:ssh:h:22:u:/real/path"));
    by_identity.id = "remote:ssh:h:22:u:/real/path".into();
    let mut by_root = wref("/repo", None);
    by_root.root_paths = Some(vec!["/old/path".into()]);
    let ws = vec![by_identity, by_root];
    let out = normalize_configured_allowed_workspaces(
        &["remote:ssh:h:22:u:/real/path".into(), "/old/path".into(), "/repo".into()],
        &ws,
    );
    assert_eq!(out, vec!["remote:ssh:h:22:u:/real/path".to_string(), "/repo".to_string()]);
    // ambiguous legacy path matches no canonical id change (kept verbatim)
    let mut a = wref("/one", None);
    a.root_paths = Some(vec!["/shared".into()]);
    let mut b = wref("/two", None);
    b.root_paths = Some(vec!["/shared".into()]);
    let out2 = normalize_configured_allowed_workspaces(&["/shared".into()], &[a, b]);
    assert_eq!(out2, vec!["/shared".to_string()]);
}

#[test]
fn resolve_workspace_by_value_index_label_and_ambiguity() {
    let ws = vec![wref("/alpha", None), wref("/beta", None)];
    assert_eq!(resolve_workspace_by_value(&ws, "2", &[]).unwrap().id, "/beta");
    assert_eq!(resolve_workspace_by_value(&ws, "12abc", &[]), None); // index 12 out of range
    assert_eq!(resolve_workspace_by_value(&ws, "1", &["/beta".into()]).unwrap().id, "/beta"); // index applies to the allowed-filtered list
    assert_eq!(resolve_workspace_by_value(&ws, "ALPHA", &[]).unwrap().id, "/alpha");
    assert_eq!(resolve_workspace_by_value(&ws, "/beta", &[]).unwrap().id, "/beta");
    let dup = vec![wref("/x/dup", None), wref("/y/dup", None)];
    assert!(resolve_workspace_by_value(&dup, "dup", &[]).is_none()); // ambiguous label
    assert_eq!(resolve_workspace_by_value(&dup, "/x/dup", &[]).unwrap().id, "/x/dup");
    assert_eq!(first_allowed_workspace(&ws, &bot(vec!["/beta".into()])).unwrap().id, "/beta");
}

#[test]
fn normalize_workspace_ref_via_resolve_closure() {
    let r = wref("/old", Some("remote:ssh:h:22:u:/old"));
    // no resolution known -> unchanged
    let same = normalize_workspace_ref(&r, |_, _| None);
    assert_eq!(same, r);
    // resolution changes path/identity -> rebuilt ref
    let moved = normalize_workspace_ref(&r, |path, _ident| {
        Some((path.replace("/old", "/new"), "remote:ssh:h:22:u:/new".into()))
    });
    assert_eq!(moved.workspace_path, "/new");
    assert_eq!(moved.workspace_identity.as_deref(), Some("remote:ssh:h:22:u:/new"));
    assert_eq!(moved.id, "remote:ssh:h:22:u:/new");
    // no identity at all -> passthrough untouched
    let local = wref("/local", None);
    assert_eq!(normalize_workspace_ref(&local, |_, _| panic!("must not resolve locals")), local);
}

#[test]
fn normalize_bot_workspace_identities_updates_remote_keys_only() {
    let mut b = bot(vec![
        "remote:ssh:h:22:u:/old".into(),
        "/plain-local".into(),
        "garbage".into(),
    ]);
    b.allowed_workspaces = normalize_bot_workspace_identities(&b, |_, ident| {
        if ident == "remote:ssh:h:22:u:/old" {
            Some(("/new".into(), "remote:ssh:h:22:u:/new".into()))
        } else {
            None
        }
    })
    .allowed_workspaces;
    assert_eq!(
        b.allowed_workspaces,
        vec!["remote:ssh:h:22:u:/new".to_string(), "/plain-local".to_string(), "garbage".to_string()]
    );
    assert_eq!(normalize_agent_provider_to_zcode_agent(Some("anything")), "glm");
    assert_eq!(project_selection_id("host1", "proj"), r#"["host1","proj"]"#); // JSON.stringify([hostId, id])
}
