# Security requirements status (risks register #5/#6/#10/#15) as of merged-62

Source: reev-security-requirements register (R-numbers). Built tree only; no device run.

| # | Req | Status |
|---|-----|--------|
| 5 | R12 signing, R11 backup | No signing config in the Rust tree. `android/MANIFEST_HARDENING.xml` + `android/res-xml/*` cover allowBackup=false, backup/extraction rules, network security config, exported=false, FLAG_SECURE notes. Still release tasks: rotate keystore, read passwords from env, minify, Play App Signing, check git history. |
| 6 | R8 PTY | DONE in `services/terminal.rs`: env allow-list (HOME PATH TERM COLORTERM SHELL USER LOGNAME TMPDIR TZ LANG LANGUAGE LC_* PROOT_* ANDROID_ROOT ANDROID_DATA), max 8 live PTYs, 1 MiB/s output cap, per-connection ownership (`attach` re-claims), process group killed 30 s after owner disconnect unless re-attached. Terminals created by the agent (no connection) stay open to all callers. |
| 6 | R9 rootfs | `reev-supervisor::bind_policy`: workspace-only default binds, /sdcard and /sys opt-in, private data dir / credential files never bound (symlink and `..` safe). Limit: proot has no read-only bind, so /proc cannot be made read-only; proot is not a sandbox. The proot argv is not built in this tree yet; whoever builds it must use `BindPolicy::proot_args()`. |
| 10 | R6 previews | DEVIATION (approved by main): keep the tokenless capability-URL `PreviewOrigin` as the one-way channel and the guarded `webview-proxy` (http/https only, private/loopback targets refused, single guarded resolve, size cap). The second listener and header rewriting are NOT dropped before release. Agent browser WebView host (`android/kotlin/ReevBrowserHost.kt`) follows R6: no JS bridge, no token, file access off, nav allow-list, storage wiped on close. Skeleton, uncompiled. |
| 15 | R10 SSH | Not applicable: no SSH client in the workspace. Rewrite R10 in before adding one. |

## Open audit items for the release checklist
- R1-R5 auth audit (bearer on HTTP and WS, Origin/Host check, constant-time compare, no `?token=`, failed-auth rate limit, header/body/frame caps) NOT done in this pass.
- R7 enc:v2 credential cipher and R13 data-safety items not reviewed here.
