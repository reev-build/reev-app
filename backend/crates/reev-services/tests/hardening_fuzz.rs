//! Step-3 hardening: deterministic fuzz + property tests for the ported parsers and the
//! providers_api proxy routing. No external fuzz crates (offline dep set); a small xorshift
//! PRNG drives reproducible random inputs.
use reev_services::command_file_parser::{generate_command_file_content, parse_command_file, CommandFileConfig};
use reev_services::providers_api::{resolve_host_proxy_for_url, HostApiNetworkOptions, HostProxyRoute};
use reev_services::settings_sync::{parse_toml, read_skill_metadata_from_markdown};
use serde_json::{json, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn pick<'a>(&mut self, items: &'a [&'a str]) -> &'a str {
        items[(self.next() % items.len() as u64) as usize]
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn string(&mut self, alphabet: &[&str], max_len: u64) -> String {
        let n = self.below(max_len);
        (0..n).map(|_| self.pick(alphabet)).collect()
    }
}

const FRONTMATTER_ALPHABET: &[&str] = &[
    "-", ":", "\n", " ", "  ", "\t", "a", "B", "1", "_", "description", "argument-hint", "key",
    "value", "---", "prompt text", "caf\u{e9}", "\u{4e2d}\u{6587}", "/", "\\", ".md", "#", "[", "]", "\"", "'",
];

// ---------- command_file_parser ----------
#[test]
fn fuzz_parse_command_file_never_panics() {
    let mut rng = Rng(0x5EED_0001);
    for _ in 0..6000 {
        let content = rng.string(FRONTMATTER_ALPHABET, 60);
        let path = rng.string(&["a", "/", "\\", ".md", "cmd", "x"], 8);
        let parsed = parse_command_file(&content, &path);
        if let Some(p) = parsed {
            // invariants on success: name is "/" + basename without .md, content holds the body
            assert!(p.name.starts_with('/'));
            assert_eq!(p.file_path, path);
            assert_eq!(p.prompt, p.content.trim().to_string());
            // metadata keys only come from frontmatter lines, never from the body
            if p.description.is_some() || p.argument_hint.is_some() {
                assert!(content.split('\n').any(|l| l.trim() == "---"));
            }
        }
    }
}

#[test]
fn command_file_generate_parse_round_trip() {
    let mut rng = Rng(0x5EED_0002);
    let values = ["simple description", "with: colon", "trim  ", "caf\u{e9}", "x y z"];
    for _ in 0..500 {
        let config = CommandFileConfig {
            prompt: rng.string(&["do ", "the ", "thing", "\n", "  "], 12),
            description: if rng.below(3) == 0 { None } else { Some(rng.pick(&values).to_string()) },
            argument_hint: if rng.below(3) == 0 { None } else { Some(rng.pick(&values).to_string()) },
        };
        let content = generate_command_file_content(&config, None);
        let parsed = parse_command_file(&content, "cmd/test.md").expect("generated content must parse");
        assert_eq!(parsed.name, "/test");
        assert_eq!(parsed.prompt, config.prompt.trim().to_string());
        let expect_desc = config.description.as_ref().map(|d| d.trim()).filter(|d| !d.is_empty());
        let expect_hint = config.argument_hint.as_ref().map(|h| h.trim()).filter(|h| !h.is_empty());
        assert_eq!(parsed.description.as_deref(), expect_desc);
        assert_eq!(parsed.argument_hint.as_deref(), expect_hint);
        // regeneration over existing content is stable (idempotent)
        let again = generate_command_file_content(&config, Some(&content));
        assert_eq!(again, content);
    }
}

#[test]
fn command_file_generate_preserves_other_frontmatter() {
    let existing = "---\nauthor: me\ndescription: old\n  continued line\nmodel: opus\n---\nold body";
    let config = CommandFileConfig { prompt: "new body".into(), description: Some("new desc".into()), argument_hint: None };
    let out = generate_command_file_content(&config, Some(existing));
    assert!(out.contains("author: me"), "unrelated keys survive");
    assert!(out.contains("model: opus"));
    assert!(!out.contains("old"), "replaced key and its continuation lines are dropped");
    assert!(out.contains("description: new desc"));
    assert!(out.ends_with("new body"));
}

// ---------- settings_sync parse_toml ----------
const TOML_ALPHABET: &[&str] = &[
    "[", "]", "[[", "]]", "=", "\n", " ", "#", "\"", "'", "\\", ".", "a", "key", "1", "1.5", "-",
    "true", "false", "[a.b]", "x = ", "\"str\"", "{", "}", ",", "[1, 2]", "\u{4e2d}", "\t",
];
#[test]
fn fuzz_parse_toml_never_panics() {
    let mut rng = Rng(0x5EED_0003);
    for _ in 0..6000 {
        let src = rng.string(TOML_ALPHABET, 50);
        let _ = parse_toml(&src);
    }
}

#[test]
fn parse_toml_structured_documents() {
    let mut rng = Rng(0x5EED_0004);
    for i in 0..500 {
        let table = format!("t{i}");
        let int_v = rng.below(1000) as i64;
        let float_v = rng.below(1000) as i64 as f64 + 0.5;
        let src = format!(
            "[{table}]\nkey = \"value{i}\"\nnum = {int_v}\nf = {float_v}\nb = {b}\narr = [1, \"two\", true]\ninl = {{ a = 1 }}\n",
            b = if rng.below(2) == 0 { "true" } else { "false" },
        );
        let v = parse_toml(&src).unwrap_or_else(|| panic!("document must parse: {src}"));
        assert_eq!(v[&table]["key"], json!(format!("value{i}")));
        assert_eq!(v[&table]["num"], json!(int_v));
        assert_eq!(v[&table]["f"], json!(float_v));
        assert_eq!(v[&table]["arr"], json!([1, "two", true]));
        assert_eq!(v[&table]["inl"], json!({"a": 1}));
    }
    // dotted headers nest
    let v = parse_toml("[a.b.c]\nx = 1").unwrap();
    assert_eq!(v["a"]["b"]["c"]["x"], json!(1));
    // literal strings keep backslashes
    let v = parse_toml("p = 'C:\\path'").unwrap();
    assert_eq!(v["p"], json!("C:\\path"));
    // malformed inputs return None (the reader's catch-all), never panic
    for bad in ["[unclosed", "x = \"unterminated", "[a", "x = { a = }", "[[a]"] {
        assert!(parse_toml(bad).is_none(), "{bad}");
    }
    // comments and blank lines are skipped
    let v = parse_toml("# hello\n\n x = 1 # tail\n").unwrap();
    assert_eq!(v["x"], json!(1));
}

#[test]
fn fuzz_skill_metadata_never_panics() {
    let mut rng = Rng(0x5EED_0006);
    for _ in 0..6000 {
        let content = rng.string(FRONTMATTER_ALPHABET, 50);
        let (name, desc) = read_skill_metadata_from_markdown(&content, "fallback");
        assert!(!name.is_empty(), "fallback applies when no name is found");
        if let Some(d) = desc {
            assert!(!d.is_empty());
        }
    }
}

// ---------- providers_api proxy routing ----------
const URL_ALPHABET: &[&str] = &[
    "http://", "https://", "ftp://", "example.com", "sub.example.com", "notexample.com", ":8080",
    ":443", "/", "path", "?", "a", ".", "://", " ", "EXAMPLE.COM", "[::1]", "localhost",
];
const PROXY_ALPHABET: &[&str] = &[
    "http://proxy:8080", "proxy:3128", "https://proxy", "socks5://proxy:1080", "not a url",
    "http://", " ", "", "127.0.0.1:8888",
];
const NOPROXY_ALPHABET: &[&str] = &[
    "*", "example.com", ".example.com", "*.example.com", "localhost", "example.com:8080",
    "sub.other.com", ",", " ", "http://example.com", "EXAMPLE.COM", "",
];
fn opts(proxy: Option<&str>, no_proxy: Option<&str>) -> HostApiNetworkOptions {
    HostApiNetworkOptions {
        http_proxy: proxy.map(str::to_string),
        no_proxy: no_proxy.map(str::to_string),
        ca_cert_path: None,
    }
}

#[test]
fn fuzz_proxy_routing_invariants() {
    let mut rng = Rng(0x5EED_0005);
    for _ in 0..6000 {
        let url = rng.string(URL_ALPHABET, 8);
        let proxy = if rng.below(4) == 0 { None } else { Some(rng.pick(PROXY_ALPHABET)) };
        let no_proxy = if rng.below(3) == 0 { None } else { Some(rng.pick(NOPROXY_ALPHABET)) };
        let route = resolve_host_proxy_for_url(&url, &opts(proxy, no_proxy));
        let parsed = url::Url::parse(&url).ok();
        let http_scheme = parsed.as_ref().map(|u| u.scheme() == "http" || u.scheme() == "https").unwrap_or(false);
        match route {
            HostProxyRoute::Direct { no_proxy_matched } => {
                if !http_scheme {
                    assert!(!no_proxy_matched, "non-http URLs never match no_proxy");
                }
                if no_proxy_matched {
                    // matched implies: the same call without no_proxy must not report a match
                    let without = resolve_host_proxy_for_url(&url, &opts(proxy, None));
                    assert!(!matches!(without, HostProxyRoute::Direct { no_proxy_matched: true }));
                }
            }
            HostProxyRoute::Proxy { proxy_url } => {
                assert!(http_scheme, "proxy only for http(s)");
                assert!(proxy_url.starts_with("http://") || proxy_url.starts_with("https://"));
                assert!(url::Url::parse(&proxy_url).is_ok());
                assert!(proxy.is_some(), "a proxy route needs a configured proxy");
            }
            HostProxyRoute::Invalid { reason } => {
                assert_eq!(reason, "Configured Host proxy URL is invalid");
                assert!(http_scheme);
                assert!(proxy.map(|p| !p.trim().is_empty()).unwrap_or(false));
            }
        }
    }
}

#[test]
fn proxy_routing_specific_rules() {
    // star matches everything
    assert_eq!(
        resolve_host_proxy_for_url("https://anything.example/", &opts(Some("http://p:1"), Some("*"))),
        HostProxyRoute::Direct { no_proxy_matched: true }
    );
    // suffix rules
    for rule in ["example.com", ".example.com", "*.example.com", "http://example.com", "EXAMPLE.COM"] {
        assert_eq!(
            resolve_host_proxy_for_url("http://sub.example.com/", &opts(Some("http://p:1"), Some(rule))),
            HostProxyRoute::Direct { no_proxy_matched: true },
            "{rule}"
        );
    }
    // suffix must not overmatch
    assert_eq!(
        resolve_host_proxy_for_url("http://notexample.com/", &opts(Some("http://p:1"), Some("example.com"))),
        HostProxyRoute::Proxy { proxy_url: "http://p:1/".into() }
    );
    // scheme-only port defaults: https -> 443
    assert_eq!(
        resolve_host_proxy_for_url("https://example.com/", &opts(Some("http://p:1"), Some("example.com:443"))),
        HostProxyRoute::Direct { no_proxy_matched: true }
    );
    assert_eq!(
        resolve_host_proxy_for_url("https://example.com/", &opts(Some("http://p:1"), Some("example.com:80"))),
        HostProxyRoute::Proxy { proxy_url: "http://p:1/".into() }
    );
    // schemeless proxy gets http:// prepended; socks5 and unparseable are invalid
    assert_eq!(
        resolve_host_proxy_for_url("http://x/", &opts(Some("proxy:3128"), None)),
        HostProxyRoute::Proxy { proxy_url: "http://proxy:3128/".into() }
    );
    assert!(matches!(
        resolve_host_proxy_for_url("http://x/", &opts(Some("socks5://proxy:1080"), None)),
        HostProxyRoute::Invalid { .. }
    ));
    assert!(matches!(
        resolve_host_proxy_for_url("http://x/", &opts(Some("http://"), None)),
        HostProxyRoute::Invalid { .. }
    ));
    // blank proxy means direct
    assert_eq!(
        resolve_host_proxy_for_url("http://x/", &opts(Some("  "), None)),
        HostProxyRoute::Direct { no_proxy_matched: false }
    );
    // invalid request URL and non-http scheme are direct without a match
    assert_eq!(
        resolve_host_proxy_for_url("not a url", &opts(Some("http://p:1"), Some("*"))),
        HostProxyRoute::Direct { no_proxy_matched: false }
    );
    assert_eq!(
        resolve_host_proxy_for_url("ftp://example.com/", &opts(Some("http://p:1"), Some("*"))),
        HostProxyRoute::Direct { no_proxy_matched: false }
    );
}
