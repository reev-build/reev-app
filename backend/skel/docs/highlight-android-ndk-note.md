# reev-highlight: licenses and Android NDK feasibility

## Licenses (from cargo metadata, resolved versions)
tree-sitter 0.25.10, tree-sitter-highlight 0.25.10, tree-sitter-language 0.1.9, grammars rust 0.24.2, json 0.24.8, python 0.23.6, javascript 0.23.1, typescript 0.23.2, bash 0.25.1, html 0.23.2, css 0.23.2: all MIT. Transitive Rust deps (regex, serde, streaming-iterator, etc.) are MIT/Apache-2.0 in the usual way; run `cargo deny` before release for the full list.

## Not included
Dart: the plan asks for Dart highlighting, but no maintained tree-sitter-dart crate is in this set (not evaluated beyond that). Dart files get no highlight spans (`Lang::from_extension("dart")` is None) and fall through to `dart analyze` diagnostics only. Options: vendor a Dart grammar after a license and build check, or a regex tokenizer for Dart only. Markdown also left out (needs injection handling).

## Android NDK
Each grammar is C compiled by `cc` in build.rs; tree-sitter itself is C. For aarch64-linux-android set `ANDROID_NDK_HOME` and the `CC_aarch64_linux_android` / `AR_aarch64_linux_android` / linker env to the NDK clang (`aarch64-linux-android24-clang`), or use `cargo ndk`. No Rust-only blockers expected: no system libraries, no network, no threads beyond std. NOT verified here: the sandbox has no NDK, so this crate was built and tested on the host only. First action when a runner with the NDK exists: `cargo ndk -t arm64-v8a build -p reev-highlight --release` and record .so size.
Size: grammar parsers are generated C tables. Typical tree-sitter grammar objects run roughly 100 KB to 1 MB each (est.; typescript, html, css are the larger ones), so the eight-language set is a few MB before stripping (est., unmeasured). Trim by cargo features per language if the APK budget needs it.
Runtime: parse + highlight is whole-file; spans are filtered to the requested line window. Cache spans per file revision in the app and re-run on edit (tree-sitter incremental parsing is not used here yet).
Columns are UTF-16 code units so Dart indices match directly. Diagnostics columns from external tools are passed through as printed (1-based).

## Update (s1g): added grammars and symbol index
- Added Dart (tree-sitter-dart 0.3.0), Markdown (tree-sitter-md 0.5.4), YAML (tree-sitter-yaml 0.7.2), TOML (tree-sitter-toml-ng 0.7.0), Kotlin (tree-sitter-kotlin-ng 1.1.0). All MIT (checked on crates.io).
- Dart and Markdown are no longer "not included".
- Markdown highlights block structure only (headings, code fences, lists, links); inline emphasis is not highlighted.
- The Kotlin highlight query and the Kotlin/TOML/Markdown tags queries are written in this repo (the crates ship none). Dart, Rust, Python, JS, TS tags come from the grammar crates.
- Compile-checked on the host only. NDK cross-build still unverified; these grammars add more C code to the build.
