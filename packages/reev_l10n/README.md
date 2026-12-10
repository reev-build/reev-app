# reev_l10n (en + ar only, zh-CN dropped)

Source: `packages/ui/src/i18n/locales/en-US.ts` (7,147 keys) + `request-security-edition/messages.ts` (2 keys, now in the main ARB).
Regenerate: `../build.sh <REEV/packages/ui/src>` (needs node + python3), then `flutter gen-l10n`.

## Regenerating: `tool/l10n_regen.sh`, never `gen-l10n` on its own

From the repo root, run `tool/l10n_regen.sh`. It regenerates all four parts - the pseudo ARBs, this
package's `lib/gen`, `dev/pseudo_pkg/lib/gen` and `reev_screens/lib/gen` - with the pinned Flutter
(3.50.2). Run `flutter gen-l10n` here on its own and three of the four stay stale: the pseudo package
is invisible to every other job (`packages/*` does not descend into `dev/`), so nothing but the drift
job notices. The drift job in `linux-gates.yml` runs that same script and requires no diff, which is
why a local green and a gate red can disagree on a change that looks like it only touched strings.
2026-12-10: adding one settings section did exactly that here, and the drift job would have been the
only thing to say so.

`../build.sh` and `flutter gen-l10n` above are the historical pipeline that produced the catalogs;
neither is the command to run after editing an ARB.

- `lib/l10n/app_en.arb` template, 7,122 keys; `app_ar.arb` machine-drafted Arabic (214 keys so far, NEEDS NATIVE REVIEW).
- Keys: dotted -> lowerCamel, `tool/key-map.json` maps old -> new (2 collisions get `Alt2`). `tool/placeholder-renames.json`: `{default}`->`{defaultValue}`, `{when}`->`{whenValue}` (Dart keywords).
- 36 plural families merged into ICU `plural` (`tool/plural-families.json`); Arabic has all 6 categories. Not merged: 7 category labels named *Other (not plurals), and chat.permission.fileChange.{add,update,mixed}Many, kept as plain keys and suspected dead (no .ts/.tsx call site found; a non-TS reference was not ruled out).
- Port rule 1 (int to ICU plural): React passed String(count) and chose one/other with `count === 1`. Flutter must pass an int `count` to the generated method and let ICU pick the category.
- Port rule 2 (explore buckets): chat.toolCall.explore.bucket.{fetch,search,list,file} now carry the number inside the plural forms (`{count} files`). Callers no longer assemble "count + label".
- Port rule 3 (viewMore): settings.plugins.store.viewMore is one key with `=0` / other (viewMoreFew folded in). Callers pass `count` = number of hidden extras, 0 when none, and `names`.
- Quoting: an ARB value is ICU MessageFormat, so a single apostrophe starts a quoted literal and an unmatched one fails `gen-l10n` with "Unmatched single quotes" - the whole job dies, before anything else runs. Write an apostrophe as `''`. Two keys today carry a *balanced* pair of quotes on purpose, `settingsModelProviderReasoningLevelMappingHint` (en and ar), because the example is `'{"reasoning_effort": reasoningLevel}'`; those work only because both ends are there. If you edit that example and drop one quote, the build fails with an error that does not name the key - the message points at the generated file, not the ARB. Doubling both ends (`''{...}''`) shows the same text and cannot break.
- Bidi: `lib/src/bidi.dart` `isolate()` (FSI/PDI). ICU does not isolate placeholders, so `build_ar.py` also wraps every String placeholder in the AR ARB with U+2068..U+2069 automatically. Use `isolate()` for strings built outside ARB.
- Digits: Western always, via `formatCount`.
- Untranslated Arabic keys fall back to English at runtime; `tool/untranslated.json` lists them.
- CI: `tool/check_i18n.py` (fails on untranslated keys in `requiredNamespaces`, lost translations, placeholder mismatch, missing plural categories); `--strict` fails on every non-deferred untranslated key. `tool/roundtrip.py`: en ARB vs source.
- Deferred (`tool/key-status.json`): ssh/wsl/docker/remote/desktop/dev-tools. "product": feedback/offPeak/manualClaimPlan/codingPlan/marketingTouch/purchase/rewards (ask Ahmed).
- Dropped: `settings.memory.viewer.updated.weekdayZh` (Chinese-only format), 3 key names with CJK transliterated.
- Pseudo-locales: `python3 tool/pseudo.py` then in `dev/pseudo_pkg` run `flutter gen-l10n && flutter test`. en_XA = accented +35% length, ar_XB = Arabic-letter RTL pseudo with 6 plural categories and isolates. Dev only, not in the app.
- Phases: `todo-translate.csv` columns phase (wave1 | phase2) and group (core | product | platform-deferred) plus arabic_draft / arabic_reviewed for the native review. Product/billing keys are INCLUDED (wave1). phase2 = ssh/wsl/docker/remote/desktop/dev tools, still ported later, English fallback; `check_i18n.py --all-phases` includes them.
- Not done: Arabic for ~6.4k keys, per-feature package split (single package analyzes in 12s, gen is 2s, so not needed), call-site plural-family audit, RTL pseudo-locale, Arabic font choice.

## Package string fold-ins (timeline rows, reev_git, file explorer)
Source: tools/extras.json (merged by extract.py/ar_core.py). 90 new ARB keys, all Arabic machine drafts listed in tool/todo-translate.csv for native review.
- chat.quota.close and chat.row.* (27 keys): new ids, Arabic from ReevRowStrings. chat.row.status.files is now an ICU plural (`chat.row.status.files`, int `count`, 6 Arabic categories); chat.row.bytes takes int `count`.
- file explorer: 59 keys under the `explorer.*` namespace (ARB `explorer<Field>`), same names as the ExplorerStrings fields.
- reev_git: its ids already exist from the original catalog, so only the package's plural helpers are new: `git.plural.{files,moreFiles,omittedLines,unmodifiedLines}` (int `count`, 6 Arabic categories). The three original `{count} files` keys (changesValue, currentDirty, commitDialog.changesValue) keep the original fixed text; the package should call `git.plural.files` instead.
- Where a package stand-in text differs from the original catalog text for an existing id (7 chat.quota/modelChange/pendingCommand strings), the original catalog text and its Arabic stay canonical.

## Arabic glyph rule
Arabic text must not use arrows (U+2190..21FF), dingbats (check marks) or similar symbols: Arabic fonts often lack them and they render as tofu. Use words (إلى, ثم). check_i18n.py fails on them. Plural entries keep exactly one zero form: viewMore uses `=0`, with no `zero` category.

## Later fold-ins
- settings.shortcuts.* (57 keys) is now required in Arabic (no longer phase2; deferred is 413). The sidebar "Keyboard Shortcuts" is settingsShortcutsTitle.
- Converted to ICU plurals (same ARB key, int `count`): settingsMcpStatusToolCount, settingsSubagentsToolsCount, chatToolCallChildCount, onboardingSessionsCount, onboardingFooterWorkspaceSelection. React callers passed String(count); pass an int.
- build_ar.py isolates Latin tool names (Find, Grep, Write, Edit, ApplyPatch, Bash, Glob) in FSI/PDI, never glues the conjunction "و" to them, and maps Individual Plan / Team Plan to الخطة الفردية / خطة الفريق.
- reev_onboarding: 115 of its 124 ids equal the canonical catalog text and keep the pipeline's Arabic. Package stand-in English that differs from the catalog (6 occupationOnboarding.* strings) is not used; the 3 purchase-shell strings are new keys (purchase.dialog.title, purchase.loadError.goToWebsite, purchase.openWebsite).

## Plural conversion (caller contract)
95 more fixed-form "{count} <noun>" keys are now ICU plurals with the same ARB key (e.g. archivesCount, botsUserCount, taskTimelineDaysAgo, resourceManagerStorageFilesCount, chat.toolCall.workflow card counts). Callers must pass an int, not a String. Where the original variable was not `count` (days, seconds, limit) it is renamed to `count`: taskTimelineDaysAgo, chatReasoningDurationSeconds, automationsErrorCreateLimit, settingsUsageDailyChartDescription. The Arabic zero form says "لا X" for pure labels, and falls back to "{count} X" inside sentences. Not converted: keys with two counts (gitGraphSubtitle*, settingsUsageHeatmap*, *FooterSummary, quickPickFindResults, chatMessageToolSliceNotice, workflow card steps/usage/truncated), because gen-l10n supports one plural per message. Token counts stay fixed ("{tokens} رمز"). chat.permission.fileChange.*Many stay plain (suspected dead). Generator: tools/gen_plural_inplace.py (spec table); output tools/extras.json.

## Two-count keys (split)
- One plural + one invariant: settings.usage.heatmap*Cell, chat.toolCall.workflow.run.usage.value (plural on messages/tools/steps, tokens fixed), settings.{skills,subagents,plugins}.footerSummary (plural on total, `enabled` fixed), quickPick.find.results, chat.message.toolSlice.notice, chat.toolCall.workflow.card.steps, chat.toolCall.workflow.run.truncated (plural on the total; `total` is renamed `count`; `current`/`shown`/`done` stay plain placeholders).
- gitGraph.subtitle and gitGraph.subtitle.hasMore are now templates `{commits} across {lanes}` (String placeholders). Build the parts with gitGraphSubtitleCommits / gitGraphSubtitleLatestCommits (hasMore) and gitGraphSubtitleLanes (each an int-count plural), then pass them in. roundtrip.py skips these overrides on purpose.
- Composer: dedicated keys composerRemove ({name}), composerAttachmentFailed ({name}), composerAttach, composerModel, composerSendFailed, composerBlocked. Reuse original ids for the rest: send=chat.send, stop=chat.stop, cancel=common.cancel, provider=chat.toolbar.combined.provider, thought=chat.reasoning.thinking, hint=chat.placeholder.newTask / newTaskMobile / followUpAsk. The composer's held copy is not a set of its own: the paused-queue dialog takes it from the catalog's queue-confirm keys, chatQueueSendConfirmTitle/Clear/Keep ("Send message?", "Clear queue", "Send message"), the same text the original queue dialog draws from chat.queue.sendConfirm.title/.clear/.keep.
- git.changeContext.openFile: new key ("Open file").

## Phase2 Arabic
All 413 deferred (phase2) keys (remote, ssh, titleBar, developerTools, tokenDebug, docker, wsl, desktopMenu, debugInfo) now have machine-drafted Arabic and are on the review list. They stay deferred: their namespaces are NOT in requiredNamespaces, so CI never requires them, but the ratchet protects the Arabic from being lost. `check_i18n.py --all-phases` also passes.

## Terminology audit (7218 keys)
One Arabic term per English term: Directory/Folder = مجلد, System prompt = تعليمات النظام, Workflow = مسار العمل, Plan mode = الخطة, Diff tab = الفروقات, Pending = معلّق, Continue = متابعة, Reev Agent = وكيل Reev. Other differences found were gender/definiteness variants and were kept.

## New keys: worked-for row and tasks chip
- `chatRowToolCount(int count)`: ICU plural, six Arabic categories ("tool/tools").
- `chatRowWorkedForTools(String seconds, String tools)`: pass `tools = l10n.chatRowToolCount(n)`; seconds is a plain number string.
- `chatRowTasksChip(String done, String total)`: "Tasks 1/3".

## Directional glyphs (chevrons, arrows)

`Icon` mirrors a glyph on its own when the ambient text direction is
right-to-left and the glyph carries `matchTextDirection`. `chevron_left`,
`chevron_right` and every `arrow_*` variant carry it; `Icon.textDirection` opts
one icon out. So:

- Name the semantic glyph once: `chevron_right` for forward, `chevron_left` for
  back, and let the framework mirror it. Do not branch on
  `Directionality.of(context)`.
- A direction branch is right only inside a subtree whose text direction is
  pinned (a `Directionality` wrapper, or `textDirection: TextDirection.ltr` on
  the icon itself), because there the framework does not mirror and the manual
  swap is the only flip.
- `EdgeInsets.only(right:)` and other physical values are the same kind of
  exception: correct inside a pinned ltr subtree, wrong outside it.

Branching by direction outside a pin is a second flip: the arrow ends up
pointing backwards. A test on `Icon.icon` cannot see that, because the constant
is right and the drawing is wrong. Measure the pixels instead: `glyphPointsIn`
in `package:reev_design/testing.dart` reads the direction a chevron actually
paints, and a test that measures both directions in one run fails if the
measurement itself is stuck on one answer.

Correct as they stand, so a sweep does not "fix" them:

- `packages/reev_file_explorer/lib/src/file_tree_row.dart:201` - swaps the
  chevron by direction AND pins the icon (`textDirection: TextDirection.ltr`),
  so the swap is the only flip; the rotation sign branches with it.
- `packages/reev_file_explorer/lib/src/code_viewer_entry.dart:306` - a literal
  `EdgeInsets.only(right: 12)` gutter inside `_CodeBody`'s pinned ltr
  `Directionality`: physical padding by design.
- `packages/reev_settings/lib/src/sections/appearance_section.dart:664` - a
  literal `EdgeInsets.only(right: 10)` inside the pinned ltr unit suffix.

Sweep: grep `Directionality.of(context)` in `app/lib` and `packages/*/lib`, and
for each hit look for an enclosing pin. The "RTL checklist" cited by
`packages/reev_design/lib/src/tokens/reev_bidi.dart` is not in this repo; this
section is the rule that is.

## A shared widget is photographed by more than one package

`ReevSidebar` and the other widgets in `reev_design` are cut into golden masters
by `packages/reev_design/test` and by `app/test`. A change to the widget moves
every master that renders it, in every package, so re-cutting only the master in
the package you were working in leaves the other one stale and red on the branch.
The suite you ran cannot see it, because that test lives in the other package.

Find them before you cut:

```sh
grep -rl "ReevSidebar" --include=*_test.dart app/test packages/*/test \
  | xargs grep -n "matchesGoldenFile"
```

That prints every test that renders the widget and the master each one cuts.
Re-cut all of them for the locale or direction you changed, and run the ones you
expect not to move: an English master that moves under a direction change means
the change was not direction-only, so read it instead of re-cutting it.

Worked example (2893ba89, the sidebar host tag): the change was in
`packages/reev_design/lib/src/widgets/reev_sidebar.dart`, and it moved
`packages/reev_design/test/goldens/sidebar_grouped_rtl.png` (806px, 0.08%) and
`app/test/goldens/sidebar_grouped_ar.png` (206px, 0.06%). Both diffs sat in the
same box, 45x8 logical pixels inside the tag, and both were the ellipsis moving
from the leading edge ("...work-") to the trailing one ("work-..."). The English
masters did not move.
