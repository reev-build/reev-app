import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart' hide Row;
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:reev_state/reev_state.dart' as rs;
import 'package:reev_timeline_rows/reev_timeline_rows.dart';
import 'package:reev_tool_cards/reev_tool_cards.dart' as tc;

import '../l10n/app_localization.dart';
import '../router.dart';
import '../shell/services.dart';
import '../shell/app_state.dart';
import '../shell/markdown_context.dart';
import 'conversation_screen.dart' show activeComposerBaseProvider;
import 'home_screen.dart' show composerLabels;
import 'state_session_controller.dart';
import 'user_input_card.dart';

/// Session route body: the pane's chrome (header, task list, permission dock)
/// over reev_state data, rows rendered by reev_timeline_rows with the real
/// markdown renderer, composer from reev_composer.
class SessionScreen extends ConsumerStatefulWidget {
  const SessionScreen({super.key, required this.sessionId});
  final String sessionId;
  @override
  ConsumerState<SessionScreen> createState() => _SessionScreenState();
}

class _SessionScreenState extends ConsumerState<SessionScreen> {
  late final StateSessionController _c;
  ProviderSubscription<rs.ConversationState>? _sub;
  final _tools = tc.ToolRendererRegistry();
  MdContext get _md => markdownContextFor(
      Localizations.localeOf(context).languageCode, ref.read(tableSaverProvider));

  @override
  void initState() {
    super.initState();
    final id = widget.sessionId;
    _c = StateSessionController(
      sessionId: id,
      loadOlderFn: () => ref.read(rs.conversationProvider(id).notifier).loadOlder(),
      stopFn: () => ref.read(composerPortProvider).stop(id),
      resolveFn: ref.read(rs.conversationTransportProvider) is rs.ReevWsConversationTransport
          ? (i, optionId, text) async {
              final t = ref.read(rs.conversationTransportProvider) as rs.ReevWsConversationTransport;
              await rs.ReevInteractionCommands(t)
                  .resolvePermission(id, i, optionId, freeText: text);
            }
          : null,
      resolveUserInputFn: ref.read(rs.conversationTransportProvider) is rs.ReevWsConversationTransport
          ? (i, action, {content, optionId, freeText}) async {
              final t = ref.read(rs.conversationTransportProvider) as rs.ReevWsConversationTransport;
              await rs.ReevInteractionCommands(t).resolveUserInput(id, i,
                  action: action, content: content, optionId: optionId, freeText: freeText);
            }
          : null,
      queueCommandFn: ref.read(rs.conversationTransportProvider) is rs.ReevWsConversationTransport
          ? (type, queueItemId, baseRevision) async {
              final t = ref.read(rs.conversationTransportProvider) as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: type,
                sessionId: id,
                payload: {'queueItemId': queueItemId},
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(rs.TransportErrorKind.other,
                    '$type ${ack.status} ${ack.reasonCode ?? ''}');
              }
            }
          : null,
      hookCommandFn: ref.read(rs.conversationTransportProvider) is rs.ReevWsConversationTransport
          ? (type, payload) async {
              final t = ref.read(rs.conversationTransportProvider) as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: type,
                sessionId: id,
                payload: payload,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(rs.TransportErrorKind.other,
                    '$type ${ack.status} ${ack.reasonCode ?? ''}');
              }
            }
          : null,
      modeCommandFn: ref.read(rs.conversationTransportProvider) is rs.ReevWsConversationTransport
          ? (modeId, baseRevision) async {
              final t = ref.read(rs.conversationTransportProvider) as rs.ReevWsConversationTransport;
              final ack = await t.sendCommand(
                type: 'switchCollaborationMode',
                sessionId: id,
                payload: {'mode': modeId},
                baseRevision: baseRevision,
                commandId: rs.newCommandId(),
              );
              if (!ack.isAdmitted && ack.status != 'noop') {
                throw rs.TransportError(rs.TransportErrorKind.other,
                    'switchCollaborationMode ${ack.status} ${ack.reasonCode ?? ''}');
              }
            }
          : null,
      hookGateEnabled: ref.read(hookReviewGateProvider),
    );
    _sub = ref.listenManual(rs.conversationProvider(id), (_, n) => _c.update(n),
        fireImmediately: true);
  }

  @override
  void dispose() {
    _sub?.close();
    _c.dispose();
    super.dispose();
  }

  Widget? _row(BuildContext context, ConversationRow row, Widget def) {
    final raw = _c.rawRow(row.id);
    if (raw == null) return null;
    return ReevConversationRowView(
      row: raw,
      toolRenderer: (ctx, v) => tc.ToolCard(
        key: ValueKey('tool.${row.id}'),
        id: row.id,
        spec: _tools.build(
            tc.ToolCallRow.fromJson(Map<String, Object?>.from(raw)),
            tc.ToolContext(
                workspacePath: ref.read(activeComposerBaseProvider)?.workspace.path ?? '',
                l10n: tc.ToolStrings(Localizations.localeOf(ctx).languageCode))),
      ),
      assistantTextBuilder: (ctx, md, streaming) =>
          MarkdownView(text: md, streaming: streaming, context: _md),
    );
  }

  Widget _composer(BuildContext context, ComposerSlot slot) {
    final ask = _c.userInput;
    if (ask != null && ask.kind == rs.InteractionKind.userInput) {
      return Padding(
        padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
        child: UserInputCard(
          key: ValueKey(ask.interactionId),
          interaction: ask,
          onAnswer: (a) async => _c.resolveUserInputFn?.call(ask, a.action,
              content: a.content, optionId: a.optionId, freeText: a.freeText),
        ),
      );
    }
    final base = ref.watch(activeComposerBaseProvider);
    if (base == null) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 4, 12, 8),
      child: ReevComposerView(
        composerKey: ComposerKey(base.workspace, base.scope, widget.sessionId),
        labels: composerLabels(context.r, hint: ComposerHintKind.followUp),
        accessControl: AccessModeDropdown(
          key: const Key('access-mode'),
          current: slot.state.mode,
          onSelected: slot.controller.setMode,
          tooltip: PaneStrings.of(context).t('mode'),
          child: AccessModeTrigger(
              semanticLabel: PaneStrings.of(context).t('mode')),
        ),
      ),
    );
  }

  /// "Reev" with no active workspace, else project name, else folder label.
  String _headerTitle() {
    final id = ref.watch(activeWorkspaceIdProvider);
    if (id == null) return 'Reev';
    final ws = ref
        .watch(workspaceEntriesProvider)
        .where((w) => w.workspaceKey == id)
        .firstOrNull;
    if (ws == null) return 'Reev';
    for (final p in ref.watch(projectEntriesProvider)) {
      if (p.roots.any((r) => r.rootPath == ws.workspacePath)) return p.name;
    }
    return ws.label;
  }

  @override
  Widget build(BuildContext context) {
    final chrome = ref.read(chromeProvider.notifier);
    _c.headerTitle = _headerTitle();
    return SessionPane(
      controller: _c,
      rowBuilder: _row,
      composerBuilder: _composer,
      markdownBuilder: (ctx, md, streaming) =>
          MarkdownView(text: md, streaming: streaming, context: _md),
      host: SessionPaneHost(
        onToggleSidebar: chrome.toggleSidebar,
        onNewTask: () {
          chrome.closeOverlays();
          context.go(Routes.home);
        },
        onToggleSidePane: chrome.toggleSidePane,
      ),
    );
  }
}
