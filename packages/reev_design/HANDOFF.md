# reev_design handoff notes

## Token lint

Run on any directory of Dart sources (the app, not this package, which defines the tokens):

    dart run tool/check_tokens.dart [--warn] [--allow FILE] DIR [DIR...]
    bash tool/check_tokens.sh --warn path/to/app/lib

It flags raw colors, font sizes and spacing literals and prints the token to use. Exit code 1 when anything is flagged (0 with `--warn`). Silence a single line with a trailing `// token-ok: reason`. Skip paths with an allowlist file (one substring per line); `tool/token_allowlist.txt` is the default and skips the token and theme definitions.

| Literal | Use instead |
| --- | --- |
| `Color(0xFF...)`, `Colors.red` | `context.colors.<token>`: foreground, foregroundSubtle, background, card, panel, popover, brand, success, warning, destructive, iconBlue |
| `Color(0xFFFFFFFF)` on a filled button | `colors.primaryForeground` (or `foregroundInverse`) |
| tint of a token | `colors.x.withValues(alpha: 0.14)` |
| `BoxShadow(color: Color(0xFF000000)...)` | allowed; keep alpha 0.28 or lower |
| `fontSize: 8 / 9 / 11 / 12 / 13 / 15 / 17` | `typography.x2s / xs / sm / caption / base / lg / xl` (sizes at uiFontSize 13) |
| `fontSize: 16` on inputs | `typography.mobileInputSafe` |
| `fontSize: 23 / 29` | `typography.settingsTitle / settingsTitleLg` |
| `EdgeInsets...(4, 8, 12, 16, 20, 24, 32, 40, 48, 64)` | `ReevSpacing.s1 s2 s3 s4 s5 s6 s8 s10 s12 s16` |
| off-grid padding (5, 10, 14) | nearest ReevSpacing step; keep the literal only with `// token-ok` for optical fixes |
| row or button height 44 or 48 | `ReevSpacing.minTapTarget` / `minTouchTarget` |
| `Duration(milliseconds: 120 / 200 / 320)` | `context.motion.fast / base / slow` (also `context.motion.effective(d)` for reduced motion) |

The RTL lint (`tool/check_rtl.sh`) is separate and still bans left/right APIs.

## Status colors and text contrast (reevLegibleOn)

The web's light-theme `warning` token is only about 3:1 on a white popover (2.73:1 on pure-white). The values are verbatim web tokens, so they are not changed. Status colors are fine for rails and large icons, but not for small text.

- Use `reevLegibleOn(accent, background, towards)` for small text or icons drawn in a status color. It moves the color toward the foreground until it reaches 4.5:1 (pass `min: 3` for large icons).
- Keep the raw token for rails, dots, fills and tints.
- `ReevApprovalDock` and its Full access row already do this.
- `test/states_theme_parity_test.dart` checks the pairs in all 26 themes.
- Any new widget that draws text in `warning`, `destructive` or `success` should do the same.

## High contrast (opt-in)

Defaults stay verbatim. `ReevTheme.zaiLight/zaiDark(highContrast: true)`,
`ReevThemes.build(spec, highContrast: true)` and `ReevColors.highContrast(dark:)`
give the AA variant: subtle alpha raised, opaque surfaces, input borders >= 3:1,
status colors >= 4.5:1 (light: success #1B7E39, destructive #D02D2D, warning
#A55B00, gitRenamed #096BD8; dark: destructive #CC4949). Seed themes that still
miss are darkened until they pass. Caveat: dark destructive text is ~3.6:1, so
use `reevLegibleOn` for small destructive text. Test: test/high_contrast_test.dart
(all 26 themes + both Zai).

## Appearance screen and automatic legible status text

- `ReevAppearance` (themeId, highContrast, fontScale 0.85-1.5, density) with
  `.theme()` and `.wrap(child)` (font scale multiplies the OS scale, capped 2x).
- `ReevAppearanceScreen(value, onChanged, labels)`: live preview, 26 theme cards
  (dark then light, mini preview painted in each theme's own colors, check when
  selected), high-contrast switch strip, five font steps, three density strips.
  `ReevThemeCard` is public. Labels come from l10n (en/ar), Western digits.
- `reevSafeStyle(context, style)` / `context.legibleStatus(color)`: BidiText,
  ReevAutoText and ReevMenu labels now correct raw status colors (destructive,
  success, warning, git*, iconPurple) to 4.5:1 on page and card automatically.
  Rails, icons and fills keep the raw token. Plain `Text` outside these widgets
  is not covered: use BidiText.

## Status-text lint

`bash tool/check_tokens.sh DIR...` (run from reev_design, pass other packages'
lib dirs) also flags plain `Text`/`Text.rich`/`TextSpan` whose color is a raw
status token (destructive, success, warning, git*, iconPurple), including
multi-line calls. Fix with BidiText, `context.legibleStatus(c)` or
`reevLegibleOn`. Suppress a deliberate case with `// token-ok: reason`.

## Motion tokens, diff/terminal readability

- Only tokens/reev_motion.dart holds duration/curve literals (`ReevMotion.fastD/baseD/slowD/pageD`, loop durations, `curveOut/curveIn`); the lint flags raw ones. test/motion_audit_test.dart asserts nothing keeps animating under `disableAnimations`.
- `ReevCodeColors` (`diffAddedText/diffRemovedText/diffAddedLine/diffRemovedLine`) and `ReevTerminalColors.legible()` give 4.5:1 on all 26 themes; raw tokens stay verbatim. See DESIGN_REVIEW_CHECKLIST.md.

## Adaptive / tablet kit

- `ReevBreakpoints` (medium 600, twoPane 720, expanded 1100, compactHeight 480, readableWidth 720, secondary 320-560, 40% default), `ReevWindow` (width/height class, fold), `reevSideInsets`.
- Widgets: `ReevTwoPane` (fold-aware, draggable `ReevSplitDivider`), `ReevReadableWidth`, `ReevSafeSides`, `ReevAdaptiveBuilder`.
- Two-pane session + files from 720dp. Headers shrink to 44 in compact height via `ReevHeightClass`.
- `ReevLayout.compactBreakpoint` (768, web parity) is unchanged and separate from the 720 two-pane breakpoint.
- Tests: test/adaptive_test.dart (20) with goldens for landscape phone, tablet portrait/landscape, fold book, LTR and RTL.

## Polish kit + brand assets

- Micro-interactions (lib/src/widgets/reev_micro.dart): ReevSendButton (idle/sending/sent, 44 hit area), ReevApprovalCard (two-pulse accent border, compact approve/deny), ReevStreamingCursor (breathing block). All reduced-motion safe.
- ReevPanda (lib/src/widgets/reev_panda.dart): mascot painter, same geometry as assets/brand/reev_panda.svg; optional breathing, monochrome variant. Brand colors are fixed (token allowlist), not themed.
- ReevEmptyState gained an illustration slot (ReevPanda replaces the icon).
- docs/POLISH_SPEC.md: spacing rhythm and widget mapping for session, onboarding, settings.
- docs/ICON_PIPELINE.md + assets/icon/*.svg + tool/export_icons.py: adaptive icon layers, monochrome themed icon, splash, Play 512, density PNGs (cairosvg/rsvg/inkscape + Pillow).
- Tests: test/micro_test.dart (12) with goldens; suite 534 passing.

## Session-pane screen kits

- reev_usage.dart: ReevUsageDashboard/ReevUsageSummary/ReevUsageBarChart/ReevRecorderMetrics (cost, tokens, cache hit, recorder metrics; chart label height follows text scale).
- reev_rewind.dart: ReevRewindView/ReevTurnTimeline/ReevRestoreDryRunList/ReevRewindConflict (dry-run checkboxes, Keep both/Overwrite local).
- reev_subagents.dart: ReevSubagentTreeView/ReevSubagentTree (nested indent, pulse live status, collapse, cancel 44).
- reev_automations.dart: ReevAutomationsView/ReevAutomationList/ReevAutomationRunHistory (switch, edit, badges).
- ReevOfflineBanner added to reev_feedback.dart; every screen takes state (loading/empty/error/content) + offline. Panda empty states.
- Specs: docs/SPEC_USAGE.md, SPEC_REWIND.md, SPEC_SUBAGENTS.md, SPEC_AUTOMATIONS.md.
- Tests: test/screens_test.dart (11) with 12 goldens: LTR, long-Arabic RTL, empty/error/offline, 2.0x text. Suite 545 passing.

## Manager kits + l10n + a11y delta 7

- reev_integrations.dart: ReevHookList/ReevSkillList/ReevMcpServerList + ReevManagerView (states wrapper).
- reev_notifications.dart: ReevNotificationList/ReevPermissionList/ReevNotificationsView (system permissions = badge + disabled switch).
- reev_quota.dart: ReevQuotaBanner (ok/warn/critical/exhausted) + ReevModelPickerList (available/current/restricted).
- tool/golden_diff.py: baseline-vs-current screenshot diff with HTML report, exits non-zero over 0.1% pixel change; verified on self-compare and an injected diff.
- A11y delta 7 applied: ReevTurn.statusLabel, merged restore checkbox node, subagent chevron semantics, ReevUsageDay.valueLabel. test/screens_a11y_test.dart passes (needed: theme in _app, finder API fixes).
- l10n: every user-facing string in the 4 screen kits is now a required param fed from ScreensL10n (see docs/SPEC_*.md l10n sections). ReevAutomation.subtitle is caller-joined (automationsScheduleNext). A/M/D markers -> localized changeLabels. ReevOfflineBanner.label required. Subagent status badges localized en+ar in goldens.
- Automations double trigger: switch/edit each fired once in tests, but the row had two edit bindings (text-area tap + icon); consolidated to the icon button only.

## i18n refactor + RTL deltas 4/5 + Arabic joining fix

- SHIP-BLOCKER root cause: ThemeData merges M3 default letterSpacing (0.15-0.5) into textTheme slots whose token style leaves it null; TextField's editable style inherits it and nonzero letterSpacing disables Arabic joining (hint/static text were unaffected). Fix: explicit letterSpacing: 0 in ReevTypography.fromUiFontSize (at() + monoBase). Verified joined in focused ReevTextField goldens (join_ab, join_ab2, regenerated caret/selection).
- caret_selection golden viewport was 70 logical px (degenerate: field overflowed); now 780x280. All caret/selection goldens regenerated joined.
- RTL delta-4: automations run-history timeLabel/summary use firstStrongDirection (digit-led LTR strings no longer flip in RTL).
- RTL delta-5: hasCursiveLetters in reev_bidi.dart + sidebar letterSpacing skip for Arabic + bidi_cursive_test.
- Design decisions applied: usage bar chart pinned chronological LTR in RTL; rewind dry-run path end-aligned in RTL (no collision with line counts).
- R4: usage bars + timeline current dot use colors.brand (visible in light theme; accent is a pale wash there); question panel header ellipsizes at 2x (Expanded+ellipsis, golden r4_question_panel_2x); light-theme golden r4_light.
- Subagent names and automation titles already clip (maxLines 1/2 + ellipsis); confirmed in goldens.

## Final polish delta

- Notifications + integrations kits: all English defaults now required ScreensL10n params (notificationsSystem/Permissions/EmptyTitle/ErrorTitle, integrationsConnect/Disconnect/Connected/Connecting/Failed/Disconnected/EmptyTitle/ErrorTitle, toolsCountLabel pre-formatted via integrationsToolsCount, screensRetry). ReevMcpStatusLabels typedef.
- usageSectionRecorder doc reference corrected to usageSectionSession ("Session metrics").
- 2x findings: ReevRewindConflict buttons Wrap (no overflow at 390/412); subagent names wrap to 2 lines (was 1).
- Screen goldens regenerated at 390x844; full suite 568 tests green on a verify pass; analyze 0 errors; RTL lint clean.

## 430 variants + full-wrap names + light contrast audit

- Every scene in screens_test.dart and managers_test.dart now shoots 390x844 AND 430x932 (`_lg` suffix); _host/scene take size. 175 goldens total.
- New manager state scenes: screen_manager_loading, screen_manager_error (with Retry), screen_mcp_offline (banner + cached list), each at both sizes.
- Subagent tree and automation list names wrap with NO line cap (was maxLines 2 + ellipsis; pane N still ellipsized at 2x). Automation row restructured: name on its own full-width line, subtitle+badge+edit+switch below.
- Light-theme contrast audit (test/screens_contrast_test.dart, 18 tests) measured what the new screens actually paint in zaiLight. Raw findings: foregroundSubtlest 2.35:1, foregroundSubtle 4.13:1, accent #EBF4FF 1.05:1 (it is a fill, not an icon color), warning icon 2.51:1 on the 12% banner fill, idle badge label 3.03:1.
- Fixes (tokens untouched, corrected at call sites): new reevLegibleText() in reev_legible.dart (composites alpha, lerps toward foreground until 4.5:1, no-op when already passing) applied to every subtle-text use in the 7 screen kits; reevLegibleOn(min: 3) for warning icons (offline banner, quota banner, notification warning); badge label colors corrected uniformly in ReevBadge; model-picker check accent->primary; notification approval icon + unread dot accent->iconBlue.
- The dark subtle tokens also fail 4.5:1, so the correction fires there too; dark goldens regenerated with slightly brighter subtitles.
- New light goldens (test/screens_light_test.dart): screen_light_automations/notifications/quota at 390x844 as visual backup for the audit.
- Follow-up for design owner: the same raw subtle tokens are used uncorrected in older widgets (sidebar, ask, composer, states); either extend reevLegibleText there or adjust tokens upstream (allowlist in contrast_test.dart already tracks the web-parity failures).
- Suite: 589 tests green; analyze 0 errors/warnings; RTL lint clean; no token-lint hits in edited files.

## Legibility extension + 2x row fixes (slim after 2ccf2cba)

- reevLegibleText extended to older widgets at the call site: sidebar (section headers, project names, host tags, counts, shortcuts), ask (hints on input bg, body text, approval option labels), composer (hint, chip labels/subtitles, attachment subtitles, model dropdown label), states (empty/error/detail text). Icons, slider ticks, switch colors untouched. Tokens untouched.
- Pane-owner 2x fixes: automation subtitle now full-width and wraps with no line cap (was ellipsizing "Next: Tomorr..."); badge/edit/switch moved to a row below. Subagent rows restructured the same way: badge + cancel under the name, so the name keeps the full row width at 2x. New screen_subagents_2x golden with a long name verifies it.
- toolbar light goldens shifted 0.09% (model dropdown label legibility) - regenerated and inspected.
- Diff harness report for the changed goldens: /downloads/golden-report-legibility/index.html (17 changed + 2 new, all accounted for: automations/subagents row restructure, sidebar/ask text legibility, toolbar label).
- Suite: 589 tests green (44 files); analyze 0 errors/warnings; RTL lint clean.

## Full legibility coverage + RTL badge alignment

- reevLegibleText now applied at every text call site using the subtle tokens: timeline (collapser label, body, summary), pill_list (subtitles, section headers), feedback (empty-state body), work_bar (label), text_field hints (on input bg). Icons, IconTheme, slider ticks, switch colors untouched. This completes full coverage: no widget ships raw foregroundSubtle/foregroundSubtlest as a text color anymore.
- RTL subagent badge alignment: root cause was the status dot vertically centering on the taller row (name + detail + badge), landing at badge height and reading as an inset in RTL. Dot now top-aligns with the name line (CrossAxisAlignment.start + top padding); badge sits flush under the name start edge.
- Hooks/skills/MCP manager kits were already shipped (reev_integrations.dart: ReevHookList, ReevSkillList, ReevMcpServerList, ReevManagerView + goldens incl. loading/error/offline state scenes at 390 and 430).
- Diff report refreshed: /downloads/golden-report-legibility/index.html. New flags vs previous round: caret_hint x2, chat light x4, controls light x4, plus previous automations/subagents/sidebar/toolbar set. All are legibility corrections; inspected chat_light_ltr_x2.0 and the RTL subagent scene visually.
- Suite: 589 tests green (44 files); analyze 0 errors/warnings; RTL lint clean.

## Dismissible session banners (engine session.updated banner payload)

- ReevBanner gained onDismiss + dismissTooltip (assert: tooltip required when dismissible; no English default). Close button at the end edge, 44dp, directional. Non-dismissible banners unchanged.
- Usage: map payload.detail.banner -> ReevBanner(kind from level, message: text.ar, onDismiss: dismissible ? ... : null, dismissTooltip from ScreensL10n).
- States check: controls gallery goldens (light/dark, ltr/rtl, 1x/1.5x/2x) now include a dismissible Arabic banner; tests for dismiss firing in RTL and absence when not dismissible. Suite 591 tests green.

## Offline banner Reconnect action

- ReevOfflineBanner: optional onReconnect + reconnectLabel (required with onReconnect, ScreensL10n-fed). Action sits UNDER the message (ghost ReevButton in a Column), so long Arabic text keeps full width. Icon top-aligned. Existing callers unchanged (label only).
- test/offline_banner_test.dart: placement + tap, no-action case, goldens offline_banner_{ltr,rtl}_x{1.0,2.0}.
- Existing offline goldens regenerated (icon alignment). Suite 597 tests green.

## Icon/indicator contrast pass

- MCP connect icon (failed/disconnected rows) was colors.accent (invisible in light, ~dark-on-dark in dark). New reevAccentOn(colors, bg) in reev_legible.dart: accent when it reaches 3:1, else iconBlue. Applied to MCP connect, approval-card shield icon, streaming cursor, rewind undo icon, subagent running dot.
- Raw warning icons corrected with reevLegibleOn(min 3): rewind conflict icon, setup-status warning, approval medium risk color, warning toast.
- test/icon_contrast_audit_test.dart: 32 checks (icon colors on background and card, both themes).
- Goldens regenerated; diff harness: 190 compared, all under the 0.1% flag (small icon-pixel changes).

## Round: gen-ui widgets (INFERRED schema)

- `lib/src/widgets/reev_gen_ui.dart`: `ReevGenUiBlock` renders a small JSON schema (Map or JSON string) with node types text/button/choice/input/list/table/form. `ReevGenUiLabels` carries all user-facing strings (required, ScreensL10n-fed). Exported from `lib/reev_design.dart`.
- Schema is INFERRED (spec option A, Flutter-native declarative); original module was not in the library at build time. Marked in doc comments.
- Safety: every action routes through `showReevConfirm` showing the exact message text; no auto-send, no URL opens, no tool calls. Single `onAction(userConfirmedMessage)` callback. Empty form sends nothing. Unknown keys ignored.
- Caps: maxNodes 60, maxDepth 4, maxTextLength 2000, maxTableRows 50, maxMessageLength 1000. Malformed/over-cap schema renders errorLabel.
- 19 tests in `test/gen_ui_test.dart` (behavior + goldens: light/dark x ltr/rtl x 1x/2x), all passing. Goldens matched on ReevGenUiBlock.
- Verify: analyze clean, check_rtl clean, no new check_tokens issues, full suite (47 files) green.
- NOT done: host wiring of onAction to session send; header title is caller-formatted; schema provisional pending corrected spec.

## Round: responsive pass (tablets/foldables, 1.5x/2.0 font) + reduced-motion audit

- test/responsive_screens_test.dart (12 goldens): the 3 main screens (chat/session, appearance/settings, ask/onboarding) at tablet 800x1280 @1.5x and fold book 696x841 + hinge @2.0, LTR and RTL. Screen compositions apply ReevSafeSides + ReevReadableWidth (content caps at 720, centered on wide views). No overflows; no kit fixes were needed.
- Motion audit: every animating widget routes through context.motion.effective (Duration.zero under reduced motion) or an explicit reduceMotion gate. Added coverage to test/motion_audit_test.dart: ReevApprovalCard pulse (never starts under reduced motion, sanity when allowed) and ReevBottomDock swap (instant under reduced motion).
- Verify: analyze clean, check_rtl clean, no lib changes (token lint untouched), full suite green (48 files).
- NOT done: gen-ui WebView card wrapper (next order); single-pane screens do not avoid the hinge area themselves (fold splitting stays ReevTwoPane's job).

## Round: gen-ui WebView card wrapper (option B frame)

- lib/src/widgets/reev_gen_ui_web.dart: ReevGenUiWebCard, the visual frame for the sandboxed gen-ui WebView. States: loading (skeleton + live-region label), error (icon/title/detail/retry), libraryMissing (offline + library not cached, retry), content (live WebView child, snapshot placeholder behind it until the child arrives).
- Controlled expand/collapse: `expanded` + `onExpandChanged`, 44dp button with semantics expanded state; content height animates collapsedHeight -> expandedHeight via AnimatedContainer on context.motion.effective (instant under reduced motion). State swaps fade via AnimatedSwitcher, also gated.
- ReevGenUiWebLabels: all strings required (ScreensL10n-fed), no English defaults. The card never opens URLs or sends messages; only onRetry and onExpandChanged callbacks exist. The WebView itself is owned by the shell and passed as `child`.
- test/gen_ui_web_test.dart: 16 tests, 10 goldens (5 states x ltr/rtl, dark): genui_web_{loading,error,offline,collapsed,expanded}_{ltr,rtl}.png, all visually inspected. Fixed an AnimatedSize-with-LayoutBuilder layout-mutation crash by switching to AnimatedSwitcher + AnimatedContainer.
- Verify: analyze 0 errors/warnings (1 pre-existing info in reev_timeline.dart untouched), check_rtl clean, no new check_tokens issues, full suite green (49 files).
- NOT done: WebView itself (shell-owned sandbox), native ReevGenUiBlock stays as the fallback renderer only; no host wiring.

## Round: RTL banner/offline golden polish (2025-12-02)

Polish pass on the golden set for banners/offline states in RTL. Finding: no kit
fixes needed. Existing RTL goldens (offline_banner_rtl at 1.0x/2.0x, controls
dark/light banner strips, states_session_rtl gallery, screen_mcp_offline LTR)
inspected: reconnect button mirrors, icons at start, dismiss at end edge, error
wrap fine. Coverage added:

- test/managers_test.dart: `mcpLabelsAr` + `serversAr` consts (Arabic status/count
  labels, English names/URLs for bidi) and scenes `screen_mcp_rtl_ar` +
  `screen_mcp_offline_rtl_ar` (dir rtl), 390 + 430(_lg) variants each.
- test/offline_banner_test.dart: `_host` gained optional `theme` param; light-theme
  goldens `offline_banner_light_{ltr,rtl}.png` pin the reevLegibleOn(3) warning-icon
  correction on light.

All 6 new goldens visually inspected (banner right-aligned, rows mirrored, URLs
LTR mono, Arabic counts legible). Verify: analyze lib 0 errors/warnings (1
pre-existing info reev_timeline.dart:269), test infos pre-existing (10),
check_rtl clean, check_tokens 82 pre-existing, full suite 691 green in 2 batches.

## Round: empty states, haptics audit, parity

### Empty states (Arabic RTL, 390w, scale 1.0 and 2.0)
Goldens `empty_<pane>_rtl_ar{,_x2}.png` for sessions, git, files, terminal, mcp, search, settings. Test: test/empty_states_test.dart.

### Haptics + press feedback
| Control | Result |
|---|---|
| ReevPressable (new, dims to 0.55, reduced-motion safe) | composer suggestion rows, pill row, timeline jump pill, work bar |
| ReevSwitch | selection haptic |
| ReevSendButton | medium haptic |
| Approval dock Allow/Deny/Always | medium haptic |
| ReevChip delete | 28dp pressable, tooltip required (`deleteTooltip`) |
| Left alone | controls already on Material ink or with haptics (reorder, expand) |

### Parity deltas (home-empty, mode-menu, add-context-menu vs shots)
| Delta | Verdict |
|---|---|
| Mode menu: icon leading, check trailing on selected | bug, fixed |
| Add-context list clipped at maxHeight 220 | intentional (scrolls) |
| Home: gradient REEV wordmark absent | intentional (shell artwork) |
| Home: send button disabled look when empty | intentional |
Not exhaustively pixel-diffed; comparison was visual.
# Parity report: kit fixtures vs original shots

Harness: `python3 tool/parity_diff.py [--tol 24] [--max-pct 2]` pairs ref/shots/*__dark__ltr__1.0__390x844.png (780x1688, downscaled to 390x844) with test/goldens/parity_*_ltr.png. Writes shot|golden|diff images and report.md. The library holds 3 shots only; all 3 are covered. Raw diff % stays above the 2% PASS line on purpose: the deltas below are intentional or shell artwork.

| shot | diff % | status |
|---|---|---|
| home-empty | 6.3 (was 11.2 before fixture + fixes) | REVIEW, all remaining deltas intentional |
| mode-menu | 7.7 | REVIEW, intentional |
| add-context-menu | 17.3 | REVIEW, intentional (suggestion list design) |

## Fixed (bugs)
| Delta | Fix |
|---|---|
| Quick chips were full pills; original is a rounded rectangle | `ReevButton(shape: ReevButtonShape.rounded)` (md radius), default pill unchanged |
| Project selector sat outside the composer; original has it as a header inside the card | `ReevComposer(header:)` slot |
| Banner (Set + dismiss) was loose glass buttons; original is a bordered bar | fixture now a bordered bar with ghost rounded Set |
| Mode menu: icon leading, selected only by check | icon leading, trailing check (earlier round) |
| Mode menu opened downward over the chips; original opens upward from the composer | `ReevSelectMenu` offsets upward (Flutter clamps on screen) |
| Mode menu selected row bold 700 | 500, check carries selection |
| Mode menu min width 200 vs original ~255 | minWidth 256 |

## Intentional deltas
| Delta | Reason |
|---|---|
| Greeting 16px bold vs 20px regular, composer text 16px vs 14px, caption sizes | readable phone sizes, token-bound (tokens untouched), A11y rules |
| Send button 44dp target with 36 visual, toolbar icons 44dp | 44dp touch rule |
| Header buttons plain icons vs bordered circles | shell chrome, not kit scope |
| REEV gradient wordmark | shell artwork |
| Mode control shows icon + label + chevron | visible label for a11y, original is icon only |
| Suggestion list: floating glass strips, brand ring on selected, no outer card | kit design decision (44dp rows, glass over any background) |
| Suggestion list: file-type icons and footer hints | now supported by `ReevSuggestion.leading` and `ReevComposer.footerHints/footerNote`; shell supplies icons and strings |
| Divider after the first mode option | now `ReevOption.dividerBefore` |
| Disabled send looks muted | same as original |

### Shell-facing APIs added
- `ReevSuggestion.leading` (Widget, 16dp, excluded from semantics) replaces the kind icon.
- `ReevComposer.footerHints` (`ReevSuggestionHint(trigger, label)`) and `footerNote`: strings passed by the app; trigger glyphs pinned LTR.
- `ReevOption.dividerBefore`: divider above a row (ignored on the first).
- `ReevSelectMenu` upward offset is the measured menu height (TextPainter at the current text scale, wrapped at the real menu width), verified at scale 1.0 and 2.0 (test/kit_apis_test.dart).
Goldens: kit_select_menu_rtl_ar, kit_suggestions_footer_rtl_ar.

### Self-review (dead code / unused tokens)
- Public types with no reference outside their own file or tests: ReevSidebarProjectHeader, ReevSidebarProjectSection, ReevJumpToLatest, ReevRewindConflict, ReevAutomationList, ReevAutomationRunHistory, ReevUsageSummary, ReevRecorderMetrics, ReevNotificationList. All are exported shell-facing API, so kept. They now have direct tests (test/shell_types_test.dart).
- Token members never referenced: spacing s0, s10, s12, s16, folderRowHeight, minTargetGap; shape xsRadius. Generated web-parity tokens, kept (tokens stay untouched).
- No other dead public widgets found. Suggestion list cap is now min(380, 45% of screen height).
- Index of all widgets: GALLERY.md (generated by tool/gen_gallery.py).

### Bug found by the new tests
`ReevSidebarProjectSection` used `AnimatedSize(duration: Duration.zero)` under reduced motion, which asserts ("RenderAnimatedSize mutated in its own performLayout"). Fixed: under reduced motion the body renders with no AnimatedSize.

### Reduced-motion sweep
- Grep of AnimatedSize / AnimatedCrossFade / AnimatedContainer / AnimatedSwitcher: only AnimatedSize with a zero duration was unsafe. 3 sites (ask other-option, work bar, sidebar project section). All now use `ReevAnimatedSize`, which returns the child under reduced motion. AnimatedContainer/Switcher/Rotation with Duration.zero are fine.
- `tool/reduced_motion_sweep.sh` (env REEV_REDUCE_MOTION=1, wired in test/flutter_test_config.dart) runs the WHOLE suite with the platform disable-animations flag. Before the fix it broke ask_test (7 tests, the AnimatedSize assert). After: no exceptions. The 6 tests that assert motion-ON behavior (micro_test approval card goldens, motion_widgets streaming text / expandable / page slide ltr+rtl, toolbar bottom dock) use `motionOnTestWidgets` (test/sweep.dart) and are skipped under the sweep. Sweep result: 0 failures, 6 skipped; normal run: all pass.

## Subagents page (design)
`lib/src/widgets/reev_subagents_page.dart`, tests test/subagents_page_test.dart, goldens subagents_page_{rtl_ar,rtl_ar_x2,ltr_en,empty_rtl_ar}.png.
- `ReevSubagentsPage(state, labels, policy, runs, offline, onStop, onHandoff, onPolicyChanged, onRetry)`: active runs (loading/empty/error/content) above the policy editor.
- `ReevSubagentRun {id, name, state(running|stopping|stopped|handedOff|done|failed), contextPct, tokensLabel, depth, costLabel, turnsLabel, updatedLabel, overrideLabel?}`: UI model; the shell maps backend runs to it and pre-formats all numbers (Arabic digits via ScreensL10n).
- `ReevSubagentPolicy {thresholdPct=40 (10..90 step 5), action(compact|handoff|off), maxDepth 1..5}`; `ReevSubagentPolicyEditor` is usable alone.
- `ReevContextMeter`: bar from the start edge, threshold tick, percent as text, warning color plus "over threshold" badge (never color alone).
- Stop and Hand off buttons only on running runs (44dp targets, medium haptic). Stop has no confirm dialog in the kit: the shell decides.
- Not in the kit: live updates, per-agent override editing (display only via overrideLabel), the page title / app bar.

## Subagents page: Stop confirm + dense cards (Dec 2)
- `onStop` fires only after a destructive `showReevConfirm` (focus on Cancel). New required labels: `stopConfirmTitle`, `stopConfirmBody(runName)`, `stopConfirmAction`, `stopConfirmCancel`. `confirmStop: false` skips it (shell may use its own dialog).
- Run card: name + state badge on one row; over-threshold / override badges only when present; one flowing stats line (tokens as isolated LTR run, turns, cost, updated); Handoff/Stop inline with stats when card width >= 420 and text scale <= 1.3, else on their own row. Meter 10dp tall, threshold tick kept. Per-agent overrides are display-only in v1.

## ChatGPT sign-in UI (`reev_provider_auth.dart`)
- `ReevProviderAccountTile` (providers/settings entry): name, status badge (signedIn/expired/signedOut with text), account detail LTR, Sign in/out button.
- `ReevSignIn(step: start|starting|waiting|completing|success|error)`. Stateless: shell maps begin -> starting, authorizeUrl opened -> waiting (shows `loopbackUrl`, Open again, Copy link, expandable paste-URL fallback with `pasteController`, `pasteError`), complete -> completing, result -> success (`accountLabel` email/plan) or error (`errorMessage` localized, `errorDetails` raw code, LTR selectable). Expired (600s TTL) = error step with its own message. All strings required via `ReevSignInLabels`.

## Review screen (`reev_review_page.dart`)
Design only; the shell maps the review RPCs. All strings via `ReevReviewLabels` (required, no defaults), numbers pre-formatted by the caller.
- `ReevReviewPage(state, labels, files, secrets, ci, pr, committing, expandedPaths, onApply, onDiscard, onCommit, onCreatePr, onOpenPr, onRetry)`. Order: summary, CI panel, secrets banner (only when findings exist), files, Commit, then Create PR (or the PR result card once `pr` is set).
- Files: `ReevReviewFile(path, kind added|modified|deleted|renamed|binary, addedLabel, removedLabel, oldPath, hunks, decision pending|applied|discarded, busy)`. Path pinned LTR (dir muted, file name bold), badge + counts, Apply / Discard row below (hidden once decided). Discard asks first (`showReevConfirm(destructive)`, focus on Cancel); `onDiscard` fires only after confirm. Binary shows `binaryNote`, no hunks shows `noHunksNote`.
- Hunk view: `ReevDiffHunk.parse(patch)` (single unified hunk, numbers from the header) or build `lines`. Always LTR, horizontal scroll, tinted via ReevDiff colors plus a +/- mark and a spoken "added/removed line" prefix (not color only).
- Secrets: `ReevSecretFinding(path, lineLabel, kind)`. Any finding disables Commit (button looks disabled, `commitBlockedNote` live region).
- CI: `ReevCiStatus(state none|pending|passing|failing, checkName, failedLogTail)`; failing shows a selectable LTR log tail (max 10 lines).
- PR: `ReevPrSheet` (title, body, base, head; base/head pinned LTR; `error`, `busy`) and the result card (`ReevPrResult(numberLabel, url)`, Open button).
- Restore dry-run: `ReevRestoreSheet(items edited|deleted|created, kindLabels, confirm/cancel)`; confirm disabled when empty or busy. Confirm label reuses chatMessageRestore.
- Kit fix shipped with it: a disabled `ReevButton` now renders at 45% opacity (it was visually identical to enabled). Goldens of screens with disabled buttons were regenerated (diffs are the disabled buttons only).
- New strings to flag for i18n: everything in `ReevReviewLabels` except title (sidePaneReview), applyLabel/discardLabel (gitActionDiscard), commitLabel (gitActionCommit), retryLabel (screensRetry); plus the PR sheet field labels and restore sheet strings.

## Plugin / MCP app side pane (`reev_plugin_pane.dart`)
Design only; the shell passes the sandboxed webview as `content`. Strings via `ReevPluginPaneLabels` (required, no defaults). Simplified per user directive: NO technical details on screen (no package names/versions, no origin line, no CSP error text).
- `ReevPluginPane(state, labels, title, sourceLabel, icon, expanded, content, installSummary, installing, installProgress, errorBody, emptyBody, onRefresh, onToggleExpand, onClose, onInstall, onRetry)`. Needs a bounded height.
- Chrome: icon + title, 44dp refresh / expand / close, sandboxed badge, source line. Controls inline at scale <= 1.3 and width >= 360, else own row.
- needsInstall: icon, title, body, one friendly `installSummary` line (caller-formatted, e.g. "3 packages · 2.6 MB"), full-width install button; `installing` swaps it for progress.
- error: friendly title + body + retry only.
- Webview, CSP and message bridge are shell work.

## 48dp sweep (Dec 2)
Interactive widgets used ReevSpacing.minTapTarget (44, the "original-app floor") or literal 44, so rows/header buttons rendered 44. All now use ReevSpacing.minTouchTarget (48); the token file is untouched (minTapTarget remains defined but unused in lib). Touched: ReevButton, glass header buttons, nav, sidebar-adjacent rows, rewind, quota, automations, notifications, toast, integrations, subagents, feedback, micro send button, switch (dense too), pill rows (hitHeight 48, 40 visual + 4dp padding), review/ask rows, gen-ui expand, work bar row. Visual-only literals (36dp circles, 44 switch track, 44 attachment-strip height) unchanged: their hit areas are 48. Goldens regenerated; tests updated (glass, pill, micro).

## Semantics tap sweep (Dec 2)
`Semantics(button: true, excludeSemantics: true, child: InkWell)` hides the InkWell's own tap action, so a11y services saw those controls as not clickable (composer send/attach, sidebar rows, timeline, nav, etc.). 19 sites now pass the same handler as an explicit `onTap:` on the Semantics. Two PopupMenuButton children (composer_parts select menu, sidebar account menu) are left: the popup button supplies the tap. Rule: any new custom control with excludeSemantics needs `onTap`. Test: test/semantics_tap_test.dart (composer). Review file-row fix folded in (shell's 3 fixes).
