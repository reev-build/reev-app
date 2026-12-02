import 'rows.dart';

enum TaskStatus { pending, inProgress, done }

class TaskItem {
  const TaskItem(this.id, this.title, this.status);
  final String id;
  final String title;
  final TaskStatus status;
}

/// Approval mode chip (two-axis permissions, P0). Only the label/mode lives
/// here; the policy engine is elsewhere.
enum ApprovalMode { careful, normal, auto, yolo }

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

class SessionBanner {
  const SessionBanner(this.id, this.message,
      {this.actionLabel,
      this.isError = false,
      this.details,
      this.retryable = false});

  /// Raw error detail (trace id, provider message). Shown behind a Copy
  /// details action; never rendered inline.
  final String? details;

  /// Error banner shows a Retry action that calls [SessionPaneController.retry].
  final bool retryable;
  final bool isError;
  final String id;
  final String message;
  final String? actionLabel;
}

/// One choice in the permission dock (original: 5 numbered options).
class PermissionOption {
  const PermissionOption(this.id, this.label,
      {this.description,
      this.freeText = false,
      this.destructive = false,
      this.elevated = false});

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
}

/// A pending approval, docked in the composer slot.
enum PermissionRisk { low, medium, high }

class PermissionPrompt {
  const PermissionPrompt(this.id,
      {required this.subject,
      this.detail,
      required this.options,
      this.risk = PermissionRisk.medium,
      this.command});
  final PermissionRisk risk;

  /// Optional shell command shown in the design-system dock (always LTR).
  final String? command;
  final String id;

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

/// A pending ask-user questionnaire, docked in the composer slot.
class QuestionPrompt {
  const QuestionPrompt(this.id, {required this.items});
  final String id;
  final List<QuestionItem> items;
}

/// The user's answer to one [QuestionItem].
class QuestionAnswer {
  const QuestionAnswer(this.itemId, this.selected, {this.otherText});
  final String itemId;
  final List<String> selected;
  final String? otherText;
}

/// Link to the relay. Offline/reconnecting drive the connection bar.
enum ConnectionStatus { online, reconnecting, offline }

/// Provider retry in flight (original: chat.apiRetryStatus, attempt of max).
class ApiRetryInfo {
  const ApiRetryInfo(this.attempt, this.maxRetries);
  final int attempt;
  final int maxRetries;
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
    this.question,
    this.queuePaused = false,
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
  final QuestionPrompt? question;

  /// Queued messages are held (e.g. after a failure) until the user resumes.
  final bool queuePaused;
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
