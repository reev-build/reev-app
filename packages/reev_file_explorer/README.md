# reev_file_explorer

File explorer and side-pane UI for the REEV Flutter port. Sibling of `reev_design`
(`path: ../reev_design`). Ported from REEV `packages/ui/src`:
`workspace-file-tree/*`, `WorkspaceFileTree.tsx` (FileManagerPane), `DirectoryBrowser.tsx`,
`app-shell/SidePaneTabTrigger.tsx`, `SidePaneTabOverview.tsx`, `sidePaneTabPresentation.ts`,
`previewPane*` (entry only).

## What is here
| Dart | Source | Notes |
|---|---|---|
| `model.dart` | `model.ts`, `searchRows.ts`, `statusStyles.ts`, sticky folders hook | Pure Dart, no Flutter. Git status merge/priority, directory dots, deleted-file virtual rows, compact `a/b/c` chains, search + changed-only filter, sticky stack, viewer source kinds. |
| `file_tree_row.dart` | `WorkspaceFileTreeRowView.tsx` | 28px row (scales with text scale), 12px depth step, hierarchy guides, chevron-only directories (the original shows no folder icon), M/A/D/R/U letter, descendant dot, spinner/warning, context menu. |
| `file_tree.dart` | `WorkspaceFileTree.tsx`, `useWorkspaceFileTreeData` | `FileTreeController` (lazy load, single-dir chain preload, expand/collapse incl. compacted paths, search index, reveal-from-search, refresh, git overlay) + `FileTree` panel (back button, search, title row, More/changed-only/refresh, sticky folders, notices). |
| `directory_browser.dart` | `DirectoryBrowser.tsx` | Path field + Jump, hidden toggle, `..`, symlink icon, stale-response guard, select/cancel footer, `embedded` mode. |
| `file_manager_pane.dart` | `FileManagerPane` | 40px header, preview + directory panel (192 default, 160 min, 60% max), narrow (<384 or mobile overlay) navigation-only mode with auto-close after choosing a file, per-workspace preference callbacks, drag handle (RTL-corrected). |
| `side_pane_tabs.dart` | `SidePaneTabTrigger/Overview` | Tab strip (28px triggers, selected fill, end-edge fade, close on active/hover and always on touch, diff badge, context menu close/others/all, middle-click close), add + overview buttons, overview popover (search, Open tabs, Recently closed). |
| `code_viewer_entry.dart` | `previewPaneCodeContent` entry | Header + read-only monospace body with line gutter (always LTR), loading/missing/binary/image-unavailable states. PDF/Office/Markdown/diff previews belong to other tracks. |
| `strings.dart` | i18n ids | `ExplorerStrings.en` / `.ar`. The app should feed these from the generated ARB; the Arabic set here is a machine draft for native review. |

## Integration contract
* Implement `FileTreeDataSource` (`readDirectory`, `gitStatus`) and `DirectoryService` over the REEV RPC layer.
* `FileTree` / `FileManagerPane` emit `ViewerSource` via `onOpenPreview` / `onNavigate`; the app opens the code-viewer tab.
* Context-menu actions that need the platform (open with, reveal, copy path, add to chat) are reported through `onMenuAction`; clipboard/shell are not done here.
* Side-pane tab kinds other than file-manager/code-viewer/diff come from the other tracks: pass `SidePaneTab(icon: ...)`.

## Decisions to review
* File icons: the original uses an icon-theme SVG set per file type. Here every file uses a neutral Material document glyph until the icon set is ported (`FileDisplayIcon`).
* Directory git-status ordering is ported exactly from the original comparator (higher number first), which places `ignored` first. Ignored paths are normally kept in a separate set, so this rarely shows.
* Native-only behaviors are not ported: HTML5 drag-and-drop of rows into the composer (use long-press menu "Add to chat" on mobile), react-resizable-panels persistence, and the virtualizer (a `ListView` with a fixed item extent is used instead).
* `DirectoryBrowser` omits the phone/Debian source prompt and "new folder" row from the original dialog (those are mobile-shell specific); `embedded` and the select footer are there. Flag if you want them.

## Tests
`flutter test` in this package: 111 tests (32 model/bidi, 34 widget/interaction, 45 golden). `flutter analyze` is clean.
Goldens (real bundled fonts, light/dark x LTR/RTL; tree and tabs also at 2.0x text scale, overflow asserted): `test/goldens/`.

## Layout rules added after review
* Every tree row reserves a fixed-width status slot (14 x text scale) between the icon and the name, even when clean, so all names at one depth share one start line. The letter/dot lives in that slot.
* Direction-sensitive glyphs (back arrow, chevron, panel toggle) are chosen explicitly by direction and drawn with a forced LTR icon, so Flutter never mirrors them a second time.
* LTR path islands (compact `a/b/c`, viewer title) are wrapped in `Align(AlignmentDirectional.centerStart)` so they stay on the start edge in RTL.
* Golden viewports are phone sizes only: 390x844, 412x915, 430x932 (wide file manager is 720x480, not a phone).
* Names and paths go through `BidiName` (`bidi_text.dart`): Latin names are laid out LTR so the ellipsis follows the text, Arabic names follow the ambient direction with the extension kept in an LTR run, and paths are an LTR run with each Arabic segment isolated (FSI..PDI).
* The tab strip fades any edge that has more tabs beyond it and scrolls the active tab into view (`tabs_scrolled_*` goldens). Tests: 111 (32 model/bidi, 34 widget, 45 golden).
