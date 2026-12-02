use reev_services::command_file_parser::{
    generate_command_file_content, parse_command_file, CommandFileConfig,
};

#[test]
fn parses_name_and_prompt_from_plain_markdown() {
    let parsed = parse_command_file("Do the thing.\nSecond line.\n", "/tmp/commands/review.md").unwrap();
    assert_eq!(parsed.name, "/review");
    assert_eq!(parsed.prompt, "Do the thing.\nSecond line.");
    assert_eq!(parsed.content, "Do the thing.\nSecond line.\n");
    assert_eq!(parsed.file_path, "/tmp/commands/review.md");
    assert_eq!(parsed.description, None);
    assert_eq!(parsed.argument_hint, None);
}

#[test]
fn parses_frontmatter_description_and_argument_hint() {
    let content = "---\ndescription: Review a PR\nargument-hint: <pr-number>\n---\n\nReview the code.\n";
    let parsed = parse_command_file(content, "commands/check.md").unwrap();
    assert_eq!(parsed.name, "/check");
    assert_eq!(parsed.description.as_deref(), Some("Review a PR"));
    assert_eq!(parsed.argument_hint.as_deref(), Some("<pr-number>"));
    assert_eq!(parsed.prompt, "Review the code.");
}

#[test]
fn windows_style_paths_use_last_segment_for_name() {
    let parsed = parse_command_file("hello", "C:\\Users\\x\\commands\\deploy.md").unwrap();
    assert_eq!(parsed.name, "/deploy");
}

#[test]
fn multiline_frontmatter_values_join_with_spaces() {
    let content = "---\ndescription: First part\n  second part\n\tthird part\nother: value\n---\nbody\n";
    let parsed = parse_command_file(content, "x.md").unwrap();
    assert_eq!(parsed.description.as_deref(), Some("First part second part third part"));
    assert_eq!(parsed.argument_hint, None);
}

#[test]
fn missing_closing_frontmatter_treats_all_lines_as_content() {
    let content = "---\ndescription: dangling\nbody\n";
    let parsed = parse_command_file(content, "x.md").unwrap();
    assert_eq!(parsed.description, None);
    assert_eq!(parsed.prompt, "---\ndescription: dangling\nbody");
}

#[test]
fn empty_description_value_reads_as_none() {
    let content = "---\ndescription:\n---\nbody\n";
    let parsed = parse_command_file(content, "x.md").unwrap();
    assert_eq!(parsed.description, None);
}

#[test]
fn generate_without_frontmatter_returns_plain_prompt() {
    let config = CommandFileConfig { prompt: "Run it.".to_string(), ..Default::default() };
    assert_eq!(generate_command_file_content(&config, None), "Run it.");
}

#[test]
fn generate_writes_description_and_argument_hint() {
    let config = CommandFileConfig {
        prompt: "Body.".to_string(),
        description: Some("  Desc  ".to_string()),
        argument_hint: Some("<x>".to_string()),
    };
    assert_eq!(
        generate_command_file_content(&config, None),
        "---\ndescription: Desc\nargument-hint: <x>\n---\n\nBody."
    );
}

#[test]
fn generate_preserves_unrelated_existing_frontmatter_and_drops_replaced_keys() {
    let existing = "---\nmodel: opus\ndescription: old\n  continuation\nargument-hint: old\n---\nold body\n";
    let config = CommandFileConfig {
        prompt: "new body".to_string(),
        description: Some("new desc".to_string()),
        argument_hint: None,
    };
    let generated = generate_command_file_content(&config, Some(existing));
    assert_eq!(
        generated,
        "---\nmodel: opus\ndescription: new desc\n---\n\nnew body"
    );
    // The dropped continuation line must not leak into the output.
    assert!(!generated.contains("continuation"));
}

#[test]
fn generate_with_blank_metadata_keeps_existing_other_keys() {
    let existing = "---\nmodel: opus\ndescription: old\n---\nbody\n";
    let config = CommandFileConfig {
        prompt: "body".to_string(),
        description: Some("   ".to_string()),
        argument_hint: None,
    };
    assert_eq!(generate_command_file_content(&config, Some(existing)), "---\nmodel: opus\n---\n\nbody");
}
