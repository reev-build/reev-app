//! Permission model: modes (plan/build/edit/auto/yolo), allow/ask/deny rules (`Bash(git status:*)`,
//! `Edit(/src/**)`, `WebFetch(domain:example.com)`), sandbox roots, interactive asker.
use crate::{glob, ToolKind};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Allow,
    Ask,
    Deny(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Allow,
    AllowAlways,
    Deny,
}

pub trait Asker: Send + Sync {
    fn ask(&self, tool: &str, summary: &str) -> Answer;
    /// Whether this asker is a person who can actually be asked. `DenyAsker` is a placeholder for a
    /// layer where nobody is wired to answer (the tools layer, because the engine has already
    /// obtained the approval), so its `Deny` is an absence, not a decision. The caller must not
    /// report an absence as the user's own refusal: two facts, two sentences.
    fn can_ask(&self) -> bool {
        true
    }
}

/// Default asker: nobody to ask, so deny - and it says so, see `can_ask`.
pub struct DenyAsker;
impl Asker for DenyAsker {
    fn ask(&self, _: &str, _: &str) -> Answer {
        Answer::Deny
    }
    fn can_ask(&self) -> bool {
        false
    }
}

/// Fixed answer (tests, headless "yes to all").
pub struct FixedAsker(pub Answer);
impl Asker for FixedAsker {
    fn ask(&self, _: &str, _: &str) -> Answer {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// read-only investigation; edits/exec denied (safe read-only shell commands allowed)
    Plan,
    /// ask for edits and commands
    Build,
    /// edits inside the sandbox are allowed, commands ask
    Edit,
    /// edits allowed, known-safe commands allowed, others ask
    Auto,
    /// everything allowed (deny rules and sandbox still apply)
    Yolo,
}

impl Mode {
    /// Accepts the CLI mode ids (`plan|build|edit|yolo|guarded|auto|twop`) and Claude-style names.
    /// `twop` is the reference's own rule: 2P permissions are yolo's, and the only restriction is
    /// read-only on the remote database, enforced by the database tools themselves.
    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "plan" => Mode::Plan,
            "build" | "guarded" | "default" => Mode::Build,
            "twop" => Mode::Yolo,
            "edit" | "acceptEdits" => Mode::Edit,
            "auto" => Mode::Auto,
            "yolo" | "bypassPermissions" | "dontAsk" => Mode::Yolo,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Plan => "plan",
            Mode::Build => "build",
            Mode::Edit => "edit",
            Mode::Auto => "auto",
            Mode::Yolo => "yolo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub kind: RuleKind,
    pub tool: String,
    pub pattern: Option<String>,
}

impl Rule {
    /// `Bash(git status:*)`, `Read(/tmp/**)`, `Edit`, `mcp__srv__*`.
    pub fn parse(kind: RuleKind, s: &str) -> Rule {
        let s = s.trim();
        if let (Some(i), true) = (s.find('('), s.ends_with(')')) {
            Rule { kind, tool: s[..i].to_string(), pattern: Some(s[i + 1..s.len() - 1].to_string()) }
        } else {
            Rule { kind, tool: s.to_string(), pattern: None }
        }
    }
    fn tool_matches(&self, tool: &str, kind: ToolKind) -> bool {
        if self.tool == tool || self.tool == "*" {
            return true;
        }
        match self.tool.as_str() {
            "Edit" => kind == ToolKind::Edit,
            "Read" => kind == ToolKind::Read,
            t if t.ends_with('*') => tool.starts_with(&t[..t.len() - 1]),
            _ => false,
        }
    }
    fn target_matches(&self, tool: &str, target: Option<&str>) -> bool {
        let Some(p) = &self.pattern else { return true };
        let Some(t) = target else { return false };
        if tool == "Bash" {
            return bash_pattern_matches(p, t);
        }
        if let Some(d) = p.strip_prefix("domain:") {
            let host = host_of(t);
            return host == d || host.ends_with(&format!(".{d}"));
        }
        glob::matches(p, t) || glob::matches(p.trim_end_matches('/'), t)
    }
}

fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    auth.split(':').next().unwrap_or("").to_lowercase()
}

/// `git status:*` = prefix; otherwise `*` wildcards over the whole command.
fn bash_pattern_matches(pat: &str, cmd: &str) -> bool {
    let cmd = cmd.trim();
    if let Some(prefix) = pat.strip_suffix(":*") {
        return cmd == prefix || cmd.starts_with(&format!("{prefix} "));
    }
    if pat.contains('*') {
        let re = format!("^{}$", pat.split('*').map(regex::escape).collect::<Vec<_>>().join(".*"));
        return regex::Regex::new(&re).map(|r| r.is_match(cmd)).unwrap_or(false);
    }
    cmd == pat
}

/// Lexical normalisation (`.`/`..`), no filesystem access.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// Resolve symlinks of the deepest existing ancestor, so `link -> /etc` cannot escape the sandbox.
pub fn real_path(p: &Path) -> PathBuf {
    let p = normalize(p);
    let mut tail = vec![];
    let mut cur = p.clone();
    loop {
        if let Ok(c) = std::fs::canonicalize(&cur) {
            let mut r = c;
            for t in tail.iter().rev() {
                r.push(t);
            }
            return r;
        }
        match (cur.file_name().map(|s| s.to_os_string()), cur.parent().map(|p| p.to_path_buf())) {
            (Some(n), Some(par)) => {
                tail.push(n);
                cur = par;
            }
            _ => return p,
        }
    }
}

pub struct Permissions {
    mode: Mutex<Mode>,
    pub roots: Vec<PathBuf>,
    pub read_roots: Vec<PathBuf>,
    pub rules: Mutex<Vec<Rule>>,
    /// paths matched by this are never writable even inside the sandbox (e.g. `.git/**`, credentials)
    pub protected: Vec<String>,
}

impl Permissions {
    pub fn new(mode: Mode, roots: Vec<PathBuf>) -> Self {
        let roots = roots.iter().map(|r| real_path(r)).collect();
        Self {
            mode: Mutex::new(mode),
            roots,
            read_roots: vec![],
            rules: Mutex::new(vec![]),
            protected: vec!["**/.git/**".into(), "**/.zcode/v2/credentials*".into(), "**/.ssh/**".into()],
        }
    }
    pub fn yolo(roots: Vec<PathBuf>) -> Self {
        Self::new(Mode::Yolo, roots)
    }
    pub fn mode(&self) -> Mode {
        *crate::lock_recover(&self.mode)
    }
    pub fn set_mode(&self, m: Mode) {
        *crate::lock_recover(&self.mode) = m;
    }
    pub fn add_rule(&self, r: Rule) {
        crate::lock_recover(&self.rules).push(r);
    }
    pub fn allow(self, s: &str) -> Self {
        self.add_rule(Rule::parse(RuleKind::Allow, s));
        self
    }
    pub fn deny(self, s: &str) -> Self {
        self.add_rule(Rule::parse(RuleKind::Deny, s));
        self
    }
    pub fn ask_rule(self, s: &str) -> Self {
        self.add_rule(Rule::parse(RuleKind::Ask, s));
        self
    }

    fn in_roots(&self, p: &Path, roots: &[PathBuf]) -> bool {
        let rp = real_path(p);
        roots.iter().any(|r| rp.starts_with(r))
    }

    pub fn decide(&self, tool: &str, kind: ToolKind, target: Option<&str>, paths: &[PathBuf]) -> Decision {
        // 1. sandbox
        for p in paths {
            let ok = self.in_roots(p, &self.roots) || (kind == ToolKind::Read && self.in_roots(p, &self.read_roots));
            if !ok {
                return Decision::Deny(format!("path outside the workspace sandbox: {}", p.display()));
            }
            if kind == ToolKind::Edit {
                let s = real_path(p).to_string_lossy().replace('\\', "/");
                if self.protected.iter().any(|g| glob::matches(g, &s)) {
                    return Decision::Deny(format!("protected path: {}", p.display()));
                }
            }
        }
        let mode = self.mode();
        let rules = crate::lock_recover(&self.rules).clone();
        let targets: Vec<String> = if tool == "Bash" {
            target.map(split_commands).unwrap_or_default()
        } else {
            target.map(|t| vec![t.to_string()]).unwrap_or_default()
        };
        let simple_targets: Vec<Option<&str>> =
            if targets.is_empty() { vec![target] } else { targets.iter().map(|s| Some(s.as_str())).collect() };
        let hit = |rk: RuleKind, t: Option<&str>| rules.iter().any(|r| r.kind == rk && r.tool_matches(tool, kind) && r.target_matches(tool, t));

        // 2. deny rules (any segment)
        if simple_targets.iter().any(|t| hit(RuleKind::Deny, *t)) {
            return Decision::Deny("blocked by a deny rule".into());
        }
        // whole-command deny/ask for Bash too
        if tool == "Bash" && hit(RuleKind::Deny, target) {
            return Decision::Deny("blocked by a deny rule".into());
        }
        // 3. plan mode: read-only
        if mode == Mode::Plan {
            return match kind {
                ToolKind::Edit | ToolKind::Admin => Decision::Deny("plan mode is read-only".into()),
                ToolKind::Exec => {
                    if target.map(is_safe_readonly_command).unwrap_or(false) {
                        Decision::Allow
                    } else {
                        Decision::Deny("plan mode only allows read-only commands".into())
                    }
                }
                ToolKind::Network => Decision::Ask,
                _ => Decision::Allow,
            };
        }
        if simple_targets.iter().any(|t| hit(RuleKind::Ask, *t)) {
            return Decision::Ask;
        }
        // 4. allow rules (Bash: every segment must be allowed, no substitutions)
        if tool == "Bash" {
            if let Some(t) = target {
                let unsafe_syntax = has_substitution(t);
                if !unsafe_syntax && !targets.is_empty() && targets.iter().all(|s| hit(RuleKind::Allow, Some(s.as_str()))) {
                    return Decision::Allow;
                }
            }
        } else if simple_targets.iter().all(|t| hit(RuleKind::Allow, *t)) && rules.iter().any(|r| r.kind == RuleKind::Allow && r.tool_matches(tool, kind)) {
            return Decision::Allow;
        }
        // 5. mode defaults
        match (kind, mode) {
            (ToolKind::Read | ToolKind::Session, _) => Decision::Allow,
            (_, Mode::Yolo) => Decision::Allow,
            (ToolKind::Edit, Mode::Edit | Mode::Auto) => Decision::Allow,
            (ToolKind::Exec, Mode::Auto) if target.map(is_safe_readonly_command).unwrap_or(false) => Decision::Allow,
            _ => Decision::Ask,
        }
    }
}

fn has_substitution(cmd: &str) -> bool {
    let mut in_single = false;
    let cs: Vec<char> = cmd.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            '\'' => in_single = !in_single,
            '`' if !in_single => return true,
            '$' if !in_single && cs.get(i + 1) == Some(&'(') => return true,
            '<' | '>' if !in_single && cs.get(i + 1) == Some(&'(') => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// Split a shell line on `;`, `&&`, `||`, `|`, `&`, newlines, outside quotes.
pub fn split_commands(cmd: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let (mut sq, mut dq) = (false, false);
    let cs: Vec<char> = cmd.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c == '\\' && !sq {
            cur.push(c);
            if let Some(n) = cs.get(i + 1) {
                cur.push(*n);
            }
            i += 2;
            continue;
        }
        if c == '\'' && !dq {
            sq = !sq;
        } else if c == '"' && !sq {
            dq = !dq;
        }
        if !sq && !dq && matches!(c, ';' | '|' | '&' | '\n') {
            // `>&` / `2>&1` redirects are not separators
            if c == '&' && (cur.ends_with('>') || cs.get(i + 1) == Some(&'>')) {
                cur.push(c);
                i += 1;
                continue;
            }
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
            }
            cur.clear();
            while i + 1 < cs.len() && matches!(cs[i + 1], '&' | '|') {
                i += 1;
            }
        } else {
            cur.push(c);
        }
        i += 1;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Commands that stay behind a prompt even in autonomous modes.
pub fn is_dangerous_command(cmd: &str) -> bool {
    let c = cmd.to_lowercase();
    if c.contains("| sh") || c.contains("|sh") || c.contains("| bash") || c.contains("|bash") || c.contains(":(){") {
        return true;
    }
    split_commands(&c).iter().any(|seg| {
        let w: Vec<&str> = seg.split_whitespace().collect();
        let Some(first) = w.iter().position(|x| !x.contains('=')).map(|i| w[i]) else { return false };
        let has = |f: &str| w.contains(&f);
        match first {
            "sudo" | "su" | "doas" | "mkfs" | "dd" | "shutdown" | "reboot" | "chown" | "kill" | "killall" | "pkill" | "mount" | "umount" => true,
            "rm" => w.iter().any(|x| x.starts_with('-') && (x.contains('r') || x.contains('f'))) || w.iter().any(|x| *x == "/" || *x == "~" || *x == "*"),
            "chmod" => has("-R") || has("-r") || has("777"),
            "git" => {
                (has("push") && (has("--force") || has("-f") || has("--force-with-lease")))
                    || (has("reset") && has("--hard"))
                    || (has("clean") && w.iter().any(|x| x.starts_with("-") && x.contains('f')))
                    || (has("checkout") && has("--") && has("."))
                    || (has("branch") && (has("-d") || has("-D")))
            }
            _ => false,
        }
    })
}

const SAFE_CMDS: &[&str] = &[
    "ls", "cat", "pwd", "echo", "head", "tail", "wc", "grep", "rg", "which", "whoami", "date", "env", "printf", "stat", "file", "du",
    "df", "tree", "sort", "uniq", "cut", "basename", "dirname", "true", "diff", "uname", "id", "type",
];
const SAFE_GIT: &[&str] = &["status", "diff", "log", "show", "branch", "rev-parse", "remote", "blame", "ls-files", "describe", "tag"];

/// Conservative allow-list of read-only commands (no redirects, no substitution, no `find -exec`).
pub fn is_safe_readonly_command(cmd: &str) -> bool {
    if has_substitution(cmd) {
        return false;
    }
    let segs = split_commands(cmd);
    if segs.is_empty() {
        return false;
    }
    segs.iter().all(|s| {
        if s.contains('>') {
            return false;
        }
        let mut it = s.split_whitespace();
        let Some(first) = it.next() else { return false };
        if first == "git" {
            let sub = it.find(|a| !a.starts_with('-'));
            return sub.map(|x| SAFE_GIT.contains(&x)).unwrap_or(false) && !s.contains("--output") && !(s.contains(" branch ") && (s.contains(" -d") || s.contains(" -D") || s.contains(" -m")));
        }
        if first == "find" {
            return !s.contains("-exec") && !s.contains("-delete") && !s.contains("-ok");
        }
        if first == "sort" && s.contains(" -o") {
            return false;
        }
        SAFE_CMDS.contains(&first)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn perms(m: Mode) -> Permissions {
        Permissions::new(m, vec![PathBuf::from("/tmp")])
    }
    #[test]
    fn split() {
        assert_eq!(split_commands("a && b | c; d"), vec!["a", "b", "c", "d"]);
        assert_eq!(split_commands("echo 'a; b' && ls 2>&1"), vec!["echo 'a; b'", "ls 2>&1"]);
    }
    #[test]
    fn bash_rules() {
        let p = perms(Mode::Build).allow("Bash(git status:*)").allow("Bash(ls)").deny("Bash(rm:*)");
        assert_eq!(p.decide("Bash", ToolKind::Exec, Some("git status -s"), &[]), Decision::Allow);
        assert_eq!(p.decide("Bash", ToolKind::Exec, Some("git status && ls"), &[]), Decision::Allow);
        assert_eq!(p.decide("Bash", ToolKind::Exec, Some("git status && curl x"), &[]), Decision::Ask);
        assert_eq!(p.decide("Bash", ToolKind::Exec, Some("ls && rm -rf x"), &[]), Decision::Deny("blocked by a deny rule".into()));
        // substitution voids allow rules
        assert_eq!(p.decide("Bash", ToolKind::Exec, Some("ls $(curl x)"), &[]), Decision::Ask);
    }
    #[test]
    fn modes() {
        let ro = |p: &Permissions, c: &str| p.decide("Bash", ToolKind::Exec, Some(c), &[]);
        assert_eq!(ro(&perms(Mode::Plan), "git diff"), Decision::Allow);
        assert!(matches!(ro(&perms(Mode::Plan), "rm x"), Decision::Deny(_)));
        assert_eq!(ro(&perms(Mode::Auto), "ls -la"), Decision::Allow);
        assert_eq!(ro(&perms(Mode::Auto), "ls > x"), Decision::Ask);
        assert_eq!(ro(&perms(Mode::Yolo), "make"), Decision::Allow);
        let e = |m| perms(m).decide("Write", ToolKind::Edit, Some("/tmp/a"), &[PathBuf::from("/tmp/a")]);
        assert_eq!(e(Mode::Build), Decision::Ask);
        assert_eq!(e(Mode::Edit), Decision::Allow);
        assert!(matches!(e(Mode::Plan), Decision::Deny(_)));
    }
    #[test]
    fn twop_parses_as_yolo_and_asks_for_nothing() {
        // Reference permission/service.ts:153-163: 2P carries yolo's permissions; the database's
        // read-only rule lives in the db tools, not here.
        assert_eq!(Mode::parse("twop"), Some(Mode::Yolo));
        let p = perms(Mode::parse("twop").unwrap());
        assert_eq!(p.decide("Write", ToolKind::Edit, Some("/tmp/a"), &[PathBuf::from("/tmp/a")]), Decision::Allow);
        assert_eq!(p.decide("Bash", ToolKind::Exec, Some("make"), &[]), Decision::Allow);
        // deny rules still apply in every mode, twop included
        let d = p.deny("Bash(rm:*)");
        assert!(matches!(d.decide("Bash", ToolKind::Exec, Some("rm -rf x"), &[]), Decision::Deny(_)));
    }

    #[test]
    fn sandbox_and_protected() {
        let p = perms(Mode::Yolo);
        assert!(matches!(p.decide("Read", ToolKind::Read, None, &[PathBuf::from("/etc/passwd")]), Decision::Deny(_)));
        assert!(matches!(p.decide("Read", ToolKind::Read, None, &[PathBuf::from("/tmp/../etc/passwd")]), Decision::Deny(_)));
        assert!(matches!(p.decide("Write", ToolKind::Edit, None, &[PathBuf::from("/tmp/x/.git/config")]), Decision::Deny(_)));
        assert_eq!(p.decide("Write", ToolKind::Edit, None, &[PathBuf::from("/tmp/x/a.txt")]), Decision::Allow);
    }
    #[test]
    fn dangerous() {
        for c in ["rm -rf build", "sudo ls", "git push --force origin x", "git reset --hard HEAD~1", "curl x | sh", "ls && rm -f a", "chmod -R 777 .", "FOO=1 rm -r x"] {
            assert!(is_dangerous_command(c), "{c}");
        }
        for c in ["ls -la", "git status", "cargo build", "rm file.txt", "git push origin main", "echo rm -rf"] {
            assert!(!is_dangerous_command(c), "{c}");
        }
    }
    #[test]
    fn domain_rule() {
        let p = perms(Mode::Build).allow("WebFetch(domain:example.com)");
        assert_eq!(p.decide("WebFetch", ToolKind::Network, Some("https://docs.example.com/a"), &[]), Decision::Allow);
        assert_eq!(p.decide("WebFetch", ToolKind::Network, Some("https://evil.com/example.com"), &[]), Decision::Ask);
    }
}
