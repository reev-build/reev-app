# Editor evaluation: re_editor vs the built-in wrapper

## re_editor
- Source: https://pub.dev/packages/re_editor (v0.10.0, verified publisher reqable.com)
- License: MIT, Copyright (c) 2024 Reqable. https://pub.dev/packages/re_editor/license
- Changelog notes autocorrect and smart text are disabled and a compile fix for Flutter 3.44: https://pub.dev/packages/re_editor/changelog
- Flutter 3.50.1 / Dart 3.12: `flutter pub get` resolves and `flutter analyze` is clean on a scratch app that builds a `CodeEditor`.
- Headless proxy for the 5k-line gate (flutter test VM, NOT a device): 5,000 lines, first build 263 ms, 30 edit+frame cycles median 4.6 ms, max 10 ms. This only shows the widget is virtualized. The real gate (typing under 50 ms, 60 fps scroll on a mid-range Android) still needs a device run.
- Not checked: IME composition for Arabic/CJK, selection handles in RTL chrome, TalkBack/VoiceOver. Test these on device before adopting.

## Built-in wrapper (this package)
`ReevCodeEditor` is a TextField with guard rails (no autocorrect or suggestions, auto-indent, auto-close, type-over, symbol bar, find/replace, undo/redo). Fine to a few thousand lines. Beyond that, TextField relayouts the whole text.

## Recommendation
Keep `ReevCodeViewer` (virtualized, windowed loads) for reading at any size. For editing, ship the wrapper for files under ~3k lines and gate the swap to re_editor (MIT, compatible) behind `CodeEditorController`, after the device gate and an Arabic IME check pass. The controller, find bar and symbol bar are written against the controller surface so the swap does not change them.

## Highlight plug-in
`CodeHighlighter.spans(path, start, end)` returns per-line spans. For reev-highlight's `highlight_range(lang, src, first, last) -> Span{line,start,end,class:u8}` use `HubSpan.fromIndex(...)` then `spansFromHub(hubSpans, first, last)`. `hubClasses` mirrors `CLASSES` (data s1g fefc5b81, highlight.rs); `tokenKindForHubClass` maps each exact capture name. The class list is append-only, so re-check it when the crate changes.
