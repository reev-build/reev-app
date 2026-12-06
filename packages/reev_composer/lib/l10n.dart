/// ComposerLabels from the generated ReevL10n (reev_l10n). Strings reuse the
/// original catalog ids; only the composer-specific ones are dedicated keys.
library;

import 'package:reev_l10n/reev_l10n.dart';

import 'src/suggestions.dart';
import 'src/view.dart';

enum ComposerHintKind { newTask, followUp }

/// [mobile] picks the short new-task placeholder.
ComposerLabels composerLabelsFrom(
  ReevL10n l, {
  ComposerHintKind hint = ComposerHintKind.followUp,
  bool mobile = true,
}) =>
    ComposerLabels(
      hint: switch (hint) {
        ComposerHintKind.followUp => l.chatPlaceholderFollowUpAsk,
        ComposerHintKind.newTask => mobile ? l.chatPlaceholderNewTaskMobile : l.chatPlaceholderNewTask,
      },
      queueHint: hint == ComposerHintKind.followUp ? l.chatPlaceholderFollowUpQueue : null,
      send: l.chatSend,
      stop: l.chatStop,
      attach: l.composerAttach,
      remove: l.composerRemove,
      failed: l.composerAttachmentFailed,
      model: l.composerModel,
      provider: l.chatToolbarCombinedProvider,
      thought: l.chatReasoningThinking,
      // Original catalog text wins over stand-ins (decision from main).
      heldTitle: l.chatQueueSendConfirmTitle,
      heldClear: l.chatQueueSendConfirmClear,
      heldKeep: l.chatQueueSendConfirmKeep,
      heldCancel: l.commonCancel,
      sendFailed: l.composerSendFailed,
      blocked: l.composerBlocked,
      chooseThought: l.composerChooseThought,
      chooseLevel: l.composerChooseLevel,
      connectionLost: l.composerConnectionLost,
      noWorkspace: l.composerNoWorkspace,
      titles: SuggestionTitles(
        commands: l.chatSlashCommandsTitle,
        agents: l.chatSlashSubagentsTitle,
        skills: l.chatSlashSkillsTitle,
        plugins: l.chatMentionPluginsTitle,
        files: l.chatMentionFilesTitle,
        sessions: l.chatMentionSessionsTitle,
      ),
      contextTitle: l.chatContextUsageTitle,
      contextDescription: l.chatContextUsageDescription,
      contextUsage: (used, total) => l.chatContextUsage(total, used),
      contextCacheHitRate: l.chatContextUsageCacheHitRate,
      // Already in the catalog and Arabic is translated; the widget's own
      // defaults are English stand-ins, so leaving them unpassed showed
      // 'Dictate' and 'Voice input failed.' in an Arabic composer.
      mic: l.composerMic,
      micStop: l.composerMicStop,
      speechFailed: l.composerSpeechFailed,
    );
