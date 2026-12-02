# Polish spec: session, onboarding, settings

The three most visible screens. Everything below uses existing tokens and the
kit widgets; nothing here is a new one-off style.

## Spacing rhythm (all three screens)

- 4pt grid via ReevSpacing; never raw EdgeInsets numbers.
- Screen padding: s4 horizontal (s6 at two-pane widths inside
  ReevReadableWidth), s2 between list rows, s3 between a row group and its
  header, s6 between sections.
- Headers: 56 tall, 44 under ReevHeightClass.compact (landscape phones).
- Lists sit inside ReevSafeSides so notches and gesture bars never clip rows.

## Session screen

- Streaming replies end with ReevStreamingCursor (breathing block, static
  under reduced motion).
- The composer send control is ReevSendButton: press shrinks to 90% (fastD),
  sending swaps in the arc, sent pops the check (baseD, curveOut).
- Tool approvals use ReevApprovalCard: accent border pulses twice on
  appearance, then rests. Approve is primary, Deny is ghost, both compact
  with 44 hit areas; actions are end-aligned and mirror in RTL.
- Empty session list: ReevEmptyState with the breathing ReevPanda
  (illustration slot), title, one-line hint, one primary action.

## Onboarding

- One idea per page; the panda leads the first and last page (static, not
  breathing, under 96px so it never dominates).
- Steps advance with the standard page fade (pageD); no slides or parallax.
- Permissions and setup checks use ReevSetupChecklist; every status has a
  spoken label, never color alone.

## Settings

- Row height 56, section headers in caption at foregroundSubtle, s6 between
  sections.
- Theme and appearance pickers come from ReevAppearance; nothing in settings
  invents its own swatch rendering.

## Micro-interaction rules

- All durations and curves come from ReevMotion; all of it stops under
  MediaQuery.disableAnimations (state swaps become instant, loops freeze).
- Motion is feedback, never decoration: press, send/sent, approval
  attention, streaming. Nothing else animates on these screens.

## Panda usage

- Source of truth: assets/brand/reev_panda.svg. In Flutter use ReevPanda
  (same geometry), monochrome variant for tinted contexts.
- Panda appears in empty states, onboarding and the splash/icon only; never
  inline in message lists or buttons.
