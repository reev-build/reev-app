# Design review checklist (lane agents)

Run before you hand a package over. Every item has a command or a test.

## Commands
- `bash tool/check_tokens.sh <your_pkg>/lib` from reev_design: raw colors, font sizes, off-grid spacing, raw Duration/Curves, plain `Text` in a status color. Fix or add `// token-ok: reason`.
- `bash tool/check_rtl.sh`: directional APIs only (start/end, no left/right).
- `flutter analyze` clean, `flutter test` green, no `test/failures` folder shipped.

## Colors
- Use `context.colors.<token>`. No `Colors.*`, no `Color(0x...)`, no Material `ColorScheme` for REEV surfaces.
- Small text in destructive/success/warning/git colors: use `BidiText`, `context.legibleStatus(c)` or `reevLegibleOn`. Rails, icons and fills may use the raw token.
- Diff lines: `diffAddedLine/diffRemovedLine` for fills, `diffAddedText/diffRemovedText` for text. Terminal: `ReevTerminalColors.legible()` or xterm `minimumContrastRatio: 4.5`.
- Never hardcode Zai values; the two Zai themes stay verbatim. Accessibility fixes live in the opt-in high-contrast variant.
- Check one dark and one light theme from the 26, plus high contrast.

## Type and spacing
- `context.typography.*` only (`copyWith` for weight/color). No literal `fontSize`.
- `ReevSpacing.*` for padding and gaps. Arabic text: bundled Noto fonts, no `fontFamily` override.
- Arabic fixtures use Western digits.

## Touch and semantics
- Every tappable target is at least 44x44 (use `ReevSpacing.minTouchTarget` / `ReevPillRow`). Visual size can be smaller, hit area cannot.
- Every tappable node has a label (`Semantics(label:)`, tooltip, or visible text). No duplicate labels on one screen (e.g. two "Files").
- Selected/on state is not color only: check, bold, or icon.
- Gear/settings opens its own screen, with its own title.

## RTL and bidi
- Directional APIs only: `EdgeInsetsDirectional`, `AlignmentDirectional`, `PositionedDirectional`, `start/end`.
- Model/user strings go through `BidiText`/`ReevAutoText`; code, paths, URLs, commands through `ReevIsland`.
- Mirror only directional icons (back, chevron, send). Never mirror play, check, clocks, logos.
- Goldens in both directions at 390, 412 and 430 wide.

## States
- Each screen has empty, loading, error, offline and long-Arabic states (`ReevStateView`, `ReevEmptyState`, `ReevErrorState`, `ReevSkeletonRows`, `ReevBanner`).
- Check at font scale 2.0: no overflow, content scrolls, buttons still reachable.

## Motion
- Durations/curves from `context.motion` (`fast` 120, `base` 200, `slow` 320) or `ReevMotion.*D`. No literal `Duration(milliseconds:)`/`Curves.*`.
- Wrap with `motion.effective(...)`; loops stop under reduced motion. Add the widget to `test/motion_audit_test.dart`.
- No `BackdropFilter` except floating header/nav. Everything else is FakeGlass or ReevLiquidGlass.

## Layout parity
- Layout and structure match the original app (reference in `~/reev/ref`); the glass look is the only change.
- Sidebar rows flat, option strips separate, buttons small with 44 hit area.
