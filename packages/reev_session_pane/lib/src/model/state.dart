import 'rows.dart';

enum TaskStatus { pending, inProgress, done }

class TaskItem {
  const TaskItem(this.id, this.title, this.status);
  final String id;
  final String title;
  final TaskStatus status;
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
  const SessionBanner(this.id, this.message, {this.actionLabel, this.isError = false});
  final bool isError;
  final String id;
  final String message;
  final String? actionLabel;
}

/// One choice in the permission dock (original: 5 numbered options).
class PermissionOption {
  const PermissionOption(this.id, this.label, {this.description, this.freeText = false, this.destructive = false, this.elevated = false});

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

enum PermissionRisk { low, medium, high }

/// One choice of an ask-user question.
class QuestionOption {
  const QuestionOption(this.id, this.label, {this.description, this.recommended = false});
  final bool recommended;
  final String id;
  final String label;
  final String? description;
}

/// One question: single or multi select, optional free-text "Other".
class QuestionItem {
  const QuestionItem(this.id, this.question,
      {this.header, required this.options, this.multiSelect = false, this.allowOther = true});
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

/// A pending approval, docked in the composer slot.
class PermissionPrompt {
  const PermissionPrompt(this.id,
      {required this.subject, this.detail, required this.options, this.risk = PermissionRisk.medium, this.command});
  final PermissionRisk risk;

  /// Optional shell command shown in the design-system dock (always LTR).
  final String? command;
  final String id;

  /// e.g. the file name. [detail] is the dim directory / diff counts text.
  final String subject;
  final String? detail;
  final List<PermissionOption> options;
}

class SessionPaneState {
  const SessionPaneState({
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
    this.question,
  });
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
  /// Non-null while the snapshot reports workspace hooks awaiting review and
  /// the host has not dismissed the banner for this session + bundle digest.
  final SessionHookAdmission? hookAdmission;

  /// Pending ask-user questionnaire, docked in the composer slot.
  final QuestionPrompt? question;
}

/// A chip attached to the composer (file, mention, image). Rendered in a strip
/// next to the text field, never inside it, so IME composition is untouched.
class ComposerChip {
  const ComposerChip(this.id, this.label, {this.kind = 'file'});
  final String id;
  final String label;
  final String kind;
}
