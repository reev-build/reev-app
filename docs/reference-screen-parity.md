# Reference screens: how many of the reference's screens our app has

What this measures: of the screens the reference app puts on a phone, how many our app has.
It answers "how much is left" at the level of screens. It is not a defect count, not a parity
audit and not a completion percentage of the work; a screen can be present and still differ from
the reference in every pixel, and that is the parity report's question, not this one.

The number is produced by `scripts/reference_screens.py` from `scripts/reference_screens.json`.
This file is the definition, and it was written before the first number was produced so the number
cannot be shaped after the fact. Editing a row is a decision with a reason; the script fails on a
row it can no longer resolve rather than letting the number drift.

## The reference, pinned

`zai-org/ZCode` at `82a618d43999f50b22115cfba5d602ec2c6b9e8b` (v4.2.0, public, Apache-2.0). Every
reference citation below is a file and line in that tree at that sha. To check or regenerate:

    git clone --depth 1 https://github.com/zai-org/ZCode.git /tmp/refpin
    git -C /tmp/refpin rev-parse HEAD      # must print 82a618d4...
    REFERENCE_ROOT=/tmp/refpin scripts/reference_screens.py

The reference is the app he actually used, which is built from this project; upstream is the only
copy we can hold, and the sha above is the sync point every other comparison in this tree cites.

## The inventory, taken from the reference's own registries

A reference screen is a top-level surface the reference puts on a phone screen. The list is not
written by hand: it is read out of the reference's two navigation registries.

1. **Main views.** `packages/ui/src/app-shell/types.ts`, `WorkspaceMainView`: the views the
   workspace shell switches between. 3 of them.
2. **Settings sections.** The nav entries in `packages/ui/src/settings/settingsPageConfig.ts`, minus
   every id the reference itself hides: `HIDDEN_SETTINGS_SECTIONS` in
   `packages/ui/src/lib/settingsNavigation.ts` (automations, plugins, workspaceFileSearch) and
   `DESKTOP_ONLY_SETTINGS_SECTIONS` in the same config file (remoteDevices, dataSync, shares,
   worktrees), which `isSettingsSectionAvailable` drops when there is no desktop host. A section id
   declared in the `SettingsSectionId` union with no nav entry is not a screen either - `migration`
   is declared and commented out of the nav. That leaves 18.

Total: 21 reference screens. The count is what a build of the reference shows on a phone, not what
the type union declares.

## What is deliberately not in the inventory

- **Dialogs and menus.** They open over a screen and are not screens.
- **Side-pane tabs.** A pane opens inside the session surface and shares its traffic, so counting
  panes as screens would double-count the session - the same reason `frontend_surfaces.json` counts
  the pane kinds but does not put them in its fraction. The reference declares 20 kinds in
  `packages/ui/src/lib/workspaceSidePane.ts` (`WorkspaceSidePaneTab`); our app has 16 kinds with
  real content (`app/lib/shell/side_pane_tabs.dart`, `paneKindsWithRealContent`). Both numbers are
  printed beside the fraction and neither is in it.
- **Onboarding and the welcome screen.** Not in either registry; it has its own row elsewhere.

## Statuses

Each row is one reference screen, and carries:

- `matched` - our app has the same screen as its own screen: a route in `app/lib/router.dart` or a
  section id in `packages/reev_settings/lib/src/nav/settings_section.dart`. The row cites the file
  and the line where it is declared.
- `merged` - the capability exists inside a different screen of ours, cited. Counted separately and
  **not** in the headline, because a user looking for that screen does not find it under its own
  name.
- `absent` - nothing in our app serves it. The row says what is missing, in a sentence, so the gap
  is a named row and not a subtraction.

The headline is `matched` of total. `merged` and `absent` are printed by name under it.

## What keeps the number honest

The script resolves every citation on both sides:

- the reference file exists, and the cited line still declares the id it claims - only when
  `REFERENCE_ROOT` is set, since the archive is not vendored here;
- our file exists, and the cited line still declares the route or section id it claims - always, on
  every run, at any tip.

A rename or a deletion fails the run. That is the property that matters: the number can only move
when someone edits this manifest on purpose, never by drift. Two runs at two tips differ by two
printed lines and a row list, which is the answer to "why did it change".

Exit status: 0 when every citation resolves, 1 when any is stale. A low number is not a failure.
