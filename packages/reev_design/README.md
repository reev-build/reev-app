# reev_design

REEV Flutter design system. Tokens are generated from the web source
(`packages/ui/src/styles.css`, ZCode 3.16.2) so Flutter and web cannot drift.

## Themes

Two shipped palettes: **Zai Light** and **Zai Dark** (+ `system`, first-launch
default dark, persistence key `zcode-theme`). The legacy web light/dark
palette is intentionally not ported.

```dart
MaterialApp(theme: ReevTheme.resolve(ReevThemeMode.system, platformBrightness));
```

Access tokens via context: `context.colors`, `context.domainColors`,
`context.terminalColors`, `context.typography`, `context.shape`,
`context.elevation`, `context.motion`, `context.layout`, `context.glass`.
Widgets must use semantic tokens, never raw `Color(0x...)` literals.

## Regenerating tokens

```bash
python3 tool/extract_tokens.py <styles.css> <tailwind-default-colors.json> assets/tokens.resolved.json
python3 tool/gen_dart.py   # emits the three color ThemeExtensions
flutter test               # tokens_golden_test compares Dart <-> JSON ARGB
```

The extractor resolves the full cascade (`:root + @theme [+ .dark] + .theme-zai-*`),
`var()` refs into the Tailwind v4 oklch palette (oklch -> sRGB), and
`color-mix(in oklab|srgb, ...)` with premultiplied-alpha interpolation.

## Glassmorphism (product direction)

Real backdrop blur only on `ReevGlassHeader` and `ReevGlassNavBar`: ONE
blurred layer per bar, sigma default 9, hard cap 12, RepaintBoundary, shadow
clipped outside the pill, opaque tint under highContrast. Everything else is
`ReevFakeGlass`: translucent tint + top highlight + 1px border, no
BackdropFilter. Pages pad content by `ReevGlass.headerSpace` + safe-area top.

## RTL / a11y

Directional APIs only; `tool/check_rtl.sh` greps banned non-directional APIs
(CI). Per-block bidi isolation is handled by the markdown/chat widgets, not
here. Touch targets 48dp, status never color-only, visible focus (the web's
global focus-ring removal is not copied), Arabic-safe line heights, bundled
fonts (Noto Sans, Noto Sans Arabic, Noto Kufi Arabic display, Noto Sans Mono
registered as `monospace`).

## Accessibility and bidi notes

- Directional icons: the library uses no left/right glyphs (only vertical
  arrows and carets, check, close, add). Material `Icons.chevron_*`,
  `arrow_back/forward`, `send`, `undo/redo` already set `matchTextDirection`,
  so they mirror under RTL; non-directional glyphs (check, close, copy, file)
  never mirror. Do not build directional icons from `IconData(...)` without
  `matchTextDirection: true`.
- Focus: modal routes (dialog, sheet, menus) return focus to the opener by
  default. `ReevSelectMenu(restoreFocusTo: composerFocusNode)` forces focus
  back to the composer input after a pick or dismiss (checklist C4).
- Mixed Arabic/Latin: wrap model-authored strings in `BidiText` (own
  first-strong direction, LTR islands isolated). Goldens:
  `test/goldens/mixed_bidi_{ltr,rtl}.png` cover paths, branches, model ids,
  versions, percentages and prices inside Arabic.
- Composer popup keyboard: Arrow Up/Down move, Enter/Tab pick, Esc closes;
  disabled rows are skipped. `@` and `$` open after whitespace, `/` only at the
  start of a line.

## Known deviations (revisit after launch)

Source colors that fail WCAG are kept bit-identical with the web for v1
(decision: parent, Dec 1 2026). They are allowlisted with regression ranges in
test/contrast_test.dart so any further drift fails CI:

| Theme | Token | Ratio | Needed |
|---|---|---|---|
| zaiLight | success (text) | 4.41 | 4.5 |
| zaiLight | warning (text) | 3.00 | 4.5 |
| zaiLight | foregroundSubtle | ~4.06 | 4.5 |
| zaiDark | destructive (text) | 3.03 | 4.5 |

Other recorded assumptions: dialog barrier black@45% (web value not
extracted; spec said 40-50%); nav labels cap at 1.3x text scale; Flutter
BackdropFilter has no `saturate`, tint compensates.

## Primitives (P0 so far)

ReevButton, ReevBadge, ReevChip, ReevTextField, ReevFakeGlass, ReevGlassHeader,
ReevGlassNavBar, ReevSheet (`showReevSheet`), ReevDialog (`showReevDialog`,
`showReevConfirm`: destructive confirm never gets default focus), ReevToast
(`ReevToaster.show`, one at a time, live region), ReevSwitch, ReevCheckbox
(tri-state), ReevRadio, ReevSegmented, ReevProgress, ReevWorkingDot,
ReevSkeleton, ReevAvatar, ReevEmptyState, ReevBanner, ReevDivider,
ReevTimeline (lazy, stick-to-bottom with user detach, jump-to-latest pill, ValueKey row ids), ReevUserBubble, ReevReasoningRow, ReevTurnGroup, ReevComposer + ReevComposerController (atomic chips as one code unit, @ and / suggestions, 16sp input, Enter=newline, send/stop), ReevTooltip (long-press), ReevMenu, ReevSplitDivider (direction-corrected drag,
arrow keys, semantic increase/decrease), ReevScrollbar. Motion widgets are
static under disableAnimations.

## Tests

`flutter test` (123). Goldens use the real bundled fonts via
test/flutter_test_config.dart (Latin, Arabic, mono, Material icons), matrix
theme x LTR/RTL x text scale 1.0/1.5/2.0 (primitives_*.png, controls_*.png), no overflow
asserted at every scale. Regenerate with `flutter test --update-goldens`.

## Fonts and consumers

Fonts are declared in this package's pubspec, so at runtime they register as
`packages/reev_design/<family>`. All text styles pass `package: 'reev_design'`,
so apps do NOT redeclare fonts. Verified with example/min_app (`flutter build
bundle` FontManifest + test). Tests in any package: `import
'package:reev_design/testing.dart'` and call `loadReevTestFonts()` from
flutter_test_config.dart. Requires Dart >=3.12 (material_ui 1.12).

Rule: pass `package: 'reev_design'` only together with a `fontFamily`. A
TextStyle with `package:` and a null family resolves to the nonexistent family
`packages/reev_design/null` and renders tofu. To restyle, `copyWith` a style
from `context.typography` instead of building a TextStyle from scratch.

## Motion and haptics

`reev_motion_widgets.dart`, tuned for mid-range phones:

- `ReevStreamingText`: one `Text` for the whole string; only the appended tail fades (180 ms). Appends during a fade extend the tail, so a fast token stream never stacks animations. Static under reduced motion.
- `ReevExpandable`: clipped `SizeTransition` plus a fade while moving. The body is not built when collapsed, and there is no opacity layer when settled. Optional light haptic.
- `ReevPageSlideRoute`: transform-only slide (22% width) from the reading-direction end, so it flips in RTL. Fade only under reduced motion.
- `reevReorderProxy(context)`, `reevReorderLift()`, `reevReorderStep()`: 1.02 scale with an outside shadow, medium haptic on lift, selection tick per slot.
- `ReevHaptics.enabled` is a global switch (wire it to a setting); `ReevHaptics.sink` is injectable for tests.

Rules: no blur, no saveLayer-heavy effects, and RepaintBoundary around animated content. All of it honors `MediaQuery.disableAnimations`.
