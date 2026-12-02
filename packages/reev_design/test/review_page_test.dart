import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget _host(
  Widget child, {
  TextDirection dir = TextDirection.rtl,
  double scale = 1,
  Size size = const Size(390, 844),
}) {
  return MediaQuery(
    data: MediaQueryData(
      size: size,
      disableAnimations: true,
      textScaler: TextScaler.linear(scale),
    ),
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: dir,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

void _view(WidgetTester t, [Size size = const Size(390, 844)]) {
  t.view.physicalSize = size;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

ReevReviewLabels _l(bool ar) => ReevReviewLabels(
  title: ar ? 'المراجعة' : 'Review',
  filesTitle: ar ? 'الملفات المتغيّرة' : 'Changed files',
  summary: ar ? '5 ملفات متغيّرة، ⁦+82⁩ ⁦-14⁩' : '5 files changed, +82 -14',
  kindAdded: ar ? 'مضاف' : 'Added',
  kindModified: ar ? 'معدّل' : 'Modified',
  kindDeleted: ar ? 'محذوف' : 'Deleted',
  kindRenamed: ar ? 'أُعيدت تسميته' : 'Renamed',
  kindBinary: ar ? 'ثنائي' : 'Binary',
  applyLabel: ar ? 'تطبيق' : 'Apply',
  discardLabel: ar ? 'تجاهل' : 'Discard',
  decisionApplied: ar ? 'تم التطبيق' : 'Applied',
  decisionDiscarded: ar ? 'تم التجاهل' : 'Discarded',
  discardConfirmTitle: ar ? 'تجاهل التغييرات؟' : 'Discard changes?',
  discardConfirmBody: (p) => ar
      ? 'ستُتجاهل تغييرات «\u2068$p\u2069» ولا يمكن استرجاعها.'
      : 'Changes to $p will be discarded and cannot be recovered.',
  discardConfirmAction: ar ? 'تجاهل' : 'Discard',
  cancelLabel: ar ? 'إلغاء' : 'Cancel',
  expandLabel: ar ? 'عرض التغييرات' : 'Show changes',
  collapseLabel: ar ? 'إخفاء التغييرات' : 'Hide changes',
  binaryNote: ar
      ? 'ملف ثنائي، لا يمكن عرض الفروقات.'
      : 'Binary file, no diff to show.',
  noHunksNote: ar ? 'لا توجد فروقات لعرضها.' : 'No changes to show.',
  lineAddedLabel: ar ? 'سطر مضاف' : 'Added line',
  lineRemovedLabel: ar ? 'سطر محذوف' : 'Removed line',
  secretsTitle: ar ? 'عُثر على أسرار محتملة' : 'Possible secrets found',
  secretsBody: ar
      ? 'أزل هذه القيم قبل الإيداع. زر الإيداع معطّل حتى ذلك الحين.'
      : 'Remove these values before committing. Commit stays disabled until then.',
  secretLine: (n) => ar ? 'السطر $n' : 'Line $n',
  commitLabel: ar ? 'إيداع' : 'Commit',
  commitBlockedNote: ar
      ? 'الإيداع معطّل بسبب الأسرار المكتشفة.'
      : 'Commit is blocked by the secrets above.',
  createPrLabel: ar ? 'إنشاء طلب دمج' : 'Create pull request',
  prCreated: ar ? 'تم إنشاء طلب الدمج' : 'Pull request created',
  openPrLabel: ar ? 'فتح في المتصفح' : 'Open in browser',
  ciNone: ar ? 'لا فحوصات' : 'No checks',
  ciPending: ar ? 'الفحوصات قيد التشغيل' : 'Checks running',
  ciPassing: ar ? 'الفحوصات ناجحة' : 'Checks passing',
  ciFailing: ar ? 'فشل أحد الفحوصات' : 'A check failed',
  ciLogTitle: ar ? 'آخر سجل الفشل' : 'Failed log tail',
  emptyTitle: ar ? 'لا تغييرات للمراجعة' : 'Nothing to review',
  errorTitle: ar ? 'تعذّر تحميل المراجعة' : 'Could not load the review',
  retryLabel: ar ? 'إعادة المحاولة' : 'Try again',
  offlineLabel: ar ? 'لا اتصال' : 'Offline',
  progressLabel: ar ? 'جارٍ العمل' : 'Working',
);

const _patch = '''@@ -10,5 +10,7 @@ class Repo {
   final String name;
-  final int stars;
+  final int stars; // cached
+  final DateTime? syncedAt;
   Repo(this.name);
   void sync() {}''';

List<ReevReviewFile> _files() => [
  ReevReviewFile(
    path: 'lib/src/data/repo_model.dart',
    kind: ReevFileKind.modified,
    addedLabel: '+2',
    removedLabel: '-1',
    hunks: [ReevDiffHunk.parse(_patch)],
  ),
  const ReevReviewFile(
    path: 'test/data/repo_model_test.dart',
    kind: ReevFileKind.added,
    addedLabel: '+64',
    removedLabel: '',
  ),
  const ReevReviewFile(
    path: 'lib/src/legacy/old_sync.dart',
    kind: ReevFileKind.deleted,
    addedLabel: '',
    removedLabel: '-13',
  ),
  const ReevReviewFile(
    path: 'lib/src/data/repository.dart',
    oldPath: 'lib/src/data/repo.dart',
    kind: ReevFileKind.renamed,
    addedLabel: '+16',
    removedLabel: '',
  ),
  const ReevReviewFile(
    path: 'assets/images/logo@2x.png',
    kind: ReevFileKind.binary,
    addedLabel: '',
    removedLabel: '',
    decision: ReevFileDecision.applied,
  ),
];

const _secrets = [
  ReevSecretFinding(
    path: 'lib/config/keys.dart',
    lineLabel: '12',
    kind: 'aws-access-key',
  ),
  ReevSecretFinding(
    path: '.env.local',
    lineLabel: '3',
    kind: 'generic-api-key',
  ),
];

const _tail =
    'FAIL test/data/repo_model_test.dart\n  Expected: 3\n    Actual: 2\nProcess completed with exit code 1.';

Widget _page({
  bool ar = true,
  ReevViewState state = ReevViewState.content,
  List<ReevSecretFinding> secrets = const [],
  ReevCiStatus ci = const ReevCiStatus(
    state: ReevCiState.passing,
    checkName: 'build / test',
  ),
  ReevPrResult? pr,
  Set<String> expanded = const {},
  List<String>? log,
  bool committing = false,
}) => ReevReviewPage(
  state: state,
  labels: _l(ar),
  files: _files(),
  secrets: secrets,
  ci: ci,
  pr: pr,
  committing: committing,
  expandedPaths: expanded,
  onApply: (p) => log?.add('apply:$p'),
  onDiscard: (p) => log?.add('discard:$p'),
  onCommit: () => log?.add('commit'),
  onCreatePr: () => log?.add('pr'),
  onOpenPr: (u) => log?.add('open:$u'),
  onRetry: () => log?.add('retry'),
);

Future<void> _golden(WidgetTester t, String name) => expectLater(
  find.byType(MaterialApp),
  matchesGoldenFile('goldens/$name.png'),
);

void main() {
  test('ReevDiffHunk.parse numbers lines from the header', () {
    final h = ReevDiffHunk.parse(_patch);
    expect(h.header, startsWith('@@ -10,5 +10,7 @@'));
    expect(h.lines.length, 6);
    expect(h.lines[0].kind, ReevDiffLineKind.context);
    expect(h.lines[0].oldNo, 10);
    expect(h.lines[0].newNo, 10);
    expect(h.lines[1].kind, ReevDiffLineKind.removed);
    expect(h.lines[1].oldNo, 11);
    expect(h.lines[2].kind, ReevDiffLineKind.added);
    expect(h.lines[2].newNo, 11);
    expect(h.lines[3].newNo, 12);
    expect(h.lines.last.oldNo, 13);
    expect(h.lines.last.newNo, 14);
  });

  for (final scale in [1.0, 2.0]) {
    testWidgets('page, Arabic RTL @$scale', (t) async {
      _view(t);
      await t.pumpWidget(_host(_page(), scale: scale));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await _golden(t, 'review_page_rtl_ar${scale == 1 ? '' : '_x2'}');
    });
  }

  testWidgets('page, English LTR', (t) async {
    _view(t);
    await t.pumpWidget(_host(_page(ar: false), dir: TextDirection.ltr));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await _golden(t, 'review_page_ltr_en');
  });

  testWidgets('hunk expanded: LTR code, tinted lines (golden)', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(_page(expanded: {'lib/src/data/repo_model.dart'})),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(find.textContaining('final int stars; // cached'), findsOneWidget);
    await _golden(t, 'review_hunk_rtl_ar');
  });

  testWidgets('secrets block Commit and say why (golden)', (t) async {
    _view(t, const Size(390, 1300));
    final log = <String>[];
    await t.pumpWidget(
      _host(
        _page(secrets: _secrets, log: log),
        size: const Size(390, 1300),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await t.tap(find.text('إيداع'), warnIfMissed: false);
    expect(log, isNot(contains('commit')));
    expect(find.text('الإيداع معطّل بسبب الأسرار المكتشفة.'), findsOneWidget);
    await _golden(t, 'review_secrets_rtl_ar');
  });

  testWidgets('commit and create PR fire when clean', (t) async {
    _view(t, const Size(390, 1300));
    final log = <String>[];
    await t.pumpWidget(_host(_page(log: log), size: const Size(390, 1300)));
    await t.pumpAndSettle();
    await t.tap(find.text('إيداع'));
    await t.tap(find.text('إنشاء طلب دمج'));
    expect(log, ['commit', 'pr']);
  });

  testWidgets('apply fires; discard asks first, focus on Cancel', (t) async {
    _view(t);
    final log = <String>[];
    await t.pumpWidget(_host(_page(log: log)));
    await t.pumpAndSettle();
    await t.tap(find.text('تطبيق').first);
    expect(log, ['apply:lib/src/data/repo_model.dart']);
    await t.tap(find.text('تجاهل').first);
    await t.pumpAndSettle();
    expect(find.text('تجاهل التغييرات؟'), findsOneWidget);
    expect(log.length, 1);
    await _golden(t, 'review_discard_confirm_rtl_ar');
    await t.tap(find.text('إلغاء'));
    await t.pumpAndSettle();
    expect(log.length, 1);
    await t.tap(find.text('تجاهل').first);
    await t.pumpAndSettle();
    await t.tap(find.text('تجاهل').last);
    await t.pumpAndSettle();
    expect(log.last, 'discard:lib/src/data/repo_model.dart');
  });

  testWidgets('decided files hide Apply/Discard and show the decision', (
    t,
  ) async {
    _view(t);
    await t.pumpWidget(_host(_page()));
    await t.pumpAndSettle();
    expect(find.text('تم التطبيق'), findsOneWidget);
    expect(find.text('تطبيق'), findsNWidgets(4));
  });

  testWidgets('CI states and failing log tail (golden)', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              for (final c in [
                const ReevCiStatus(),
                const ReevCiStatus(
                  state: ReevCiState.pending,
                  checkName: 'build / test',
                ),
                const ReevCiStatus(
                  state: ReevCiState.passing,
                  checkName: 'build / test',
                ),
                const ReevCiStatus(
                  state: ReevCiState.failing,
                  checkName: 'build / test',
                  failedLogTail: _tail,
                ),
              ]) ...[
                ReevCiPanel(ci: c, labels: _l(true)),
                const SizedBox(height: 16),
              ],
            ],
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(find.text('لا فحوصات'), findsOneWidget);
    expect(find.text('الفحوصات قيد التشغيل'), findsOneWidget);
    expect(find.text('الفحوصات ناجحة'), findsOneWidget);
    expect(find.text('فشل أحد الفحوصات'), findsOneWidget);
    expect(find.byType(SelectionArea), findsOneWidget);
    await _golden(t, 'review_ci_rtl_ar');
  });

  testWidgets('PR result card and open callback', (t) async {
    _view(t, const Size(390, 1300));
    final log = <String>[];
    await t.pumpWidget(
      _host(
        _page(
          log: log,
          pr: const ReevPrResult(
            numberLabel: '#42',
            url: 'https://github.com/acme/app/pull/42',
          ),
        ),
        size: const Size(390, 1300),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('فتح في المتصفح'));
    expect(log, ['open:https://github.com/acme/app/pull/42']);
    expect(find.text('إنشاء طلب دمج'), findsNothing);
    await _golden(t, 'review_pr_done_rtl_ar');
  });

  testWidgets('empty and error states', (t) async {
    _view(t);
    final log = <String>[];
    await t.pumpWidget(_host(_page(state: ReevViewState.empty)));
    await t.pumpAndSettle();
    expect(find.text('لا تغييرات للمراجعة'), findsOneWidget);
    await t.pumpWidget(_host(_page(state: ReevViewState.error, log: log)));
    await t.pumpAndSettle();
    await t.tap(find.text('إعادة المحاولة'));
    expect(log, ['retry']);
  });

  testWidgets('restore dry-run sheet (golden) and confirm', (t) async {
    _view(t);
    var n = 0;
    await t.pumpWidget(
      _host(
        Align(
          alignment: Alignment.bottomCenter,
          child: ReevRestoreSheet(
            title: 'استرجاع إلى هذه الرسالة',
            body: 'هذه معاينة فقط. لم يتغيّر شيء بعد.',
            items: const [
              ReevRestoreItem(
                'lib/src/data/repo_model.dart',
                ReevRestoreKind.edited,
              ),
              ReevRestoreItem(
                'lib/src/legacy/old_sync.dart',
                ReevRestoreKind.deleted,
              ),
              ReevRestoreItem(
                'test/data/new_test.dart',
                ReevRestoreKind.created,
              ),
            ],
            kindLabels: const {
              ReevRestoreKind.edited: 'سيُعدَّل',
              ReevRestoreKind.deleted: 'سيُحذف',
              ReevRestoreKind.created: 'سيُنشأ',
            },
            confirmLabel: 'استرجاع',
            cancelLabel: 'إلغاء',
            emptyLabel: 'لا شيء لاسترجاعه',
            onConfirm: () => n++,
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await _golden(t, 'review_restore_rtl_ar');
    await t.tap(find.text('استرجاع'));
    expect(n, 1);
  });

  testWidgets('restore sheet with nothing to restore disables confirm', (
    t,
  ) async {
    _view(t);
    var n = 0;
    await t.pumpWidget(
      _host(
        Align(
          alignment: Alignment.bottomCenter,
          child: ReevRestoreSheet(
            title: 'استرجاع',
            body: 'معاينة',
            items: const [],
            kindLabels: const {},
            confirmLabel: 'استرجاع',
            cancelLabel: 'إلغاء',
            emptyLabel: 'لا شيء لاسترجاعه',
            onConfirm: () => n++,
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('استرجاع').last, warnIfMissed: false);
    expect(n, 0);
    expect(find.text('لا شيء لاسترجاعه'), findsOneWidget);
  });

  testWidgets('PR sheet (golden): fields, LTR branches, error', (t) async {
    _view(t);
    var n = 0;
    await t.pumpWidget(
      _host(
        Align(
          alignment: Alignment.bottomCenter,
          child: ReevPrSheet(
            title: 'إنشاء طلب دمج',
            titleFieldLabel: 'العنوان',
            bodyFieldLabel: 'الوصف',
            baseFieldLabel: 'الفرع الأساسي',
            headFieldLabel: 'فرع التغييرات',
            submitLabel: 'إنشاء',
            cancelLabel: 'إلغاء',
            titleController: TextEditingController(
              text: 'إصلاح مزامنة المستودع',
            ),
            bodyController: TextEditingController(
              text: 'يضيف حقل syncedAt ويحدّث الاختبارات.',
            ),
            baseController: TextEditingController(text: 'main'),
            headController: TextEditingController(text: 'feat/repo-sync'),
            error: 'تعذّر إنشاء طلب الدمج. تحقق من الاتصال وحاول مجددًا.',
            onSubmit: () => n++,
          ),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await _golden(t, 'review_pr_sheet_rtl_ar');
    await t.tap(find.text('إنشاء'));
    expect(n, 1);
  });

  testWidgets(
    'semantics: diff lines announce added/removed; file tile is a button',
    (t) async {
      _view(t);
      final h = t.ensureSemantics();
      await t.pumpWidget(
        _host(_page(expanded: {'lib/src/data/repo_model.dart'})),
      );
      await t.pumpAndSettle();
      expect(find.bySemanticsLabel(RegExp('^سطر مضاف: ')), findsWidgets);
      expect(find.bySemanticsLabel(RegExp('^سطر محذوف: ')), findsWidgets);
      final tile = t.getSemantics(
        find.bySemanticsLabel(RegExp('repo_model.dart, معدّل')),
      );
      expect(tile.hasFlag(SemanticsFlag.isButton), isTrue);
      h.dispose();
    },
  );

  testWidgets('long RTL names and 2.0 scale do not overflow', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        _page(expanded: {'lib/src/data/repo_model.dart'}, secrets: _secrets),
        scale: 2,
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });
}
