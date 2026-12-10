/// ComposerLabels from the generated ReevL10n (reev_l10n). Strings reuse the
/// original catalog ids; only the composer-specific ones are dedicated keys.
library;

import 'package:reev_l10n/reev_l10n.dart';

import 'src/context_breakdown_panel.dart';
import 'src/suggestions.dart';
import 'src/view.dart';

/// The catalog's name for a context source in the ring's popup. The five the
/// engine publishes reuse the reference's own ids (chat.contextUsage.breakdown
/// .systemPrompt and friends); the two that have no reference counterpart
/// (memoryInstructions, summary) are new ids, and anything the catalog has not
/// named yet falls back to the panel's humanizer, which is still words rather
/// than a wire id.
String contextSourceLabelFrom(ReevL10n l, String key) => switch (key) {
      'system' => l.chatContextUsageBreakdownSystemPrompt,
      'tools' => l.chatContextUsageBreakdownSystemTools,
      'memoryInstructions' => l.chatContextUsageBreakdownMemoryInstructions,
      'summary' => l.chatContextUsageBreakdownSummary,
      'messages' => l.chatContextUsageBreakdownMessages,
      'meta_user_context' => l.chatContextUsageBreakdownMetaUserContext,
      'tool_prompt' => l.chatContextUsageBreakdownToolPrompt,
      _ => contextBreakdownLabel(key),
    };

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
      // A running task wins over the history check, whichever composer this is
      // (reference chatPlaceholder.ts:17 @82a618d4: isTaskProcessing returns
      // followUpQueue before it looks at hasHistoryMessages). Keying it to the
      // followUp kind left the home composer saying "Message REEV" while a turn
      // was running, so the "keep typing to queue" hint never appeared there.
      queueHint: l.chatPlaceholderFollowUpQueue,
      // Held press on Send queues instead of steering (report row 37). The
      // reference names the gesture in the send button's tooltip; the catalog
      // already carries the words.
      sendLongPressHint: l.chatFollowupAddToQueue,
      // Row 48: the reference replaces the placeholder with
      // remote.conversation.sendUnavailable while the session refuses input.
      sendUnavailable: l.remoteConversationSendUnavailable,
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
      // The count sentence is a catalog ICU plural (six Arabic categories), so
      // Arabic gets its dual and its many form instead of an English sentence.
      heldDescription: l.chatQueueSendConfirmDescription,
      retry: l.chatErrorRetry,
      reconnect: l.remoteConversationReconnect,
      dismissError: l.chatErrorDismiss,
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
        boards: l.chatMentionWhiteboardsTitle,
      ),
      contextTitle: l.chatContextUsageTitle,
      contextDescription: l.chatContextUsageDescription,
      contextUsage: (used, total) => l.chatContextUsage(total, used),
      contextCacheHitRate: l.chatContextUsageCacheHitRate,
      contextSourceLabel: (key) => contextSourceLabelFrom(l, key),
      contextBreakdownUnavailable: l.chatContextUsageBreakdownUnavailable,
      contextBreakdownFailed: l.chatContextUsageBreakdownFailed,
      contextBreakdownEstimate: l.chatContextUsageBreakdownEstimate,
      contextProviderCaption: l.chatContextUsageProviderCaption,
      contextEstimateCaption: l.chatContextUsageEstimateCaption,
      contextNoProviderCount: l.chatContextUsageNoProviderCount,
      // Already in the catalog and Arabic is translated; the widget's own
      // defaults are English stand-ins, so leaving them unpassed showed
      // 'Dictate' and 'Voice input failed.' in an Arabic composer.
      mic: l.composerMic,
      micStop: l.composerMicStop,
      speechFailed: l.composerSpeechFailed,
      speechFailedCode: l.composerSpeechFailedCode,
      speechNoMatch: l.composerSpeechNoMatch,
      speechPermission: l.composerSpeechPermission,
      speechPermissionBlocked: l.composerSpeechPermissionBlocked,
      speechNetwork: l.composerSpeechNetwork,
      speechLanguage: l.composerSpeechLanguage,
      speechNoEngine: l.composerSpeechNoEngine,
      speechOnDevice: l.composerSpeechOnDevice,
      speechAudio: l.composerSpeechAudio,
      speechBusy: l.composerSpeechBusy,
      // Rows 28/29: the catalog's own Highspeed keys are generated and
      // translated already; leaving them unpassed showed the composer's English
      // stand-ins in an Arabic toolbar.
      highspeedLabel: l.chatHighspeedLabel,
      highspeedOriginalModel: l.chatHighspeedOriginalModel,
      highspeedExpiresAt: l.chatHighspeedExpiresAt,
      highspeedRemainingTime: l.chatHighspeedRemainingTime,
    );
