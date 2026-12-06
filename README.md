# REEV skel workspace
packages/: reev_design (3e114032), reev_markdown (3758ca19) + doc/pdf preview, reev_tool_cards, reev_session_pane, reev_state (base + ws transport overlay), reev_test_support (test-only helpers, dev dependency of the packages whose goldens use them).
app/: reev_app shell. Flutter 3.50.1. Run `cd packages/reev_l10n && flutter gen-l10n` once after cloning (the generated localizations are checked in and go stale as the ARB changes; without the regen the app does not compile), then `cd app && flutter pub get && flutter test`.
Slots: app/lib/shell/slots.dart (ReevSlots) is where tracks plug in sessionList/session/files/git/settings/diff.
l10n: single entry point app/lib/l10n/app_localization.dart (AppL10n); swap for reev_l10n there only.
Note: reev_markdown lists reev_design as dev-only dep; the app supplies it directly.

## Connect (first run)
Direct connect to the self-hosted Rust hub: server URL (ws/wss) + auth token + generated, persisted clientId (+ optional origin). Parser: app/lib/shell/connection.dart.
Documented non-goal (this phase): the original desktop's hosted-relay v2 pairing link (`<origin>/remote/v4?sid=<deviceSid>[&mid][&name][&app_version]`). It needs account OAuth login, then POST /api/v1/remote/token {role:"terminal"} (one-shot 60s token) and wss .../api/v1/remote/ws2?token=. A pasted link in that shape is detected and refused with a clear message. Possible later track.
