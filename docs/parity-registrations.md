# Parity rows registered instead of fixed

Rows from the frontend parity report that cannot be closed by changing the file the row names.
Each entry says what the row claims, what this tree already provides, and the shape of the work
that closes it, so the next lane starts from the real job.

A registration is a claim about today's tree, not a decision. Re-check it before building on it,
the same way an absence comment gets checked (`docs/verified-absent-capabilities.md`).

## Rows 28 and 29: a missing highspeed-card client, not missing wire fields

**What the rows claim.** Row 28: the toolbar shows no highspeed model indicator and no countdown
while a card is active (ref `V4ComposerToolbar.tsx:1317-1323`, `:1407-1409`, countdown at
`:135-175`). Row 29: the model pill stays switchable during an accelerated turn (ref `:1377`
`lockReasonMessage`, `:1389-1391` `open={!modelLocked && ...}`, `SessionPane.tsx:5332` toasts
`chat.highspeed.modelLocked` when a shortcut tries it). Both rows are labelled `fix: local` in the
report, and both are right about the symptom: in ours the composer shows the ordinary model pill
during a card, with no time remaining and nothing stopping or explaining a model switch
(`packages/reev_composer/lib/src/view.dart:1007-1218`).

**What the backend already provides.** `backend/crates/reev-services/src/highspeed.rs` defines
`CardSnapshot { cardId, taskId, provider, model, issuedAt, expiresAt }` and
`COMMANDS = ["prepareTurn", "getSnapshot", "invalidateCard", "healthy"]`, served on channel
`"highspeed-card"` and registered as a remote service at
`backend/crates/reev-protocol/src/services_remote.rs:47` (`register_highspeed`, with the Coding Plan
gateway credentials and the mock scenarios).

**What is missing.** No Dart client. A grep of `packages/reev_state/lib`, `packages/reev_composer/lib`
and `app/lib` for `highspeed-card`, `prepareTurn` and `highspeedCard` returns nothing.
`packages/reev_state/lib/src/shell/misc.dart:109` only derives turn-speed metrics from conversation
rows after the fact, and `shell.dart:185` drops legacy mock card rows on read.

**The job.** The three values both rows need - `model`, `expiresAt`, and a non-null card id - come
from a service that is already registered and already carries them. So this is a Dart client for
`highspeed-card` (`prepareTurn` on send, `getSnapshot` on session load, `invalidateCard` on expiry)
plus the composer state it feeds, and then the indicator, the countdown and the lock in the toolbar.
It is not a new field on the session snapshot.

Row 29 is a consequence of the same missing client, not a separate gap: with no active-card state
there is nothing for the model pill to lock against. Do not close it with a lock flag that guesses
at card state.

**Correction.** An earlier registration of these two rows described them as needing wire fields on
the session snapshot. That was wrong. It came from reading the snapshot shape and the unreferenced
catalog strings (`chatHighspeedLabel`, `chatHighspeedExpiresAt`, `chatHighspeedRemainingTime`) without
checking whether the same data already arrives over a service channel that our client never calls.
