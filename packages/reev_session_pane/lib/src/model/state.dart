import 'package:flutter/widgets.dart' show Widget;

import 'rows.dart';

enum TaskStatus { pending, inProgress, done }

class TaskItem {
  const TaskItem(this.id, this.title, this.status);
  final String id;
  final String title;
  final TaskStatus status;
}

/// One row of the status panel's Plans section (a settled plan tool call).
class SessionPlanItem {
  const SessionPlanItem({
    required this.toolCallId,
    required this.markdown,
    this.title,
  });

  final String toolCallId;
  final String markdown;

  /// Derived from the markdown; null falls back to the "Plan" label.
  final String? title;
}

/// Composer access modes (original GLM set, user ruling 7:34): Plan
/// (read-only planning, no mutating hooks), Ask before changes (default),
/// Autonomous (guarded), 2P (read-only remote DB analysis; original shows it
/// only with a DB profile), Full access (yolo). Hooks follow the mode; no
/// review gate. Order matches the rendered reference mode menu.
enum ApprovalMode { plan, normal, guarded, twop, yolo }

/// Computed once (decomposition risk 3): runtimeReady && !readOnly && ...
class SessionCapabilities {
  const SessionCapabilities({
    this.runtimeReady = true,
    this.readOnly = false,
    this.canStop = false,
  });
  final bool runtimeReady;
  final bool readOnly;
  final bool canStop;
  bool get canSend => runtimeReady && !readOnly;
}

/// Workspace hooks pending review (original: soft-gate banner, D4).
class SessionHookAdmission {
  const SessionHookAdmission({
    required this.pendingCount,
    required this.bundleDigest,
    this.workspaceIdentity,
  });
  final int pendingCount;
  final String bundleDigest;
  final String? workspaceIdentity;
}

class SessionBanner {
  const SessionBanner(this.id, this.message,
      {this.actionLabel,
      this.isError = false,
      this.details,
      this.retryable = false,
      this.dismissible = true,
      this.iconDismiss = false,
      this.modelConfig = false,
      this.modelActionLabel});

  /// Raw error detail (trace id, provider message). Shown behind a Copy
  /// details action; never rendered inline.
  final String? details;

  /// Error banner shows a Retry action that calls [SessionPaneController.retry].
  final bool retryable;
  final bool isError;
  final String id;
  final String message;
  final String? actionLabel;

  /// Engine payload banners (session.updated detail.banner): when false, no
  /// dismiss affordance renders at all.
  final bool dismissible;

  /// Engine payload banners dismiss via ReevBanner's end-edge close button
  /// (onDismiss + localized tooltip) instead of the action-row label.
  final bool iconDismiss;

  /// The banner is the engine's model-config error (its saved model is not
  /// usable): the user's fix is to pick another model, so the banner carries
  /// an action that opens the model picker instead of only Dismiss.
  final bool modelConfig;

  /// Label for that action, from the host's own l10n ("Choose model"); the
  /// pane's short fallback is used when a host passes nothing.
  final String? modelActionLabel;
}

/// One choice in the permission dock (original: 5 numbered options).
class PermissionOption {
  const PermissionOption(this.id, this.label,
      {this.description,
      this.freeText = false,
      this.destructive = false,
      this.elevated = false,
      this.enabled = true,
      this.kind});

  /// False greys the option out (the host gates it, e.g. Allow while a
  /// workflow settings pick is still unavailable). Deny/custom stay enabled.
  final bool enabled;

  /// Broad risky grant (Full access): drawn as an elevated warning tile.
  final bool elevated;

  /// Styled as a rejection (red when selected).
  final bool destructive;
  final String id;
  final String label;
  final String? description;

  /// Selecting this option shows a text field ("Tell the model what to do
  /// instead...") and the typed text is sent with the answer.
  final bool freeText;

  /// Wire option kind (`allowOnce`, `allowAlways`, `rejectOnce`,
  /// `rejectAlways`, `custom`). The engine's own label is display text; the
  /// kind is the only reliable way to tell a rejection from an extra grant,
  /// and the reference orders and styles the list by it.
  final String? kind;
}

enum PermissionRisk { low, medium, high }

/// Who raised a permission request. The wire already carries it
/// (interactions.dart:51 parses `origin`); the reference shows a badge naming
/// the subagent when that is who asked (InteractionRequestOriginBadge.tsx:10-20).
class PermissionOrigin {
  const PermissionOrigin({this.kind, this.description, this.agentType});

  /// 'subagent' when a child raised it; absent or other kinds are the session
  /// in view.
  final String? kind;

  /// Names the subagent ("<name> (<siteId>@<ordinal>)" for a workflow child).
  final String? description;
  final String? agentType;
  bool get isSubagent => kind == 'subagent';
}

class PermissionPrompt {
  const PermissionPrompt(this.id,
      {required this.subject,
      this.detail,
      required this.options,
      this.risk = PermissionRisk.medium,
      this.command,
      this.header,
      this.origin});

  /// Host-built content shown above the dock options (the workflow
  /// confirmation block). The dock keeps owning the option row.
  final Widget? header;
  final PermissionRisk risk;

  /// Optional shell command shown in the design-system dock (always LTR).
  final String? command;
  final String id;

  /// Who raised it; null when the wire carried no origin.
  final PermissionOrigin? origin;

  /// e.g. the file name. [detail] is the dim directory / diff counts text.
  final String subject;
  final String? detail;
  final List<PermissionOption> options;
}

/// One choice of an ask-user question.
class QuestionOption {
  const QuestionOption(this.id, this.label,
      {this.description, this.recommended = false});
  final bool recommended;
  final String id;
  final String label;
  final String? description;
}

/// One question: single or multi select, optional free-text "Other".
class QuestionItem {
  const QuestionItem(this.id, this.question,
      {this.header,
      required this.options,
      this.multiSelect = false,
      this.allowOther = true});
  final String id;
  final String question;

  /// Short label above the question (e.g. "Auth method").
  final String? header;
  final List<QuestionOption> options;
  final bool multiSelect;
  final bool allowOther;
}

/// The engine's own deadline for a question it will answer itself, from
/// `pendingInteraction.autoResolution` on the wire: `visibleAt` and `deadlineAt`
/// as epoch ms, plus `state`. The reference reads the same fields
/// (ElicitationDialog.tsx:53-71, getElicitationCountdownSeconds) and draws its
/// countdown only inside the window they describe.
class QuestionAutoResolution {
  const QuestionAutoResolution({
    required this.visibleAtMs,
    required this.deadlineAtMs,
    this.snoozed = false,
  });

  /// When the countdown becomes visible (the engine's deadline minus its lead).
  final int visibleAtMs;

  /// When the engine answers the question without the user.
  final int deadlineAtMs;

  /// True once the user has touched the prompt: the countdown is stopped on
  /// purpose and the question waits for them (reference: `state: "snoozed"`).
  final bool snoozed;
}

/// A pending ask-user questionnaire, docked in the composer slot.
class QuestionPrompt {
  const QuestionPrompt(this.id, {required this.items, this.autoResolution});
  final String id;
  final List<QuestionItem> items;

  /// The engine's auto-answer deadline, when it has one. Null means the
  /// question waits for the user however long that takes.
  final QuestionAutoResolution? autoResolution;
}

/// The user's answer to one [QuestionItem].
class QuestionAnswer {
  const QuestionAnswer(this.itemId, this.selected, {this.otherText});
  final String itemId;
  final List<String> selected;
  final String? otherText;
}

/// The `answers` map for an AskUserQuestion accept response: one entry per
/// question the user actually answered, keyed by the question text (the wire
/// format has no question ids). A blank question is omitted rather than sent
/// as an empty string, so the agent receives a partial answer set instead of a
/// fabricated one - the reference submits only what the user provided and lets
/// the agent continue on its best judgement (ElicitationDialog.tsx:276-286).
Map<String, dynamic> questionAnswersContent(
    List<String> questionTexts, List<QuestionAnswer> answers) {
  final out = <String, dynamic>{};
  for (var n = 0; n < answers.length; n++) {
    final a = answers[n];
    final text = (a.otherText != null && a.otherText!.isNotEmpty)
        ? a.otherText!
        : a.selected.join(', ');
    if (text.trim().isEmpty) continue;
    out[n < questionTexts.length ? questionTexts[n] : a.itemId] = text;
  }
  return out;
}

/// Link to the relay. Offline/reconnecting drive the connection bar.
enum ConnectionStatus { online, reconnecting, offline }

/// Provider retry in flight (original: chat.apiRetryStatus, attempt of max).
///
/// The wire counts attempts, the line counts retries. The bridge sends
/// `nextAttempt` (1-based) and `maxAttempts` (the policy's whole budget), and
/// the reference derives `maxRetries = maxAttempts - 1` in its own view layer
/// (ConversationTurnGroup.tsx:203-205 @82a618d4). That conversion happens here, once, so
/// no second number for the same thing exists downstream.
class ApiRetryInfo {
  const ApiRetryInfo(this.attempt, this.maxRetries,
      {this.statusCode, this.turnId});
  final int attempt;
  final int maxRetries;

  /// The provider's HTTP status, when the failure carried one. The reference
  /// appends it to the line (" - HTTP 429"), so it travels with the notice.
  final int? statusCode;

  /// The turn the wait belongs to, when the control object says. The bridge
  /// does not forward it yet (v4_bridge.rs:421-427 copies delayMs, nextAttempt,
  /// reason, statusCode and retryAfterMs only), so this is null today; it is
  /// read here so the field is already carried when the bridge sends it.
  final String? turnId;

  /// The first two retries look like ordinary loading and draw nothing
  /// (reference ConversationTurnGroup.tsx:141 @82a618d4, MIN_VISIBLE_API_RETRY_ATTEMPT).
  static const int minVisibleAttempt = 3;

  /// Read the notice out of the snapshot's control object, or null when there
  /// is nothing to draw.
  ///
  /// Every reason not to draw is a null rather than an exception, because this
  /// runs on every control patch: no `apiRetry`, a shape we do not know, an
  /// attempt below [minVisibleAttempt], or no `maxAttempts`. The last one is
  /// deliberate - the line reads "Retrying {a} of {n}" and the ported copy has
  /// no attempt-only form, so a missing budget hides the line instead of
  /// inventing a denominator or a new Arabic string.
  static ApiRetryInfo? fromControl(Object? control) {
    if (control is! Map) return null;
    final r = control['apiRetry'];
    if (r is! Map) return null;
    final attempt = _apiRetryInt(r['nextAttempt']);
    final budget = _apiRetryInt(r['maxAttempts']);
    if (attempt == null || budget == null) return null;
    if (attempt < minVisibleAttempt) return null;
    final retries = budget - 1;
    final turn = r['turnId'];
    return ApiRetryInfo(
      attempt,
      retries < attempt ? attempt : retries,
      statusCode: _apiRetryInt(r['statusCode']),
      turnId: turn is String && turn.isNotEmpty ? turn : null,
    );
  }
}

int? _apiRetryInt(Object? v) => v is int
    ? v
    : (v is num ? v.toInt() : (v is String ? int.tryParse(v) : null));

/// One running background work, as the status panel shows it.
///
/// Read-only: no tap target, no cancel (the ws client has no
/// `cancelBackgroundWork`). [workId] is the join key against the session's
/// `workflowRuns` projection (`workId` ≡ `runId` in the v4 protocol).
class BackgroundWorkItem {
  const BackgroundWorkItem(this.workId, this.title,
      {this.kind,
      this.settled,
      this.total,
      this.cancellable = false,
      this.startedAt});
  final String workId;
  final String title;
  final String? kind;
  final int? settled;
  final int? total;

  /// When the work started, from the wire's `startedAt` (epoch ms). Null when
  /// the wire did not carry one: the row then shows no elapsed time, never one
  /// counted from when the row was first drawn.
  final DateTime? startedAt;

  /// Running and cancellable per the wire (`cancellable !== false`).
  final bool cancellable;
}

class SessionPaneState {
  const SessionPaneState({
    this.connection = ConnectionStatus.online,
    this.apiRetry,
    this.title = '',
    this.rows = const [],
    this.tasks = const [],
    this.capabilities = const SessionCapabilities(),
    this.mode = ApprovalMode.normal,
    this.banners = const [],
    this.connecting = false,
    this.hasOlder = false,
    this.modelLabel,
    this.contextUsage,
    this.permission,
    this.hookAdmission,
    this.pendingRecoveryCount = 0,
    this.subscriptionError,
    this.question,
    this.queuePaused = false,
    this.quotaBanner,
    this.running = false,
    this.goalObjective,
    this.goalIteration,
    this.queued = 0,
    this.backgroundWorks = const [],
    this.goalStatus,
    this.runningBash = 0,
    this.runningSubagent = 0,
    this.sessionPlanTitle,
    this.sessionPlans = const <SessionPlanItem>[],
    this.workflowRuns = const [],
    this.runningAgents = const [],
    this.endedAgents = 0,
  });
  final ConnectionStatus connection;
  final ApiRetryInfo? apiRetry;
  final String title;
  final List<ConversationRow> rows;
  final List<TaskItem> tasks;
  final SessionCapabilities capabilities;
  final ApprovalMode mode;
  final List<SessionBanner> banners;
  final bool connecting;
  final bool hasOlder;

  /// Model button label in the composer toolbar (null hides it).
  final String? modelLabel;

  /// 0..1 context window usage ring (null hides it).
  final double? contextUsage;
  final PermissionPrompt? permission;

  /// Queue autoDrain == false: paused banner with a Resume action above the
  /// composer (original ConversationQueuePanel paused banner).
  final bool queuePaused;

  /// Original ConversationQuotaBanner: low-quota / provider-limit card above
  /// the composer. Null hides it. The host pre-resolves [message] (l10n) and
  /// decides the optional action; dismissal is renderer-local per
  /// [dismissKey] (original: sessionQuotaBannerDismissalStore).
  final QuotaBannerInfo? quotaBanner;

  /// Non-null while the snapshot reports workspace hooks awaiting review and
  /// the host has not dismissed the banner for this session + bundle digest.
  final SessionHookAdmission? hookAdmission;

  /// Commands the persisted ledger has no proof about: sent, never confirmed,
  /// and absent from this snapshot. Drives the recovery banner.
  final int pendingRecoveryCount;

  /// Terminal subscription failure (reference SessionSubscriptionErrorPanel):
  /// the pane replaces the timeline with the error and a reconnect action.
  /// Null means the subscription is fine; a transient outage stays on the
  /// connection bar instead.
  final String? subscriptionError;

  /// Pending ask-user questionnaire, docked in the composer slot.
  final QuestionPrompt? question;

  /// A turn is in flight (wire `control.canStop`). Drives the status panel's
  /// working/idle line only; it is not a send-capability signal.
  final bool running;

  /// `snapshot.goal.objective` / `.iteration` (v4 GoalState). Null hides the
  /// goal line. The panel is read-only: no pause/resume, since our ws client
  /// has no goal command.
  final String? goalObjective;
  final int? goalIteration;

  /// Queued (not yet sent) inputs. The queue panel already renders the cards;
  /// the status panel shows the bare count, like the reference's `+N`.
  final int queued;

  /// Running background works for the status panel. Empty hides the section.
  final List<BackgroundWorkItem> backgroundWorks;

  /// `snapshot.goal.status` (`active`, `paused`, `verifying`, `notSatisfied`,
  /// `verified`). Null when the projection carries none.
  final String? goalStatus;

  /// Live counts for the status capsule's running-count fallback.
  final int runningBash;
  final int runningSubagent;

  /// Latest saved plan title, when the projection has one.
  final String? sessionPlanTitle;

  /// The session's plans, newest first (status panel Plans section).
  final List<SessionPlanItem> sessionPlans;

  /// Running workflow runs (status card Workflows section).
  final List<BackgroundWorkItem> workflowRuns;

  /// Live child sessions (status card Agents section).
  final List<SubagentRow> runningAgents;

  /// Child sessions that have finished: the Agents section's ended count.
  final int endedAgents;
}

/// A chip attached to the composer (file, mention, image). Rendered in a strip
/// next to the text field, never inside it, so IME composition is untouched.
class ComposerChip {
  const ComposerChip(this.id, this.label,
      {this.kind = 'file',
      this.uploading = false,
      this.failed = false,
      this.description,
      this.value,
      this.markdown});

  /// Second line in the suggestion list (path, skill summary).
  final String? description;
  final String id;
  final String label;

  /// 'file' | 'directory' | 'image' | 'skill' | 'command' | 'session' |
  /// 'subagent' | 'plugin' | 'whiteboard' | 'attachment'.
  final String kind;

  /// Canonical value of a picked mention (path, slug, session id, plugin id).
  final String? value;

  /// Canonical markdown carrier written on send (buildMentionMarkdown).
  final String? markdown;

  /// Attachment still uploading: send is held until it finishes.
  final bool uploading;

  /// Upload failed: strip shows an error chip; tap retries, x removes.
  final bool failed;
}

/// Quota banner content (original SessionQuotaBannerState, pre-resolved).
class QuotaBannerInfo {
  const QuotaBannerInfo({
    required this.message,
    required this.dismissKey,
    this.actionLabel,
    this.dismissible = true,
  });
  final String message;

  /// Stable key for renderer-local dismissal (session + bucket/reminder).
  final String dismissKey;
  final String? actionLabel;
  final bool dismissible;
}
