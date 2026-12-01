# reev_settings
Flutter port of the REEV settings screens (ground truth: original React `SettingsPage` + `settings/*`).
Deps: reev_design (sibling), reev_l10n (real ARB / `ReevL10n`). material_ui 1.12, Flutter 3.50.

Nav: 3 groups (basics, agentCapabilities, dataAndStats); automations, legacy plugins, workspaceFileSearch hidden as in original.
Notifications / updates / proxy are General rows. Feedback + account/logout are sidebar footer items in the original: only a `footer` slot is provided.
Layout: 268 sidebar (>=1024), 68 icon rail (>=768), chip strip below; content max 896.
Integration: use material_ui `GlobalMaterialLocalizations.delegates` (not flutter_localizations') plus `ReevL10n.delegate`.

Tests: `flutter test` (118 pass): nav model, behavior, phone hub (drill-in, back, system back), end-edge alignment, 2.0x overflow matrix, goldens (390x844, 412x915, 430x932 phones; md; lg).
Test harness ignores the framework's ar locale notice caused by material_ui's always-appended English-only default delegates.

## Deviations / gaps
- Usage tab pills sit inside the section, not beside the title.
- Model provider, plugin store/detail, add/edit forms simplified; subpages (MCP form, skill/command/hook/subagent edit, plugin detail, automations, fileSearch) not ported.
- remoteDevices strings deferred (English fallback).
- No "native" tool-search mode strings: Auto/Local/Off.
- Dark variant names, code theme names, 'العربية' label are literals (no ARB key).
- Arabic plugin update string shows a missing glyph (tofu) before the version in golden plugin_ar_dark_phone: comes from ARB text, check font coverage.
- Visual reference library not yet received; layout from source.

## Rev 2 (user rulings)
- Phone (<768): opens on a hub listing all sections in grouped cards; tapping drills in with a header back button; system back returns to the hub. Top strip removed. Desktop/tablet keep sidebar/rail. `phoneStartsAtHub` param (default true).
- Row end slot: trailing control sits at the end edge (max 45% width); switches have semantics-only labels.
- Plugin version: LTR isolate around "v1.0.0".
- pubspec path deps: ../reev_design, ../reev_l10n.
- No settings string file of our own: all text comes from reev_l10n ARB. Rebuild against the newest i18n tgz (my local copy is old, so the golden still shows the old arrow tofu).
