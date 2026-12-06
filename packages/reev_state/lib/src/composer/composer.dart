import 'dart:async';
import 'dart:convert';

import 'package:riverpod/riverpod.dart';

import '../conversation/conversation_providers.dart' show clockProvider;
import '../core/scheduler.dart';
import '../prefs/prefs_keys.dart';
import '../prefs/prefs_repository.dart';

/// `(clientNamespace, hostId, projectId)` -> storage scope (same JSON shape as web).
class ComposerScope {
  const ComposerScope(this.clientNamespace, this.hostId, [this.projectId]);
  final String clientNamespace, hostId;
  final String? projectId;
  String get key => jsonEncode([clientNamespace, hostId, projectId]);
  @override
  bool operator ==(Object o) => o is ComposerScope && o.key == key;
  @override
  int get hashCode => key.hashCode;
}

class ComposerDraft {
  const ComposerDraft({
    this.text = '',
    this.projectId,
    this.taskGroupId,
    this.documentJson,
    this.mention,
    this.mode,
    this.planEnabled,
    this.modelSelection,
    this.updatedAt = 0,
  });
  final String text;
  final String? projectId, taskGroupId;

  /// Flutter composer document (replaces Lexical `editorStateJson`; only
  /// `text` and `mention` are portable from web drafts).
  final String? documentJson;
  final Map<String, dynamic>? mention;
  final String? mode;
  final bool? planEnabled;
  final Map<String, dynamic>? modelSelection;
  final int updatedAt;

  bool get isEmpty => text.isEmpty && mention == null && documentJson == null;

  ComposerDraft copyWith({String? text, String? documentJson, Map<String, dynamic>? mention,
          String? mode, bool? planEnabled, Map<String, dynamic>? modelSelection, int? updatedAt}) =>
      ComposerDraft(
          text: text ?? this.text,
          projectId: projectId,
          taskGroupId: taskGroupId,
          documentJson: documentJson ?? this.documentJson,
          mention: mention ?? this.mention,
          mode: mode ?? this.mode,
          planEnabled: planEnabled ?? this.planEnabled,
          modelSelection: modelSelection ?? this.modelSelection,
          updatedAt: updatedAt ?? this.updatedAt);

  Map<String, dynamic> toJson() => {
        'text': text,
        if (projectId != null) 'projectId': projectId,
        if (taskGroupId != null) 'taskGroupId': taskGroupId,
        if (documentJson != null) 'editorStateJson': documentJson,
        if (mention != null) 'mention': mention,
        if (mode != null) 'mode': mode,
        if (planEnabled != null) 'planEnabled': planEnabled,
        if (modelSelection != null) 'modelSelection': modelSelection,
        'updatedAt': updatedAt,
      };

  static ComposerDraft? fromJson(Object? j) {
    if (j is! Map || j['text'] is! String) return null;
    return ComposerDraft(
      text: j['text'] as String,
      projectId: j['projectId'] as String?,
      taskGroupId: j['taskGroupId'] as String?,
      documentJson: j['editorStateJson'] as String?,
      mention: (j['mention'] as Map?)?.cast<String, dynamic>(),
      mode: j['mode'] as String?,
      planEnabled: j['planEnabled'] as bool?,
      modelSelection: (j['modelSelection'] as Map?)?.cast<String, dynamic>(),
      updatedAt: (j['updatedAt'] as int?) ?? 0,
    );
  }
}

const composerDraftDebounceMs = 400;

/// Draft per scope. Writes are debounced; [flush] runs on send/background so
/// a kill never loses more than the debounce window. Drafts survive restarts
/// (tricky behavior 9) and are versioned (`version: 1`).
final composerDraftProvider =
    NotifierProvider.family<ComposerDraftNotifier, ComposerDraft, ComposerScope>(
        ComposerDraftNotifier.new);

/// Draft -> real session id aliases. A prewarmed draft id (`draft-cmd-...`)
/// may be promoted by the hub to its canonical session id on the first
/// send; commands that take a session id (stop, mailbox, followup mode,
/// selection side chat) must resolve through this map or they hit
/// "Invalid session id: draft-cmd-..." engine-side (emulator a4238f1).
final sessionIdAliasesProvider =
    StateProvider<Map<String, String>>((_) => const {});

/// Canonical id for [id] when an alias is known; [id] itself otherwise.
String resolveSessionId(Map<String, String> aliases, String id) =>
    aliases[id] ?? id;

class ComposerDraftNotifier extends FamilyNotifier<ComposerDraft, ComposerScope> {
  Timer? _t;
  late PrefsRepository _prefs;
  late Clock _clock;

  String get _storageKey => '${PrefsKeys.composerDraftsPrefix}${arg.clientNamespace}:${arg.hostId}';

  @override
  ComposerDraft build(ComposerScope arg) {
    _prefs = ref.watch(prefsRepositoryProvider);
    _clock = ref.watch(clockProvider);
    ref.onDispose(() {
      if (_t?.isActive == true) {
        _t!.cancel();
        _write(state);
      }
    });
    final f = _prefs.getJsonMap(_storageKey);
    if (f != null && f['version'] == 1) {
      final d = ComposerDraft.fromJson((f['scopes'] as Map?)?[arg.key]);
      if (d != null) return d;
    }
    return const ComposerDraft();
  }

  void update(ComposerDraft Function(ComposerDraft) f) {
    state = f(state).copyWith(updatedAt: _clock.nowMs());
    _t?.cancel();
    _t = _clock.after(const Duration(milliseconds: composerDraftDebounceMs), () => _write(state));
  }

  void setText(String text) => update((d) => d.copyWith(text: text));

  void flush() {
    _t?.cancel();
    _write(state);
  }

  void clear() {
    _t?.cancel();
    // The model/level pick belongs to the session config, not to the typed
    // text: it survives the post-send clear (in memory only; isEmpty ignores
    // it, so _write still drops the stored scope).
    state = ComposerDraft(modelSelection: state.modelSelection);
    _write(state);
  }

  void _write(ComposerDraft d) {
    final f = _prefs.getJsonMap(_storageKey);
    final scopes = <String, dynamic>{
      if (f != null && f['version'] == 1) ...((f['scopes'] as Map?)?.cast<String, dynamic>() ?? {}),
    };
    if (d.isEmpty) {
      scopes.remove(arg.key);
    } else {
      scopes[arg.key] = d.toJson();
    }
    _prefs.setJson(_storageKey, {'version': 1, 'scopes': scopes});
  }
}

// ---------- pending task draft (new-task submission recovery) ----------

class PendingTaskDraft {
  const PendingTaskDraft(this.draftId, {this.workspacePath, this.commandId, this.sessionId});
  final String draftId;
  final String? workspacePath, commandId, sessionId;
  Map<String, dynamic> toJson() => {
        'draftId': draftId,
        if (workspacePath != null) 'workspacePath': workspacePath,
        if (commandId != null) 'commandId': commandId,
        'sessionId': sessionId,
      };
}

final _uuidRe = RegExp(r'^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$',
    caseSensitive: false);

class PendingTaskDrafts {
  PendingTaskDrafts(this.prefs, {required this.newId});
  final PrefsRepository prefs;
  final String Function() newId;
  String _k(ComposerScope s) => '${PrefsKeys.pendingTaskDraftPrefix}${s.key}';

  PendingTaskDraft? read(ComposerScope s) {
    final m = prefs.getJsonMap(_k(s));
    if (m == null) return null;
    final id = m['draftId'];
    if (id is! String || !_uuidRe.hasMatch(id)) return null;
    if (m['workspacePath'] != null && m['workspacePath'] is! String) return null;
    if (m['commandId'] != null && m['commandId'] is! String) return null;
    if (m['sessionId'] != null && m['sessionId'] is! String) return null;
    return PendingTaskDraft(id,
        workspacePath: m['workspacePath'] as String?,
        commandId: m['commandId'] as String?,
        sessionId: m['sessionId'] as String?);
  }

  PendingTaskDraft ensure(ComposerScope s) {
    final c = read(s);
    if (c != null) return c;
    final n = PendingTaskDraft(newId());
    prefs.setJson(_k(s), n.toJson());
    return n;
  }

  void bind(ComposerScope s, String draftId, String path) {
    final c = read(s);
    if (c?.draftId == draftId && c!.workspacePath != path) {
      prefs.setJson(_k(s), PendingTaskDraft(draftId, workspacePath: path, commandId: c.commandId, sessionId: c.sessionId).toJson());
    }
  }

  void complete(ComposerScope s, String draftId) {
    if (read(s)?.draftId == draftId) prefs.remove(_k(s));
  }

  /// A second, different command for the same draft is refused: one
  /// submission in flight per draft.
  void markCommand(ComposerScope s, String draftId, String commandId, String? sessionId) {
    final c = read(s);
    if (c?.draftId != draftId) return;
    if (c!.commandId != null && c.commandId != commandId) {
      throw StateError('composer.draft-submission-pending');
    }
    prefs.setJson(_k(s),
        PendingTaskDraft(draftId, workspacePath: c.workspacePath, commandId: commandId, sessionId: sessionId).toJson());
  }

  void releaseCommand(ComposerScope s, String draftId, String commandId) {
    final c = read(s);
    if (c?.draftId == draftId && c!.commandId == commandId) {
      prefs.setJson(_k(s), PendingTaskDraft(draftId, workspacePath: c.workspacePath).toJson());
    }
  }
}

// ---------- attachment uploads ----------

enum UploadStatus { queued, uploading, done, failed }

class AttachmentUpload {
  const AttachmentUpload(this.id, this.name,
      {this.status = UploadStatus.queued, this.progress = 0, this.errorKind, this.error, this.ref, this.retries = 0, this.staged = false, this.adopted = false});
  final String id, name;
  final UploadStatus status;
  final double progress;
  final String? errorKind, ref;

  /// The host's own reason for a failed upload, shown verbatim inside the
  /// localized "Upload failed: {message}" line (reference
  /// useComposerAttachments keeps `uploadError` for exactly this). Null when
  /// the host said nothing; the composer then shows its generic failure.
  final String? error;
  final int retries;
  final bool staged, adopted;
  AttachmentUpload copyWith({UploadStatus? status, double? progress, Object? errorKind = _k, Object? error = _k, String? ref, int? retries, bool? staged, bool? adopted}) =>
      AttachmentUpload(id, name,
          status: status ?? this.status,
          progress: progress ?? this.progress,
          errorKind: identical(errorKind, _k) ? this.errorKind : errorKind as String?,
          error: identical(error, _k) ? this.error : error as String?,
          ref: ref ?? this.ref,
          retries: retries ?? this.retries,
          staged: staged ?? this.staged,
          adopted: adopted ?? this.adopted);
}

const Object _k = Object();

final attachmentUploadsProvider = NotifierProvider.autoDispose
    .family<AttachmentUploadsNotifier, List<AttachmentUpload>, ComposerScope>(
        AttachmentUploadsNotifier.new);

class AttachmentUploadsNotifier extends AutoDisposeFamilyNotifier<List<AttachmentUpload>, ComposerScope> {
  @override
  List<AttachmentUpload> build(ComposerScope arg) => const [];
  void add(AttachmentUpload a) => state = [...state, a];
  void _map(String id, AttachmentUpload Function(AttachmentUpload) f) =>
      state = [for (final a in state) a.id == id ? f(a) : a];
  void progress(String id, double p) =>
      _map(id, (a) => a.copyWith(status: UploadStatus.uploading, progress: p.clamp(0.0, 1.0)));
  void done(String id, String ref) =>
      _map(id, (a) => a.copyWith(status: UploadStatus.done, progress: 1, ref: ref, errorKind: null));
  void fail(String id, String kind, {String? error}) =>
      _map(id, (a) => a.copyWith(status: UploadStatus.failed, errorKind: kind, error: error));
  void retry(String id) => _map(
      id, (a) => a.copyWith(status: UploadStatus.queued, progress: 0, errorKind: null, error: null, retries: a.retries + 1));
  void remove(String id) => state = state.where((a) => a.id != id).toList();
  bool get allReady => state.isNotEmpty && state.every((a) => a.status == UploadStatus.done);
  bool get anyBusy => state.any((a) => a.status == UploadStatus.queued || a.status == UploadStatus.uploading);

  /// Cleared on send.
  void clear() => state = const [];
}
