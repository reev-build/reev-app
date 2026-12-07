import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart' show debugPrint;
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_design/reev_design.dart' show ReevToastKind, ReevToaster;
import 'package:reev_state/reev_state.dart';

import '../l10n/app_localization.dart';
import '../screens/active_composer_base.dart';
import 'attach.dart';
import 'services.dart';

/// Native share-sheet channel (contract fixed with the Android side): the
/// native half stages the shared content in the app cache and hands Dart paths
/// only, so no `content://` URI ever reaches this side.
///
///   take()    -> {text: String?, files: [{path, name, mime, size}],
///                 errors: [{name, code}]}, or null when nothing is pending.
///                Does NOT consume: [clear] does.
///   clear()   -> deletes the staged copies and neutralizes the launching
///                intent. Only after the content has been ingested.
///   'shared'  -> pushed, no args, when a share finishes staging while the app
///                is already running. Read it back through take().
const shareChannelName = 'reev/share';

/// One file a share handed over, already staged in the app cache.
class ShareFile {
  const ShareFile({
    required this.path,
    required this.name,
    this.mime = '',
    this.size = 0,
  });

  /// Cache path the native side staged the content to.
  final String path;

  /// Display name the sharing app reported (or the staged file's name).
  final String name;

  /// MIME the sharing app reported; empty when it reported none.
  final String mime;

  /// Size known up front, so an oversize file is rejected without reading it
  /// (0 when the native side could not stat it).
  final int size;

  /// A file entry with no readable path is dropped rather than applied blind.
  static ShareFile? fromWire(Object? v) {
    if (v is! Map) return null;
    final path = v['path'];
    if (path is! String || path.isEmpty) return null;
    final name = v['name'];
    final mime = v['mime'];
    final size = v['size'];
    return ShareFile(
      path: path,
      name: name is String && name.isNotEmpty ? name : _nameFromPath(path),
      mime: mime is String ? mime : '',
      size: size is num ? size.toInt() : 0,
    );
  }

  static String _nameFromPath(String path) {
    final i = path.lastIndexOf('/');
    final tail = i < 0 ? path : path.substring(i + 1);
    return tail.isEmpty ? 'attachment' : tail;
  }
}

/// A file the native side could not stage: the sender revoked access, or the
/// batch went over its size cap. The rest of the batch still lands; this one is
/// reported to the user by name.
class ShareError {
  const ShareError({required this.name, required this.code});

  /// File name to show the user.
  final String name;

  /// Native reason code, passed through rather than guessed at.
  final String code;

  static ShareError? fromWire(Object? v) {
    if (v is! Map) return null;
    final name = v['name'];
    final code = v['code'];
    if (code is! String || code.isEmpty) return null;
    return ShareError(
      name: name is String && name.isNotEmpty ? name : 'attachment',
      code: code,
    );
  }
}

/// One share: the text, the files and the per-file failures it carried.
class SharePayload {
  const SharePayload({
    this.text,
    this.files = const [],
    this.errors = const [],
  });

  /// Shared text (a link, a selection); null when the share carried none.
  final String? text;

  /// Files the native side staged in the app cache.
  final List<ShareFile> files;

  /// Files that never made it into [files].
  final List<ShareError> errors;

  /// Nothing to put in the composer. A share like this can still carry
  /// [errors], which are shown even when nothing else lands.
  bool get isEmpty => (text?.trim().isEmpty ?? true) && files.isEmpty;

  /// Null when the wire value is not a share at all (no plugin, junk args).
  static SharePayload? fromWire(Object? v) {
    if (v is! Map) return null;
    final text = v['text'];
    final files = v['files'];
    final errors = v['errors'];
    final parsedFiles = <ShareFile>[];
    if (files is List) {
      for (final f in files) {
        final sf = ShareFile.fromWire(f);
        if (sf != null) parsedFiles.add(sf);
      }
    }
    final parsedErrors = <ShareError>[];
    if (errors is List) {
      for (final e in errors) {
        final se = ShareError.fromWire(e);
        if (se != null) parsedErrors.add(se);
      }
    }
    return SharePayload(
      text: text is String && text.trim().isNotEmpty ? text : null,
      files: parsedFiles,
      errors: parsedErrors,
    );
  }
}

/// Client for [shareChannelName]. Never throws: a build without the Android
/// side (tests, desktop) and a platform error both read as "no share", so the
/// intake can never break startup.
class ShareChannel {
  ShareChannel([MethodChannel? channel])
      : _ch = channel ?? const MethodChannel(shareChannelName);

  final MethodChannel _ch;

  /// The pending share, or null. Does not consume it: [clear] does, and only
  /// once the content has been ingested.
  Future<SharePayload?> take() async {
    try {
      final m = await _ch.invokeMapMethod<String, Object?>('take');
      return SharePayload.fromWire(m);
    } on MissingPluginException {
      return null;
    } on PlatformException catch (e) {
      debugPrint('[reev.share] take failed: ${e.code} ${e.message}');
      return null;
    }
  }

  /// Drops the staged copies and neutralizes the launching intent. Called only
  /// after the share has been ingested: before that it would destroy it.
  Future<void> clear() async {
    try {
      await _ch.invokeMethod<void>('clear');
    } on MissingPluginException {
      // Nothing staged: nothing to clear.
    } on PlatformException catch (e) {
      debugPrint('[reev.share] clear failed: ${e.code} ${e.message}');
    }
  }

  /// Registers the native push for a share that arrives while the app runs.
  /// The push carries no arguments; the payload is read back with [take].
  void setHandler(Future<void> Function() onPush) {
    _ch.setMethodCallHandler((call) async {
      if (call.method != 'shared') return null;
      await onPush();
      return null;
    });
  }
}

/// The shares that have arrived but have not reached a composer yet, plus the
/// channel that feeds them.
///
/// Lives outside the widget tree on purpose: a share that launched the app is
/// taken before the runtime (and therefore any composer) exists, and it must
/// survive the shell being rebuilt.
///
/// Only one native batch is outstanding at a time: [take] does not consume, so
/// a second take before [clear] would return the same batch again. A push that
/// arrives while one is outstanding is deferred until the clear.
class ShareIntake {
  ShareIntake([ShareChannel? channel]) : _ch = channel ?? ShareChannel();

  /// The one inbox the shell uses.
  static final ShareIntake instance = ShareIntake();

  final ShareChannel _ch;
  final List<SharePayload> _queue = <SharePayload>[];
  void Function()? _onQueued;
  bool _started = false;
  bool _nativeHeld = false;
  bool _pushDeferred = false;

  bool get hasPending => _queue.isNotEmpty;

  /// Starts the intake: registers the live push and takes the launch share.
  /// Safe before the runtime exists - it never touches the hub, and the staged
  /// batch survives here until a composer can take it.
  Future<void> start(void Function()? onQueued) async {
    _onQueued = onQueued;
    _ch.setHandler(onPush);
    if (_started) return;
    _started = true;
    await _take();
  }

  /// Detaches the shell callback (the channel handler keeps queueing, so a
  /// share that arrives during a rebuild is still kept).
  void listen(void Function()? onQueued) => _onQueued = onQueued;

  Future<void> _take() async {
    if (_nativeHeld) return;
    final p = await _ch.take();
    if (p == null) return;
    if (p.isEmpty && p.errors.isEmpty) {
      // Nothing to ingest, so there is nothing worth keeping staged.
      await _ch.clear();
      return;
    }
    _nativeHeld = true;
    enqueue(p);
  }

  /// The native 'shared' push body (also the test seam for it).
  Future<void> onPush() async {
    if (_nativeHeld) {
      // The outstanding batch is still being ingested; read this one after.
      _pushDeferred = true;
      return;
    }
    await _take();
  }

  /// Drops the native copies now that Dart owns their content, then reads a
  /// share that arrived while the previous batch was still staged.
  Future<void> releaseNative() async {
    if (!_nativeHeld) return;
    await _ch.clear();
    _nativeHeld = false;
    if (_pushDeferred) {
      _pushDeferred = false;
      await _take();
    }
  }

  /// Queue one share. A share with nothing to apply and no errors is a no-op.
  void enqueue(SharePayload p) {
    if (p.isEmpty && p.errors.isEmpty) return;
    _queue.add(p);
    _onQueued?.call();
  }

  /// Puts a share back at the front after applying it failed, so it is retried
  /// on the next drain instead of being lost.
  void restore(SharePayload p) => _queue.insert(0, p);

  SharePayload? takeNext() => _queue.isEmpty ? null : _queue.removeAt(0);
}

/// The shell's share inbox (one per process).
final ShareIntake shareIntake = ShareIntake.instance;

/// What [applyShare] managed to land, so the shell can say what did not.
class ShareApplyReport {
  const ShareApplyReport({
    this.text = false,
    this.added = 0,
    this.tooLarge = 0,
    this.overLimit = 0,
    this.unreadable = const [],
    this.errors = const [],
  });

  /// The shared text was written into the draft.
  final bool text;

  /// Files handed to the composer's upload strip.
  final int added;

  /// Files rejected for size (shown as the composer's too-large reason).
  final int tooLarge;

  /// Files dropped because the composer was already full (the composer's
  /// max-files warning names the limit).
  final int overLimit;

  /// File names whose staged copy could not be read.
  final List<String> unreadable;

  /// Failures the native side reported for files it never staged.
  final List<ShareError> errors;
}

/// Applies one share to [key]'s composer: the text into that composer's draft,
/// and every file through [ingestPickedAttachment] - the same ingest a picked
/// attachment takes, so the size check, the registry and the upload strip all
/// behave exactly as they do for "+".
///
/// The draft text is never overwritten: a share appends to what the user has
/// already typed. [mounted] is the caller's liveness check: a file whose read
/// finishes after the shell is gone is not registered against a dead ref.
Future<ShareApplyReport> applyShare(
  WidgetRef ref,
  ComposerKey key,
  SharePayload payload, {
  bool Function()? mounted,
}) async {
  final alive = mounted ?? () => true;
  if (payload.isEmpty) return ShareApplyReport(errors: payload.errors);

  var wroteText = false;
  final text = payload.text?.trim();
  if (text != null && text.isNotEmpty) {
    final draft = ref.read(composerDraftProvider(key.scope));
    final current = draft.text.trimRight();
    ref
        .read(composerDraftProvider(key.scope).notifier)
        .setText(current.isEmpty ? text : '$current\n$text');
    wroteText = true;
  }

  var added = 0;
  var tooLarge = 0;
  var overLimit = 0;
  final room = attachmentRoom(ref, key);
  final unreadable = <String>[];
  // A share is a fresh intake like a pick or a paste, so it takes the same
  // remaining room instead of stacking past the cap.
  final take = intakeTake(payload.files.length, used: 0, room: room);
  for (var i = 0; i < payload.files.length; i++) {
    final f = payload.files[i];
    if (i >= take) {
      overLimit++;
      continue;
    }
    final id = 'up-${ref.read(composerPortProvider).newCommandId()}';
    var rejected = false;
    try {
      await ingestPickedAttachment(
        id: id,
        name: f.name,
        extension: _extensionOf(f.name),
        sizeBytes: f.size,
        readBytes: () => File(f.path).readAsBytes(),
        register: (bytes, mime) => ref
            .read(attachmentRegistryProvider)
            .register(id, bytes,
                // A draft composer has no session yet: the upload starts when
                // the prewarmed one arrives, so read it then, not now.
                sessionId: () =>
                    key.sessionId ?? ref.read(draftSessionProvider).valueOrNull,
                // The sharing app's own MIME beats the extension guess.
                mime: f.mime.isNotEmpty ? f.mime : mime),
        reject: () {
          rejected = true;
          ref.read(attachmentRegistryProvider).markTooLarge(id);
        },
        add: (id, name) => ref
            .read(composerFlowProvider(key).notifier)
            .addAttachment(id, name),
        mounted: alive,
      );
    } catch (e) {
      // The staged copy is gone or unreadable. Show it in the strip as failed
      // rather than lose it quietly.
      debugPrint('[reev.share] unreadable ${f.name}: $e');
      unreadable.add(f.name);
      try {
        final uploads = ref.read(attachmentUploadsProvider(key.scope).notifier);
        uploads.add(AttachmentUpload(id, f.name));
        uploads.fail(id, 'upload');
      } catch (_) {
        // The shell went away mid-apply: the report still names the file.
      }
      continue;
    }
    if (rejected) {
      tooLarge++;
    } else {
      added++;
    }
  }
  return ShareApplyReport(
    text: wroteText,
    added: added,
    tooLarge: tooLarge,
    overLimit: overLimit,
    unreadable: unreadable,
    errors: payload.errors,
  );
}

String? _extensionOf(String name) {
  final i = name.lastIndexOf('.');
  if (i <= 0 || i == name.length - 1) return null;
  return name.substring(i + 1);
}

/// Runs the intake for the shell: starts it once (taking the launch share
/// before the runtime exists), keeps the live push registered, and applies
/// queued shares as soon as a composer is mounted and the runtime is ready.
/// Renders [child] unchanged.
class ShareIntakeHost extends ConsumerStatefulWidget {
  const ShareIntakeHost({super.key, required this.path, required this.child});

  /// Current shell route path, used to find the composer a share belongs in.
  final String path;
  final Widget child;

  @override
  ConsumerState<ShareIntakeHost> createState() => _ShareIntakeHostState();
}

class _ShareIntakeHostState extends ConsumerState<ShareIntakeHost> {
  bool _scheduled = false;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    // Not awaited: a cold-start share must never delay the first frame.
    unawaited(shareIntake.start(_scheduleDrain));
  }

  @override
  void dispose() {
    shareIntake.listen(null);
    super.dispose();
  }

  /// A share lands where a composer is mounted: home (the draft composer) and a
  /// session route. Anywhere else it waits in the queue rather than being
  /// written into a composer nobody is showing.
  static bool _hasComposer(String path) =>
      path == '/' || path.startsWith('/session/');

  static String? _sessionIdFromPath(String path) {
    if (!path.startsWith('/session/')) return null;
    final raw = path.substring('/session/'.length);
    if (raw.isEmpty) return null;
    try {
      return Uri.decodeComponent(raw);
    } on ArgumentError {
      return raw;
    }
  }

  /// One failed file as the user reads it. A revoked share grant has its own
  /// sentence, so the user is told what to do about it; every other native code
  /// (UNSUPPORTED_URI, UNREADABLE, COPY_FAILED, TOO_LARGE) keeps the
  /// read-failure text with the code in parentheses, so the file is always
  /// named and no reason is invented.
  ///
  /// TOO_LARGE stays on the generic line on purpose: the native side sends it
  /// for a file over the 20 MiB per-file cap and for a share over the 64 MiB
  /// batch cap (ReevSharePlugin.kt), and `shareIntakeFileTooLarge` only says
  /// the batch limit, so it would be wrong for a single 25 MiB file.
  String _fileReason(String name, String? code) {
    final r = context.r;
    return switch (code) {
      'PERMISSION_DENIED' => r.shareIntakeFileRevoked(name),
      _ => r.chatAttachmentsReadFailed(code == null ? name : '$name ($code)'),
    };
  }

  void _scheduleDrain() {
    if (!mounted || _scheduled) return;
    _scheduled = true;
    // Never write a provider from inside a build.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _scheduled = false;
      unawaited(_drain());
    });
  }

  Future<void> _drain() async {
    if (_busy || !mounted) return;
    _busy = true;
    try {
      while (mounted && shareIntake.hasPending) {
        // The runtime is ready once the workspace identity exists.
        final base = ref.read(activeComposerBaseProvider);
        if (base == null || !_hasComposer(widget.path)) return;
        final fromPath = _sessionIdFromPath(widget.path);
        final draft = ref.read(draftSessionProvider);
        // The home composer is keyed with the prewarmed draft session as soon
        // as that settles; applying under a different key would target a
        // composer that is not mounted.
        if (fromPath == null && draft.isLoading) return;
        final payload = shareIntake.takeNext();
        if (payload == null) return;
        final key = ComposerKey(
            base.workspace, base.scope, fromPath ?? draft.valueOrNull);
        ShareApplyReport report;
        try {
          report = await applyShare(ref, key, payload, mounted: () => mounted);
        } catch (e) {
          // Keep the share, and keep the staged copies: it is retried on the
          // next drain trigger.
          debugPrint('[reev.share] apply failed: $e');
          shareIntake.restore(payload);
          return;
        }
        // Only now, with the content in Dart's hands, are the staged copies
        // dropped: clearing earlier would destroy a share that failed here.
        await shareIntake.releaseNative();
        if (!mounted) return;
        final reasons = <String>[
          for (final e in report.errors) _fileReason(e.name, e.code),
          for (final name in report.unreadable) _fileReason(name, null),
          if (report.tooLarge > 0) context.r.composerAttachmentTooLarge,
          if (report.overLimit > 0)
            context.r.chatAttachmentsMaxFiles(attachmentMaxCount),
        ];
        if (reasons.isNotEmpty) {
          ReevToaster.show(
            context,
            message: reasons.join('\n'),
            kind: ReevToastKind.warning,
          );
        }
      }
    } finally {
      _busy = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final base = ref.watch(activeComposerBaseProvider);
    final waiting =
        shareIntake.hasPending && base != null && _hasComposer(widget.path);
    // Only prewarm the draft session when a share actually needs its id.
    final draftSettled = !waiting ||
        _sessionIdFromPath(widget.path) != null ||
        !ref.watch(draftSessionProvider).isLoading;
    if (waiting && draftSettled) _scheduleDrain();
    return widget.child;
  }
}
