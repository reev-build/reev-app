# The hub's local HTTP surface: what is authenticated and what is not

The hub listens on `127.0.0.1:3030` on device (`backend/crates/reev-android/src/lib.rs:76-90`). On Android,
loopback is not a boundary: any app on the device can open a socket to it. So nothing in this file is defended
by the bind address.

**The boundary is the token, not the loopback address.** The hub token is 256 bits of randomness, rotated on
every start (`lib.rs:457`, comment at `:174`), and the endpoint file that carries it is written `0600` inside the
app's private files directory (`lib.rs:182-205`). Reaching the port is not the same as holding the credential.

This note exists so nobody "fixes" the loopback bind to `0.0.0.0` later because it looks inconsistent with
something else. Do not.

## The one gate

Every request that touches data passes `check_upgrade_dev` (`backend/crates/reev-protocol/src/ws.rs:58-110`).
It is one function used in two places, not per-route checks scattered around:

- the WebSocket upgrade callback (`hub.rs:1485-1495`);
- plain HTTP, before any route that matters (`http_routes.rs:307-309`).

It applies, in order: a bearer token compared in constant time (`rpc::constant_time_eq`), or a paired device
token resolved to `full`/`viewer` tier; a per-peer rate limit on token failures; an Origin allow-list (a missing
Origin is accepted only when `cfg.allow_missing_origin`); and a Host allow-list. No token, a stale token, a wrong
Origin and a wrong Host are four distinct rejections (401, 401, 403, 403).

Behind it: the device pressure signal, `/api/mobile/runtime/ensure`, `/api/mobile/power-settings`,
`/api/mobile/notify-visibility`, `/api/v1/preview-open`, `/api/v1/preview-events`, the plugin-install progress
route, and the host JSON hook for `POST`/`PUT` on `/api/*`.

## The three exemptions, and why each is acceptable

1. **`GET /oauth/mcp/callback`** (`http_routes.rs:~271`). No bearer, because the request arrives from the user's
   own browser mid-OAuth. The credential is the unguessable OAuth `state` in the query, which the flow minted.
2. **`GET /api/server-info`** (`http_routes.rs:~289`). No bearer, because the supervisor polls it and the Java
   boot path probes it before any token exists (`reev-supervisor/src/supervisor.rs:58`). It returns server
   identity only: nothing private, nothing user-owned.
3. **`GET` on any path that is not `/ws`, `/ws/*` or `/api/*`** (`http_routes.rs:302-306`, protected set at
   `:446-448`). This serves the staged web UI from `static_root` with no credential, because it is the SPA's own
   bytes. This is the widest exemption and the only one that would matter if `static_root` ever pointed at
   content the user owns. Keep that in mind before pointing it anywhere new.

`/api/v1/preview-events` is explicitly *not* exempt: it is an EventSource that keeps the connection open, so it
is gated by hand at `http_routes.rs:191`.

## Static files cannot leave their root

Because exemption 3 is unauthenticated, "served from `static_root`" must never become "read from the
filesystem". `resolve_static_file` (`http_routes.rs:486-521`) percent-decodes once, refuses NUL bytes, refuses
drive-qualified paths, normalises the joined path lexically and refuses anything that is not a component-prefix
of the root, then canonicalises both the candidate and the root and refuses a symlink that resolves outside.

`backend/crates/reev-protocol/tests/static_root_escape.rs` pins it: raw `..`, encoded `%2e%2e` and `%2E%2E`,
encoded separators, absolute paths, doubled slashes, drive paths, a sibling directory whose name shares the
root's prefix, a symlink to a file outside and a symlinked directory outside, plus a positive control that a real
asset, a directory index and the SPA fallback still resolve. With both guards removed the test fails with the
escaping path named; that is the point of keeping it.

## The second listener: preview origin

`preview_origin.rs:35-40` binds `127.0.0.1:0` (ephemeral) and carries no token **by design**. Access is by an
unguessable per-preview capability URL `/p/<cap>` minted by the authenticated hub, with a Host header check
against DNS rebinding (`:78`) and per-capability expiry (tests at `:160` and `:166`). This is a capability model,
not an open route: the URL is the credential and it dies.

## Out of scope here

The Node HTTP server (`server/entry-http.cjs`, port 3030, `reev-supervisor/src/config.rs:4-6`) is **unverified**:
its source is not in this repository (`assets/node-assets/README.md` - staged at build time from `REEV_ORIG_ROOT`),
and it does not ship on the APK, which is built `--no-default-features` with no `node` feature
(`reev-android/Cargo.toml:33-35`). It is a development-build surface at most. Nothing in this tree supplies it a
credential (`config.rs:123-180` passes `PORT`, `ZCODE_SERVER_HOST` and paths, no secret), so if it authenticates
it invents its own.
