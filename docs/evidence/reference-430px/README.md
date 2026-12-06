# Reference screenshots: the old app at phone width

These are screenshots of the reference app (old REEV / ZCode 3.16.2), not of our build. They exist so a parity pass can settle questions source cannot: spacing, density, what an empty state actually looks like, which controls sit above the composer.

## Provenance

All 16 files were extracted from Ahmed's own Drive archive `REEV-perf-mobile-round-1.tar.gz` (Drive id `1RxYwGzKiSVtrqEgjDXO71Bxi7cp-y19q`, 200,820,109 bytes, created 2026-12-01), from two directories inside it: `REEV/docs/evidence-2026-10-26-430px/` (6 files) and `REEV/docs/evidence-2026-10-26-430px-d18/` (10 files). Original filenames are preserved. The two source directories are kept as subdirectories because `04-settings-general.png` exists in both sets and the two files differ.

Phone-width captures are dark mode, English UI, and come at three sizes: eight at 430x800 logical points at 2x (860x1600), six at 390x844 at 3x (1170x2532), and one at 430x800 at 1x. The desktop one (1280x800) is the only wide capture and is the only evidence we have of the desktop settings layout. Every dimension in the tables below was read from the PNG's IHDR chunk, not from a rendered view: an image viewer reports the size it downscaled to, and these files are large enough that two of them come back as 786x1462 and 728x1577 through one - both a fixed 1.148-megapixel budget, neither a real capture size. Re-measuring through a preview will give you those numbers again and make it look as though the tree changed.

Honest limit: the directories are dated 2026-10-26 while the code archive is dated 2026-12-01, so these are evidence of layout, density and behaviour, not a pixel-exact match to the current build. Measure against them; do not diff against them and call the difference a defect.

## Files

### `evidence-2026-10-26-430px/`

| File | Dimensions | What it shows | Reference source it corresponds to |
| --- | --- | --- | --- |
| `01-chat-home.png` | 860x1600 | Empty chat, draft state: sidebar toggle, back, forward and new-chat in the header; a faint pale "Z" watermark above the greeting "Noon break?"; a "No model available" banner with Upgrade, Set and dismiss; a "Select project" row above the composer; composer with "+", an "Ask before changes" permission pill, "Manage models" and send; three suggestion chips (Weekly Summary, Error Fix, PPT Creation). | `packages/ui/src/v4/ConversationDraftEmptyState.tsx` (greeting and logo; strings at `chat.empty.greeting.*`, `i18n/locales/en-US.ts:5762`), `packages/ui/src/v4/ConversationDraftSuggestedPrompts.tsx` (chips), `packages/ui/src/v4/ConversationComposer.tsx` (composer and permission pill) |
| `02-drawer-open.png` | 860x1600 | The sidebar as an overlay drawer at phone width: New task (cmd-N), Automations, Plugin Marketplace; then Task list with Projects and Tasks groups, coloured status dots, relative times, "Show more"; Connect and a gear pinned to the bottom. The page stays visible to the right of the drawer, so it overlays rather than pushes. | `packages/ui/src/WorkspaceSidebar.tsx` and `packages/ui/src/WorkspaceSidebar/` |
| `03-drawer-closed-backdrop.png` | 860x1600 | The same home screen with the drawer dismissed and the backdrop gone. | as `01-chat-home.png` |
| `04-settings-general.png` | 860x1600 | Settings, General page: a top tab strip (General, Appearance, Model settings, with Onboard in a dashed pill), a back chevron, a "?" help button, the page title, a "System default" chip, then grouped cards: Language, Interface mode (Office mode vs Coding mode, Coding mode selected), Proactive task suggestions with a disabled toggle, Inherit system terminal profile. | `packages/ui/src/SettingsPage.tsx` (`GeneralSectionHeader` and `GeneralSectionContent` imported at :121-122, rendered at :1855-1861), `packages/ui/src/settingsPageHelpers.ts`, section ids in `packages/ui/src/lib/settingsNavigation.ts` |
| `05-settings-model.png` | 860x1600 | Model settings: a narrow provider rail on the left, then one provider card with an enable toggle and overflow menu, Base URL, API format dropdown, masked API key with reveal, and a Model list whose rows carry a 1M badge, link, edit, delete and toggle. | `packages/ui/src/settings/ModelProviderSection.tsx` |
| `06-conversation-430.png` | 860x1600 | A conversation: header with the same controls plus the title, a folder icon, overflow, help, side-pane toggle and full-view toggle; a right-aligned user bubble; a "Worked for 14s" divider; a collapsed Terminal tool row (`ls -F scripts/`); an error banner ("Provider rejected...") with Copy and Report issue; the composer. | `packages/ui/src/v4/ConversationRowView.tsx` and `packages/ui/src/v4/ConversationTurnGroup.tsx` (rows and dividers), `packages/ui/src/ToolCallBlocks/` (tool rows), `packages/ui/src/v4/ConversationComposer.tsx`. The error banner is hosted by `packages/ui/src/v4/SessionPane.tsx`; its exact component is not pinned. |

### `evidence-2026-10-26-430px-d18/`

| File | Dimensions | What it shows | Reference source it corresponds to |
| --- | --- | --- | --- |
| `01-boot-empty-chat.png` | 860x1600 | The same empty chat as `01-chat-home.png` in the other set, but with the full-colour REEV logo drawn above the greeting instead of the faint watermark. This is the strongest evidence for the logo deviation below. | `packages/ui/src/v4/ConversationDraftEmptyState.tsx` (imports `@/assets/Z.svg`) |
| `02-sidebar-drawer.png` | 860x1600 | The drawer open with the full-colour logo visible behind it; same structure as the other set's `02-drawer-open.png`. | `packages/ui/src/WorkspaceSidebar.tsx` |
| `03-after-archive.png` | 1170x2532 | The drawer open with the Tasks group collapsible and one row highlighted as current; same drawer, different state. | `packages/ui/src/WorkspaceSidebar.tsx` |
| `04-settings-general.png` | 1170x2532 | The General settings page, same content as the other set's `04-settings-general.png` at a different capture size. | `packages/ui/src/SettingsPage.tsx`, `packages/ui/src/settingsPageHelpers.ts` |
| `05-developer-credit.png` | 1170x2532 | General scrolled further down: a Group file changes card with its description and toggle, a Data storage path card with a path field plus Choose folder and Save, an Onboard card with "Open onboarding", and a footer line reading "Reev - developed by ahmed abdulrahman". | `packages/ui/src/SettingsPage.tsx` (`GeneralSectionContent`) |
| `06-model-settings-rail.png` | 1170x2532 | Model settings with the "Custom providers" rail labelled and two provider entries, one selected. | `packages/ui/src/settings/ModelProviderSection.tsx` |
| `07-model-rows.png` | 1170x2532 | The same Model settings card with the model list rows truncated to a single line each. | `packages/ui/src/settings/ModelProviderSection.tsx` |
| `08-model-rows-two-line.png` | 1170x2532 | The same card with model rows wrapping to two lines, showing full ids (`gemini-3.8-flash`, `gemini-3.5-flash-lite`); the two-line variant is the behaviour to match. | `packages/ui/src/settings/ModelProviderSection.tsx` |
| `09-desktop-1280-row.png` | 1280x800 | Desktop settings at 1280 wide: the section list is a left navigation rail, not a tab strip, grouped as Basics (General, Appearance, Model settings, Browser Use, Keyboard Shortcuts), Agent capabilities (Memory, Subagents, Plugins, MCP Servers, Skills, Commands, Hooks) and Data and statistics (Usage stats, Archive management), with "Back to workspace" and Connect pinned. The Model settings page is open on the right. | `packages/ui/src/SettingsPage.tsx` and `packages/ui/src/lib/settingsNavigation.ts` (section list and grouping) |
| `10-d18-1-scroll-large-fixture-430px.png` | 430x800 | A conversation scrolled through a long synthetic fixture, with a "Synthetic todo 1194" popover over the text and the composer pinned at the bottom. Useful for scroll and composer pinning, not for content. | `packages/ui/src/v4/ConversationRowView.tsx`, `packages/ui/src/v4/ConversationComposer.tsx` |

## Two deliberate deviations from the reference

Both of these are decisions, not defects. A faithful parity pass will otherwise revert them.

1. **The empty state carries no large logo.** The reference draws one: a faint watermark in `evidence-2026-10-26-430px/01-chat-home.png` and a full-colour mark in `evidence-2026-10-26-430px-d18/01-boot-empty-chat.png`, both above the greeting. Ahmed's standing instruction is no big logo in the empty state, so our empty state has none. The screenshot does not overrule the instruction; the instruction was given after seeing the reference.

2. **Settings is a hub page, not a tab strip.** The reference at phone width uses a top tab strip (General, Appearance, Model settings, plus Onboard in a dashed pill, visible in both `04-settings-general.png` files). Ahmed's instruction is one hub page listing all settings pages, each opening its own page with a header back button, no top tab strip. Ours follows the instruction. Note the desktop capture (`09-desktop-1280-row.png`) uses a left navigation rail rather than a tab strip, so the reference itself is not consistent across widths; neither form is what we build.
