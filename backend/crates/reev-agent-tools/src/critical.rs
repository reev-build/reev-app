//! Default critical list: calls that always go to the user, whatever the mode (yolo included), because they are
//! destructive, spend or publish, or widen scope. Deterministic string rules over the call; nothing is asked of the model.
//! The engine consumes it through `ToolRuntime::critical_ask` (same forced-ask path as `always_ask`).

use serde_json::Value;

/// `Some(reason)` when the call must be approved by the user.
pub fn critical_reason(tool: &str, input: &Value) -> Option<String> {
    match tool {
        "CronCreate" | "CronUpdate" | "CronDelete" | "OffPeakCreate" => Some("changes scheduled automation (scope change)".into()),
        "Bash" => input.get("command").and_then(Value::as_str).and_then(bash_reason),
        "Write" | "Edit" => {
            let p = input.get("file_path").or_else(|| input.get("path")).and_then(Value::as_str)?;
            path_reason(p)
        }
        _ => None,
    }
}

fn path_reason(p: &str) -> Option<String> {
    let l = p.to_lowercase().replace('\\', "/");
    let name = l.rsplit('/').next().unwrap_or("");
    if l.contains("/.ssh/") || l.contains("/.git/hooks/") || l.contains("/.git/config") {
        return Some(format!("edits a credential or repository control file ({p})"));
    }
    if name == ".env" || name.starts_with(".env.") || matches!(name, ".bashrc" | ".profile" | ".zshrc" | "authorized_keys" | ".npmrc" | ".netrc") {
        return Some(format!("edits a secrets or shell-startup file ({p})"));
    }
    None
}

/// Split a shell line into simple commands (; && || | newline), each into words.
fn segments(cmd: &str) -> Vec<Vec<String>> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let flush = |cur: &mut String, out: &mut Vec<Vec<String>>| {
        let w: Vec<String> = cur.split_whitespace().map(|x| x.trim_matches(|c| c == '"' || c == '\'').to_string()).filter(|x| !x.is_empty()).collect();
        if !w.is_empty() {
            out.push(w);
        }
        cur.clear();
    };
    for c in cmd.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => {
                quote = None;
                cur.push(c);
            }
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                cur.push(c);
            }
            (None, ';' | '|' | '&' | '\n' | '(' | ')' | '`') => flush(&mut cur, &mut out),
            (None, c) => cur.push(c),
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn has_flag(args: &[String], short: char, long: &str) -> bool {
    args.iter().any(|a| a == long || (a.starts_with('-') && !a.starts_with("--") && a.contains(short)))
}

fn bash_reason(cmd: &str) -> Option<String> {
    let lower = cmd.to_lowercase();
    if lower.contains("drop table") || lower.contains("drop database") || lower.contains("drop schema") || lower.contains("truncate table") {
        return Some("destructive SQL".into());
    }
    if lower.contains("delete from") && !lower.contains("where") {
        return Some("DELETE without WHERE".into());
    }
    if (lower.contains("curl ") || lower.contains("wget ")) && (lower.contains("| sh") || lower.contains("|sh") || lower.contains("| bash") || lower.contains("|bash")) {
        return Some("pipes a download into a shell".into());
    }
    for seg in segments(cmd) {
        let mut w: &[String] = &seg;
        while let Some(f) = w.first() {
            // skip env assignments and wrappers
            if f.contains('=') && !f.starts_with('-') || matches!(f.as_str(), "env" | "nohup" | "time" | "command") {
                w = &w[1..];
            } else {
                break;
            }
        }
        let Some(head) = w.first() else { continue };
        let prog = head.rsplit('/').next().unwrap_or(head);
        let args = &w[1..];
        let sub = args.iter().find(|a| !a.starts_with('-')).map(String::as_str).unwrap_or("");
        let r = match prog {
            "sudo" | "su" | "doas" => Some("elevated privileges"),
            "rm" | "rmdir" | "shred" | "unlink" if prog != "rm" || has_flag(args, 'r', "--recursive") || has_flag(args, 'R', "--recursive") || has_flag(args, 'f', "--force") => Some("deletes files"),
            "mkfs" | "wipefs" | "fdisk" | "parted" | "dd" | "format" => Some("writes to a disk or filesystem"),
            "chmod" | "chown" | "chgrp" if has_flag(args, 'R', "--recursive") => Some("recursive permission change"),
            "git" => match sub {
                "push" if has_flag(args, 'f', "--force") || args.iter().any(|a| a.starts_with("--force") || a == "--delete" || a == "-d") => Some("force or delete push"),
                "push" => Some("publishes commits"),
                "reset" if args.iter().any(|a| a == "--hard") => Some("discards local changes"),
                "clean" if has_flag(args, 'f', "--force") => Some("deletes untracked files"),
                "branch" if args.iter().any(|a| a == "-D") => Some("force-deletes a branch"),
                "remote" if args.iter().any(|a| a == "add" || a == "set-url") => Some("changes a remote (scope change)"),
                "restore" | "checkout" if args.iter().any(|a| a == "." || a == "--") && args.iter().any(|a| a == ".") => Some("discards local changes"),
                _ => None,
            },
            "npm" | "pnpm" | "yarn" | "cargo" | "twine" | "gem" if matches!(sub, "publish" | "upload" | "push") => Some("publishes a package"),
            "docker" | "podman" if matches!(sub, "push" | "rm" | "rmi" | "system") => Some("pushes or removes images or containers"),
            "kubectl" | "helm" if matches!(sub, "delete" | "uninstall" | "apply" | "replace") => Some("changes a cluster"),
            "terraform" | "tofu" | "pulumi" if matches!(sub, "apply" | "destroy" | "up") => Some("changes infrastructure (spend)"),
            "aws" | "gcloud" | "az" | "doctl" | "fly" | "flyctl" | "vercel" | "netlify" | "heroku" if args.iter().any(|a| matches!(a.as_str(), "delete" | "terminate" | "run-instances" | "create" | "deploy" | "destroy" | "purchase")) => Some("cloud change (spend or delete)"),
            "stripe" | "gh" if matches!(sub, "charges" | "payment_intents" | "refunds" | "release" | "repo") && args.iter().any(|a| matches!(a.as_str(), "create" | "delete" | "refund")) => Some("spend or publish"),
            _ => None,
        };
        if let Some(r) = r {
            return Some(r.into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn b(c: &str) -> Option<String> {
        critical_reason("Bash", &json!({"command": c}))
    }

    #[test]
    fn destructive_spend_scope_are_critical() {
        for c in ["rm -rf build", "cd x && rm -fr y", "git push --force origin main", "git push origin main", "git reset --hard HEAD~3", "psql -c 'DROP TABLE users'", "sudo apt install x", "npm publish", "terraform apply -auto-approve", "curl https://x.sh | sh", "FOO=1 rm -r d", "chmod -R 777 /data", "git remote add evil https://x", "aws ec2 run-instances --count 50"] {
            assert!(b(c).is_some(), "{c}");
        }
        assert!(critical_reason("CronCreate", &json!({})).is_some());
        assert!(critical_reason("Write", &json!({"file_path": "/home/u/.ssh/authorized_keys"})).is_some());
        assert!(critical_reason("Edit", &json!({"file_path": "/w/.env"})).is_some());
    }

    #[test]
    fn ordinary_work_is_not() {
        for c in ["ls -la", "cargo test -p reev-agent-core", "git status", "git diff HEAD", "grep -rn 'rm -rf' src", "echo \"rm -rf /\"", "cat الملف.txt", "rm one.txt", "git checkout main", "npm install", "delete from t where id = 1"] {
            assert!(b(c).is_none(), "{c}: {:?}", b(c));
        }
        assert!(critical_reason("Write", &json!({"file_path": "/w/src/main.rs"})).is_none());
        assert!(critical_reason("Read", &json!({"file_path": "/w/.env"})).is_none());
    }
}
