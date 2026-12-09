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
  String get screensCollapse => 'طيّ';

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
    return '⁨$schedule - $next⁩';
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
    return '⁨+$added -$removed⁩';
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
  String get subagentsErrorTitle => 'تعذّر تحميل الوكلاء';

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
  String get notificationsErrorTitle => 'تعذّر تحميل الإشعارات';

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
  String get integrationsErrorTitle => 'تعذّر التحميل';

  @override
  String integrationsToolsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أداة',
      many: '$count أداةً',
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
      'تعذّر بدء تسجيل الدخول. حاول مرة أخرى.';

  @override
  String get hubErrorOauthCallbackInvalid =>
      'استجابة تسجيل الدخول غير مكتملة. حاول مرة أخرى.';

  @override
  String hubErrorOauthRefreshUnsupported(String displayName) {
    return 'لا يمكن تجديد الدخول إلى ⁨$displayName⁩. سجّل الدخول مرة أخرى.';
  }

  @override
  String get hubErrorTokenExchangeFailed =>
      'تعذّر إكمال تسجيل الدخول لدى المزوّد.';

  @override
  String hubErrorBigmodelExchangeFailed(String code) {
    return 'تعذّر إكمال تسجيل الدخول لدى المزوّد (الرمز ⁨$code⁩).';
  }

  @override
  String get hubErrorAccountSettingsChanged =>
      'تغيرت إعدادات الحساب. حاول مرة أخرى.';

  @override
  String get hubErrorDeviceNameLength =>
      'يجب أن يتراوح اسم الجهاز بين 1 و80 حرفًا.';

  @override
  String get hubErrorWidgetStateInvalid => 'حالة الودجت غير صالحة.';

  @override
  String get hubErrorInternal => 'حدث خطأ ما. حاول لاحقًا.';

  @override
  String get hubErrorZaiOauthRequired => 'سجّل الدخول إلى Z.ai أولًا.';

  @override
  String get hubErrorNoBigmodelApiKey => 'أضف مفتاح API لـ BigModel أولًا.';

  @override
  String signInStartTitle(String provider) {
    return 'تسجيل الدخول بحساب ⁨$provider⁩';
  }

  @override
  String get signInStartBody =>
      'استخدم اشتراكك الحالي بدل مفتاح API. سيفتح المتصفح لإتمام الدخول.';

  @override
  String signInStartAction(String provider) {
    return 'تسجيل الدخول بحساب ⁨$provider⁩';
  }

  @override
  String get signInStartingTitle => 'جارٍ تجهيز تسجيل الدخول';

  @override
  String signInWaitingTitle(String provider) {
    return 'بانتظار مصادقة ⁨$provider⁩...';
  }

  @override
  String get signInWaitingBody =>
      'أكمل الدخول في المتصفح، وسيعود التطبيق تلقائيًا.';

  @override
  String get signInLoopbackCaption => 'ينتظر التطبيق الرد على العنوان';

  @override
  String get signInOpenAgain => 'فتح المتصفح مرة أخرى';

  @override
  String get signInCopyLink => 'نسخ الرابط';

  @override
  String get signInLinkCopied => 'تم النسخ';

  @override
  String get signInPasteToggle => 'لم يعد المتصفح؟ الصق رابط إعادة التوجيه';

  @override
  String get signInPasteTitle => 'رابط إعادة التوجيه';

  @override
  String get signInPasteBody =>
      'انسخ العنوان الكامل من شريط المتصفح بعد تسجيل الدخول والصقه هنا.';

  @override
  String get signInPasteSubmit => 'إتمام تسجيل الدخول';

  @override
  String get signInCompletingTitle => 'جارٍ إتمام تسجيل الدخول';

  @override
  String get signInSuccessTitle => 'تم تسجيل الدخول';

  @override
  String get signInSuccessBody => 'تم ربط الحساب';

  @override
  String get signInDone => 'تم';

  @override
  String get signInErrorTitle => 'تعذّر تسجيل الدخول';

  @override
  String get signInErrorDetails => 'التفاصيل التقنية';

  @override
  String get signInRetry => 'إعادة المحاولة';

  @override
  String get signInProgress => 'جارٍ الانتظار';

  @override
  String accountName(String provider) {
    return 'حساب ⁨$provider⁩';
  }

  @override
  String get accountSignedIn => 'تم تسجيل الدخول';

  @override
  String get accountSignedOut => 'تم تسجيل الخروج';

  @override
  String get accountExpired => 'انتهت الجلسة';

  @override
  String get accountActionSignIn => 'تسجيل الدخول';

  @override
  String get accountActionSignOut => 'تسجيل الخروج';

  @override
  String get accountActionSignInAgain => 'تسجيل الدخول مرة أخرى';

  @override
  String get subagentsPageActiveTitle => 'الوكلاء الفرعيون النشطون';

  @override
  String get subagentsPageSettingsTitle => 'إدارة السياق';

  @override
  String get subagentsPageThresholdTitle => 'حد السياق';

  @override
  String get subagentsPageThresholdHint =>
      'عند بلوغ هذه النسبة من نافذة السياق يُنفَّذ الإجراء المختار.';

  @override
  String get subagentsPageActionTitle => 'عند بلوغ الحد';

  @override
  String get subagentsPageCompactTitle => 'ضغط مبكر';

  @override
  String get subagentsPageCompactBody =>
      'يلخّص الوكيل سياقه ويكمل في نفس الجلسة.';

  @override
  String get subagentsPageHandoffTitle => 'إغلاق وتسليم لوكيل جديد';

  @override
  String get subagentsPageHandoffBody =>
      'يُغلق الوكيل ويُنشأ وكيل جديد بملخص المهمة.';

  @override
  String get subagentsPageOffTitle => 'معطّل';

  @override
  String get subagentsPageOffBody => 'لا إجراء تلقائي عند بلوغ الحد.';

  @override
  String get subagentsPageMaxDepthTitle => 'أقصى عمق للتداخل';

  @override
  String get subagentsPageMaxDepthHint => 'عدد مستويات الوكلاء داخل بعضها.';

  @override
  String get subagentsPageDecrease => 'تقليل';

  @override
  String get subagentsPageIncrease => 'زيادة';

  @override
  String get subagentsPageStop => 'إيقاف الوكيل';

  @override
  String get subagentsPageHandoff => 'تسليم';

  @override
  String get stopConfirmTitle => 'إيقاف هذا الوكيل الفرعي؟';

  @override
  String stopConfirmBody(String runName) {
    return 'يتوقف «⁨$runName⁩» الآن، ولا يمكن استئنافه من حيث توقف.';
  }

  @override
  String get stopConfirmAction => 'إيقاف';

  @override
  String get stopConfirmCancel => 'إلغاء';

  @override
  String get subagentsPageContextUsed => 'السياق المستخدم';

  @override
  String get subagentsPageTokens => 'الرموز';

  @override
  String get subagentsPageOverThreshold => 'تجاوز الحد';

  @override
  String get subagentsPageStateRunning => 'قيد العمل';

  @override
  String get subagentsPageStateStopping => 'جارٍ الإيقاف';

  @override
  String get subagentsPageStateStopped => 'متوقف';

  @override
  String get subagentsPageStateHandedOff => 'تم التسليم';

  @override
  String get subagentsPageStateDone => 'اكتمل';

  @override
  String get subagentsPageStateFailed => 'فشل';

  @override
  String get subagentsPageEmptyTitle => 'لا يوجد وكلاء فرعيون نشطون';

  @override
  String get subagentsPageErrorTitle => 'تعذّر تحميل الوكلاء';

  @override
  String get subagentsPageOffline => 'غير متصل';

  @override
  String get reviewScanSecrets => 'فحص الأسرار';

  @override
  String get reviewCreatePr => 'إنشاء طلب دمج';

  @override
  String get reviewOpenPr => 'فتح طلب الدمج';

  @override
  String get reviewCiLabel => 'CI';

  @override
  String get reviewCiNone => 'لا توجد فحوصات';

  @override
  String get reviewCiPending => 'معلّق';

  @override
  String get reviewCiPassing => 'ناجح';

  @override
  String get reviewCiFailing => 'فاشل';

  @override
  String get reviewSecretsScanFailed => 'فشل فحص الأسرار؛ الكوميت معطّل';

  @override
  String reviewCiStatus(String status) {
    return 'حالة CI: ⁨$status⁩';
  }

  @override
  String reviewSummary(int count, int added, int removed) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملف متغيّر',
      many: '$count ملفًا متغيّرًا',
      few: '$count ملفات متغيّرة',
      two: 'ملفان متغيّران',
      one: 'ملف واحد متغيّر',
      zero: 'لا ملفات متغيّرة',
    );
    return '$_temp0، ⁦+$added⁩ ⁦-$removed⁩';
  }

  @override
  String reviewSummaryCounts(int added, int removed) {
    return '⁦+$added⁩ ⁦-$removed⁩';
  }

  @override
  String get reviewTitle => 'المراجعة';

  @override
  String get reviewFilesTitle => 'الملفات المتغيّرة';

  @override
  String get reviewKindAdded => 'مضاف';

  @override
  String get reviewKindModified => 'معدَّل';

  @override
  String get reviewKindDeleted => 'محذوف';

  @override
  String get reviewKindRenamed => 'مُعاد تسميته';

  @override
  String get reviewKindBinary => 'ثنائي';

  @override
  String get reviewApply => 'تطبيق';

  @override
  String get reviewDiscard => 'تجاهل';

  @override
  String get reviewDecisionApplied => 'تم التطبيق';

  @override
  String get reviewDecisionDiscarded => 'تم التجاهل';

  @override
  String get reviewDiscardConfirmTitle => 'تجاهل التغييرات؟';

  @override
  String reviewDiscardConfirmBody(String path) {
    return 'ستُتجاهل تغييرات «⁨$path⁩» ولا يمكن استرجاعها.';
  }

  @override
  String get reviewDiscardConfirmAction => 'تجاهل';

  @override
  String get reviewShowChanges => 'عرض التغييرات';

  @override
  String get reviewHideChanges => 'إخفاء التغييرات';

  @override
  String get reviewBinaryNote => 'ملف ثنائي، لا يمكن عرض الفروقات.';

  @override
  String get reviewNoHunksNote => 'لا توجد فروقات لعرضها.';

  @override
  String get reviewLineAdded => 'سطر مضاف';

  @override
  String get reviewLineRemoved => 'سطر محذوف';

  @override
  String get reviewSecretsTitle => 'عُثر على أسرار محتملة';

  @override
  String get reviewSecretsBody =>
      'أزل هذه القيم قبل الكوميت. زر الكوميت معطّل حتى ذلك الحين.';

  @override
  String reviewSecretLine(int n) {
    return 'السطر $n';
  }

  @override
  String get reviewCommitBlockedNote => 'الكوميت معطّل بسبب الأسرار المكتشفة.';

  @override
  String get reviewPageCreatePr => 'إنشاء طلب دمج';

  @override
  String get reviewPagePrCreated => 'تم إنشاء طلب الدمج';

  @override
  String get reviewPageOpenPr => 'فتح في المتصفح';

  @override
  String get reviewPageCiNone => 'لا فحوصات';

  @override
  String get reviewPageCiPending => 'الفحوصات قيد التشغيل';

  @override
  String get reviewPageCiPassing => 'الفحوصات ناجحة';

  @override
  String get reviewPageCiFailing => 'فشل أحد الفحوصات';

  @override
  String get reviewCiLogTitle => 'آخر سجل الفشل';

  @override
  String get reviewEmptyTitle => 'لا تغييرات للمراجعة';

  @override
  String get reviewErrorTitle => 'تعذّر تحميل المراجعة';

  @override
  String get reviewOffline => 'غير متصل';

  @override
  String get reviewProgress => 'جارٍ العمل';

  @override
  String get reviewPrSheetTitle => 'إنشاء طلب دمج';

  @override
  String get reviewPrTitleField => 'العنوان';

  @override
  String get reviewPrBodyField => 'الوصف';

  @override
  String get reviewPrBaseField => 'الفرع الأساسي';

  @override
  String get reviewPrHeadField => 'فرع المصدر';

  @override
  String get reviewPrSubmit => 'إنشاء';

  @override
  String get reviewPrBusy => 'جارٍ إنشاء طلب الدمج...';

  @override
  String get reviewPrError => 'تعذّر إنشاء طلب الدمج. حاول مرة أخرى.';

  @override
  String get reviewRestoreTitle => 'استعادة الملفات؟';

  @override
  String get reviewRestoreBody =>
      'ستُجرى هذه التغييرات على الملفات في مساحة العمل.';

  @override
  String get reviewRestoreEdited => 'معدّل';

  @override
  String get reviewRestoreDeleted => 'محذوف';

  @override
  String get reviewRestoreCreated => 'منشأ';

  @override
  String get reviewRestoreEmpty => 'لا توجد تغييرات في الملفات لاستعادتها';

  @override
  String get pluginPaneRefresh => 'تحديث';

  @override
  String get pluginPaneExpand => 'توسيع اللوحة';

  @override
  String get pluginPaneCollapse => 'طيّ اللوحة';

  @override
  String get pluginPaneClose => 'إغلاق';

  @override
  String get pluginPaneSandbox => 'معزول';

  @override
  String get pluginPaneLoadingTitle => 'جارٍ تحميل التطبيق...';

  @override
  String get pluginPaneProgress => 'جارٍ التحميل';

  @override
  String get pluginPaneInstallTitle => 'يلزم تثبيت هذا التطبيق';

  @override
  String get pluginPaneInstallBody =>
      'سيُنزَّل التطبيق ويعمل داخل بيئة معزولة، ولن يصل إلى ملفاتك.';

  @override
  String get pluginPaneInstall => 'تثبيت';

  @override
  String get pluginPaneInstalling => 'جارٍ التثبيت...';

  @override
  String get pluginPaneErrorTitle => 'تعذّر عرض التطبيق';

  @override
  String get pluginPaneRetry => 'إعادة المحاولة';

  @override
  String get pluginPaneEmptyTitle => 'لا شيء لعرضه بعد';

  @override
  String get pluginPaneEmptyBody => 'ستظهر هنا واجهة الإضافة عند تشغيل أداتها.';

  @override
  String get pluginPaneErrorTimeout => 'انتهت مهلة تحميل واجهة التطبيق.';

  @override
  String pluginPaneSourceFrom(String name) {
    return 'من الإضافة ⁨$name⁩';
  }

  @override
  String pluginPaneInstallSummary(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '⁦$count⁩ حزمة',
      many: '⁦$count⁩ حزمة',
      few: '⁦$count⁩ حزم',
      two: 'حزمتان',
      one: 'حزمة واحدة',
      zero: 'لا حزم',
    );
    return '$_temp0 · ⁦$size⁩';
  }

  @override
  String pluginPaneSizeBytes(String value) {
    return '⁦$value⁩ بايت';
  }

  @override
  String pluginPaneSizeKb(String value) {
    return '⁦$value⁩ كيلوبايت';
  }

  @override
  String pluginPaneSizeMb(String value) {
    return '⁦$value⁩ ميجابايت';
  }

  @override
  String pluginPaneSizeGb(String value) {
    return '⁦$value⁩ جيجابايت';
  }

  @override
  String get connectTitle => 'الاتصال بالخادم';

  @override
  String get connectBody => 'أدخل عنوان خادم Reev ورمز الدخول.';

  @override
  String get connectUrlLabel => 'عنوان الخادم';

  @override
  String get connectTokenLabel => 'رمز الدخول';

  @override
  String get connectOriginLabel => 'الأصل (اختياري)';

  @override
  String get connectErrEmpty => 'أدخل عنوان الخادم.';

  @override
  String get connectErrUrl => 'هذا العنوان غير صالح.';

  @override
  String get connectErrScheme =>
      'استخدم عنوانًا يبدأ بـ ws:// أو wss:// أو http:// أو https://.';

  @override
  String get connectErrToken => 'أدخل رمز الدخول.';

  @override
  String get connectRelayUnsupported =>
      'روابط الترحيل المستضاف غير مدعومة في هذا الإصدار. استخدم العنوان المباشر للخادم والرمز.';

  @override
  String get homeWorkspacesLoading => 'جارٍ تحميل مساحات العمل…';

  @override
  String get homeWorkspacesEmpty => 'لا توجد مساحات عمل على هذا الخادم.';

  @override
  String get homeWorkspacesFailed => 'تعذّر تحميل مساحات العمل.';

  @override
  String get homeChangeServer => 'تغيير الخادم';

  @override
  String get sidePaneNoWorkspace => 'لا توجد مساحة عمل نشطة';

  @override
  String get sidePaneTabUnavailable => 'نوع التبويب هذا غير متاح بعد';

  @override
  String get sidePaneNoFiles => 'لا توجد ملفات للعرض';

  @override
  String get sidePaneNoFilesHint => 'ستظهر ملفات مساحة العمل هنا بعد الاتصال';

  @override
  String get sidePaneSemantics => 'اللوحة الجانبية';

  @override
  String get terminalStartFailed => 'تعذّر بدء الطرفية';

  @override
  String get terminalUnavailable => 'الطرفية غير متاحة';

  @override
  String get terminalLocalShellHint =>
      'طرفية محلية تفاعلية. تظهر عمليات تشغيل أوامر الوكيل في المحادثة وليس هنا.';

  @override
  String terminalExitedWithCode(String code) {
    return 'انتهت العملية (الرمز ⁨$code⁩)';
  }

  @override
  String get terminalRun => 'تشغيل';

  @override
  String tableSaved(String name) {
    return 'تم حفظ ⁨$name⁩';
  }

  @override
  String get userInputHint => 'اكتب إجابتك';

  @override
  String get userInputSkip => 'تخطي';

  @override
  String get userInputOther => 'أخرى';

  @override
  String get userInputDismiss => 'إغلاق';

  @override
  String get mdImageLabel => 'صورة';

  @override
  String get mdFileLabel => 'ملف';

  @override
  String get mdOpenImage => 'فتح الصورة بملء الشاشة';

  @override
  String get mdTableWrap => 'تبديل التفاف الخلايا';
}
