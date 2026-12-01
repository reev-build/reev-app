# reev_onboarding

Flutter port of the REEV **onboarding, login, provider-config entry and
purchase-entry** flows from `packages/ui` (React/TS) onto
`package:reev_design` + `package:material_ui`. Structure, copy, skip
semantics and state handling mirror the original sources; only service
transport (RPC hooks) is replaced by delegate callbacks so the data layer
can be bound at integration time.

Place as a sibling package next to `reev_design`:

```
packages/
  reev_design/      # design system (delivered separately)
  reev_onboarding/  # this package
```

## Screens

| Original (packages/ui/src) | Flutter widget | Notes |
| --- | --- | --- |
| `WelcomeScreen.tsx` (LoginPanel) | `ReevWelcomeScreen` / `ReevLoginPanel` | OAuth provider list (z.ai fixed first, BigModel second, region tags inside the buttons), waiting state with cancel, error state with retry/cancel, "Use API key" switch |
| `login/LoginApiKeyForm.tsx` | `ReevLoginApiKeyForm` | Provider select (z.ai / BigModel), masked key field, inline "Get API Key" link hidden once the user types, empty-key / save / skip error banners |
| `onboarding/OccupationOnboarding.tsx` | `ReevOccupationOnboarding` | First-run 3 steps: occupation grid (12 options, developer preselected), UI mode cards (coding/office), preferences checkboxes. Skip semantics preserved: skipping a step records an explicit `null`; suggestions toggle only exists in office mode; picking office defaults memory+suggestions on unless edited. Side visual only at width >= 1024 (web `lg`) |
| `onboarding/OnboardingDialog.tsx` + `OnboardingDialogParts`/`FlowParts` | `ReevMigrationOnboardingDialog` | Welcome split view, wizard sidebar with numbered steps (session → skills → MCP → commands → AGENTS.md → migration; plugins-import and agent-settings stay disabled upstream), sessions step (range/limit selects, scan, select-all, per-workspace checkboxes, all selected by default), AGENTS.md step with destructive overwrite confirm, progress step, finish step with 3 summary cards. "Begin migration" disabled when nothing is selected |
| `settings/CodingPlanEntryButton.tsx` | `ReevCodingPlanEntryButton` | Shared inventory gate: loading disables, error turns the button into retry and never fires the purchase action, `bypassGate` supported |
| `settings/CodingPlanEmbeddedWebviewDialog.tsx` | `ReevCodingPlanUpgradeDialogShell` | Chrome only (title bar, loading, close). On webview load failure shows the website fallback, matching the web decision to have no legacy dialog fallback. The webview body itself is host-supplied |

## i18n / RTL

`ReevOnboardingStrings` holds every string the flows need; English values are
verbatim from `en-US.ts` (key names kept in source comments). Arabic ships in
`ReevOnboardingStringsAr` and is **machine-drafted: add to the native review
list**. Strings resolve from `Localizations.localeOf` (`ar` -> Arabic), or
wrap a subtree in `ReevOnboardingStringsScope` to serve ARB-backed values
from the app-level i18n pipeline at integration time.

Filesystem paths are forced LTR inside RTL layouts. The skills/MCP/commands
step bodies are host-supplied via `externalImportSteps` (they belong to the
settings track's `ExternalAgentImportDialog` port).

## Documented approximations

- `ReevHeroVisual`: the web renders an animated 24fps WebGL gradient mesh
  (`onboardingMeshRenderer.ts`); the port is a static two-stop radial blend
  of the same palette colors (zai light/dark from
  `openWorkspacePageThemeHero.tsx`). No animation.
- Brand logo is a placeholder bolt glyph inside the exact dark gradient
  shell from the original; swap via `ReevWelcomeScreen.logo` when the brand
  asset lands.
- Lucide icons map to the nearest Material icons (Code2 -> code,
  ShieldCheck -> verified_user, PanelsTopLeft -> dashboard, etc.).
- Desktop-only extras not ported: `[app-region:drag]` strips, native window
  controls (slot exists: `ReevOccupationOnboarding.windowControls`), keyboard
  shortcuts (Esc close, interface-mode toggle) and onboarding telemetry
  (`useOnboardingTelemetry`) — all host concerns.
- The `appHeaderGoToProviderConfig` entry itself is a menu action that opens
  the settings provider section; that section belongs to the settings
  track. This package covers the provider-credential entry inside login
  (API key form) only.

## Validation

- `flutter analyze lib test` — clean
- `flutter test` — 33/33 (13 behavior tests + 20 goldens:
  5 scenarios x light/dark x en-LTR/ar-RTL), real fonts via
  `loadReevTestFonts()`
- Goldens in `test/goldens/` render with bundled Noto fonts including
  Noto Sans Arabic / Kufi for the Arabic passes.
