# reev_composer

ReevComposer wired to reev_state. Sibling packages: reev_design (3e114032), reev_state (7a0c5730 + ws-transport overlay 40840656).

- `ComposerPort` (lib/src/port.dart): the ONLY thing the app must implement: newCommandId, sendText -> accepted|blocked|confirmationRequired, stop, searchFiles, uploadAttachment. reev_state has no command-send API yet (ConversationTransport is subscribe-only), so this port is the seam; wire it to the v4 command channel.
- `ComposerFlow` (flow.dart): send/stop/attachments. Optimistic clear + markCommandPending, accepted -> expectAcceptedInput (watchdog, never replays), blocked/confirmation/transport error -> settle + restore draft unless user typed since. Held queue (`inputRouting.mode == choice`) asks clear/keep first. Stop only when `control.canStop` and nothing to submit.
- `ComposerSuggestionSource` (suggestions.dart): `/` from workspaceConfigProvider.slashCommands (port of filterSlashCommands scoring), `@` from async file search with cache + stale guard.
- catalog.dart: provider/model/thought selection persisted in the draft's `modelSelection`.
- view.dart: `ReevComposerView` (ReevComposer + provider/model menus + thought slider + attachment strip + Esc stop + held confirmation + ComposerCommandBus inserts).

Port rules: chips are stored in the draft as plain `@label`/`/label` text (documentJson not used yet); Android Esc / hardware keys only.

## Wiring (transport 159f9e2d)
composerPortProvider.overrideWithValue(ReevWsComposerPort(cmds, workspaceIdForDraft: () => workspaceId));
- Mentions: no wire field, so `serializeComposerMarkdown` puts canonical markdown in the text (`[name](./rel/path)`, `[$skill](path)`, `/command`).
- Draft task attachments wait for a session (original `waitingSession`); AttachmentSource must resolve sessionId lazily at upload start.
