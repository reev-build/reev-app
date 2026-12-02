//! Port of packages/ui/src/gen-ui/domain/references.test.ts — the ::visualize contract.
use reev_services::gen_ui_references::{project_gen_ui_references, GenUiPart, GenUiReference, GenUiResolution};

const NONE: &GenUiResolution = &GenUiResolution { workspace_path: None, workspace_identity: None, remote_session_id: None };

fn token() -> String {
    "\u{e200}visualize\u{e202}{\"path\":\"/work/demo.html\"}\u{e201}".to_string()
}
fn directive() -> String {
    "::visualize{path=\"/work/demo.html\" title=\"工作区体积\" mode=\"wide\"}".to_string()
}
fn json_directive() -> String {
    "::visualize{\"path\":\"/work/demo.html\",\"title\":\"贝塞尔曲线进阶\"}".to_string()
}
fn text(s: &str) -> GenUiPart {
    GenUiPart::Text(s.to_string())
}
fn ui(path: &str, title: Option<&str>, mode: Option<&str>, offset: usize) -> GenUiPart {
    GenUiPart::Ui {
        reference: GenUiReference { path: path.into(), title: title.map(Into::into), mode: mode.map(Into::into) },
        offset,
    }
}

#[test]
fn renders_json_directive_in_completed_response() {
    let src = format!("Before\n{}\nAfter", json_directive());
    assert_eq!(
        project_gen_ui_references(&src, true, NONE),
        vec![text("Before\n"), ui("/work/demo.html", Some("贝塞尔曲线进阶"), None, 7), text("\nAfter")]
    );
}

#[test]
fn decodes_json_escapes_and_quoted_braces() {
    let reference = serde_json::json!({
        "path": r"C:\work area\demo.html",
        "title": "Group {A} and \"B\" ::visualize{path=\"x\"}",
        "mode": "wide",
    });
    let src = format!("::visualize {}", serde_json::to_string(&reference).unwrap());
    assert_eq!(
        project_gen_ui_references(&src, true, NONE),
        vec![ui(
            r"C:\work area\demo.html",
            Some("Group {A} and \"B\" ::visualize{path=\"x\"}"),
            Some("wide"),
            0
        )]
    );
}

#[test]
fn renders_key_value_directive_with_prose() {
    let src = format!("Before\n{}\nAfter", directive());
    assert_eq!(
        project_gen_ui_references(&src, true, NONE),
        vec![text("Before\n"), ui("/work/demo.html", Some("工作区体积"), Some("wide"), 7), text("\nAfter")]
    );
}

#[test]
fn preserves_offsets_for_mixed_formats() {
    let src = format!("{}\n{}\n{}", directive(), token(), json_directive());
    let offsets: Vec<usize> = project_gen_ui_references(&src, true, NONE)
        .into_iter()
        .filter_map(|p| match p {
            GenUiPart::Ui { offset, .. } => Some(offset),
            _ => None,
        })
        .collect();
    // TS .length is UTF-16 code units; compare in the same units.
    let u16 = |s: &str| s.chars().map(|c| c.len_utf16()).sum::<usize>();
    assert_eq!(offsets, vec![0, u16(&directive()) + 1, u16(&directive()) + u16(&token()) + 2]);
}

#[test]
fn directive_quoting_rules_for_braces_escapes_and_windows_paths() {
    let src = r#"::visualize{path="C:\work area\demo.html" title="Group {A} and \"B\""}"#;
    assert_eq!(
        project_gen_ui_references(src, true, NONE),
        vec![ui(r"C:\work area\demo.html", Some("Group {A} and \"B\""), None, 0)]
    );
}

#[test]
fn code_ranges_are_inert() {
    let cases = vec![
        format!("`{}`", directive()),
        format!("```text\n{}\n```", directive()),
        format!("~~~text\n{}\n~~~", directive()),
        format!("<pre>{}</pre>", directive()),
        "```text\n::visualize{path=\"".to_string(),
        "`::visualize`".to_string(),
        format!("`{}`", json_directive()),
        format!("```text\n{}\n```", json_directive()),
    ];
    for src in cases {
        for completed in [true, false] {
            assert_eq!(project_gen_ui_references(&src, completed, NONE), vec![text(&src)], "{src:?} completed={completed}");
        }
    }
}

#[test]
fn streamed_directives_never_mount_and_partial_prefix_is_suppressed() {
    for source in [directive(), json_directive()] {
        for length in 2..=source.len() {
            if !source.is_char_boundary(length) {
                continue;
            }
            let src = format!("Before {}", &source[..length]);
            let parts = project_gen_ui_references(&src, false, NONE);
            assert!(!parts.iter().any(|p| matches!(p, GenUiPart::Ui { .. })), "{src:?}");
            assert_eq!(
                parts.iter().filter(|p| matches!(p, GenUiPart::Text(_))).cloned().collect::<Vec<_>>(),
                vec![text("Before ")],
                "{src:?}"
            );
        }
    }
    assert_eq!(project_gen_ui_references(&directive(), false, NONE), vec![GenUiPart::Pending]);
    assert_eq!(
        project_gen_ui_references("::visualize{path=\"/work/demo.html\"", true, NONE),
        vec![GenUiPart::Invalid]
    );
}

#[test]
fn rejects_invalid_directive_parameters() {
    let cases = [
        "::visualize{path=\"https://example.com/demo.html\"}",
        "::visualize{path=\"relative/demo.html\"}",
        "::visualize{path=\"/work/../demo.html\"}",
        "::visualize{path=\"/work/demo.html\" mode=\"fullscreen\"}",
        "::visualize{path=\"/work/demo.html\" sessionId=\"other\"}",
        "::visualize{title=\"No path\"}",
        "::visualize{path:\"/work/demo.html\"}",
        "::visualize{\"path\":\"/work/demo.html\",}",
        "::visualize{\"path\":\"/work/demo.html\",\"sessionId\":\"other\"}",
        "::visualize{\"path\":\"/work/demo.html\",\"mode\":\"fullscreen\"}",
        "::visualize{\"path\":\"/work/demo.html\",\"title\":7}",
        "::visualize{\"path\":\"/work/../demo.html\"}",
        "::visualize{\"path\":\"https://example.com/demo.html\"}",
        "::visualize{\"path\":\"/work/demo.html\"",
    ];
    for src in cases {
        assert_eq!(project_gen_ui_references(src, true, NONE), vec![GenUiPart::Invalid], "{src}");
    }
}

#[test]
fn does_not_extend_unrelated_directive_syntax() {
    for src in [
        ":visualize{path=\"/work/demo.html\"}",
        ":::visualize{path=\"/work/demo.html\"}",
        "::visualizer{path=\"/work/demo.html\"}",
    ] {
        assert_eq!(project_gen_ui_references(src, true, NONE), vec![text(src)], "{src}");
    }
}

#[test]
fn unclosed_json_directive_does_not_swallow_prose() {
    let src = "::visualize{\"path\":\"/work/demo.html\"\nThis is ordinary prose.";
    assert_eq!(project_gen_ui_references(src, false, NONE), vec![text(src)]);
}

#[test]
fn only_completed_text_executes_references() {
    let src = format!("before{}after", token());
    let kinds: Vec<&str> = project_gen_ui_references(&src, true, NONE)
        .iter()
        .map(|p| match p {
            GenUiPart::Text(_) => "text",
            GenUiPart::Ui { .. } => "ui",
            GenUiPart::Pending => "pending",
            GenUiPart::Invalid => "invalid",
        })
        .collect();
    assert_eq!(kinds, ["text", "ui", "text"]);
    assert_eq!(project_gen_ui_references(&token(), false, NONE), vec![GenUiPart::Pending]);
}

#[test]
fn quoted_code_inert_and_partial_markers_suppressed() {
    assert_eq!(project_gen_ui_references("```html\n\u{e200}vis", false, NONE), vec![text("```html\n\u{e200}vis")]);
    let t = format!("`{}`", token());
    assert_eq!(project_gen_ui_references(&t, true, NONE), vec![text(&t)]);
    assert_eq!(
        project_gen_ui_references("hello\u{e200}visualize\u{e202}{\"path\":", false, NONE),
        vec![text("hello"), GenUiPart::Pending]
    );
}

#[test]
fn malformed_paths_do_not_execute_and_repeats_survive() {
    let src = "\u{e200}visualize\u{e202}{\"path\":\"https://evil/a.html\"}\u{e201}";
    assert!(matches!(project_gen_ui_references(src, true, NONE)[0], GenUiPart::Invalid));
    let double = format!("{}{}", token(), token());
    assert_eq!(
        project_gen_ui_references(&double, true, NONE).iter().filter(|p| matches!(p, GenUiPart::Ui { .. })).count(),
        2
    );
}

#[test]
fn bare_path_form_resolves_against_workspace() {
    // §33.8 form: ::visualize <path> to end of line. Relative paths join workspacePath and
    // basenames normalize (underscores -> dashes, .html appended).
    let res = GenUiResolution { workspace_path: Some("/work".into()), workspace_identity: None, remote_session_id: None };
    let parts = project_gen_ui_references("::visualize my_chart v2.html", true, &res);
    // basename "my_chart v2.html" -> "my-chart-v2.html"; joined against /work
    assert_eq!(parts, vec![ui("/work/my-chart-v2.html", None, None, 0)]);
    // absolute bare path with normalizable basename
    let parts = project_gen_ui_references("::visualize /work/my_chart", true, NONE);
    assert_eq!(parts, vec![ui("/work/my-chart.html", None, None, 0)]);
    // relative without workspace stays unresolved -> invalid
    let parts = project_gen_ui_references("::visualize demo.html", true, NONE);
    assert_eq!(parts, vec![GenUiPart::Invalid]);
    // un-normalizable basename keeps the joined path and fails the strict schema
    let parts = project_gen_ui_references("::visualize Demo.HTML", true, &res);
    assert_eq!(parts, vec![ui("/work/demo.html", None, None, 0)]);
}
