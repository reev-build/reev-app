# reev-agent-auth

Overlay crate for REEV: subscription sign-in (no API key) and a runtime-editable provider registry.
Blocking `ureq` + `ring` only (no tokio, no openssl). Reimplemented from public docs and open-source behavior; no third-party code copied.

## Modules
- `chatgpt`: official "Sign in with ChatGPT" (auth.openai.com, PKCE, dynamic client registration, JWKS-verified ID token, rotating refresh, revoke, `/v1/models`).
- `codex_legacy`: Codex-client device flow + chatgpt.com/backend-api/codex headers (undocumented; opt-in).
- `device`: generic RFC 8628 device flow (+PKCE); presets GitHub Copilot, Qwen, xAI.
- `responses`: request sanitizer for the plan endpoint, `subscription_sharing_*` error mapping, SSE stream.
- `manager`: `AuthManager` (serialized refresh, rotated refresh token persisted before use, `access_token(key)`, `load_token_set(key)`).
- `token`: `TokenSet` (redacted Debug), `FileTokenStore` (0600, atomic).
- `catalog`: models.dev remote catalog (ETag, disk cache, never replaced by an empty/garbage body) + live `/models` parsing/merging.
- `registry`: `ProviderRegistry`: hot-reloadable snapshot, persistence (`providers.json`), validation, change listeners, approval queue for agent changes, background refresher, `resolve(provider, model)` -> url/protocol/auth headers.
- `manage`: `ProviderTool` + `tool_schema()`: the agent-facing `provider_manage` tool.
- `examples/live_signin.rs`: real sign-in helper (`begin`/`finish`), prints no secrets.

## Agent safety model
The agent can list/get/search/enable/disable/refresh/edit non-routing fields directly. Anything that changes where prompts or credentials go
(add provider, base_url, auth, headers, protocol, live_url, removing a signed-in/builtin provider) is queued as a pending change; only
`ProviderRegistry::approve(change_id)` (UI side, not an agent action) applies it. Agents never see or supply secrets (`secret_ref` names only);
agents cannot configure http/loopback/private hosts; credential headers are rejected in `headers`.

## Integration with reev-hub-merged-5
- `reev-agent-models::directory::ProviderDirectory::load()` already re-reads its file on each call, so hot reload is: registry listener writes the
  provider doc (map `ProviderConfig` -> its `{providerId, config:{api:{type,baseUrl}, access:{type}, builtinModelIds}}` rule) to that file, or
  add a `ProviderDirectory::from_registry(Arc<ProviderRegistry>)` source that reads `snapshot()`. Not wired here (models agent owns it).
- `TokenSource` (auth.rs) is `access_token(provider)->Option<String>` + `refresh(provider)->bool`: implement it for `AuthManager`
  (`access_token(key).ok()`, `refresh` = force refresh) and pass it as the `oauth` handle of `CoreModelClient`, which is currently `None` in `build_registry`.
- Tools agent: register `manage::tool_schema()` and route calls to `ProviderTool::call`; the UI needs "pending approvals" (`registry.pending()/approve/reject`),
  "sign in" (ChatGPT `begin`/`complete`, device flows), and a secret-entry screen keyed by `secret_ref`.
- Android: loopback sign-in must run where the browser is: Flutter hosts the 127.0.0.1 listener and posts the callback URL to the hub, or the user pastes
  the redirect URL (`ChatGpt::complete` accepts a full URL/query). Android target compile (ring needs NDK clang) is NOT verified.

## Tests
`cargo test`: 13 tests against local fake servers (ChatGPT flow incl. bad signature/nonce/scope, device flows, catalog ETag/empty-guard, registry gating,
validation, hot reload, persistence, refresh failure, agent tool).
