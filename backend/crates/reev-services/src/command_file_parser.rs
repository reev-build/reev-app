//! commands/commandFileParser.ts: markdown command file parse/generate with frontmatter handling.
//!
//! settings-sync reads command metadata through this parser; commands tooling generates files with
//! it. The frontmatter reader supports multi-line values (indented continuation lines) and never
//! treats nested keys as top-level.

/// Parsed markdown command file (ParsedCommandFile).
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCommandFile {
    pub name: String,
    pub prompt: String,
    pub content: String,
    pub file_path: String,
    pub description: Option<String>,
    pub argument_hint: Option<String>,
}

/// CommandConfig fields the generator writes.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommandFileConfig {
    pub prompt: String,
    pub description: Option<String>,
    pub argument_hint: Option<String>,
}

fn get_cross_platform_basename(file_path: &str) -> &str {
    file_path.rsplit(['/', '\\']).next().unwrap_or(file_path)
}

struct MarkdownCommandParts {
    frontmatter_lines: Vec<String>,
    content_lines: Vec<String>,
}

/// `splitMarkdownCommandContent`: the first `---` line opens frontmatter, the next closes it.
fn split_markdown_command_content(content: &str) -> MarkdownCommandParts {
    let lines: Vec<&str> = content.split('\n').collect();
    let frontmatter_start = lines.iter().position(|line| line.trim() == "---");
    let frontmatter_end = frontmatter_start.and_then(|start| {
        lines
            .iter()
            .enumerate()
            .skip(start + 1)
            .find(|(_, line)| line.trim() == "---")
            .map(|(index, _)| index)
    });
    match (frontmatter_start, frontmatter_end) {
        (Some(start), Some(end)) => MarkdownCommandParts {
            frontmatter_lines: lines[start + 1..end].iter().map(|l| l.to_string()).collect(),
            content_lines: lines[end + 1..].iter().map(|l| l.to_string()).collect(),
        },
        _ => MarkdownCommandParts {
            frontmatter_lines: Vec::new(),
            content_lines: lines.iter().map(|l| l.to_string()).collect(),
        },
    }
}

/// `readFrontmatterKey`: only unindented `key:` lines are top-level keys.
fn read_frontmatter_key(line: &str) -> Option<String> {
    if line.starts_with(' ') || line.starts_with('\t') {
        return None;
    }
    let trimmed = line.trim();
    let colon = trimmed.find(':')?;
    let key = &trimmed[..colon];
    if !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Some(key.to_lowercase())
    } else {
        None
    }
}

/// `readFrontmatterMultilineValue`: continuation lines (indented) join with spaces.
fn read_frontmatter_multiline_value(lines: &[String], target_key: &str) -> Option<String> {
    let mut collected: Vec<String> = Vec::new();
    let mut collecting = false;
    for line in lines {
        if let Some(key) = read_frontmatter_key(line) {
            if collecting {
                break;
            }
            if key == target_key {
                collecting = true;
                // The original slices off the key and rejoins on ":", keeping later colons.
                let value = line.split(':').skip(1).collect::<Vec<_>>().join(":");
                let value = value.trim();
                if !value.is_empty() {
                    collected.push(value.to_string());
                }
            }
            continue;
        }
        if collecting && (line.starts_with(' ') || line.starts_with('\t')) {
            collected.push(line.trim().to_string());
        }
    }
    let value = collected.join(" ").trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// `preserveFrontmatterLines`: keep existing frontmatter lines except the keys being replaced
/// (including their indented continuation lines).
fn preserve_frontmatter_lines(existing_content: Option<&str>, replaced_keys: &[&str]) -> Vec<String> {
    let mut preserved: Vec<String> = Vec::new();
    let mut skip_until_next_key = false;
    for line in split_markdown_command_content(existing_content.unwrap_or("")).frontmatter_lines {
        if let Some(key) = read_frontmatter_key(&line) {
            skip_until_next_key = replaced_keys.contains(&key.as_str());
        }
        if !skip_until_next_key {
            preserved.push(line);
        }
    }
    preserved
}

fn parse_markdown_command_file(content: &str, file_path: &str) -> Option<ParsedCommandFile> {
    let parts = split_markdown_command_content(content);
    let file_name = get_cross_platform_basename(file_path);
    let stem = strip_md_extension(file_name);
    let name = format!("/{stem}");
    let prompt = parts.content_lines.join("\n").trim().to_string();
    if name.is_empty() {
        return None;
    }
    Some(ParsedCommandFile {
        name,
        prompt,
        content: parts.content_lines.join("\n"),
        file_path: file_path.to_string(),
        description: read_frontmatter_multiline_value(&parts.frontmatter_lines, "description"),
        argument_hint: read_frontmatter_multiline_value(&parts.frontmatter_lines, "argument-hint"),
    })
}

fn strip_md_extension(file_name: &str) -> String {
    if file_name.len() > 3 && file_name[file_name.len() - 3..].eq_ignore_ascii_case(".md") {
        file_name[..file_name.len() - 3].to_string()
    } else {
        file_name.to_string()
    }
}

/// `CommandFileParser.parseCommandFile`: parse failures return None, never throw.
pub fn parse_command_file(content: &str, file_path: &str) -> Option<ParsedCommandFile> {
    parse_markdown_command_file(content, file_path)
}

/// `CommandFileParser.generateCommandFileContent`: replaced keys are rewritten, other frontmatter
/// is preserved verbatim.
pub fn generate_command_file_content(config: &CommandFileConfig, existing_content: Option<&str>) -> String {
    let mut frontmatter_lines = preserve_frontmatter_lines(existing_content, &["description", "argument-hint"]);
    if let Some(description) = config.description.as_ref().map(|d| d.trim()).filter(|d| !d.is_empty()) {
        frontmatter_lines.push(format!("description: {description}"));
    }
    if let Some(argument_hint) = config.argument_hint.as_ref().map(|h| h.trim()).filter(|h| !h.is_empty()) {
        frontmatter_lines.push(format!("argument-hint: {argument_hint}"));
    }
    if frontmatter_lines.is_empty() {
        return config.prompt.clone();
    }
    format!("---\n{}\n---\n\n{}", frontmatter_lines.join("\n"), config.prompt)
}
