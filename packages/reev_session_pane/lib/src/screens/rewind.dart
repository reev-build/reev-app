import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'screen_scaffold.dart';
import 'screen_strings.dart';

/// The four rewind choices (restore code+conversation, conversation only,
/// code only, summarize from here).
enum RewindAction { restoreAll, conversationOnly, codeOnly, summarizeFromHere }

extension RewindActionInfo on RewindAction {
  /// Whether the action touches files (and so needs a dry run).
  bool get touchesCode =>
      this == RewindAction.restoreAll || this == RewindAction.codeOnly;
}

enum ConflictResolution { keepBoth, overwriteLocal }

class RewindTurnInfo {
  const RewindTurnInfo(
      {required this.id,
      required this.title,
      required this.time,
      this.status = ReevTurnStatus.done});
  final String id;
  final String title;
  final DateTime time;
  final ReevTurnStatus status;
}

class RewindFileChange {
  const RewindFileChange(this.path, this.change,
      {this.added = 0, this.removed = 0});
  final String path;
  final ReevRestoreChange change;
  final int added;
  final int removed;
}

/// Result of a dry run: nothing is written until [RewindSource.apply].
class RewindPlan {
  const RewindPlan({this.files = const [], this.conflicts = const []});
  final List<RewindFileChange> files;

  /// Paths changed locally after the target turn (would be overwritten).
  final List<String> conflicts;
}

/// Data and commands behind the rewind UI. The shell implements this over
/// the checkpoint store; [MockRewindSource] is the in-memory version.
abstract class RewindSource {
  Future<List<RewindTurnInfo>> turns();
  Future<RewindPlan> dryRun(String turnId, RewindAction action);

  /// [paths] = files the user left selected; [resolution] answers conflicts.
  Future<void> apply(String turnId, RewindAction action,
      {Set<String> paths = const {}, ConflictResolution? resolution});
}

class MockRewindSource implements RewindSource {
  MockRewindSource(
      {this.fail = false,
      this.empty = false,
      this.withConflict = true,
      this.ar = false,
      DateTime? now})
      : now = now ?? DateTime(2026, 12, 2, 10, 30);
  final bool fail;
  final bool empty;
  final bool withConflict;
  final bool ar;
  final DateTime now;
  final applied = <String>[];

  @override
  Future<List<RewindTurnInfo>> turns() async {
    if (fail) throw StateError('offline');
    if (empty) return const [];
    if (ar) {
      return [
        RewindTurnInfo(
            id: 't1',
            title: 'إصلاح مشكلة تسجيل الدخول على أندرويد',
            time: now.subtract(const Duration(hours: 2))),
        RewindTurnInfo(
            id: 't2',
            title:
                'إضافة تخزين رمز التحديث مع اختبار انحدار يغطي حالة انتهاء الصلاحية بالكامل',
            time: now.subtract(const Duration(hours: 1))),
        RewindTurnInfo(
            id: 't3',
            title: 'تشغيل جميع الاختبارات',
            time: now.subtract(const Duration(minutes: 20)),
            status: ReevTurnStatus.failed),
        RewindTurnInfo(
            id: 't4',
            title: 'تحسين رسالة الخطأ',
            time: now.subtract(const Duration(minutes: 2)),
            status: ReevTurnStatus.current),
      ];
    }
    return [
      RewindTurnInfo(
          id: 't1',
          title: 'Fix the login bug on Android',
          time: now.subtract(const Duration(hours: 2))),
      RewindTurnInfo(
          id: 't2',
          title:
              'Add refresh token storage and a regression test that covers the expired case',
          time: now.subtract(const Duration(hours: 1))),
      RewindTurnInfo(
          id: 't3',
          title: 'Run the whole test suite',
          time: now.subtract(const Duration(minutes: 20)),
          status: ReevTurnStatus.failed),
      RewindTurnInfo(
          id: 't4',
          title: 'Polish the error message',
          time: now.subtract(const Duration(minutes: 2)),
          status: ReevTurnStatus.current),
    ];
  }

  @override
  Future<RewindPlan> dryRun(String turnId, RewindAction action) async =>
      RewindPlan(
        files: const [
          RewindFileChange(
              'lib/auth/token_store.dart', ReevRestoreChange.modified,
              added: 12, removed: 40),
          RewindFileChange(
              'test/token_store_test.dart', ReevRestoreChange.deleted,
              removed: 58),
          RewindFileChange('lib/auth/refresh.dart', ReevRestoreChange.added,
              added: 21),
        ],
        conflicts:
            withConflict ? const ['lib/auth/token_store.dart'] : const [],
      );

  @override
  Future<void> apply(String turnId, RewindAction action,
      {Set<String> paths = const {}, ConflictResolution? resolution}) async {
    applied.add('$turnId:${action.name}:${paths.length}:${resolution?.name}');
  }
}

String _actTitle(ScreenStrings s, RewindAction a) => s.t(switch (a) {
      RewindAction.restoreAll => 'actRestoreAll',
      RewindAction.conversationOnly => 'actConversation',
      RewindAction.codeOnly => 'actCode',
      RewindAction.summarizeFromHere => 'actSummarize',
    });
String _actHint(ScreenStrings s, RewindAction a) => s.t(switch (a) {
      RewindAction.restoreAll => 'actRestoreAllHint',
      RewindAction.conversationOnly => 'actConversationHint',
      RewindAction.codeOnly => 'actCodeHint',
      RewindAction.summarizeFromHere => 'actSummarizeHint',
    });
IconData _actIcon(RewindAction a) => switch (a) {
      RewindAction.restoreAll => Icons.history,
      RewindAction.conversationOnly => Icons.chat_bubble_outline,
      RewindAction.codeOnly => Icons.code,
      RewindAction.summarizeFromHere => Icons.short_text,
    };

/// Opens the rewind sheet for [turn]. Resolves once it closes.
Future<void> showRewindSheet(BuildContext context,
    {required RewindSource source, required RewindTurnInfo turn}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    showDragHandle: true,
    backgroundColor: context.colors.background,
    builder: (_) => RewindSheet(source: source, turn: turn),
  );
}

/// Bottom sheet: 4 action tiles (each at least 44 high), then the dry-run
/// list and conflict card for actions that touch code. Nothing is committed
/// until the confirm button; Overwrite is always destructive-styled.
class RewindSheet extends StatefulWidget {
  const RewindSheet({super.key, required this.source, required this.turn});
  final RewindSource source;
  final RewindTurnInfo turn;
  @override
  State<RewindSheet> createState() => _RewindSheetState();
}

class _RewindSheetState extends State<RewindSheet> {
  RewindAction _action = RewindAction.restoreAll;
  RewindPlan? _plan;
  bool _loading = false;
  bool _failed = false;
  bool _busy = false;
  final _off = <String>{};
  ConflictResolution? _resolution;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    if (!_action.touchesCode) {
      setState(() {
        _plan = null;
        _loading = false;
        _failed = false;
      });
      return;
    }
    final a = _action;
    setState(() {
      _loading = true;
      _failed = false;
      _plan = null;
      _resolution = null;
      _off.clear();
    });
    try {
      final p = await widget.source.dryRun(widget.turn.id, a);
      if (!mounted || a != _action) return;
      setState(() {
        _plan = p;
        _loading = false;
      });
    } catch (_) {
      if (!mounted || a != _action) return;
      setState(() {
        _loading = false;
        _failed = true;
      });
    }
  }

  bool get _needsChoice =>
      (_plan?.conflicts.isNotEmpty ?? false) && _resolution == null;
  bool get _canConfirm => !_busy && !_loading && !_failed && !_needsChoice;

  Future<void> _confirm() async {
    setState(() => _busy = true);
    final paths = {
      for (final f in _plan?.files ?? const <RewindFileChange>[])
        if (!_off.contains(f.path)) f.path
    };
    await widget.source
        .apply(widget.turn.id, _action, paths: paths, resolution: _resolution);
    ReevHaptics.fire(ReevHapticKind.medium);
    if (mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final c = context.colors;
    final ty = context.typography;
    final plan = _plan;
    final files = plan?.files ?? const <RewindFileChange>[];
    return SingleChildScrollView(
      padding: EdgeInsetsDirectional.only(
          start: ReevSpacing.s4,
          end: ReevSpacing.s4,
          bottom: MediaQuery.viewInsetsOf(context).bottom + ReevSpacing.s4),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Semantics(
            header: true,
            child: Text(s.t('rewindHere'),
                style: ty.lg.copyWith(color: c.foreground))),
        const SizedBox(height: ReevSpacing.s1),
        Text(widget.turn.title,
            key: const Key('rewind-turn-title'),
            style: ty.base.copyWith(color: c.foregroundSubtle)),
        const SizedBox(height: ReevSpacing.s3),
        for (final a in RewindAction.values)
          _ActionTile(
            key: Key('rewind-${a.name}'),
            icon: _actIcon(a),
            title: _actTitle(s, a),
            hint: _actHint(s, a),
            selected: a == _action,
            onTap: () {
              if (a == _action) return;
              ReevHaptics.fire(ReevHapticKind.selection);
              setState(() => _action = a);
              _load();
            },
          ),
        if (_action.touchesCode) ...[
          const SizedBox(height: ReevSpacing.s4),
          ScreenSectionTitle(s.t('dryRun')),
          if (_loading)
            Semantics(
                liveRegion: true,
                label: s.t('dryRunLoading'),
                child: const ReevSkeletonRows(count: 3))
          else if (_failed)
            ReevErrorState(
                title: s.t('rewindError'),
                retryLabel: s.t('retry'),
                onRetry: _load)
          else ...[
            if (plan!.conflicts.isNotEmpty) ...[
              ReevRewindConflict(
                key: const Key('rewind-conflict'),
                paths: plan.conflicts,
                title: s.t('conflictTitle'),
                keepLabel: s.t('keepBoth'),
                overwriteLabel: s.t('overwriteLocal'),
                onKeep: () =>
                    setState(() => _resolution = ConflictResolution.keepBoth),
                onOverwrite: () => setState(
                    () => _resolution = ConflictResolution.overwriteLocal),
              ),
              if (_resolution != null)
                Padding(
                  padding:
                      const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
                  child: Text(
                      _resolution == ConflictResolution.keepBoth
                          ? s.t('keepBoth')
                          : s.t('overwriteLocal'),
                      key: const Key('rewind-resolution'),
                      style: ty.xs.copyWith(color: c.foregroundSubtle)),
                ),
              const SizedBox(height: ReevSpacing.s3),
            ],
            if (files.isEmpty)
              Text(s.t('dryRunNone'),
                  style: ty.base.copyWith(color: c.foregroundSubtle))
            else ...[
              ReevRestoreDryRunList(
                changeLabels: s.changeLabels,
                files: [
                  for (final f in files)
                    ReevRestoreFile(
                      path: f.path,
                      change: f.change,
                      linesLabel: '+${f.added} -${f.removed}',
                      selected: !_off.contains(f.path),
                    ),
                ],
                onToggle: (i) => setState(() {
                  final p = files[i].path;
                  _off.contains(p) ? _off.remove(p) : _off.add(p);
                }),
              ),
              Padding(
                padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
                child: Text(
                    s.t('filesSelected', {
                      'n': files.length - _off.length,
                      'total': files.length
                    }),
                    style: ty.xs.copyWith(color: c.foregroundSubtle)),
              ),
            ],
          ],
        ],
        if (_needsChoice)
          Padding(
            padding: const EdgeInsetsDirectional.only(top: ReevSpacing.s2),
            child: Text(s.t('chooseConflict'),
                style: ty.xs.copyWith(color: c.foregroundSubtle)),
          ),
        const SizedBox(height: ReevSpacing.s4),
        Row(children: [
          Expanded(
              child: ReevButton(
                  key: const Key('rewind-cancel'),
                  label: s.t('cancel'),
                  variant: ReevButtonVariant.ghost,
                  onPressed: () => Navigator.pop(context))),
          const SizedBox(width: ReevSpacing.s2),
          Expanded(
            child: ReevButton(
              key: const Key('rewind-confirm'),
              label: _action == RewindAction.summarizeFromHere
                  ? s.t('confirmSummarize')
                  : s.t('confirmRewind'),
              variant: _action.touchesCode
                  ? ReevButtonVariant.destructive
                  : ReevButtonVariant.primary,
              onPressed: _canConfirm ? _confirm : null,
            ),
          ),
        ]),
      ]),
    );
  }
}

class _ActionTile extends StatelessWidget {
  const _ActionTile(
      {super.key,
      required this.icon,
      required this.title,
      required this.hint,
      required this.selected,
      required this.onTap});
  final IconData icon;
  final String title;
  final String hint;
  final bool selected;
  final VoidCallback onTap;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    final ty = context.typography;
    return Padding(
      padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
      child: Semantics(
        button: true,
        selected: selected,
        inMutuallyExclusiveGroup: true,
        label: '$title. $hint',
        excludeSemantics: true,
        onTap: onTap,
        child: Material(
          color: selected ? c.selected : c.input,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(16),
            side: BorderSide(
                color: selected ? c.primary : c.border,
                width: selected ? 1.5 : 1),
          ),
          child: InkWell(
            borderRadius: BorderRadius.circular(16),
            onTap: onTap,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 56),
              child: Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                    horizontal: ReevSpacing.s3, vertical: ReevSpacing.s2),
                child: Row(children: [
                  Icon(icon,
                      size: 20,
                      color: selected ? c.primary : c.foregroundSubtle),
                  const SizedBox(width: ReevSpacing.s3),
                  Expanded(
                    child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(title,
                              style: ty.base.copyWith(color: c.foreground)),
                          Text(hint,
                              style: ty.xs.copyWith(color: c.foregroundSubtle)),
                        ]),
                  ),
                  if (selected) Icon(Icons.check, size: 18, color: c.primary),
                ]),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Wraps a transcript message: a horizontal swipe toward the end edge opens
/// the rewind sheet. A custom semantics action gives screen reader users
/// the same entry (drag gestures are not reachable by assistive tech).
class SwipeToRewind extends StatefulWidget {
  const SwipeToRewind(
      {super.key,
      required this.child,
      required this.onRewind,
      this.threshold = 72});
  final Widget child;
  final VoidCallback onRewind;
  final double threshold;
  @override
  State<SwipeToRewind> createState() => _SwipeToRewindState();
}

class _SwipeToRewindState extends State<SwipeToRewind> {
  double _dx = 0;
  bool _armed = false;

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final c = context.colors;
    // Movement toward the end edge: right in LTR, left in RTL.
    final sign = rtl ? -1.0 : 1.0;
    final reduce = context.motion.reduceMotion;
    return Semantics(
      customSemanticsActions: {
        CustomSemanticsAction(label: s.t('rewindHere')): widget.onRewind
      },
      child: GestureDetector(
        key: const Key('swipe-rewind'),
        behavior: HitTestBehavior.translucent,
        onHorizontalDragUpdate: (d) {
          final next =
              (_dx + d.delta.dx * sign).clamp(0.0, widget.threshold * 1.4);
          final armed = next >= widget.threshold;
          if (armed && !_armed) ReevHaptics.fire(ReevHapticKind.light);
          setState(() {
            _dx = next;
            _armed = armed;
          });
        },
        onHorizontalDragEnd: (_) {
          final fire = _armed;
          setState(() {
            _dx = 0;
            _armed = false;
          });
          if (fire) widget.onRewind();
        },
        onHorizontalDragCancel: () => setState(() {
          _dx = 0;
          _armed = false;
        }),
        child: Stack(alignment: AlignmentDirectional.centerStart, children: [
          PositionedDirectional(
            start: ReevSpacing.s4,
            child: IgnorePointer(
              child: Opacity(
                opacity: (_dx / widget.threshold).clamp(0.0, 1.0),
                child: Icon(Icons.history,
                    size: 22, color: _armed ? c.accent : c.foregroundSubtle),
              ),
            ),
          ),
          AnimatedContainer(
            duration:
                reduce ? Duration.zero : const Duration(milliseconds: 120),
            transform: Matrix4.translationValues(_dx * sign, 0, 0),
            child: widget.child,
          ),
        ]),
      ),
    );
  }
}

/// Rewind page: turn timeline (kit) plus the sheet on selection.
class RewindScreen extends StatefulWidget {
  const RewindScreen({super.key, required this.source, DateTime? now})
      : _now = now;
  final RewindSource source;
  final DateTime? _now;
  @override
  State<RewindScreen> createState() => _RewindScreenState();
}

class _RewindScreenState extends State<RewindScreen> {
  ReevViewState _state = ReevViewState.loading;
  List<RewindTurnInfo> _turns = const [];

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() => _state = ReevViewState.loading);
    try {
      final t = await widget.source.turns();
      if (!mounted) return;
      setState(() {
        _turns = t;
        _state = t.isEmpty ? ReevViewState.empty : ReevViewState.content;
      });
    } catch (_) {
      if (mounted) setState(() => _state = ReevViewState.error);
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final now = widget._now ?? DateTime.now();
    String status(ReevTurnStatus st) => s.t(switch (st) {
          ReevTurnStatus.done => 'turnDone',
          ReevTurnStatus.current => 'turnCurrent',
          ReevTurnStatus.upcoming => 'turnUpcoming',
          ReevTurnStatus.failed => 'turnFailed',
        });
    return ScreenScaffold(
      title: s.t('rewindTitle'),
      backLabel: s.t('back'),
      body: ReevRewindView(
        state: _state,
        retryLabel: s.t('retry'),
        offlineLabel: s.t('offline'),
        changeLabels: s.changeLabels,
        conflictTitle: s.t('conflictTitle'),
        keepLabel: s.t('keepBoth'),
        overwriteLabel: s.t('overwriteLocal'),
        turns: [
          for (final t in _turns)
            ReevTurn(
                title: t.title,
                timeLabel: s.when(now, t.time),
                status: t.status,
                statusLabel: status(t.status)),
        ],
        emptyTitle: s.t('rewindEmpty'),
        errorTitle: s.t('rewindError'),
        onRetry: _load,
        onSelectTurn: (i) =>
            showRewindSheet(context, source: widget.source, turn: _turns[i]),
      ),
    );
  }
}
