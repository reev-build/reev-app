# reev_markdown

Streaming markdown renderer for REEV (Flutter). Implements markdown-renderer-design.md sections 2.2-2.9.

Pipeline: pre-pass (citation projection, single-dollar math normalize) -> block splitter (fences, $$, lists, tables) ->
MdEngine (closed blocks cached by index+src, only the open tail reparsed with virtual repair; full static parse once on
completion) -> `markdown` pkg AST (GFM, `~~` only, no raw HTML, `$..$` inline math) -> own widgets (MarkdownView).

Highlights: per-block bidi direction, LRI/PDI isolates for inline code in RTL, LTR code/math, file-link chips with
workspace-containment check, http(s) only to host, other schemes inert, flutter_math_fork with LRU, highlight pkg
(post-completion only), per-block error fallback.

Citations: `MdContext(renderCitations: true, workspacePath: ...)` (opt-in, like TS renderZCodeFileCitations). Ported
assistantDirectiveParser + zcodeFileCitation: `:`/`::`/`:::` directives, smart quotes, streaming tail/prefix hiding,
code ranges protected, out-of-workspace stays raw text. A valid citation (artifact_kind must match the extension kind:
pdf/docx/xlsx/pptx/video/audio) renders as a card ONLY when the row is final (streaming=false); while streaming, or for
other kinds, it is the normal file chip. Replace the card via `MdContext.citationCardBuilder` (e.g. open preview pane).

Not done here: composer (session-pane track).
Not verified on device: lib/mermaid_webview.dart (webview_flutter adapter; page itself verified in headless Chromium).

Fonts: no font is declared here. MdTheme passes `package: 'reev_design'` (family 'Noto Sans', fallbacks Noto Sans Arabic /
Noto Kufi Arabic, mono 'monospace'); apps must not redeclare them. Tests load all fonts (Noto, MaterialIcons, KaTeX) with reev_design's shared `loadReevTestFonts()` from test/flutter_test_config.dart; no private loader remains.

Document previews: `MdContext.documentPreviewBuilder` (see packages/reev_doc_preview). When set, tapping a final-row citation
card pushes a route titled with the file that shows the builder's widget; otherwise the tap calls onOpenFile.

Tests: `flutter test` (87, incl. 2 goldens in test/goldens; regenerate: --update-goldens). Fixtures: test/fixtures/prod_bugs.json, math_corpus.json (SP-4 corpus), citation oracle cases in test/citation_test.dart.

## Accessibility

- `MdContext.labels` takes `MdLabels` (English default, `MdLabels.ar()` for Arabic). Tooltips and semantics labels for code copy/wrap, file chips, images and diagrams come from it.
- Tap targets are at least 44x44 (code buttons 48; file chip pill is small but its tap area is 44). Image/diagram taps and citation cards are labeled buttons.
- Reduced motion: the diagram loading spinner becomes a static icon under `disableAnimations`.
- Error placeholders are live regions. `test/a11y_test.dart` runs the Flutter tap-target and label guidelines at text scale 1.0 and 2.0, LTR and RTL.

## Performance

- Closed blocks keep their parsed AST (engine) and their built Widget (view cache), so a streaming chunk rebuilds only the open tail. Cache is invalidated when the theme, `MdContext` instance or streaming mode changes: pass a stable `MdContext` (do not allocate a new one every build).
- For long messages use `MarkdownSliver` inside a `CustomScrollView`: blocks are built lazily as they scroll in. `MarkdownView` (a Column) builds everything up front, so keep it for short messages.

## Direction rules

Paragraphs, headings and list items: first strong character. Table cells: original `isRtlText` count rule (tie or neutral-only is LTR). Column order follows the ambient Directionality. In RTL paragraphs only, bare paths in prose are kept on one line and isolated LTR (LTR text is left untouched so copied text has no invisible characters).

## Golden test fonts

The test fonts have no Hebrew or emoji glyphs, so those lines render as tofu in goldens. Direction and layout are still verified; real devices use platform fallback fonts.

## Theme

All three packages import `package:material_ui/material_ui.dart` (not `flutter/material.dart`) so `Theme.of` sees the same `ThemeData` as the app and `reev_design`. `MdTheme.fromTheme` takes light/dark from it and sizes from `ReevTypography.uiFontSize` (compact base 13, code = base - 1); plain ThemeData keeps the 15/13 defaults.
