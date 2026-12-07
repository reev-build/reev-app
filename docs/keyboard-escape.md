# Escape: every binding, and the order the key reaches them

Written after report rows 33 and 34, because both rows were diagnosed against a
single binding that was not the one doing the work. There are five.

## The bindings

1. `packages/reev_design/lib/src/widgets/reev_composer.dart:526` - the field.
   Nearest to the focused text field, so it wins whenever the user is typing.
   Order inside it: `ownsEscape` (the host's "+" menu, row 34), then the
   suggestion popup, then the stop when `running`.
2. `packages/reev_composer/lib/src/view.dart:1617` - the composer view. Covers
   focus on the composer's own controls (the "+" button, the toolbar pills).
   Order: `_menuOwnsEscape()`, then the stop when `showStop` and the route is
   current.
3. `packages/reev_composer/lib/src/escape_stop.dart` - `ReevEscapeStopScope`,
   mounted by the session route around the whole pane body (row 33). Catches
   the key when focus is anywhere else in the pane. `enabled` is false while a
   permission prompt is unanswered, because that prompt owns the key.
4. `packages/reev_session_pane/lib/src/widgets/composer.dart:388` - the
   mention/slash panel. Dismisses the panel and consumes the press. Predates
   the rows.
5. `app/lib/screens/user_edit_row.dart:73` - the edit field. Cancels the edit
   and consumes the press.

## Why that is the order

Flutter sends a key event from the focused node up the focus chain: a `Focus`
node's own `onKeyEvent` runs first, then the nearest `Shortcuts`/`CallbackShortcuts`
in that chain handles it and stops the walk. So the list above is ordered by
proximity to focus, not by file or mount order, and a nearer binding can swallow
a press a farther one would have handled.

Dialogs and popup menu routes own their own focus scope, so none of the bindings
above fire while one is open. A popup that is an `OverlayEntry` instead of a
route - the "+" menu - has no focus scope of its own, which is why the composer
has to ask it rather than let it take the key (row 34).

## Do not reach for a global handler

`HardwareKeyboard.instance.addHandler` runs before the focus tree
(`packages/flutter/lib/src/services/hardware_keyboard.dart`: `_hardwareKeyboard
.handleKeyEvent` is called before `_dispatchKeyMessage`), so a global handler
would preempt all five bindings above - including the field's own text editing
and the edit row's cancel. The reference can afford a window-level listener
because the DOM delivers the event through the element tree first and its
listener stands down on `defaultPrevented`; the Flutter equivalent of that
"already handled" check does not exist at the `HardwareKeyboard` layer.
