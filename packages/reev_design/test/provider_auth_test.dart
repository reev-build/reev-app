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

const _ar = ReevSignInLabels(
  startTitle: 'تسجيل الدخول بحساب \u2068ChatGPT\u2069',
  startBody:
      'استخدم اشتراكك الحالي بدل مفتاح API. سيفتح المتصفح لإتمام الدخول.',
  startAction: 'تسجيل الدخول بحساب \u2068ChatGPT\u2069',
  startingTitle: 'جارٍ تجهيز تسجيل الدخول',
  waitingTitle: 'بانتظار مصادقة \u2068ChatGPT\u2069...',
  waitingBody: 'أكمل الدخول في المتصفح، وسيعود التطبيق تلقائيًا.',
  loopbackCaption: 'ينتظر التطبيق الرد على العنوان',
  openAgain: 'فتح المتصفح مرة أخرى',
  copyLink: 'نسخ الرابط',
  linkCopied: 'تم النسخ',
  pasteToggle: 'لم يعد المتصفح؟ الصق رابط إعادة التوجيه',
  pasteTitle: 'رابط إعادة التوجيه',
  pasteBody: 'انسخ العنوان الكامل من شريط المتصفح بعد تسجيل الدخول والصقه هنا.',
  pasteHint: 'http://127.0.0.1:1455/auth/callback?code=...',
  pasteSubmit: 'إتمام تسجيل الدخول',
  completingTitle: 'جارٍ إتمام تسجيل الدخول',
  successTitle: 'تم تسجيل الدخول',
  successBody: 'تم ربط الحساب',
  doneAction: 'تم',
  errorTitle: 'تعذّر تسجيل الدخول',
  errorDetailsLabel: 'التفاصيل التقنية',
  retryAction: 'إعادة المحاولة',
  cancelAction: 'إلغاء',
  progressLabel: 'جارٍ الانتظار',
);
const _en = ReevSignInLabels(
  startTitle: 'Sign in with ChatGPT',
  startBody:
      'Use your existing plan instead of an API key. Your browser opens to finish.',
  startAction: 'Sign in with ChatGPT',
  startingTitle: 'Preparing sign-in',
  waitingTitle: 'Waiting for ChatGPT authentication...',
  waitingBody:
      'Finish signing in in your browser. The app continues on its own.',
  loopbackCaption: 'Listening for the browser on',
  openAgain: 'Open browser again',
  copyLink: 'Copy link',
  linkCopied: 'Copied',
  pasteToggle: 'Browser did not return? Paste the redirect URL',
  pasteTitle: 'Redirect URL',
  pasteBody:
      'Copy the full address from the browser bar after signing in and paste it here.',
  pasteHint: 'http://127.0.0.1:1455/auth/callback?code=...',
  pasteSubmit: 'Finish sign-in',
  completingTitle: 'Finishing sign-in',
  successTitle: 'Signed in',
  successBody: 'Account linked',
  doneAction: 'Done',
  errorTitle: 'Sign-in failed',
  errorDetailsLabel: 'Technical details',
  retryAction: 'Try again',
  cancelAction: 'Cancel',
  progressLabel: 'Waiting',
);

const _url = 'http://127.0.0.1:1455/auth/callback';

Widget _s(
  ReevSignInStep step, {
  ReevSignInLabels l = _ar,
  bool paste = false,
  TextEditingController? ctl,
  String? pasteError,
  List<String>? log,
}) => SingleChildScrollView(
  child: ReevSignIn(
    step: step,
    labels: l,
    loopbackUrl: _url,
    accountLabel: 'ahmed@example.com · Plus',
    errorMessage: 'انتهت صلاحية الطلب بعد 10 دقائق. ابدأ من جديد.',
    errorDetails: 'auth_request_expired (600s)',
    pasteOpen: paste,
    pasteController: ctl,
    pasteError: pasteError,
    onStart: () => log?.add('start'),
    onCancel: () => log?.add('cancel'),
    onOpenAgain: () => log?.add('open'),
    onCopyLink: () => log?.add('copy'),
    onTogglePaste: () => log?.add('toggle'),
    onSubmitPaste: (v) => log?.add('paste:$v'),
    onRetry: () => log?.add('retry'),
    onDone: () => log?.add('done'),
  ),
);

void main() {
  final steps = {
    'start': ReevSignInStep.start,
    'starting': ReevSignInStep.starting,
    'waiting': ReevSignInStep.waiting,
    'completing': ReevSignInStep.completing,
    'success': ReevSignInStep.success,
    'error': ReevSignInStep.error,
  };
  for (final scale in [1.0, 2.0]) {
    for (final e in steps.entries) {
      testWidgets('${e.key} renders RTL @$scale', (t) async {
        _view(t);
        await t.pumpWidget(_host(_s(e.value), scale: scale));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        if (scale == 1 &&
            (e.key == 'waiting' ||
                e.key == 'success' ||
                e.key == 'error' ||
                e.key == 'start')) {
          await expectLater(
            find.byType(MaterialApp),
            matchesGoldenFile('goldens/provider_auth_${e.key}_rtl_ar.png'),
          );
        }
      });
    }
  }

  testWidgets('waiting with paste open (golden), error text, LTR URL', (
    t,
  ) async {
    _view(t);
    final ctl = TextEditingController();
    await t.pumpWidget(
      _host(
        _s(
          ReevSignInStep.waiting,
          paste: true,
          ctl: ctl,
          pasteError: 'الرابط غير صالح. تأكد من نسخه كاملا.',
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(
      find.ancestor(
        of: find.byType(SelectableText),
        matching: find.byWidgetPredicate(
          (w) => w is Directionality && w.textDirection == TextDirection.ltr,
        ),
      ),
      findsWidgets,
    );
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/provider_auth_paste_rtl_ar.png'),
    );
  });

  testWidgets('waiting and paste at 2.0 (goldens)', (t) async {
    _view(t);
    await t.pumpWidget(_host(_s(ReevSignInStep.waiting), scale: 2));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/provider_auth_waiting_rtl_ar_x2.png'),
    );
    final ctl = TextEditingController();
    await t.pumpWidget(
      _host(
        _s(
          ReevSignInStep.waiting,
          paste: true,
          ctl: ctl,
          pasteError: 'الرابط غير صالح. تأكد من نسخه كاملا.',
        ),
        scale: 2,
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/provider_auth_paste_rtl_ar_x2.png'),
    );
  });

  for (final e in {
    'start': ReevSignInStep.start,
    'success': ReevSignInStep.success,
    'error': ReevSignInStep.error,
  }.entries) {
    testWidgets('${e.key} English LTR (golden)', (t) async {
      _view(t);
      await t.pumpWidget(_host(_s(e.value, l: _en), dir: TextDirection.ltr));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('goldens/provider_auth_${e.key}_ltr_en.png'),
      );
    });
  }

  testWidgets('account tile English LTR (golden)', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        Column(
          children: const [
            ReevProviderAccountTile(
              name: 'ChatGPT account',
              status: ReevAccountStatus.signedIn,
              statusLabel: 'Signed in',
              actionLabel: 'Sign out',
              detail: 'ahmed@example.com · Plus',
            ),
            ReevProviderAccountTile(
              name: 'ChatGPT account',
              status: ReevAccountStatus.expired,
              statusLabel: 'Session expired',
              actionLabel: 'Sign in again',
            ),
          ],
        ),
        dir: TextDirection.ltr,
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/provider_auth_tile_ltr_en.png'),
    );
  });

  testWidgets('English LTR waiting', (t) async {
    _view(t);
    await t.pumpWidget(
      _host(
        _s(ReevSignInStep.waiting, l: _en, paste: true),
        dir: TextDirection.ltr,
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/provider_auth_waiting_ltr_en.png'),
    );
  });

  testWidgets('callbacks fire; paste submits field text', (t) async {
    _view(t);
    final log = <String>[];
    final ctl = TextEditingController(text: '$_url?code=abc');
    await t.pumpWidget(
      _host(_s(ReevSignInStep.waiting, paste: true, ctl: ctl, log: log)),
    );
    await t.pumpAndSettle();
    await t.tap(find.text(_ar.openAgain));
    await t.tap(find.text(_ar.copyLink));
    await t.tap(find.text(_ar.pasteToggle));
    await t.tap(find.text(_ar.pasteSubmit));
    await t.tap(find.text(_ar.cancelAction));
    expect(log, ['open', 'copy', 'toggle', 'paste:$_url?code=abc', 'cancel']);
  });

  testWidgets('start / success / error callbacks', (t) async {
    _view(t);
    final log = <String>[];
    for (final s in [
      ReevSignInStep.start,
      ReevSignInStep.success,
      ReevSignInStep.error,
    ]) {
      await t.pumpWidget(_host(_s(s, log: log)));
      await t.pumpAndSettle();
    }
    await t.pumpWidget(_host(_s(ReevSignInStep.start, log: log)));
    await t.pumpAndSettle();
    await t.tap(find.widgetWithText(ReevButton, _ar.startAction));
    await t.pumpWidget(_host(_s(ReevSignInStep.success, log: log)));
    await t.pumpAndSettle();
    await t.tap(find.text(_ar.doneAction));
    await t.pumpWidget(_host(_s(ReevSignInStep.error, log: log)));
    await t.pumpAndSettle();
    await t.tap(find.text(_ar.retryAction));
    expect(log, ['start', 'done', 'retry']);
  });

  testWidgets('semantics: live region title, progress label, paste expanded', (
    t,
  ) async {
    _view(t);
    final h = t.ensureSemantics();
    await t.pumpWidget(_host(_s(ReevSignInStep.waiting, paste: true)));
    await t.pumpAndSettle();
    final sem = t.getSemantics(find.text(_ar.waitingTitle));
    expect(sem.label, contains(_ar.waitingTitle));
    expect(sem.hasFlag(SemanticsFlag.isLiveRegion), isTrue);
    expect(find.bySemanticsLabel(_ar.pasteToggle), findsOneWidget);
    h.dispose();
  });

  testWidgets('account tile: statuses and action', (t) async {
    _view(t);
    var n = 0;
    await t.pumpWidget(
      _host(
        Column(
          children: [
            ReevProviderAccountTile(
              name: 'حساب \u2068ChatGPT\u2069',
              status: ReevAccountStatus.signedIn,
              statusLabel: 'مسجّل الدخول',
              actionLabel: 'تسجيل الخروج',
              detail: 'ahmed@example.com · Plus',
              onAction: () => n++,
            ),
            const ReevProviderAccountTile(
              name: 'حساب \u2068ChatGPT\u2069',
              status: ReevAccountStatus.expired,
              statusLabel: 'انتهت الجلسة',
              actionLabel: 'تسجيل الدخول مرة أخرى',
            ),
          ],
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await t.tap(find.text('تسجيل الخروج'));
    expect(n, 1);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/provider_auth_tile_rtl_ar.png'),
    );
  });
}
