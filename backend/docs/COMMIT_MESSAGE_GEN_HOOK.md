# Commit message generator host hook

`review/generateCommitMessage` produces the seed text for the review UI's
commit box. The original TS generator is LLM-based
(`gitCommitMessageGenerator.ts`); the hub has no model provider, so the LLM
lives behind a host hook that the engine/models lane plugs in.

## Contract

Register at hub startup:

```rust
reev_protocol::services::review_github::set_commit_message_gen(
    std::sync::Arc::new(|diff_summary: &str| -> Result<String, String> {
        // call the model, return the commit message
    })
);
```

- Input: a **scrubbed, size-capped diff summary**. One `status path` line per
  changed file (status: added/modified/deleted/renamed/binary), truncated to
  12000 chars (`... (N more files)` tail marker). It contains no file
  contents and no diff hunks.
- Before any hook call, the summary passes `reev_snapshots::scan_text`. If
  the scan trips, the hook is NOT called and the deterministic fallback is
  used. Diff text sent to a model never carries a matched secret.
- Output: the commit message, single string. It is returned as
  `{message, generated: true}`; the UI treats it as editable and never
  overwrites user input.
- Empty/whitespace results and any `Err` fall back to the deterministic
  generator ("Update a.txt" / "Update N files") with `{message}` (no
  `generated` flag). Not registering a hook is a normal configuration.

## Deterministic fallback

Single selected file: `Update <path>`. Multiple: `Update <N> files`.

## Secrets (GitHub token)

`review/hasGithubToken`, `review/createPullRequest`, `review/ciStatus` read
the GitHub token only through `SecretResolver`:

```rust
reev_protocol::services::review_github::set_secret_resolver(
    std::sync::Arc::new(MyVaultResolver)   // get("github") -> token
);
```

The services lane owns the vault-backed implementation. The token is never
logged and never returned over the wire; egress is api.github.com only. A
`REEV_DEV_GITHUB_TOKEN` env fallback exists solely behind the non-default
`debug-secrets` cargo feature for local dev.
