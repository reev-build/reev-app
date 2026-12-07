import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'screen_scaffold.dart';
import 'screen_strings.dart';

/// Live subagent tree. The shell implements [watch] over the run stream.
abstract class SubagentSource {
  /// Emits the full tree on every change (roots with nested children).
  Stream<List<ReevSubagent>> watch();
  Future<void> cancel(String id);
}

/// Controllable in-memory source for tests and fixtures.
class MockSubagentSource implements SubagentSource {
  MockSubagentSource({List<ReevSubagent>? initial, this.fail = false})
      : _last = initial;
  final bool fail;
  final _ctl = StreamController<List<ReevSubagent>>.broadcast();
  List<ReevSubagent>? _last;
  final cancelled = <String>[];

  void emit(List<ReevSubagent> roots) {
    _last = roots;
    _ctl.add(roots);
  }

  @override
  Stream<List<ReevSubagent>> watch() async* {
    if (fail) throw StateError('offline');
    if (_last != null) yield _last!;
    yield* _ctl.stream;
  }

  @override
  Future<void> cancel(String id) async => cancelled.add(id);

  static List<ReevSubagent> sampleAr() => const [
        ReevSubagent(
          id: 'a',
          name: 'استكشاف وحدة المصادقة',
          detail: 'قراءة lib/auth (12 ملفا)',
          status: ReevSubagentStatus.running,
          children: [
            ReevSubagent(
                id: 'a1',
                name: 'البحث عن استخدامات الرمز',
                detail: '7 نتائج',
                status: ReevSubagentStatus.done),
            ReevSubagent(
                id: 'a2',
                name:
                    'مراجعة مسار تحديث الرمز مقابل المواصفة لحالات الجلسات المنتهية',
                detail: 'تشغيل grep',
                status: ReevSubagentStatus.running),
          ],
        ),
        ReevSubagent(
            id: 'b',
            name: 'كتابة اختبارات الانحدار',
            detail: 'بانتظار وكيل الاستكشاف',
            status: ReevSubagentStatus.queued),
        ReevSubagent(
            id: 'c',
            name: 'فحص جودة الكود',
            detail: '3 أخطاء',
            status: ReevSubagentStatus.failed),
      ];

  static List<ReevSubagent> sample() => const [
        ReevSubagent(
          id: 'a',
          name: 'Explore the auth module',
          detail: 'Reading lib/auth (12 files)',
          status: ReevSubagentStatus.running,
          children: [
            ReevSubagent(
                id: 'a1',
                name: 'Search for token usages',
                detail: '7 matches',
                status: ReevSubagentStatus.done),
            ReevSubagent(
                id: 'a2',
                name:
                    'Check the refresh flow against the spec for expired sessions',
                detail: 'Running grep',
                status: ReevSubagentStatus.running),
          ],
        ),
        ReevSubagent(
            id: 'b',
            name: 'Write regression tests',
            detail: 'Waiting for the explore agent',
            status: ReevSubagentStatus.queued),
        ReevSubagent(
            id: 'c',
            name: 'Lint the project',
            detail: '3 errors',
            status: ReevSubagentStatus.failed),
      ];
}

int _count(List<ReevSubagent> l, ReevSubagentStatus s) =>
    l.fold(0, (a, n) => a + (n.status == s ? 1 : 0) + _count(n.children, s));

/// Subagent progress tree page: summary line, tree (kit) with stop buttons.
class SubagentsScreen extends StatefulWidget {
  const SubagentsScreen({super.key, required this.source});
  final SubagentSource source;
  @override
  State<SubagentsScreen> createState() => _SubagentsScreenState();
}

class _SubagentsScreenState extends State<SubagentsScreen> {
  StreamSubscription<List<ReevSubagent>>? _sub;
  ReevViewState _state = ReevViewState.loading;
  List<ReevSubagent> _roots = const [];

  @override
  void initState() {
    super.initState();
    _listen();
  }

  void _listen() {
    _sub?.cancel();
    setState(() => _state = ReevViewState.loading);
    _sub = widget.source.watch().listen((r) {
      if (!mounted) return;
      setState(() {
        _roots = r;
        _state = r.isEmpty ? ReevViewState.empty : ReevViewState.content;
      });
    }, onError: (_) {
      if (mounted) setState(() => _state = ReevViewState.error);
    });
  }

  @override
  void dispose() {
    _sub?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final s = ScreenStrings.of(context);
    final c = context.colors;
    final running = _count(_roots, ReevSubagentStatus.running);
    final done = _count(_roots, ReevSubagentStatus.done);
    final failed = _count(_roots, ReevSubagentStatus.failed);
    return ScreenScaffold(
      title: s.t('subTitle'),
      backLabel: s.t('back'),
      body: Column(children: [
        if (_state == ReevViewState.content)
          Semantics(
            liveRegion: true,
            child: Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(
                  ReevSpacing.s4, 0, ReevSpacing.s4, ReevSpacing.s1),
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: Text(
                    s.t('subSummary',
                        {'running': running, 'done': done, 'failed': failed}),
                    key: const Key('sub-summary'),
                    style: context.typography.xs
                        .copyWith(color: c.foregroundSubtle)),
              ),
            ),
          ),
        Expanded(
          child: ReevStateView(
            state: _state,
            loading: const ReevSkeletonRows(count: 4),
            empty: ReevEmptyState(
              icon: Icons.account_tree_outlined,
              illustration: const ReevPanda(breathing: true),
              title: s.t('subEmpty'),
            ),
            error: ReevErrorState(
                title: s.t('subError'),
                retryLabel: s.t('retry'),
                onRetry: _listen),
            content: ReevSubagentTree(
              scrollable: true,
              padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
              roots: _roots,
              onCancel: widget.source.cancel,
              cancelLabel: s.t('subCancel'),
              statusLabels: s.subStatus,
            ),
          ),
        ),
      ]),
    );
  }
}
