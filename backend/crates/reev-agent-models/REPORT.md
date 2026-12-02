# reev-agent-models (track B: model providers)
Needs reev-agent-core (sibling overlay) in the workspace: `CoreModelClient` implements its `ModelClient`.
Zero registration lines: workspace `members = ["crates/*"]`.
Native trait for other callers: `ModelProvider::stream_turn(&TurnRequest,&CancelToken,sink) -> TurnResult`.
Ported: option maps (restricted CEL + JSON merge patch, ownership conflicts), builtin model rules (context window, reasoning values, maps),
Anthropic Messages / OpenAI Chat / OpenAI Responses SSE clients, tool-call assembly + truncated-JSON repair, thinking blocks with signatures,
usage + cache tokens, retry/backoff/Retry-After, 401 refresh hook, cancel, API-key + OAuth auth, provider directory (personal file + builtin templates/account providers).
Not ported: google-liveapi (WebSocket), model discovery (/models), off-peak/highspeed account headers, reasoning->history replay for non-Anthropic, image output.
Android: `--no-default-features --features net` builds clean on aarch64 NDK r26d; default features add `tools` (web_net) which pulls termios via portable-pty (needs the existing Android termios patch).
Android: `--no-default-features --features net` builds clean on aarch64 NDK r26d; default adds `tools` (web_net), which pulls termios via portable-pty (needs the existing Android termios patch).
OAuth: pass `Arc<Services>` or `Arc<OAuthService>` as `Arc<dyn TokenSource>` (no reev-services change). `CoreModelClient::catalog()` feeds settings.model.available.
Also: `web_net::UreqHttpClient` (impl tools `HttpClient`; same-host redirects followed, cross-host returned unrequested) and
`web_net::NativeWebSearch` (impl `SearchProvider`; provider-native `web_search_20250305` via the selected Anthropic-compatible provider).
`CoreModelClient::context_window(model, selection)` / `model_info(..)` expose per-model context window for `EngineConfig.context_window`.

## Overlay 4/5
- ProviderDirectory hot reload: upsert/update/remove/list_managed, remote catalog (ETag, offline cache), generation + on_change.
- `admin_impl::DirectoryProviderAdmin` implements `reev_agent_tools::admin::ProviderAdmin` (feature `tools`): flat secret-free configs, `refresh(id)` GETs `<baseUrl>/models`, `refresh("catalog")` re-fetches the remote catalog. `set_api_key` is UI-only.
- ChatGPT plan provider `account:chatgpt-plan` (Responses API, Codex backend, TokenSource::extra_headers). Wire details unverified live.

## Overlay 4 (on merged-7)
- `registry_bridge` (feature `auth`, off by default): `AuthTokenSource` (AuthManager + vault secrets as TokenSource, plus `chatgpt-account-id` from the stored account), `sync_registry(dir, registry)` (mirrors registry providers into the ProviderDirectory, hot reload on every registry change), `RegistryProviderAdmin` (ProviderAdmin over the registry; agent changes go through the registry's approval queue).
- New access type `token-source` (accountType = OAuth key, or `secret:<vault name>`); no credentials are copied into rules.
- `reev-agent-auth` crate is included unchanged only so the optional path dependency resolves.
- `DirectoryProviderAdmin` (feature `tools`) is the registry-less variant.
- Mixed-protocol providers (OpenCode Zen) are mirrored as one rule per protocol: `<id>` plus `<id>~<protocol>`.

## Overlay 6
- ProviderAdmin is the single `call(args)` trait: `DirectoryProviderAdmin` (generic list/add/edit/remove/refresh) and `RegistryProviderAdmin` (native `provider_manage` args, normalizes flat configs, serves the registry's schema).
- Catch-all openai-chat-completions / openai-responses rules no longer send thinking/enable_thinking/reasoning_effort/reasoning for models without a specific rule; chat uses `max_tokens`. Codex/gpt-5/o-series Responses models get reasoning.effort.

## Overlay 7
- Tool-call arguments that are truncated/invalid JSON are no longer repaired: input becomes `{"_arguments_error": msg, "_raw_arguments": raw}` (`decode::args_error`). The runtime must return that error to the model instead of executing.
- Registry model entries default name/tool_call/vision/free/deprecated (`#[serde(default)]` on auth's ModelEntry, plus normalization in the admin adapter).
- DirectoryProviderAdmin::call queues add and endpoint/auth/header edits as needs_approval; UI calls approve/reject/pending.

## Overlay 9 (gap items, on merged-19)
- `routing`: RoutingModelClient/RoutePolicy: cheap vs hard turns, sticky per user turn (keeps the model's cache), escalation on tool error, failover to hard.
- `shape`: stable tool order and canonical schemas (applied in the adapter) so the cached prefix does not move.
- `telemetry`: MeteredClient: per-turn tokens, cache-hit ratio, TTFT, reasoning tokens (estimated when the provider omits them), prefix-stability check (first differing message), Summary with warm-turn hit ratio and `meets_cache_target(0.9)`.
- `compaction`: BackgroundCompactor + Summarizer/ModelSummarizer: summary precomputed at the soft threshold, applied at the hard threshold or when the cache is already cold (idle >= TTL); chained summaries; emits the core's compactSummary message.
- Not yet: keepalive pings, gzip bodies, SSE keepalive, spend limits, native provider compaction.

## Overlay 10 (keepalive warming, hit-rate surface, thread overrides)
- `warm.rs` WarmingClient: replays the last request per conversation at 90% of cache TTL with a 16-token cap (identical prefix), max 2 pings per idle period, `tick(now)` + optional `spawn(secs)` thread. `CoreModelClient::stream_limited` carries the cap, so `ModelRequest` is unchanged.
- `telemetry.rs` Summary: `latest_hit_rate`, `weighted_hit_rate` (token-weighted) for the context meter.
- `overrides.rs` OverrideClient: thread-only model selection / effort overrides.

## Overlay 11 (usage backend, Arabic input, per-provider cache shaping)
- `usage.rs`: SQLite UsageStore (events/tools/conns/prices/rollups), RPC `UsageStore::call("usage.session|summary|export|alerts|budget.get|budget.set|budget.approve|purge|wipe", args)`, PriceTable from the models.dev catalog (snapshot id per event, plan auth = no dollars), RecordingClient (one event per call, TTFT, bytes, estimated flag, cost) with budget enforcement (warn 80%, hard stop `budget_exceeded` until approved), 90-day retention with rollups, CSV/JSON export, alerts. Needs `rusqlite` (already in workspace via reev-services).
- Kimi `cache_write_tokens` now normalized (prompt_total unchanged). OpenAI/DeepSeek cached subset already subtracted.
- `cache_policy.rs`: Anthropic max 4 breakpoints + optional 1h TTL (first party only), OpenAI `prompt_cache_key`, nothing added elsewhere. `CoreModelClient::set_cache_policy`.
- `arabic.rs`: normalize_input (tatweel, presentation forms, fullwidth; Arabic-Indic digits to ASCII only in code/paths), language_instruction (for an input attachment), TokenFactors (per-model Arabic factor from a probe).
- Known gap: core `Usage` has no cache_creation field, so the adapter folds it into input; per-call cache_creation is 0 in events until core adds it.

## Overlay 12 (tool_choice, mock provider)
- `ToolChoice {Auto, None, Required, Tool(name)}` on `TurnRequest`; Anthropic `{type:none|any|tool}`, Chat/Responses `none|required|{function}`; Auto emits nothing extra (byte-stable). With `none` the tool list stays in the prompt so a compaction call keeps the cache prefix. Through the core: `modelSelection.options.toolChoice` = "none" | "auto" | "required" | {"tool":name}.
- `mock.rs`: built-in provider `mock` (hidden, no key, no network), registered in builtin_providers.json. Model id = script: hello-stream, edit-file-with-diff (Read then Edit on `<root>/hello.py`), permission-prompt (Bash touch), subagent-fan-out (3 parallel `Task`), long-terminal-command (Bash loop, 20 lines), 429-then-retry, context-overflow (fails until a compactSummary is in history). `CoreModelClient::set_mock_root(path)`; `mock::sample_repo_files()` gives the demo repo files.

## Overlay 13 (retry watchdog, gzip, delta T)
- RetryPolicy: `max_total_delay` (150 s, then the error surfaces) and `overload_factor` (529/503 wait 2.5x longer). `HttpModelClient::on_retry` / `CoreModelClient::on_retry(attempt, delay, reason)` for early provider-error reporting before each backoff sleep.
- Gzip request bodies, opt-in: `CoreModelClient::set_gzip(Some(min_bytes))` (pure-Rust flate2 backend). Only for gateways that accept `content-encoding: gzip`; first-party APIs do not document it.
- SSE keepalive: comment lines (`: ping`) are ignored by the parser and reset the transport read timeout (300 s of silence is the stall limit).
- R&D delta T (`Price::gate_pricing/gate_cfg`) folded into usage.rs behind cargo feature `cscontext` (off): merged-19's reev-context has no `cscontext` module yet, so enabling it needs delta S first. Tests for it run with `--features cscontext`.

## Overlay 14 (web_net egress staged)
Tools-lane `web_net.rs` replacement (GuardedResolver pre-flight egress check, `get_no_redirect`, `redirect_location`) is in `src/web_net_egress.rs` behind cargo feature `egress` (off). merged-19's reev-agent-tools has no `egress` module, no `HttpResponse.redirect_location` and no `HttpClient::get_no_redirect`, so it cannot compile yet. When those land: `mv web_net_egress.rs web_net.rs`, delete the feature. Unmodified from the tools lane's file.

## Overlay 15
- Quota banner data: `src/quota.rs` (`QuotaNotice`, `classify`), `UsageStore` quota map, RPC `usage.quota`; set on plan-limit / insufficient-balance errors, cleared on next success.
- modelDiscovery already exists as `DirectoryProviderAdmin::refresh`; new `tests/providers.rs` covers list shapes, auth headers, empty/error, plus built-in plan/highspeed/off-peak providers, catalog and client-config validation.
- Native provider compaction deferred (needs opaque items in core Message/Part); engine summarizer covers all providers.

## Overlay 16 (on merged-24)
- Failover/retry: `tests/failover.rs` (10 tests over a local HTTP server): Retry-After seconds / HTTP-date / `retry-after-ms` (new parsing), 120 s per-hint cap, 529/503 overload factor, attempt bound, total wait budget, status classes, drop before content retried, drop after content never replayed (partial text kept once), cancel during backoff.
- New behaviour: 429 plan-limit / no-balance errors are not retried (`quota_wall` in client.rs); they surface at once for the quota banner.
- Stream resume: a drop after output reached the UI is reported as a retryable `stream` error and not replayed (model output is not deterministic, replay would duplicate or contradict text). Retry before first content is transparent.
- Cost estimate: `estimate.rs` (`estimate_cost`: cached prefix at read price, fresh input, expected output; plan/unpriced give tokens only) and `TokenFactors::observe` (learns the Arabic factor per model from real usage). Tests: default factor within 25% across 1.3 to 1.8 families, within 5% after 3 observed calls, USD within 3%.
- Mock pack: scripts `long-stream`, `quota-error`, `network-drop` (10 total), `scenario_pack()` JSON with expectations per script; `tests/mock_pack.rs`.

## Overlay 17 (on merged-24, includes 15 and 16)
- Timings: `timing.rs` (`Timings`, `ConnectProbe::probe_connect`: DNS + TCP connect once per host, first request charged, later 0, failed host remembered as unknown). `HttpModelClient::last_timings()` (ttfb of the winning attempt, total incl. retries, attempts), `with_connect_ms`. `CoreModelClient::set_connect_probe(bool)` (off by default) and `last_timings()` for the engine's RequestRec (`connect_ms`, `ttfb_ms`). TLS handshake time is not included in connect_ms.
- Cache harness: `cache_harness.rs` (`segments`, `CacheSim`): logical-order prefix compare (tools, system, messages), cache markers and routing keys ignored, per-model, minimum cacheable size. `tests/cache_hit.rs` runs 12-turn conversations on 4 provider targets.
- Fix found by the harness: Anthropic bodies serialised a message as a plain string when it did not hold the cache breakpoint and as a block array when it did, so bytes of the same prefix changed between turns. Every non-empty string content is now emitted as one text block (existing unit test updated).
- Stream fuzz: `tests/stream_fuzz.rs`: random chunking (1 byte to 9 bytes, split Arabic/emoji), malformed frames, truncation at every byte offset for the 3 decoders, random byte damage, truncated tool args flagged and not repaired.

## Overlay 18 (on merged-27)
- **Stream edge suite** `tests/stream_edge.rs`: 5 targets (GLM anthropic-compat, Anthropic, GLM/OpenAI chat, OpenAI responses) x LF/CRLF/CR x 1/3/7/4096-byte pieces: fragmented tool-arg JSON, reasoning deltas, usage only in last chunk, keepalives/comments, Arabic UTF-8 split across chunks, premature EOF, duplicate `[DONE]`. Bug fixed in `client.rs`: events after the terminal event were still decoded and leaked text.
- **Retry-After + breaker**: `retry.rs` reads `retry-after-ms`, `retry-after` (seconds or date), exhausted OpenAI `x-ratelimit-reset-*` and Anthropic `anthropic-ratelimit-*-reset` headers (longest wins). `breaker.rs` `BreakerClient` per provider: 3 failures (unavailable/network/stream/timeout) open it, 30s cooldown doubling to 300s, one half-open probe, rate-limit wait honoured (max 600s), request errors never trip, cancel not counted, mock bypassed. UI state via `on_change`, `snapshot`, RPC `provider.health` / `provider.health.reset` (level + code: ok/degraded/probing/rate_limited/circuit_open). Errors: `circuit_open`, `circuit_half_open`, `rate_limited` (not retryable). Core `ModelError` has no retry_after, so the adapter appends " (retry after Ns)".
- **Capability table** `capabilities.rs`: `lookup` gives context window, max output, tools, vision, cache (Some(true)/None), reasoning, source builtin|default|override. Unknown models now get 128k window / 8192 output (the builtin `.*` rule gave 1M / 128k) via `rules.rs` `has_specific_rule`. User overrides: `CapabilityOverrides` (private JSON file, validated 1k..10M, output <= window), RPC `capabilities.get/list/set/clear`, applied live as last site rules through `ProviderDirectory::set_capability_overrides`, so request clamp, catalog and UI agree.
- **requestAuth** (`auth.rs` `RequestAuth`): `modelSelection.requestAuth {apiKey?, apiKeyId?, accountScope?, headers?}` removed from the selection before lookup, used for that one request only (key replaces stored credential, headers win), never in body/log, secrets redacted from provider errors (`redact_error`), bad shapes are `config` errors.
- **Media** `media.rs`: parses `[Attachment (image|video|pdf): name ref=uri]` / absolute-path form from user text, `MediaResolver` trait (host implements; `CoreModelClient::set_media_resolver`), `LocalResolver` handles `data:` and absolute paths; types come from bytes. Images -> image blocks (5 MB cap, needs vision), pdf -> document block (20 MB, first-party Anthropic/OpenAI only; OpenAI chat `file`, responses `input_file`), video unsupported. Anything refused becomes a short text note, the turn still runs. Deterministic output (cache-stable).
- Tests: `tests/breaker.rs` (16), `tests/stream_edge.rs` (4), `tests/capabilities_media.rs` (14), lib +retry units. Full crate + reev-protocol lib green; aarch64 NDK r26d build passes.

## Overlay 19 (on merged-27 + overlay 18)
- **Smoke harness** `src/bin/smoke.rs` (bin `smoke`, requires feature `net`). Real-key run, one command: `REEV_SMOKE_BASE_URL=... REEV_SMOKE_API_KEY=... REEV_SMOKE_MODEL=GLM-5.3 [REEV_SMOKE_API=anthropic-messages|openai-chat-completions|openai-responses] cargo run -p reev-agent-models --bin smoke -- smoke` records the exact request body the client builds plus the raw SSE reply into `tests/fixtures/smoke/`, then replays it through the full client. Modes: `smoke|record|baseline|replay`. Replay checks decode, usage and request-body drift. Baseline fixtures for all three APIs are committed (offline, no key). Key is never written to disk.
- **Golden bodies** `tests/golden_bodies.rs`: exact Anthropic wire JSON (text always in block form, system as block, cache_control on tools/system/last block, empty tools dropped) and image/document blocks on Anthropic, OpenAI chat and Responses.
- **Token estimate accuracy** `tests/token_estimate.rs`: against a synthetic tokenizer with Arabic factor 1.3/1.5/1.8: uncalibrated within 25% (pure Arabic, English, mixed), probe-calibrated within 5%, `observe` learning and smoothing.
- `tests/smoke_replay.rs`: replays the baselines for all APIs, drift is caught.

## Overlay 20 (models lane: provider runtime, provisioning target, ZCode built-in release)
- `runtime.rs`: `ProviderRuntime` (start idempotent, refresh, status) over an `AccountSource` trait. Account providers (`account:*`, zhipu/chatgpt access) are fail-closed (`access.entitled=false`): not in the catalog, not selectable (Auth 401). A source error falls back to fail-closed; only account rules are accepted from a source. RPC `provider.runtime.status|refresh`.
- `provisioning.rs`: `ProvisioningTarget::apply` behind traits `AccountSettingsTarget`, `CredentialSink`, `PersonalConfigRepo`. Strict v1/v2 envelope schema with zod-style error paths, credential allowlist, verbatim Chinese messages, syncId dedupe state file (private, legacy form read, bad records dropped), order settings CAS -> oauth credentials -> personal config CAS -> runtime refresh, CAS-guarded reverse rollback (failed / rollback_failed). RPC `provider.provisioning.apply`.
- `builtin_release.rs`: `download_release` / `fetch_remote_release` (two GETs, 20s budget, no redirects, 10MB cap, fixed error strings), `ReleaseHttp` trait plus ureq impl under feature `net`.
- Open: `decodeZCodeBuiltinRelease` is not in the extraction, so the release decoder is a hook (`DecodeRelease`, default only requires an object). `configRevision` uses `PersonalConfigRepo::revision()` (hub has no registry snapshot `sourceRevisions.config`).
- Tests: provisioning.rs (16), release.rs (8). Full crate suite and reev-protocol lib pass; NDK aarch64 build passes.

## Overlay 21 (real `decodeZCodeBuiltinRelease`)
- `builtin_release.rs`: `decode_zcode_builtin_release` replaces the lenient default. Strict root/config, revision 0..=2^53-1, provider rules parsed before the retired `builtin:zapi` veto (verbatim Chinese message, whole release refused), model rules parsed after via `ModelRules::from_json`. `serialize_zcode_builtin_release` added. `@zcode/provider` rule parsers were not extracted, so providers/templates get a shape + unique-id check only.

## Overlay 22 (R&D: microcompact A/B)
- `tests/ab_microcompact.rs`: engine + microcompact on/off, warm/cold cache, Arabic/English transcript, prefix-cache simulator. Results in `results-microcompact-ab.md` (not in the tgz).

## Overlay 22b (provider health score + score-ordered failover)
- `health.rs`: `HealthBoard` (EWMA success + TTFB, idle healing, rate limit = half failure, request-class errors and cancels not recorded), `ScoredClient` (records each call), `FailoverClient` (candidates ranked by score, ties keep user order, sticky per user turn for cache, moves on only after a provider-class error with no output, all-unhealthy still tries everything). RPC `provider.health.scores`. Tests: `tests/health.rs` (5).

## Overlay 23 (rule-parser parity)
- `rule_schema.rs`: strict ports of builtin provider/template rules (builtin omits personalModelIds/modelOrder and standard-personal group; templates pick logo/access/api/builtinModelIds with no apiKey and no account access), the five-group model rules (pattern must compile as `^(?:p)$`, verbatim `无效匹配正则`, type-tagged in the original order), personal provider rules (account: + access veto) and personal model rules (smart/manual double declaration veto), with the verbatim Chinese messages. Errors: `invalid schema at <path> (<zod code>)`, custom ones `(custom): <message>`.
- `decode_zcode_builtin_release` now uses them (providers, then the ZAPI veto, then model rules).
- Gaps: optionSpecs internals (enum values / option map, `Option map 无法编译`) were not extracted, shape only; regexes use fancy-regex, not the JS engine; `inputFormat/outputFormat` are the five-boolean maps seen in the shipped rules.
- Tests: `tests/rule_schema.rs` (7, includes the shipped builtin rules passing their own schema), `tests/release.rs` updated.

## Overlay 23b (rebase on engine overlay43)
- `ModelRequest.messages` is `Arc<Vec<Message>>`: four literals adapted with `.into()` (src/bin/smoke.rs, tests/breaker.rs, tests/capabilities_media.rs). Everything else (including health, provisioning, release, rule_schema, ab_microcompact) compiled unchanged. Full crate suite, reev-agent-core types and the NDK aarch64 build pass on overlay43.

## Overlay 24 (adaptive timeouts)
- `adaptive.rs`: `TimeoutAdvisor` (per host, last 50 successful calls: p95 TTFB and p95 longest chunk silence; connect = max(5 s, p95 ttfb), read = 4 x worst of p95 silence/ttfb; clamped connect 5..30 s, read 30..600 s; defaults 20/300 s until 8 samples). `AdaptiveTransport` wraps any transport factory, picks a transport per bucketed (power of two seconds) timeout pair and feeds back timings of successful calls only. `AdaptiveTransport::ureq` under feature `net`. Wiring: replace `UreqTransport::new()` with `AdaptiveTransport::ureq(Arc::new(TimeoutAdvisor::new()))`. Tests: `tests/adaptive.rs` (3).

## Overlay 25: ChatGPT sign-in (AccountSource + RPCs)
- `src/chatgpt_signin.rs` (feature `auth`), registered in lib.rs.
- `ChatGptAccountSource::new(auth, &dir, Target)`: `account:chatgpt-plan` is entitled only when AuthManager holds a valid (refreshable) token; Official also needs scope `chatgpt.tokens.use.direct`. Fail-closed otherwise.
- Official target: rule rewritten to api.openai.com/v1 Responses, plain bearer, no Codex CLI headers. CodexLegacy (token key `chatgpt-codex`) is opt-in.
- RPCs: `provider.auth.chatgpt.begin {redirectUri}` -> {authorizeUrl,state,redirectUri,expiresInSec}; `complete {state,callback}` (callback = full URL or query) -> {signedIn,planUsageGranted,email,expiresAt,message}; `status`; `signOut`. Redirect must be http://127.0.0.1:<port>/auth/callback. Pending: 600s TTL, max 8, single use. PKCE verifier and tokens never returned.
- Tests: tests/chatgpt_signin.rs (5). Live sign-in untested (no network/account).
- Android: reev-agent-auth builds for aarch64 NDK r26d. models with `auth` also pulls tools->portable-pty->termios (pre-existing, needs the Android termios patch); models without auth builds.

## Overlay 26: provider gates (OpenCode keyed path + adaptive gate handling)
- `src/gate.rs`: classifies "the provider refused the CLIENT" responses: OpenCode `FreeTierError`, `ModelProtocolUnsupported`, `FreeUsageLimitError`, Cloudflare-style challenge pages (403/429/503), "use the official app / unusual activity". New `ModelError::Gate{code,message}` (code "gate", never retryable). Message: `[gate:<code>] <clear text> (<status detail>)`.
- `client.rs`: a gate answer is one request, no retry burst, no refresh loop. A vendor whose base moved (OpenCode Zen `/zen/v1` -> documented `/inference/openai/v1` or `/inference/anthropic`) gets ONE retry on the documented URL on a free-tier gate or 404/410, then sticks.
- `breaker.rs`: kind "gate" opens the circuit at once (free-tier/official-client 60 min, free-usage 30, edge 15, protocol 10) so the next provider in the user's order is used. Other providers untouched.
- Keyed path (recommended): OpenCode Zen/Go with the user's own key (existing builtin templates, `api-key`). Per https://opencode.ai/docs/zen/ : "Free-tier chat models require OpenCode; use paid models or Go from other clients." The documented Zen bases are now `/inference/openai/v1/{chat/completions,responses}` and `/inference/anthropic/v1/messages`; Go is under `/inference/go/...` (model table is dynamic, so only the models endpoint `/inference/go/v1/models` is confirmed). Templates in builtin_providers.json and reev-agent-auth registry.rs still say `/zen/v1`, `/zen/go/v1`: not changed (release extraction / other crate); the one-shot base fallback covers Zen.
- NOT built: the experimental free-tier path (forged OpenCode CLI identity headers, mirrored fake session ids, injected copies of OpenCode's tool schemas, as 9router does). It impersonates the vendor's client to pass an access gate the vendor documents as "OpenCode only". The client never changes its identity in answer to a gate (a test asserts no opencode/session headers are sent).
- Tests: tests/gate.rs (6) + gate unit tests (3). Local scripted server only.
- Live-tested: nothing (no OpenCode account/key, no network from the build box). Untested: real FreeTierError body shape (matched on the type name seen in 9router issue #4836 reports), the base-URL fallback against opencode.ai (mapping unit-tested only), Go endpoint paths.

## Overlay 27: tool-call schema stats (instrumentation only)
- `src/schema_stats.rs`, field `CoreModelClient.schema_stats`. Every tool call a provider returns is checked against the tool's declared input schema (type, required, enum/const, items, additionalProperties:false, anyOf/oneOf; unknown keywords ignored) and counted per provider+model: calls, ok, invalid, invalidRate, byKind {truncated_or_invalid_json, args_not_object, unknown_tool, missing_required, wrong_type, enum_violation, extra_property, no_branch_matches}.
- Nothing is repaired or blocked; the engine gets exactly the same events as before (a truncated call still carries `_arguments_error`).
- RPC (call on `schema_stats`): `provider.schemaStats` -> {providers:[{provider,model,calls,ok,invalid,invalidRate,byKind}], samples:[last 100 {ts,provider,model,tool,kind,path}], totals}; `provider.schemaStats.reset`. Optional JSONL log: `schema_stats.set_log(Some(path))` (one line per invalid call, rotates at 2 MB).
- Privacy: samples and log carry provider/model/tool/kind/schema path only, never argument values (tested).
- Tests: 2 unit + tests/schema_stats.rs (adapter, scripted provider: valid + missing required + truncated).
- Token-saving rule from the user: nothing ships default-on without measured proof it does not lose context or hurt results. Applied to the queue: adaptive max_tokens and the histctx/toolset-hold/Arc-cache A/B extensions will land OFF by default behind a flag, with the A/B harness results attached before any default flips.
## Overlay 29: adaptive max_output_tokens (OFF by default)
- `max_tokens.rs`: `MaxTokensAdvisor` on `CoreModelClient.max_tokens`. Per provider+model history of output lengths (window 50, min 8 samples). Cap = min(configured cap, max(4096, 3 x p95), room left in context window). A cap-hit is recorded at the cap, so the estimate grows.
- Retry: if a clamped call stops on the cap before emitting anything, it is re-sent once at the full cap. If anything was already streamed there is no retry (never double-emit).
- RPCs: `provider.maxTokens` (snapshot: clamps, retries, per-model samples), `provider.maxTokens.enable {enabled}`. Disabled by default; no behaviour change until enabled.
- Not measured against real traffic. Do not flip default-on without A/B (owner rule). Saving is mostly runaway-output and context headroom, not price.
- Tests: lib unit tests (2), `tests/max_tokens.rs` (off by default, clamp after 8 samples, retry at full cap). NDK aarch64 build passes.
