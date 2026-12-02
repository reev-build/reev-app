// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Arabic (`ar`).
class ScreensL10nAr extends ScreensL10n {
  ScreensL10nAr([String locale = 'ar']) : super(locale);

  @override
  String get screensRetry => 'إعادة المحاولة';

  @override
  String get screensCancel => 'إلغاء';

  @override
  String get screensEdit => 'تعديل';

  @override
  String get screensOffline => 'غير متصل، تُعرض البيانات المخزّنة مؤقتًا';

  @override
  String get screensExpand => 'توسيع';

  @override
  String get screensCollapse => 'طي';

  @override
  String get automationsEmptyTitle => 'لا توجد أتمتة بعد';

  @override
  String get automationsErrorTitle => 'تعذّر تحميل الأتمتة';

  @override
  String get automationsHistory => 'سجل التشغيل';

  @override
  String automationsEditTooltip(String name) {
    return 'تعديل ⁨$name⁩';
  }

  @override
  String get automationsRunSuccess => 'نجح';

  @override
  String get automationsRunFailed => 'فشل';

  @override
  String get automationsRunRunning => 'قيد التشغيل';

  @override
  String get automationsRunSkipped => 'تم التخطي';

  @override
  String automationsScheduleNext(String schedule, String next) {
    return '⁨$schedule⁩ - ⁨$next⁩';
  }

  @override
  String get rewindEmptyTitle => 'لا شيء للتراجع عنه';

  @override
  String get rewindErrorTitle => 'تعذّر تحميل الدورات';

  @override
  String rewindTurn(int n) {
    return 'الدورة $n';
  }

  @override
  String get rewindTurnDone => 'اكتملت';

  @override
  String get rewindTurnCurrent => 'الحالية';

  @override
  String get rewindTurnUpcoming => 'القادمة';

  @override
  String get rewindTurnFailed => 'فشلت';

  @override
  String get rewindTurnSelected => 'محددة';

  @override
  String get rewindConflictTitle => 'تغييرات محلية أحدث';

  @override
  String get rewindConflictKeep => 'الإبقاء على الاثنين';

  @override
  String get rewindConflictOverwrite => 'استبدال المحلي';

  @override
  String get rewindChangeAdded => 'مضاف';

  @override
  String get rewindChangeModified => 'معدَّل';

  @override
  String get rewindChangeDeleted => 'محذوف';

  @override
  String rewindLines(int added, int removed) {
    return '+⁨$added⁩ -⁨$removed⁩';
  }

  @override
  String rewindFilesWillChange(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'سيُستعاد $count ملف',
      many: 'سيُستعاد $count ملفًا',
      few: 'ستُستعاد $count ملفات',
      two: 'سيُستعاد ملفان',
      one: 'سيُستعاد ملف واحد',
      zero: 'لن يُستعاد أي ملف',
    );
    return '$_temp0';
  }

  @override
  String get subagentsEmptyTitle => 'لا وكلاء فرعيين قيد التشغيل';

  @override
  String get subagentsErrorTitle => 'تعذّر تحميل الوكلاء الفرعيين';

  @override
  String subagentsCancelTooltip(String name) {
    return 'إلغاء ⁨$name⁩';
  }

  @override
  String get subagentQueued => 'في الطابور';

  @override
  String get subagentRunning => 'قيد التشغيل';

  @override
  String get subagentDone => 'اكتمل';

  @override
  String get subagentFailed => 'فشل';

  @override
  String get subagentCanceled => 'أُلغي';

  @override
  String get usageEmptyTitle => 'لا استخدام بعد';

  @override
  String get usageErrorTitle => 'تعذّر تحميل الاستخدام';

  @override
  String get usageSectionDaily => 'يوميًا';

  @override
  String get usageSectionSession => 'مقاييس الجلسة';

  @override
  String get usageChartDailyCost => 'التكلفة اليومية';

  @override
  String get usageStatTokens => 'الرموز';

  @override
  String get usageStatCost => 'التكلفة';

  @override
  String get usageStatSessions => 'الجلسات';

  @override
  String get usageStatRequests => 'الطلبات';

  @override
  String get notificationsSystem => 'النظام';

  @override
  String get notificationsPermissions => 'الأذونات';

  @override
  String get notificationsEmptyTitle => 'لا توجد إشعارات';

  @override
  String get notificationsErrorTitle => 'تعذر تحميل الإشعارات';

  @override
  String get integrationsConnect => 'اتصال';

  @override
  String get integrationsDisconnect => 'قطع الاتصال';

  @override
  String get integrationsConnected => 'متصل';

  @override
  String get integrationsConnecting => 'جارٍ الاتصال';

  @override
  String get integrationsFailed => 'فشل';

  @override
  String get integrationsDisconnected => 'غير متصل';

  @override
  String get integrationsEmptyTitle => 'لا شيء هنا بعد';

  @override
  String get integrationsErrorTitle => 'تعذر التحميل';

  @override
  String integrationsToolsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أداة',
      many: '$count أداة',
      few: '$count أدوات',
      two: 'أداتان',
      one: 'أداة واحدة',
      zero: 'لا أدوات',
    );
    return '$_temp0';
  }

  @override
  String get hubErrorOauthFlowExpired =>
      'انتهت صلاحية تسجيل الدخول. حاول مرة أخرى.';

  @override
  String get hubErrorOauthFlowSuperseded => 'حلّ محله طلب تسجيل دخول أحدث.';

  @override
  String get hubErrorOauthNoActiveProvider => 'لا يتوفر مزوّد لتسجيل الدخول.';

  @override
  String get hubErrorNotSignedIn => 'لم تسجّل الدخول.';

  @override
  String get hubErrorOauthNoRefreshToken => 'سجّل الدخول مرة أخرى.';

  @override
  String get hubErrorOauthInitInvalid =>
      'تعذر بدء تسجيل الدخول. حاول مرة أخرى.';

  @override
  String get hubErrorOauthCallbackInvalid =>
      'استجابة تسجيل الدخول غير مكتملة. حاول مرة أخرى.';

  @override
  String hubErrorOauthRefreshUnsupported(String displayName) {
    return 'لا يمكن تجديد الدخول إلى ⁨$displayName⁩. سجّل الدخول مرة أخرى.';
  }

  @override
  String get hubErrorTokenExchangeFailed =>
      'تعذر إكمال تسجيل الدخول لدى المزوّد.';

  @override
  String hubErrorBigmodelExchangeFailed(String code) {
    return 'تعذر إكمال تسجيل الدخول لدى المزوّد (الرمز ⁨$code⁩).';
  }

  @override
  String get hubErrorAccountSettingsChanged =>
      'تغيرت إعدادات الحساب. حاول مرة أخرى.';

  @override
  String get hubErrorDeviceNameLength =>
      'يجب أن يتراوح اسم الجهاز بين 1 و80 حرفًا.';

  @override
  String get hubErrorWidgetStateInvalid => 'حالة الأداة غير صالحة.';

  @override
  String get hubErrorInternal => 'حدث خطأ ما. حاول لاحقًا.';

  @override
  String get hubErrorZaiOauthRequired => 'سجّل الدخول إلى Z.ai أولًا.';

  @override
  String get hubErrorNoBigmodelApiKey => 'أضف مفتاح API لـ BigModel أولًا.';
}
