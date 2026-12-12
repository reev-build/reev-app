// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for Arabic (`ar`).
class ReevL10nAr extends ReevL10n {
  ReevL10nAr([String locale = 'ar']) : super(locale);

  @override
  String get fileViewerTruncatedChip => 'مقتطع';

  @override
  String fileViewerTruncatedDetail(String size) {
    return 'يُعرض أول $size';
  }

  @override
  String get previewImageCopy => 'نسخ الصورة';

  @override
  String get previewImageActions => 'إجراءات الصورة';

  @override
  String get previewImageAdded => 'تمت الإضافة إلى المحادثة';

  @override
  String get previewImageAddFailed =>
      'تعذّرت إضافة الصورة. افتح محادثة قابلة للتحرير في مساحة العمل هذه أولًا.';

  @override
  String get previewImageCopied => 'تم نسخ الصورة';

  @override
  String get previewImageCopyFailed =>
      'تعذّر نسخ الصورة. تحقق من صلاحية الوصول إلى الحافظة وحاول مرة أخرى.';

  @override
  String get archivesNav => 'إدارة الأرشيف';

  @override
  String get archivesTitle => 'الجلسات المؤرشفة';

  @override
  String get archivesDeleteAll => 'حذف الكل';

  @override
  String get archivesSearch => 'بحث في الجلسات المؤرشفة';

  @override
  String get archivesClearSearch => 'مسح البحث';

  @override
  String get archivesSortLabel => 'ترتيب حسب';

  @override
  String get archivesSortUpdated => 'وقت التحديث';

  @override
  String get archivesSortCreated => 'وقت الإنشاء';

  @override
  String get archivesProjectLabel => 'المشروع';

  @override
  String get archivesAllProjects => 'كل المشاريع';

  @override
  String get archivesUnclassified => 'غير مصنّف';

  @override
  String get archivesRemovedProject => 'مشروع محذوف';

  @override
  String get archivesRemoved => 'محذوف';

  @override
  String archivesGroupActions(String name) {
    return 'إجراءات الأرشيف لـ ⁨$name⁩';
  }

  @override
  String get archivesDelete => 'حذف';

  @override
  String archivesDeleteTask(String title) {
    return 'حذف «⁨$title⁩»';
  }

  @override
  String get archivesUnarchive => 'إلغاء الأرشفة';

  @override
  String get archivesUnarchiveAll => 'إلغاء أرشفة الكل';

  @override
  String get archivesShowMore => 'عرض المزيد';

  @override
  String get archivesDeleteDescription =>
      'سيتم حذف الجلسات الواردة في هذا التحديد المؤكد فقط. لا يمكنك استعادتها داخل التطبيق.';

  @override
  String get archivesWorking => 'جارٍ المعالجة…';

  @override
  String archivesResult(String failed, String skipped, String succeeded) {
    return 'نجح: ⁨$succeeded⁩؛ فشل: ⁨$failed⁩؛ تم تخطيه بعد التغييرات: ⁨$skipped⁩';
  }

  @override
  String get archivesLoadFailed => 'تعذّر تحميل الجلسات المؤرشفة';

  @override
  String get archivesRetry => 'إعادة المحاولة';

  @override
  String get archivesLoading => 'جارٍ تحميل الجلسات المؤرشفة…';

  @override
  String get archivesEmpty => 'لا توجد جلسات مؤرشفة';

  @override
  String get archivesNoResults => 'لا توجد جلسات مؤرشفة مطابقة';

  @override
  String get projectSwitchDevice => 'تبديل الجهاز؟';

  @override
  String get projectSwitchDeviceDescription =>
      'سيتم مسح المجلدات المحددة. سيبقى اسم المشروع.';

  @override
  String get projectConnectAndBrowse => 'الاتصال واختيار مجلد';

  @override
  String get projectHostRemoved =>
      'تمت إزالة هذا الجهاز من قائمة المشاريع. اختر جهازًا مرة أخرى.';

  @override
  String get projectConnectionUnavailable =>
      'هذا الجهاز غير متاح. أعد توصيله من الإعدادات.';

  @override
  String get projectAddRemoteDevice => 'إضافة جهاز بعيد…';

  @override
  String get projectDeviceStatusOnline => 'متصل';

  @override
  String get projectDeviceStatusOffline => 'غير متصل';

  @override
  String get projectDeviceStatusConnecting => 'جارٍ الاتصال';

  @override
  String get projectDeviceStatusPending => 'يحتاج إلى انتباه';

  @override
  String get projectDeviceStatusFailed => 'فشل';

  @override
  String get projectDevice => 'الجهاز';

  @override
  String get projectThisComputer => 'هذا الحاسوب';

  @override
  String get projectHasUnread => 'يحتوي المشروع على مهام غير مقروءة';

  @override
  String get projectProjectOrder => 'ترتيب المشاريع';

  @override
  String get projectTaskOrder => 'ترتيب المهام';

  @override
  String get projectBrowseHint => 'يستطيع Reev قراءة هذه المجلدات وتعديلها';

  @override
  String projectConnectAndBrowseHint(String status) {
    return 'حالة الجهاز: ⁨$status⁩. يتصل Reev أولًا.';
  }

  @override
  String get projectSelectHost => 'اختر اتصالًا بعيدًا';

  @override
  String get projectBack => 'رجوع';

  @override
  String get projectNext => 'التالي';

  @override
  String get projectRemoteDescription => 'اختر مجلدات على حاسوب متصل';

  @override
  String get projectLocalDescription =>
      'عدّل الملفات وشغّلها واختبرها على حاسوبك';

  @override
  String get projectRemote => 'بعيد';

  @override
  String get projectLocal => 'محلي';

  @override
  String get projectType => 'نوع المشروع';

  @override
  String get projectCreate => 'إنشاء مشروع';

  @override
  String get projectTrustFolderTitle => 'الوثوق بهذا المجلد؟';

  @override
  String get projectTrustFoldersTitle => 'الوثوق بهذه المجلدات؟';

  @override
  String get projectTrustFoldersDescription =>
      'يستطيع Reev قراءة الملفات في هذه المجلدات وتعديلها وتشغيل الأوامر ضمن إعدادات الأذونات الحالية. تابع فقط إذا كنت تثق بكل مجلد في القائمة.';

  @override
  String get projectTrustFoldersAndCreate => 'الوثوق بالمجلدات والإنشاء';

  @override
  String get projectTrustFoldersAndRestore => 'الوثوق بالمجلدات والاستعادة';

  @override
  String get projectExistingOnDeviceHint =>
      'هل لديك مشاريع موجودة على هذا الجهاز؟';

  @override
  String get projectExistingOnDeviceAction => 'إضافة إلى الشريط الجانبي';

  @override
  String get projectBackToCreate => 'العودة إلى مشروع جديد';

  @override
  String get projectNoExistingProjects =>
      'لا توجد مشاريع موجودة على هذا الجهاز';

  @override
  String get projectAddRemoteProject => 'إضافة مشروع بعيد';

  @override
  String get projectConnect => 'اتصال';

  @override
  String get projectRemoveHost => 'إزالة الاتصال';

  @override
  String get projectAddHost => 'إضافة اتصال';

  @override
  String get projectOffline => 'غير متصل';

  @override
  String get projectLegacySingleRoot => 'مجلد واحد';

  @override
  String get projectLegacyUpgradeRequired =>
      'حدّث الخادم لإنشاء المشاريع وتعديلها';

  @override
  String get projectUnresolved => 'اختر مشروعًا';

  @override
  String get projectRemoveEntry => 'إزالة من هذا الجهاز';

  @override
  String get projectAddFolder => 'إضافة مجلد إلى المشروع';

  @override
  String get projectProjects => 'المشاريع';

  @override
  String get projectTimeline => 'الخط الزمني';

  @override
  String get projectView => 'تصفية العرض';

  @override
  String get taskGroupNewGroup => 'مجموعة جديدة';

  @override
  String get taskGroupEmptyDropZoneAction => 'مهمة جديدة، أو اسحب إلى هنا.';

  @override
  String get taskGroupRenameAction => 'إعادة تسمية';

  @override
  String get taskGroupColor => 'لون المجموعة';

  @override
  String get taskGroupChangeColor => 'تغيير اللون';

  @override
  String get taskGroupMoveToGroup => 'نقل إلى مجموعة';

  @override
  String get taskGroupMoveToTop => 'نقل إلى الأعلى';

  @override
  String get taskGroupRemoveFromGroup => 'إزالة من المجموعة';

  @override
  String get taskGroupCreateFailed => 'تعذّر إنشاء المجموعة';

  @override
  String get taskGroupRenameFailed => 'تعذّرت إعادة تسمية المجموعة';

  @override
  String get taskGroupColorFailed => 'تعذّر تحديث لون المجموعة';

  @override
  String get taskGroupUngroupFailed => 'تعذّر فك تجميع المهام';

  @override
  String get taskGroupUpdateFailed => 'تعذّر تحديث ترتيب المجموعات';

  @override
  String get taskGroupView => 'حسب المجموعة';

  @override
  String get taskGroupAdd => 'مجموعة جديدة';

  @override
  String get taskGroupDefaultTitle => 'مجموعة جديدة';

  @override
  String get taskGroupMove => 'نقل إلى مجموعة';

  @override
  String get taskGroupRemove => 'إزالة من المجموعة';

  @override
  String get taskGroupNoGroups => 'لا توجد مجموعات';

  @override
  String get taskGroupFailed => 'فشل إجراء المجموعة. حاول مرة أخرى.';

  @override
  String get taskGroupRetryPlacement => 'إعادة محاولة وضع المجموعة';

  @override
  String get taskGroupExpandAll => 'توسيع كل المجموعات';

  @override
  String get taskGroupCollapseAll => 'طيّ كل المجموعات';

  @override
  String get taskGroupExpand => 'توسيع المجموعة';

  @override
  String get taskGroupCollapse => 'طيّ المجموعة';

  @override
  String get taskGroupReorder => 'اسحب لإعادة الترتيب';

  @override
  String get taskGroupNewTask => 'مهمة جديدة في المجموعة';

  @override
  String get taskGroupMenu => 'إجراءات المجموعة';

  @override
  String get taskGroupRename => 'إعادة تسمية المجموعة';

  @override
  String get taskGroupUngroup => 'فك التجميع';

  @override
  String get taskGroupEmpty => 'اسحب المهام إلى هذه المجموعة';

  @override
  String get taskGroupCron => 'المهام المجدولة';

  @override
  String get taskGroupOffPeak => 'مهام خارج أوقات الذروة';

  @override
  String get taskGroupColorGray => 'رمادي';

  @override
  String get taskGroupColorRed => 'أحمر';

  @override
  String get taskGroupColorOrange => 'برتقالي';

  @override
  String get taskGroupColorYellow => 'أصفر';

  @override
  String get taskGroupColorGreen => 'أخضر';

  @override
  String get taskGroupColorBlue => 'أزرق';

  @override
  String get taskGroupColorPurple => 'بنفسجي';

  @override
  String get projectViewByProject => 'حسب المشروع';

  @override
  String get projectViewRecentlyUpdated => 'المحدّثة مؤخرًا';

  @override
  String get projectArchived => 'المؤرشفة';

  @override
  String get projectSort => 'ترتيب المشاريع';

  @override
  String get projectManual => 'ترتيب المشاريع';

  @override
  String get projectRecent => 'النشاط الأخير';

  @override
  String get projectExpandAll => 'توسيع كل المشاريع';

  @override
  String get projectCollapseAll => 'طيّ كل المشاريع';

  @override
  String get projectNew => 'مشروع جديد';

  @override
  String get projectTasks => 'المهام';

  @override
  String get projectCreateTask => 'مهمة جديدة';

  @override
  String get projectShowMore => 'عرض المزيد';

  @override
  String get projectRestore => 'استعادة المشروع';

  @override
  String get projectEdit => 'تعديل المشروع';

  @override
  String get projectDeviceSettings => 'إعدادات الجهاز البعيد';

  @override
  String get projectDescription =>
      'جمّع المجلدات على المضيف نفسه. تحتفظ المهام الحالية بمجلد عملها.';

  @override
  String get projectName => 'اسم المشروع';

  @override
  String get projectFolders => 'مجلدات المصدر';

  @override
  String get projectPrimary => 'المجلد الأساسي';

  @override
  String get projectPrimaryBadge => 'أساسي';

  @override
  String get projectSetPrimary => 'تعيين كأساسي';

  @override
  String get projectAddSourceFolder => 'إضافة مجلد';

  @override
  String get projectRemoveFolder => 'إزالة المجلد';

  @override
  String get projectFolderPath => 'مسار المجلد';

  @override
  String get projectAdd => 'إضافة';

  @override
  String get projectBrowse => 'اختيار مجلد';

  @override
  String get projectNoFolders => 'لا توجد مجلدات مصدر في هذا المشروع';

  @override
  String get projectPrimaryRootMissing =>
      'تم حذف المجلد الرئيسي لهذا المشروع أو نقله';

  @override
  String get projectPrimaryRootUnavailable =>
      'تعذّر الوصول إلى المجلد الرئيسي لهذا المشروع';

  @override
  String get projectCancel => 'إلغاء';

  @override
  String get projectSave => 'حفظ';

  @override
  String projectRestoreDescription(String name) {
    return 'يستخدم مشروع محذوف باسم ⁨$name⁩ المجلدات نفسها. هل تريد استعادته؟';
  }

  @override
  String get projectActions => 'إجراءات المشروع';

  @override
  String get projectUnpin => 'إلغاء التثبيت';

  @override
  String get projectPin => 'تثبيت';

  @override
  String get projectDelete => 'حذف المشروع';

  @override
  String get settingsSourceCurrentProfile => 'الحالي';

  @override
  String get settingsSourceInfoVersion => 'الإصدار';

  @override
  String get settingsSourceInfoHostname => 'اسم المضيف';

  @override
  String get settingsSourceInfoOsUser => 'مستخدم النظام';

  @override
  String get settingsSourceInfoDeviceId => 'معرّف الجهاز';

  @override
  String get settingsSourceUnfinishedConnections => 'اتصالات غير مكتملة';

  @override
  String get settingsSourceClearUnfinished => 'مسح الكل';

  @override
  String get settingsSourceClearUnfinishedDescription =>
      'حذف كل سجلات الاتصالات غير المكتملة. تبقى الأجهزة التي اتصلت سابقًا.';

  @override
  String get remoteChooseLater => 'اختر لاحقًا';

  @override
  String get remoteConversationUnavailable => 'أعد الاتصال لمواصلة العمل.';

  @override
  String get remoteConversationTasksContinue =>
      'المهام الجارية على الجهاز ستستمر.';

  @override
  String get remoteConversationReconnect => 'إعادة الاتصال';

  @override
  String get remoteConversationPlaceholder =>
      'انقطع اتصال الجهاز. أعد الاتصال لمواصلة هذه المحادثة.';

  @override
  String get remoteConversationSendUnavailable =>
      'انقطع اتصال الجهاز. الإرسال غير متاح.';

  @override
  String get remoteConversationDraft => 'مسودة غير مرسلة';

  @override
  String get remoteStatusOnline => 'متصل';

  @override
  String get remoteStatusConnecting => 'جارٍ الاتصال';

  @override
  String get remoteStatusOffline => 'غير متصل';

  @override
  String get remoteStatusPending => 'يحتاج إلى انتباه';

  @override
  String get remoteStatusFailed => 'فشل الاتصال';

  @override
  String get remoteStatusUpdating => 'جارٍ التحديث';

  @override
  String get remoteStatusNeedsInstall => 'يلزم التثبيت';

  @override
  String get remoteStatusNeedsUpdate => 'يلزم التحديث';

  @override
  String get remoteStatusNeedsIdentity => 'تأكيد الجهاز الجديد';

  @override
  String get remoteStatusNeedsCredentials => 'كلمة المرور مطلوبة';

  @override
  String get remoteActionConnect => 'اتصال';

  @override
  String get remoteActionDisconnect => 'قطع الاتصال';

  @override
  String get remoteActionCancel => 'إلغاء الاتصال';

  @override
  String get remoteActionUpdateServer => 'تحديث الجهاز البعيد';

  @override
  String get remoteActionUpdateDesktop => 'تحديث تطبيق سطح المكتب';

  @override
  String get remoteActionInstall => 'تثبيت واتصال';

  @override
  String get remoteActionConfirmIdentity => 'استخدامه كجهاز جديد';

  @override
  String remoteReusedConnection(String connection) {
    return 'هذا الجهاز متصل بالفعل عبر ⁨$connection⁩. يُستخدم الاتصال الحالي الآن.';
  }

  @override
  String get remoteConnectionCancelled => 'أُلغي';

  @override
  String get remoteCancelConnection => 'إلغاء الاتصال';

  @override
  String get remoteActionCredentials => 'إدخال كلمة المرور';

  @override
  String get remoteActionEditAuth => 'تعديل كلمة المرور أو المفتاح';

  @override
  String get remoteActionEditHost => 'تعديل المضيف';

  @override
  String get remoteActionSecurity => 'عرض معلومات الأمان';

  @override
  String get remoteActionDetails => 'عرض التفاصيل';

  @override
  String get remoteActionRetry => 'إعادة المحاولة';

  @override
  String get remoteActionNone => '';

  @override
  String get remoteErrorAuthentication => 'فشلت مصادقة SSH';

  @override
  String get remoteErrorDetails => 'التفاصيل';

  @override
  String get remoteErrorHostUnreachableReason =>
      'تحقق من عنوان الجهاز والمنفذ، وتأكد من أنه يعمل ويمكن الوصول إليه.';

  @override
  String get remoteErrorConnectionTimeoutReason =>
      'لم يستجب الجهاز في الوقت المناسب. تحقق من اتصالك وأعد المحاولة.';

  @override
  String get remoteErrorHostNotFoundReason =>
      'تحقق من اسم المضيف أو جرّب عنوان IP.';

  @override
  String get remoteErrorHostKeyChangedReason =>
      'هوية الجهاز تختلف عن السجل المحفوظ. تحقق منها مع المسؤول قبل تحديث المضيفين المعروفين.';

  @override
  String get remoteErrorDownloadFailedReason =>
      'تعذّر تنزيل حزمة التثبيت. تحقق من اتصالك وأعد المحاولة.';

  @override
  String get remoteErrorUploadFailedReason =>
      'تعذّر إرسال حزمة التثبيت إلى الجهاز. تحقق من اتصالك وأعد المحاولة.';

  @override
  String get remoteErrorPreflightFailedReason =>
      'الجهاز لا يستوفي متطلبات التثبيت. اعرض التفاصيل.';

  @override
  String get remoteErrorInstallFailedReason =>
      'لم يكتمل التثبيت. اعرض التفاصيل وأعد المحاولة.';

  @override
  String get remoteErrorSpaceInsufficientReason =>
      'حرّر مساحة على قرص الجهاز وأعد المحاولة.';

  @override
  String get remoteErrorPermissionDeniedReason =>
      'لا يستطيع المستخدم الحالي الكتابة في مجلد التثبيت. تحقق من صلاحياته.';

  @override
  String get remoteErrorConnectionCanceledReason =>
      'أُلغي الاتصال. يمكنك إعادة الاتصال في أي وقت.';

  @override
  String get remoteErrorCredentialsRequiredReason =>
      'أدخل كلمة المرور أو عبارة مرور المفتاح لهذا الاتصال.';

  @override
  String get remoteErrorAuthenticationReason =>
      'تحقق من اسم مستخدم SSH وكلمة المرور أو المفتاح الخاص وأعد المحاولة.';

  @override
  String get remoteErrorUnknownReason =>
      'تعذّر الاتصال. أعد المحاولة أو اعرض التفاصيل.';

  @override
  String get remoteErrorHostUnreachableWsl => 'تعذّر الوصول إلى توزيعة WSL';

  @override
  String get remoteErrorHostUnreachableWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorHostUnreachableDocker => 'تعذّر الوصول إلى الحاوية';

  @override
  String get remoteErrorHostUnreachableDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorConnectionTimeoutWsl => 'انتهت مهلة الاتصال بـ WSL';

  @override
  String get remoteErrorConnectionTimeoutWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorConnectionTimeoutDocker =>
      'انتهت مهلة الاتصال بالحاوية';

  @override
  String get remoteErrorConnectionTimeoutDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorHostNotFoundWsl => 'التوزيعة غير موجودة';

  @override
  String get remoteErrorHostNotFoundWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorHostNotFoundDocker => 'الحاوية غير موجودة';

  @override
  String get remoteErrorHostNotFoundDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorPreflightFailedWsl => 'فشل فحص بيئة التوزيعة';

  @override
  String get remoteErrorPreflightFailedWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorPreflightFailedDocker => 'فشل فحص بيئة الحاوية';

  @override
  String get remoteErrorPreflightFailedDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorInstallFailedWsl => 'فشل التثبيت في التوزيعة';

  @override
  String get remoteErrorInstallFailedWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorInstallFailedDocker => 'فشل التثبيت في الحاوية';

  @override
  String get remoteErrorInstallFailedDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorSpaceInsufficientWsl =>
      'لا توجد مساحة كافية في التوزيعة';

  @override
  String get remoteErrorSpaceInsufficientWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorSpaceInsufficientDocker =>
      'لا توجد مساحة كافية في الحاوية';

  @override
  String get remoteErrorSpaceInsufficientDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorPermissionDeniedWsl =>
      'لا توجد صلاحية كتابة في التوزيعة';

  @override
  String get remoteErrorPermissionDeniedWslReason =>
      'تأكد من تثبيت التوزيعة وقدرتها على العمل.';

  @override
  String get remoteErrorPermissionDeniedDocker =>
      'لا توجد صلاحية كتابة في الحاوية';

  @override
  String get remoteErrorPermissionDeniedDockerReason =>
      'تأكد من وجود الحاوية وأنها قيد التشغيل.';

  @override
  String get remoteErrorSourceServerInstallRequiredReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorSourceServerIdentityChangePendingReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorSourceServerUpgradeRequiredReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorSourceServerRunningTasksReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorWorkspaceTaskIdentityConflictReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorWorkspaceConfigConflictReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorBindCanceledReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorBindSessionMissingReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorWorkspaceDirectoryUnavailableReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorRecoveryBudgetExhaustedReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorWorkspaceMigrationPlanDivergedReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorWorkspaceSessionGenerationChangedReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorRetryableHintReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteErrorConnectionClosedReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackMissingReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackFailedReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get settingsSourceErrorSourceServerRemovePersistFailedReason =>
      'عرض التفاصيل واتباع التعليمات ثم إعادة المحاولة.';

  @override
  String get remoteContinueInBackground => 'المتابعة في الخلفية';

  @override
  String get remoteCopyLog => 'نسخ السجلات';

  @override
  String get remotePhaseSubDownloading => 'جارٍ تنزيل حزمة التثبيت';

  @override
  String get remoteRenameSaved => 'تم الحفظ';

  @override
  String get remoteRenameFailed => 'تعذّر الحفظ. حاول مرة أخرى.';

  @override
  String get remoteBoundaryHint =>
      'تستمر المهام البعيدة في العمل عندما يكون هذا الحاسوب غير متصل.';

  @override
  String get remoteDismissBoundaryHint => 'تجاهل التلميح';

  @override
  String get remoteRecentDirectories => 'الأخيرة';

  @override
  String get remoteStatusConnected => 'متصل';

  @override
  String get remoteInfoUnavailable => 'غير متاح';

  @override
  String get remoteInstallSize => 'حجم حزمة التثبيت';

  @override
  String get remoteRunningTasksUnavailable =>
      'لم يوفّر الجهاز قائمة المهام. فرض التحديث سيقاطع المهام الجارية.';

  @override
  String get remoteTransferTimeUnknown => 'جارٍ تقدير الوقت المتبقي';

  @override
  String remoteTransferTimeRemaining(num seconds) {
    return 'يتبقى نحو $seconds ث';
  }

  @override
  String get remotePhaseChannelSsh => 'جارٍ الاتصال بمضيف SSH';

  @override
  String get remotePhaseChannelWsl => 'جارٍ تشغيل التوزيعة والاتصال بها';

  @override
  String get remotePhaseChannelDocker => 'جارٍ الاتصال بالحاوية';

  @override
  String startPlanRecommendationSubagentDescription(String model) {
    return 'لدى خطة Start Plan الخاصة بك حصة متاحة لـ ⁨$model⁩. هل تريد تبديل نموذج هذا الوكيل الفرعي إلى Start Plan؟';
  }

  @override
  String get startPlanRecommendationPreferenceSaveFailed =>
      'تعذّر حفظ «عدم السؤال مرة أخرى». سنواصل بخيارك لهذه العملية.';

  @override
  String get startPlanRecommendationTitle => 'حصة Start Plan متاحة';

  @override
  String startPlanRecommendationDescription(String model) {
    return 'لا تزال لدى خطة Start Plan حصة لـ ⁨$model⁩. هل تريد استخدامها؟';
  }

  @override
  String get startPlanRecommendationSwitch => 'تبديل الخطة';

  @override
  String get startPlanRecommendationDecline => 'ليس الآن';

  @override
  String get startPlanRecommendationDismiss => 'عدم العرض مرة أخرى';

  @override
  String get occupationOnboardingStepMode => 'وضع الواجهة';

  @override
  String get occupationOnboardingModeTitle => 'اختر وضع الواجهة';

  @override
  String get occupationOnboardingModeDescription =>
      'كيف تريد أن يعرض Reev عمله؟';

  @override
  String get occupationOnboardingCoding => 'وضع البرمجة';

  @override
  String get occupationOnboardingCodingDescription =>
      'أريد رؤية الشيفرة ومخرجات الأوامر وتفاصيل التغييرات طوال عملية التطوير.';

  @override
  String get occupationOnboardingOfficeMode => 'وضع المكتب';

  @override
  String get occupationOnboardingOfficeModeDescription =>
      'أركّز على تقدّم المهام ونتائجها، دون حاجة إلى الشيفرة أو مخرجات الأوامر أو التفاصيل التقنية الأخرى.';

  @override
  String get chatOpeningWorkingForYou => 'لحظة، نعمل من أجلك…';

  @override
  String get chatOpeningPreparingConversation => 'جارٍ تجهيز محادثتك…';

  @override
  String get chatOpeningAlmostThere => 'أوشكنا على الانتهاء…';

  @override
  String get chatOpeningLoadingLatest => 'جارٍ تحميل أحدث الرسائل…';

  @override
  String get chatOpeningGatheringThoughts => 'نجمع أفكارنا…';

  @override
  String get chatOpeningRestoringContext => 'نستعيد سياقك…';

  @override
  String get chatOpeningDustingOffHistory => 'ننفض الغبار عن السجل…';

  @override
  String get chatOpeningWarmingUp => 'نُسخّن المحرك…';

  @override
  String get chatOpeningHoldTight => 'تمهّل، أوشكنا على الجاهزية…';

  @override
  String get chatOpeningGoodThings => 'الأشياء الجيدة تستحق لحظة…';

  @override
  String get chatOpeningFetchingThreads => 'نجلب محادثاتك…';

  @override
  String get chatOpeningJustAHeartbeat => 'على بُعد نبضة قلب فقط…';

  @override
  String get settingsPowerTitle => 'الطاقة والأداء';

  @override
  String get settingsPowerSubtitle =>
      'أنت تحدد مدى نشاط Reev: السرعة مقابل البطارية. يُطبَّق فورًا.';

  @override
  String get settingsPowerModePerformance => 'طاقة كاملة';

  @override
  String get settingsPowerModePerformanceHint =>
      'يبقى نشطًا بالكامل في الخلفية دون تقييد';

  @override
  String get settingsPowerModeBalanced => 'متوازن';

  @override
  String get settingsPowerModeBalancedHint =>
      'سرعة كاملة أثناء استخدامه؛ خمول خفيف عند الإغلاق';

  @override
  String get settingsPowerModeSaver => 'توفير البطارية';

  @override
  String get settingsPowerModeSaverHint =>
      'موارد دنيا؛ قد تكون الردود في الخلفية أبطأ';

  @override
  String get settingsPowerTurnNotifications => 'إشعار اكتمال الرد';

  @override
  String get settingsPowerTurnNotificationsHint =>
      'إشعار من النظام عندما ينهي الوكيل ردًا';

  @override
  String get settingsExecutionTitle => 'بيئة التنفيذ';

  @override
  String get settingsDbTitle => 'قاعدة بيانات بعيدة (وضع 2P)';

  @override
  String get settingsDbSubtitle =>
      'اربط خادم SQL بعيدًا وحلّله للقراءة فقط من المحادثة بوضع 2P. الاتصال مستقل عن Debian/Termux.';

  @override
  String get settingsDbHost => 'المضيف';

  @override
  String get settingsDbPort => 'المنفذ';

  @override
  String get settingsDbUsername => 'اسم المستخدم';

  @override
  String get settingsDbPassword => 'كلمة المرور';

  @override
  String get settingsDbDatabase => 'قاعدة البيانات';

  @override
  String get settingsDbEncrypt => 'تشفير الاتصال (TLS)';

  @override
  String get settingsDbEncryptHint =>
      'عند الإيقاف يبقى الاتصال مشفّرًا، لكن شهادة الخادم لا تُتحقق، فلا تثبت هوية الخادم.';

  @override
  String get settingsDbSystemPrompt => 'تعليمات نظام مخصصة';

  @override
  String get settingsDbSystemPromptPlaceholder =>
      'تعليمات إضافية للوكيل عند تفعيل وضع 2P (خصائص المخطط، قواعد التسمية، مصطلحات العمل…)';

  @override
  String get settingsDbSave => 'حفظ';

  @override
  String get settingsDbSaved => 'تم الحفظ';

  @override
  String get settingsDbSaveFailed => 'فشل الحفظ';

  @override
  String get settingsDbTest => 'اختبار الاتصال';

  @override
  String settingsDbTestOk(String latency, String version) {
    return 'تم الاتصال ⁨$latency⁩ مللي ثانية، SQL Server ⁨$version⁩';
  }

  @override
  String get settingsDbTestFailed => 'فشل الاتصال';

  @override
  String get settingsDbTestCertFailed =>
      'لم تتحقق شهادة الخادم مقابل جهات إصدار الشهادات العامة المضمنة في التطبيق. الشهادات العامة تعمل، أما الشهادة الموقعة ذاتيًا أو شهادة جهة داخلية فغير مدعومة بعد.';

  @override
  String get settingsDbClear => 'مسح الملف';

  @override
  String get settingsDbPasswordMissing =>
      'لم تُحفظ كلمة المرور بعد؛ يبقى وضع 2P مخفيًا حتى ينجح الاختبار وتُحفظ كلمة المرور.';

  @override
  String get settingsExecutionStatus => 'حالة الجسر';

  @override
  String settingsExecutionStatusGuestFailed(String error) {
    return 'الأوامر تُنفَّذ الآن في الصدفة المدمجة. لم تبدأ حاوية Debian: ⁨$error⁩.';
  }

  @override
  String get settingsExecutionModeAuto => 'تلقائي (Termux على هذا الجهاز)';

  @override
  String get settingsExecutionModeAutoHint =>
      'غير متاح في هذا الإصدار - يحتاج عميل SSH لا يملكه التطبيق بعد.';

  @override
  String get settingsExecutionModeCustom => 'هدف SSH مخصص';

  @override
  String get settingsExecutionModeCustomHint =>
      'غير متاح في هذا الإصدار - يحتاج عميل SSH لا يملكه التطبيق بعد.';

  @override
  String get settingsExecutionModeLocal => 'محلي (على الجهاز، دون SSH)';

  @override
  String get settingsExecutionModeLocalHint =>
      'يعمل مباشرة على الهاتف بالصدفة المدمجة. متاح دائمًا، بدون تنزيل، ويعمل دون إنترنت. لا apt ولا gcc ولا root.';

  @override
  String get settingsExecutionModeLocalDebian => 'Debian محلي (على الجهاز)';

  @override
  String get settingsExecutionModeLocalDebianHint =>
      'Debian 13 مع apt وgcc وPython حقيقية، يعمل داخل حاوية داخل التطبيق. الحاوية root داخل نفسها فقط - والتطبيق نفسه بلا root ولا يصل إلى بيانات التطبيقات الأخرى. أبطأ من المحلي.';

  @override
  String get settingsExecutionHost => 'المضيف';

  @override
  String get settingsExecutionPort => 'المنفذ';

  @override
  String get settingsExecutionUsername => 'اسم المستخدم';

  @override
  String get settingsExecutionWorkspaceRoot => 'جذر المشاريع';

  @override
  String get settingsExecutionAuthType => 'المصادقة';

  @override
  String get settingsExecutionAuthTypeKey => 'مفتاح SSH (موصى به)';

  @override
  String get settingsExecutionAuthTypePassword => 'كلمة المرور (موصى بها)';

  @override
  String get settingsExecutionPassword => 'كلمة المرور';

  @override
  String get settingsExecutionPasswordHint =>
      'اتركه فارغًا للإبقاء على الحالية';

  @override
  String get settingsExecutionPasswordNote =>
      'تُستخدم لاختبار الاتصال ولتنفيذ أوامر الوكيل (تُحفظ مشفرة على الجهاز ولا تظهر في السجلات).';

  @override
  String settingsExecutionTestAuthenticated(
      String host, String latency, String port) {
    return 'نجح تسجيل دخول SSH إلى ⁨$host:$port⁩ ونُفّذ أمر (⁨$latency⁩ مللي ثانية): المصادقة تعمل';
  }

  @override
  String settingsExecutionTestAuthFailed(String detail) {
    return 'المنفذ يستجيب لكن فشل تسجيل دخول SSH: ⁨$detail⁩';
  }

  @override
  String get settingsExecutionPasswordSavedHint =>
      'تم الحفظ. اكتب كلمة مرور جديدة لاستبدالها';

  @override
  String get settingsExecutionConnect => 'ربط التطبيق';

  @override
  String get settingsExecutionConnecting =>
      'جارٍ الاتصال… (قد تستغرق المصافحة الأولى حتى دقيقتين)';

  @override
  String settingsExecutionConnectOk(String latency) {
    return 'تأسس اتصال على مستوى التطبيق وتم التحقق منه (⁨$latency⁩ مللي ثانية): تعمل أوامر الوكيل عبره';
  }

  @override
  String get settingsExecutionConnectStill =>
      'الخدمة لا تزال تُجري المصافحة؛ حاول مرة أخرى بعد ثوانٍ (راجع connection.muxError للسجل المباشر)';

  @override
  String settingsExecutionConnectFailed(String detail) {
    return 'فشل الاتصال على مستوى التطبيق: ⁨$detail⁩';
  }

  @override
  String get settingsExecutionTest => 'اختبار بيانات الاعتماد (سريع ومباشر)';

  @override
  String get settingsExecutionSave => 'حفظ';

  @override
  String get settingsExecutionSaveFailed => 'فشل الحفظ';

  @override
  String settingsExecutionTestOk(String host, String port) {
    return 'يمكن الوصول: قبل ⁨$host:$port⁩ الاتصال';
  }

  @override
  String settingsExecutionTestFail(String detail) {
    return 'لا يمكن الوصول: ⁨$detail⁩';
  }

  @override
  String get settingsExecutionClearPin => 'مسح مفتاح المضيف المثبّت';

  @override
  String get settingsExecutionPinNote =>
      'بصمة الخادم مثبّتة (ثقة عند أول اتصال) ويُتحقق منها في كل اتصال؛ امسحها فقط إذا أعدت بناء الخادم.';

  @override
  String get appSshConnectionEstablished => 'تم إنشاء اتصال SSH دائم';

  @override
  String get sourcePickerQuestion => 'أين توجد ملفات مشروعك؟';

  @override
  String get sourcePickerPhone => 'مجلدات الهاتف (Termux)';

  @override
  String get sourcePickerPhoneHint =>
      'تصفّح مساحة تخزين الهاتف، وهي مشتركة مع Debian';

  @override
  String get sourcePickerDebian => 'داخل Debian';

  @override
  String get sourcePickerDebianHint => 'جذر المشاريع ونظام ملفات Linux';

  @override
  String get sourcePickerManualPath => 'المسار…';

  @override
  String get sourcePickerGo => 'انتقال';

  @override
  String get sourcePickerLoading => 'جارٍ التحميل…';

  @override
  String get sourcePickerEmpty => 'مجلد فارغ';

  @override
  String get sourcePickerSelect => 'اختيار هذا المجلد';

  @override
  String get sourcePickerNewFolderPlaceholder => 'اسم المجلد الجديد…';

  @override
  String get sourcePickerNewFolder => 'مجلد جديد';

  @override
  String get settingsExecutionConnectionConnected =>
      'SSH متصل؛ الاتصال الدائم يعمل';

  @override
  String get settingsExecutionConnectionDisconnected =>
      'SSH غير متصل؛ يُفتح تلقائيًا عند تشغيل التطبيق';

  @override
  String settingsExecutionConnectionLastConnected(String time) {
    return 'آخر اتصال: ⁨$time⁩';
  }

  @override
  String settingsExecutionConnectionLastUpdate(String time) {
    return 'تحديث الإعدادات: ⁨$time⁩';
  }

  @override
  String get settingsExecutionPasswordStored => 'محفوظة';

  @override
  String get chatInitializationFailed => 'فشلت التهيئة. الإرسال غير متاح.';

  @override
  String get chatInitializationRetry => 'إعادة المحاولة';

  @override
  String get chatOfficeSuggestionsSetting => 'اقتراحات المهام الاستباقية';

  @override
  String get chatOfficeSuggestionsSettingDescription =>
      'متاحة في وضع المكتب فقط.';

  @override
  String get chatPluginsBrowseMarketplace => 'تصفّح سوق الإضافات';

  @override
  String get chatPluginsLoadError =>
      'تعذّر تحميل الإضافات. أعد فتح القائمة للمحاولة مرة أخرى.';

  @override
  String get chatOfficeSuggestionsSaveError =>
      'تعذّر حفظ إعدادات الاقتراحات. حاول مرة أخرى.';

  @override
  String get chatOfficeSuggestionsRefresh => 'عرض المزيد';

  @override
  String get chatOfficeSuggestionsCloseTitle => 'إيقاف اقتراحات المهام؟';

  @override
  String get chatOfficeSuggestionsCloseDescription =>
      'يمكنك تشغيلها مرة أخرى من الإعدادات.';

  @override
  String get chatOfficeSuggestionsCloseError =>
      'تعذّر إيقاف الاقتراحات. حاول مرة أخرى.';

  @override
  String get occupationOnboardingSuggestionsHeading => 'مهام مقترحة';

  @override
  String get occupationOnboardingInfrastructure =>
      'ضمان الجودة / العمليات / الأمن';

  @override
  String get occupationOnboardingProduct => 'المنتج / المشاريع / الحلول';

  @override
  String get occupationOnboardingDesign =>
      'واجهات المستخدم / تجربة المستخدم / التصميم المرئي';

  @override
  String get occupationOnboardingCreator => 'الإعلام / صناعة المحتوى';

  @override
  String get occupationOnboardingOperations =>
      'العمليات / التجارة / خدمة العملاء';

  @override
  String get occupationOnboardingMarketing =>
      'التسويق / العلامة التجارية / العلاقات العامة';

  @override
  String get occupationOnboardingFinance => 'المالية / المحاسبة / الاستشارات';

  @override
  String get occupationOnboardingIndependent =>
      'ريادة الأعمال / العمل الحر / الشركات الفردية';

  @override
  String get occupationOnboardingAccounting => 'المحاسبة / التدقيق / الضرائب';

  @override
  String get occupationOnboardingLegal => 'القانون / الإدارة / الموارد البشرية';

  @override
  String get occupationOnboardingSkip => 'تخطي';

  @override
  String get occupationOnboardingStart => 'ابدأ';

  @override
  String get occupationOnboardingContinue => 'التالي';

  @override
  String get occupationOnboardingSaving => 'جارٍ الحفظ…';

  @override
  String get occupationOnboardingBack => 'رجوع';

  @override
  String get occupationOnboardingError => 'فشل الحفظ. حاول مرة أخرى.';

  @override
  String get occupationOnboardingStepRole => 'عملك';

  @override
  String get occupationOnboardingStepPreferences => 'التفضيلات';

  @override
  String get occupationOnboardingHeroTitle =>
      'بسيط وسريع وجاهز للبرمجة بالحدس!';

  @override
  String get occupationOnboardingHeroDescription =>
      'أنجز الأهداف المعقدة بعدة وكلاء.\nوابقَ متحكمًا أينما كنت.';

  @override
  String get occupationOnboardingTitle => 'ما مجال عملك؟';

  @override
  String get occupationOnboardingDescription => 'اختر الأقرب إلى عملك اليومي.';

  @override
  String get occupationOnboardingOffice => 'موظف مكتبي';

  @override
  String get occupationOnboardingDeveloper =>
      'البرمجيات / البيانات / الذكاء الاصطناعي';

  @override
  String get occupationOnboardingStudent => 'الطلاب / التدريس / البحث';

  @override
  String get occupationOnboardingOther => 'مهن أخرى';

  @override
  String get occupationOnboardingPreferences => 'خصّص مساعد عملك';

  @override
  String get occupationOnboardingPreferencesDescription =>
      'اختر الميزات التي تريد تفعيلها.';

  @override
  String get occupationOnboardingMigration => 'ترحيل المحادثات';

  @override
  String get occupationOnboardingMigrationDescription =>
      'رحّل سجل المحادثات من Claude Code';

  @override
  String get occupationOnboardingMemory => 'تفعيل ذاكرة مساحة العمل';

  @override
  String get occupationOnboardingMemoryDescription =>
      'دع Reev يتذكر تفضيلاتك وسياق عملك.';

  @override
  String get occupationOnboardingSuggestions =>
      'تفعيل اقتراحات المهام الاستباقية';

  @override
  String get occupationOnboardingSuggestionsDescription =>
      'اعرض الاقتراحات في المحادثات الجديدة. انقر لملء مربع الكتابة.';

  @override
  String get occupationOnboardingClose => 'الخروج من الإعداد الأولي';

  @override
  String get startupGlobalSilent => 'جارٍ تشغيل Reev';

  @override
  String get startupGlobalUpgrading => 'جارٍ ترقية البيانات المحلية';

  @override
  String get startupGlobalInitializing => 'جارٍ تهيئة البيانات المحلية';

  @override
  String get startupGlobalWaiting => 'بانتظار تجهيز قاعدة البيانات';

  @override
  String get startupGlobalSaving => 'جارٍ حفظ التحديثات';

  @override
  String get startupGlobalFinishing => 'جارٍ إنهاء التشغيل';

  @override
  String get startupGlobalServicesFailed =>
      'البيانات المحلية جاهزة، لكن تعذّر تشغيل خدمات التطبيق. انسخ التشخيص، ثم اخرج وأعد فتح Reev.';

  @override
  String get startupGlobalStarting => 'جارٍ تجهيز البيانات المحلية';

  @override
  String get startupGlobalPreparingHostStorage => 'جارٍ تجهيز فهرس المهام';

  @override
  String get startupGlobalPreparingSessionStorage => 'جارٍ تجهيز سجل المحادثات';

  @override
  String get startupGlobalStartingServices => 'جارٍ تشغيل Reev';

  @override
  String get startupGlobalReady => 'البيانات المحلية جاهزة';

  @override
  String get startupGlobalFailed => 'فشل تجهيز التشغيل';

  @override
  String get startupGlobalFailedReason => 'تعذّر إكمال بدء التشغيل.';

  @override
  String get startupGlobalHelp =>
      'سيُفتح Reev عند انتهاء التجهيز. قد تستغرق السجلات الكبيرة وقتًا أطول. أبقِ التطبيق قيد التشغيل.';

  @override
  String get startupGlobalDiagnostic => 'معرّف التشخيص';

  @override
  String get startupGlobalCopy => 'نسخ التشخيص';

  @override
  String get startupGlobalExit => 'خروج';

  @override
  String get startupGlobalCopied => 'تم النسخ';

  @override
  String get startupGlobalCopyFailed => 'فشل النسخ. دوّن معرّف التشخيص.';

  @override
  String get startupGlobalErrorStorageFull =>
      'مساحة التخزين ممتلئة أو تم بلوغ حدّ السعة. تحقق من وحدات التخزين التي تحتوي على بياناتك والمجلدات المؤقتة للنظام. حرّر مساحة أو عدّل الحصة، ثم أعد المحاولة.';

  @override
  String get startupGlobalErrorPermissionDenied =>
      'قاعدة البيانات غير قابلة للكتابة. تحقق من أذونات مجلدات البيانات والمجلدات المؤقتة، ثم أعد المحاولة.';

  @override
  String get startupGlobalErrorIoError =>
      'فشلت عملية الإدخال والإخراج لقاعدة البيانات. تحقق من القرص أو اتصال التخزين، ثم أعد المحاولة.';

  @override
  String get startupGlobalErrorOutOfMemory =>
      'فشل تخصيص ذاكرة أثناء تجهيز البيانات. أغلق التطبيقات الأخرى لتحرير الذاكرة، ثم أعد المحاولة.';

  @override
  String get startupGlobalErrorCorrupt =>
      'يبدو أن قاعدة البيانات تالفة. احتفظ ببياناتك وبالتشخيص وتواصل مع الدعم. لا تحذف قاعدة البيانات.';

  @override
  String get startupGlobalErrorChecksumMismatch =>
      'سجلات الترحيل لا تطابق إصدار التطبيق هذا. احتفظ ببياناتك وبالتشخيص وتواصل مع الدعم.';

  @override
  String get startupGlobalErrorOpenFailed =>
      'تعذّر فتح قاعدة البيانات. تحقق من وجود مجلد البيانات وإمكانية الوصول إليه، ثم أعد المحاولة.';

  @override
  String get startupGlobalErrorLockTimeout =>
      'انتهت مهلة انتظار قفل الكتابة في قاعدة البيانات. ربما توجد عملية Reev أو CLI أخرى تحدّث البيانات. أعد المحاولة بعد انتهائها.';

  @override
  String get startupGlobalErrorSqlFailed =>
      'لم يكتمل التجهيز. انسخ التشخيص وافحص السجلات. عالج المشكلة ثم أعد المحاولة يدويًا. لن يعيد التطبيق المحاولة تلقائيًا.';

  @override
  String get startupGlobalErrorStartupStatusTimeout =>
      'لم تصل أي حالة تشغيل. اخرج وأعد فتح Reev. إذا فشل مجددًا، زوّد الدعم بالتشخيص.';

  @override
  String get startupGlobalErrorTransportClosed =>
      'انتهت عملية التجهيز أو انقطع اتصالها. اخرج وأعد فتح Reev لفحص سجلات الترحيل مرة أخرى.';

  @override
  String get startupGlobalErrorUnsupportedRuntime =>
      'الوكيل المُعدّ لا يدعم تجهيز التخزين. استعد الوكيل المضمَّن، ثم أعد فتح Reev.';

  @override
  String get startupDatabaseChecking => 'جارٍ فحص السجل';

  @override
  String get startupDatabaseWaitingForLock =>
      'بانتظار نافذة أخرى لتجهيز البيانات';

  @override
  String get startupDatabaseMigrating => 'جارٍ ترقية السجل';

  @override
  String get startupDatabaseCommitting => 'جارٍ حفظ الترقية';

  @override
  String get startupDatabaseReady => 'السجل جاهز';

  @override
  String get startupDatabaseFailed => 'تعذّر تجهيز السجل';

  @override
  String get startupDatabaseHelp =>
      'ستُفتح مساحة العمل عند الجاهزية. أبقِ التطبيق قيد التشغيل.';

  @override
  String get startupDatabaseFailedHelp =>
      'تم الاحتفاظ بقاعدة البيانات الأصلية. افحص سجلات التشخيص، وعالج المشكلة، ثم أعد المحاولة.';

  @override
  String startupDatabaseElapsed(num minutes, num seconds) {
    return 'المدة المنقضية: $minutes د $seconds ث';
  }

  @override
  String get startupDatabaseLongRunning =>
      'قد تستغرق السجلات الكبيرة وقتًا أطول. لا يزال التطبيق بانتظار انتهاء قاعدة البيانات.';

  @override
  String get rewardsTitle => 'المكافآت';

  @override
  String get rewardsMenuTitle => 'ادعُ صديقًا';

  @override
  String get rewardsMenuBadge => 'المكافآت';

  @override
  String get rewardsLoadFailed =>
      'تعذّر تحميل هذه الصفحة. يرجى إعادة المحاولة.';

  @override
  String get rewardsOpenWebsite => 'فتح الموقع';

  @override
  String bashOutputOpen(String title) {
    return 'عرض مخرجات ⁨$title⁩';
  }

  @override
  String get bashOutputFullFile => 'ملف المخرجات الكامل';

  @override
  String get bashOutputRetry => 'إعادة المحاولة';

  @override
  String get bashOutputEmpty => 'لا توجد مخرجات بعد';

  @override
  String get bashOutputStatusRunning => 'قيد التشغيل';

  @override
  String get bashOutputErrorUnavailable => 'المهمة أو الجلسة غير متاحة';

  @override
  String get bashOutputErrorUnsupported =>
      'بيئة التشغيل هذه لا تدعم المخرجات في الخلفية';

  @override
  String get bashOutputErrorReadFailed => 'تعذّرت قراءة ملف المخرجات';

  @override
  String get bashOutputErrorQueryFailed => 'تعذّر الاتصال ببيئة تشغيل المهمة';

  @override
  String get purchaseEntryLoading => 'جارٍ تحميل الخطط…';

  @override
  String get purchaseEntryRetry => 'تعذّر تحميل الخطط. أعد المحاولة';

  @override
  String get botsRuntimeDeliveryFailed => 'فشل تسليم رد البوت';

  @override
  String get botsRuntimeDeliveryFailedDescription =>
      'تعذّر تسليم الرسالة. شارك التفاصيل أدناه لاستكشاف الخطأ. يزول هذا الإشعار بعد الإرسال الناجح التالي.';

  @override
  String get chatSelectionsPreviewSideBlocked =>
      'عالج الطلبات المعلقة في المهمة الرئيسية أو المحادثة الجانبية أولًا.';

  @override
  String get chatSelectionsPreviewSideUnavailable =>
      'استخدم مهمة رئيسية قابلة للتحرير تدعم المحادثات الجانبية.';

  @override
  String chatSelectionsFile(String name) {
    return '⁨$name⁩ · تحديد';
  }

  @override
  String get chatPreviewCardsOpenExternalFailed =>
      'تعذّر فتح هذا الملف في المتصفح';

  @override
  String get settingsModelProviderConnectionModeSwitchToStartPlan =>
      'التبديل إلى Start Plan';

  @override
  String get chatComposerContextSearchHint =>
      'اكتب للبحث في الإضافات والملفات والمحادثات';

  @override
  String get chatComposerContextShortcut => 'إضافة سياق';

  @override
  String get chatComposerCapabilityShortcut => 'اختيار القدرات';

  @override
  String get chatComposerSkillShortcut => 'اختيار المهارات';

  @override
  String get chatComposerAddSection => 'إضافة';

  @override
  String get chatComposerAddWorkflow => 'مسار عمل';

  @override
  String get chatComposerAttachment => 'المرفقات';

  @override
  String get chatPermissionFeedbackAriaLabel =>
      'ملاحظات اختيارية للنموذج عند الرفض';

  @override
  String get chatPermissionFeedbackPlaceholder =>
      'أخبر النموذج بما يفعله بدلًا من ذلك...';

  @override
  String get offPeakChatCreatedDefaultTitle => 'مهمة وقت الخمول';

  @override
  String get offPeakChatCreatedQueued => 'في الطابور لحوسبة وقت الخمول';

  @override
  String offPeakChatCreatedQueuedAt(String position) {
    return 'رقم ⁨$position⁩ في الطابور';
  }

  @override
  String get offPeakChatCreatedOpen => 'الانتقال إلى مهام وقت الخمول';

  @override
  String get settingsComputerUseDisabledToast =>
      'استخدام الحاسوب معطّل. تتطلب المحادثات الحالية إعادة تشغيل Reev ليسري ذلك.';

  @override
  String get settingsModelProviderConnectionUnavailableNotice =>
      'الخطة الحالية غير متاحة.';

  @override
  String settingsModelProviderSwitchConnection(String connection) {
    return 'التبديل إلى «⁨$connection⁩»';
  }

  @override
  String get settingsModelProviderConnectionSuggestionStale =>
      'تغيّرت إتاحة الخطة. اختر اتصالًا في إعدادات النموذج.';

  @override
  String get settingsModelProviderConnectionSwitchFailed =>
      'تعذّر تبديل الخطط. الاتصال الأصلي لم يتغير. أعد المحاولة.';

  @override
  String get settingsModelProviderConnectionUnavailable =>
      'الاتصال المحدد غير متاح. اختر اتصالًا آخر.';

  @override
  String get settingsModelProviderNavigationUnavailable =>
      'المزوّد المطلوب غير متاح. اختر مزوّدًا آخر.';

  @override
  String get marketingTouchIdle => 'جاهز';

  @override
  String get marketingTouchVerifying => 'جارٍ التحقق…';

  @override
  String get marketingTouchSubmitting => 'جارٍ المعالجة…';

  @override
  String get marketingTouchPreparing => 'نجح الإجراء. جارٍ تجهيز النتيجة…';

  @override
  String get marketingTouchFailed => 'فشل الإجراء. يرجى المحاولة لاحقًا.';

  @override
  String get marketingTouchUncertain =>
      'تعذّر تأكيد النتيجة. تحقق من مزاياك لاحقًا. لن يُعاد هذا الإجراء في هذه الجلسة لتجنب الإرسال المكرر.';

  @override
  String get marketingTouchSucceeded => 'نجح الإجراء';

  @override
  String workspaceContextLastActivity(String time) {
    return 'آخر نشاط ⁨$time⁩';
  }

  @override
  String get botsPrivateDeliveryRetry => 'إعادة إرسال الرد';

  @override
  String get botsPrivateDeliveryRetryHint =>
      'يعيد إرسال الرد كاملًا كنص. قد يتكرر المحتوى الذي وصل بالفعل.';

  @override
  String get botsPrivateDeliveryRetryFailed =>
      'فشل الإرسال. تحقق من تفاصيل الخطأ قبل إعادة المحاولة.';

  @override
  String get botsBoundGroupsTitle => 'المجموعات المرتبطة';

  @override
  String botsBoundGroupsToggle(String name) {
    return 'تفعيل المجموعة: ⁨$name⁩';
  }

  @override
  String get botsBoundGroupsLoading => 'جارٍ تحميل المجموعات…';

  @override
  String get botsBoundGroupsEmpty =>
      'لا توجد مجموعات مرتبطة. اذكر البوت مع /enable في مجموعة لإضافتها هنا.';

  @override
  String get botsBoundGroupsBotOff =>
      'البوت متوقف. فعّله لتغيير مفاتيح المجموعات.';

  @override
  String get botsBoundGroupsLoadFailed =>
      'تعذّر تحميل المجموعات. حدّث للمحاولة مرة أخرى.';

  @override
  String get botsBoundGroupsSaveFailed =>
      'تعذّر تأكيد تغيير المجموعة. حدّث وأعد المحاولة.';

  @override
  String get botsBoundGroupsRefresh => 'تحديث';

  @override
  String get botsTopicOpen => 'فتح الموضوع في Feishu / Lark';

  @override
  String get botsTopicDetails => 'تفاصيل الموضوع';

  @override
  String get botsTopicLoading => 'جارٍ تحميل السياق…';

  @override
  String get botsTopicUnavailable => 'السياق غير متاح. حاول لاحقًا.';

  @override
  String get botsTopicHistoryOn => 'ستقرأ الإشارة التالية نقاش الموضوع الجديد.';

  @override
  String get botsTopicHistoryOff =>
      'سجل الموضوع متوقف؛ لا يُرسل إلا الطلب الحالي والمراجع الصريحة.';

  @override
  String get botsTopicContext => 'خلفية الدورة وملخصها';

  @override
  String get botsTopicCorrection =>
      'أرسل التصحيحات كطلب جديد. تُحفظ السجلات الأصلية.';

  @override
  String get botsGroupSyncing => 'تتم مزامنة الردود مع مجموعة Feishu/Lark';

  @override
  String get botsGroupPaused => 'تم إيقاف مزامنة المجموعة مؤقتًا';

  @override
  String get botsGroupSharedWorkspace => 'يشترك الأعضاء في ملفات مساحة العمل.';

  @override
  String get botsGroupDeliveryUnknown => 'تسليم Feishu غير مؤكد';

  @override
  String get botsGroupDeliveryFailed => 'فشل تسليم Feishu';

  @override
  String get botsGroupConfirmReceived => 'تم التحقق: وصلت';

  @override
  String get botsGroupConfirmNotReceived => 'تم التحقق: لم تصل';

  @override
  String get botsGroupResend => 'إعادة إرسال النتيجة';

  @override
  String get botsGroupProviderFeishu => 'Feishu';

  @override
  String get manualClaimPlanBannerAria => 'خطة تجريبية قابلة للمطالبة';

  @override
  String get manualClaimPlanBannerTag => 'عرض لفترة محدودة';

  @override
  String get manualClaimPlanBannerUnitTokens => 'رموز';

  @override
  String manualClaimPlanBannerSubtitleDaily(String model) {
    return 'مكافأة يومية لنموذج ⁨$model⁩';
  }

  @override
  String manualClaimPlanBannerSubtitleOneTime(String model) {
    return 'مكافأة لمرة واحدة لنموذج ⁨$model⁩';
  }

  @override
  String manualClaimPlanClaimTicketBenefit(
      num amount, String model, String unit) {
    return '⁨$model⁩ $amount ⁨$unit⁩';
  }

  @override
  String manualClaimPlanClaimTicketBenefitDaily(
      num amount, String model, String unit) {
    return '⁨$model⁩ يوميًا $amount ⁨$unit⁩';
  }

  @override
  String get manualClaimPlanBannerPeriodDaily => 'يوميًا';

  @override
  String get manualClaimPlanBannerPeriodOneTime => 'مرة واحدة';

  @override
  String get manualClaimPlanBannerBonus => 'مكافأة';

  @override
  String get manualClaimPlanBannerClose => 'إغلاق العرض';

  @override
  String get manualClaimPlanBannerClaim => 'مطالبة';

  @override
  String get manualClaimPlanBannerDismissConfirmTitle => 'ستفوّت فرصة المطالبة';

  @override
  String get manualClaimPlanBannerDismissConfirmDescription =>
      'فرص المطالبة بهذا العرض محدودة. إذا أغلقته فقد تفوّت هذه الفرصة. هل تريد المطالبة به الآن؟';

  @override
  String get manualClaimPlanBannerDismissConfirmClaim => 'المطالبة الآن';

  @override
  String get manualClaimPlanBannerDismissConfirmClose => 'إغلاق على أي حال';

  @override
  String manualClaimPlanClaimSuccessTitle(String plan) {
    return 'أصبح لديك وصول إلى ⁨$plan⁩';
  }

  @override
  String get manualClaimPlanClaimSuccessDescription =>
      'Start Plan جاهزة للاستخدام.';

  @override
  String get manualClaimPlanClaimSuccessDescriptionPrefix => '';

  @override
  String get manualClaimPlanClaimSuccessDescriptionSuffix =>
      ' جاهزة للاستخدام.';

  @override
  String get manualClaimPlanClaimSuccessPendingDescriptionPrefix => '';

  @override
  String get manualClaimPlanClaimSuccessPendingDescriptionBeforeTime =>
      ' ستتوفر في ';

  @override
  String get manualClaimPlanClaimSuccessPendingDescriptionAfterTime => '.';

  @override
  String get manualClaimPlanClaimFailureTitle => 'فشلت المطالبة';

  @override
  String get manualClaimPlanClaimFailureNotFound => 'هذه الخطة غير موجودة.';

  @override
  String get manualClaimPlanClaimFailureUnavailable =>
      'انتهى هذا العرض أو أنه غير متاح.';

  @override
  String get manualClaimPlanClaimFailureAlreadyClaimed =>
      'لقد طالبت بهذه الخطة بالفعل.';

  @override
  String get manualClaimPlanClaimFailureIneligible =>
      'حسابك أو إصدار التطبيق غير مؤهل لهذا العرض.';

  @override
  String get manualClaimPlanClaimFailureQuotaExhausted =>
      'استُنفدت حصة المطالبة لهذا اليوم.';

  @override
  String get manualClaimPlanClaimFailureQuotaExhaustedNextTime =>
      'استُنفدت حصة المطالبة لهذا اليوم. يرجى المراجعة في المرة القادمة.';

  @override
  String get manualClaimPlanClaimFailureQuotaExhaustedTomorrow =>
      'استُنفدت حصة المطالبة لهذا اليوم. يرجى المحاولة غدًا.';

  @override
  String get manualClaimPlanClaimFailureInvalidRequest =>
      'طلب مطالبة غير صالح. حدّث الصفحة وحاول مرة أخرى.';

  @override
  String get manualClaimPlanClaimFailureLoginRequired =>
      'سجّل الدخول قبل المطالبة بهذه الخطة.';

  @override
  String get manualClaimPlanClaimFailureGeneric =>
      'فشلت المطالبة. يرجى المحاولة لاحقًا.';

  @override
  String get manualClaimPlanClaimStartUsingUnavailable =>
      'Start Plan ليست جاهزة بعد. لم تتغير إعدادات النموذج لديك؛ حدّث الصفحة وحاول لاحقًا.';

  @override
  String get manualClaimPlanClaimDialogConfirm => 'ابدأ الاستخدام';

  @override
  String get manualClaimPlanClaimDialogModelSettings => 'عرض الخطة';

  @override
  String get manualClaimPlanClaimDialogAcknowledge => 'فهمت';

  @override
  String get manualClaimPlanClaimDialogStartsAt => 'تبدأ';

  @override
  String get manualClaimPlanClaimDialogEndsAt => 'صالحة حتى';

  @override
  String get manualClaimPlanClaimDialogReplay => 'إعادة تشغيل حركة التذكرة';

  @override
  String get manualClaimPlanClaimShareLabel => 'نسخ ومشاركة';

  @override
  String get manualClaimPlanClaimShareClose => 'إغلاق المشاركة';

  @override
  String get manualClaimPlanClaimShareGetImage => 'الحصول على الصورة';

  @override
  String get manualClaimPlanClaimShareSaveImage => 'حفظ الصورة';

  @override
  String get manualClaimPlanClaimShareCopyImage => 'نسخ الصورة';

  @override
  String get manualClaimPlanClaimShareCopyText => 'نسخ النص';

  @override
  String get manualClaimPlanClaimShareCopyTextSucceeded => 'تم نسخ النص';

  @override
  String get manualClaimPlanClaimShareCopyImageSucceeded => 'تم نسخ الصورة';

  @override
  String get manualClaimPlanClaimShareActionFailed =>
      'فشل إجراء المشاركة. يرجى المحاولة مرة أخرى.';

  @override
  String manualClaimPlanClaimShareTwitterText(String subtitle) {
    return 'طالبت بـ ⁨$subtitle⁩ على Reev. نزّل Reev وثبّته لتطالب بالعرض الخاص بك. https://zcode.z.ai';
  }

  @override
  String get manualClaimPlanClaimShareTwitterTextLabel => 'نص منشور Twitter/X';

  @override
  String get commonLoading => 'جارٍ التحميل...';

  @override
  String get commonListSeparator => '، ';

  @override
  String get commonGenerating => 'جارٍ الإنشاء...';

  @override
  String get commonConnecting => 'جارٍ الاتصال...';

  @override
  String get commonCancel => 'إلغاء';

  @override
  String get commonRetry => 'إعادة المحاولة';

  @override
  String get commonClose => 'إغلاق';

  @override
  String get commonGotIt => 'فهمت';

  @override
  String get chatPlanRemoveMarker => 'إزالة الخطة من الإرسال التالي';

  @override
  String get commonConfirm => 'تأكيد';

  @override
  String get commonMore => 'المزيد';

  @override
  String get commonRefresh => 'تحديث';

  @override
  String get commonOpen => 'فتح';

  @override
  String get commonSave => 'حفظ';

  @override
  String get commonSaveChanges => 'حفظ التغييرات';

  @override
  String get commonSaving => 'جارٍ الحفظ...';

  @override
  String get commonDelete => 'حذف';

  @override
  String get conversationSharePopoverTitle => 'مشاركة المحادثة';

  @override
  String get conversationShareRangeLabel => 'المحتوى المشارَك';

  @override
  String conversationShareRangeAll(num count) {
    return 'كل الدورات المكتملة · $count';
  }

  @override
  String conversationShareRangeSelected(num count) {
    return 'تم تحديد $count';
  }

  @override
  String get conversationShareRangeLocate => 'تحديد موضع المحادثة';

  @override
  String get conversationShareRangeAdjust => 'تعديل';

  @override
  String get conversationShareRangeConfirm => 'تأكيد';

  @override
  String get conversationShareTrigger => 'مشاركة';

  @override
  String get conversationShareArtifactNotIncluded => 'لم يُدرج هذا الناتج';

  @override
  String get conversationShareArtifactSourceUnavailable => 'المصدر غير متاح';

  @override
  String get conversationShareArtifactUnsupported =>
      'غير مدعوم في هذه المشاركة';

  @override
  String get conversationShareArtifactLimitExceeded =>
      'تم تجاوز حد حجم المشاركة';

  @override
  String get conversationShareArtifactDashboardUnavailable =>
      'لوحة المعلومات غير متاحة';

  @override
  String get conversationShareArtifactDashboardInvalid =>
      'تعذّر عرض لوحة المعلومات';

  @override
  String get conversationShareArtifactOpenDownload => 'فتح / تنزيل';

  @override
  String get conversationShareArtifactOpenFile => 'فتح الملف';

  @override
  String get conversationShareArtifactResourceUnavailable => 'المورد غير متاح';

  @override
  String get conversationShareArtifactPreviewFailed =>
      'فشلت المعاينة؛ جرّب فتح الملف';

  @override
  String get conversationShareArtifactLoading => 'جارٍ التحميل…';

  @override
  String get conversationShareWorkflowUnavailable =>
      'لقطة مسار العمل غير متاحة';

  @override
  String get conversationShareWorkflowPartial =>
      'بعض بيانات مسار العمل غير متاحة في هذه اللقطة';

  @override
  String get conversationShareCapturedSnapshot => 'لقطة وقت المشاركة';

  @override
  String get conversationShareReadonlyHistory => 'الاستدلال';

  @override
  String get conversationShareReadonlyComputerUse => 'استخدام الحاسوب';

  @override
  String get conversationShareReadonlyExplore => 'الاستكشاف';

  @override
  String get conversationShareReadonlyExecute => 'التنفيذ';

  @override
  String get conversationShareReadonlyChanges => 'التغييرات';

  @override
  String get conversationShareReadonlyArtifactPreview => 'تنزيل الملف';

  @override
  String get conversationShareReadonlyMarkerCompact => 'تم ضغط السياق';

  @override
  String get conversationShareReadonlyMarkerModelChange => 'تم تبديل النموذج';

  @override
  String get conversationShareReadonlyUnsupportedRows =>
      'يتطلب بعض المحتوى إصدارًا أحدث من Reev';

  @override
  String get conversationShareWorkflowSnapshot =>
      'لقطة وقت تنفيذ الأداة؛ لا تُحدَّث مباشرةً';

  @override
  String get conversationShareShareTitle => 'عنوان المشاركة';

  @override
  String get conversationSharePermissionLabel => 'الوصول';

  @override
  String get conversationSharePermissionPrivate => 'أنا فقط';

  @override
  String get conversationSharePermissionLinkViewer => 'الرابط: للعرض فقط';

  @override
  String get conversationSharePermissionLinkViewerSummary =>
      'الرابط: للعرض فقط';

  @override
  String get conversationSharePermissionLinkEditor => 'الرابط: استيراد ومتابعة';

  @override
  String get conversationSharePermissionLinkEditorSummary =>
      'الرابط: استيراد ومتابعة';

  @override
  String get conversationSharePermissionPrivateSummary => 'أنا فقط';

  @override
  String get conversationShareOpenLink => 'فتح صفحة المشاركة';

  @override
  String get conversationShareResultTitle => 'تم إنشاء المشاركة';

  @override
  String get conversationShareResultOpenInBrowser => 'العرض في المتصفح';

  @override
  String get conversationShareResultDismiss => 'إغلاق نتيجة المشاركة';

  @override
  String get conversationShareGeneratingLink => 'جارٍ إنشاء رابط المشاركة';

  @override
  String get conversationShareCopyLink => 'نسخ الرابط';

  @override
  String get conversationShareCopySucceeded => 'تم نسخ رابط المشاركة';

  @override
  String get conversationSharePublishSucceeded => 'تم إنشاء رابط المشاركة';

  @override
  String conversationSharePublishSucceededWithSkips(num count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تم إنشاء رابط المشاركة؛ تم تخطي $count ملف',
      many: 'تم إنشاء رابط المشاركة؛ تم تخطي $count ملفًا',
      few: 'تم إنشاء رابط المشاركة؛ تم تخطي $count ملفات',
      two: 'تم إنشاء رابط المشاركة؛ تم تخطي ملفين',
      one: 'تم إنشاء رابط المشاركة؛ تم تخطي ملف واحد',
      zero: 'تم إنشاء رابط المشاركة؛ لم يُتخطَّ أي ملف',
    );
    return '$_temp0';
  }

  @override
  String get conversationShareCopyFailed => 'تعذّر نسخ رابط المشاركة';

  @override
  String get conversationShareErrorServiceUnavailable =>
      'خدمة المشاركة غير متاحة مؤقتًا. حاول لاحقًا.';

  @override
  String get conversationShareErrorSafetyCheckRejected =>
      'لم يجتز المحتوى فحص الأمان. عدّل المحادثة أو الملفات المحددة.';

  @override
  String get conversationShareErrorSafetyCheckUnavailable =>
      'خدمة فحص الأمان غير متاحة. حاول لاحقًا.';

  @override
  String get conversationShareErrorPreparationNotFound =>
      'تجهيز المشاركة لم يعد متاحًا. أنشئ رابطًا جديدًا.';

  @override
  String get conversationShareErrorPreparationExpired =>
      'انتهت صلاحية تجهيز المشاركة. أنشئ رابطًا جديدًا.';

  @override
  String get conversationShareImportNotAllowed =>
      'هذه المشاركة للعرض فقط. اطلب من صاحبها تفعيل الاستيراد.';

  @override
  String get conversationShareImportUnsupportedVersion =>
      'تنسيق هذه المشاركة غير مدعوم. حدّث Reev.';

  @override
  String get conversationShareIssueRuleLabel => 'قاعدة التحقق';

  @override
  String get conversationShareIssuePathLabel => 'مسار الحقل';

  @override
  String get conversationShareIssueFieldLabel => 'الحقل';

  @override
  String get conversationShareIssueRowLabel => 'صف المحتوى (بدءًا من 1)';

  @override
  String get conversationShareIssueRowKindLabel => 'نوع المحتوى';

  @override
  String get conversationSharePublishFailed =>
      'تعذّر إنشاء رابط المشاركة. حاول مرة أخرى.';

  @override
  String get conversationShareErrorAuthenticationRequired =>
      'سجّل الدخول إلى Reev قبل المشاركة. إذا كنت مسجّلًا بالفعل، فسجّل الدخول مرة أخرى وأعد المحاولة.';

  @override
  String get conversationShareErrorFeatureDisabled =>
      'المشاركة غير متاحة حاليًا. حاول لاحقًا.';

  @override
  String get conversationShareErrorArtifactNotAllowed =>
      'نوع ملف معاين غير مدعوم للمشاركة. ألغِ تحديد تلك المحادثة وأعد المحاولة.';

  @override
  String get conversationShareErrorLimitExceeded =>
      'تتجاوز المحادثة المحددة أو ملفاتها حد المشاركة. حدّد عددًا أقل من المحادثات.';

  @override
  String get conversationShareErrorRateLimited =>
      'محاولات مشاركة كثيرة جدًا. انتظر قليلًا ثم حاول مرة أخرى.';

  @override
  String conversationShareErrorInvalidContractHttp(String status) {
    return 'أعادت خدمة المشاركة HTTP ⁨$status⁩. أعد المحاولة، وقدّم تفاصيل الخطأ إذا استمرت المشكلة.';
  }

  @override
  String get conversationShareErrorInvalidContract =>
      'تعذّر على Reev قراءة استجابة خدمة المشاركة، فلم تكتمل المشاركة. حاول لاحقًا. إذا استمر الفشل، انسخ معرّف الطلب من تفاصيل الخطأ وتواصل مع الدعم.';

  @override
  String get conversationShareIssueClientRequestIdLabel => 'معرّف طلب العميل';

  @override
  String get conversationShareIssueCodeLabel => 'رمز الخطأ';

  @override
  String get conversationShareErrorNetwork =>
      'انقطع اتصال المشاركة أو انتهت مهلته. تحقق من الشبكة وأعد المحاولة.';

  @override
  String get conversationShareErrorSafetyCheckTimeout =>
      'استغرق فحص أمان المشاركة وقتًا طويلًا. حاول لاحقًا.';

  @override
  String get conversationShareErrorInvalidSelection =>
      'تغيّرت المحادثة المحددة. أعد فتح لوحة المشاركة وحدّدها مرة أخرى.';

  @override
  String get conversationShareErrorInvalidConversation =>
      'لا يمكن نشر المحادثة المحددة. راجع المشكلات المحددة وأعد المحاولة.';

  @override
  String get conversationShareErrorRunningTurn =>
      'لا تزال إحدى الدورات المحددة قيد التشغيل. ألغِ تحديدها وانتظر انتهاءها قبل المشاركة.';

  @override
  String get conversationShareErrorStreamingRow =>
      'لا يزال أحد الردود المحددة قيد البث. انتظر انتهاء الدورة قبل المشاركة.';

  @override
  String get conversationShareErrorActiveToolCall =>
      'لا يزال استدعاء أداة محدد نشطًا. انتظر انتهاءه قبل المشاركة.';

  @override
  String get conversationShareErrorActiveSubagent =>
      'لا تزال مهمة فرعية محددة قيد التشغيل. انتظر انتهاءها قبل المشاركة.';

  @override
  String get conversationShareErrorInputAttachment =>
      'تعذّرت مشاركة مرفق أدخله المستخدم. تحقق من أنه لا يزال موجودًا وحاول مرة أخرى.';

  @override
  String get conversationShareErrorInlineToolImage =>
      'تحتوي دورة محددة على صورة أداة مضمّنة غير مدعومة. ألغِ تحديد تلك الدورة وأعد المحاولة.';

  @override
  String get conversationShareErrorUnsupportedTimeline =>
      'تحتوي دورة محددة على سجل فرع أو استعادة غير مدعوم. ألغِ تحديد تلك الدورة وأعد المحاولة.';

  @override
  String get conversationShareErrorUnsafeUrl =>
      'يحتوي المحتوى المحدد على عنوان ملف محلي أو مضمّن. أزله قبل المشاركة.';

  @override
  String get conversationShareErrorMissingProductTurn =>
      'المحادثة المحددة غير مكتملة. أعد فتح لوحة المشاركة وحدّد الدورة مرة أخرى.';

  @override
  String get conversationShareErrorArtifactTypeNotAllowed =>
      'نوع ملف معاين غير مسموح بمشاركته. ألغِ تحديد دورته وأعد المحاولة.';

  @override
  String get conversationShareErrorArtifactExtensionMissing =>
      'ملف معاين ليس له امتداد صالح. تحقق من الملف وأعد المحاولة.';

  @override
  String get conversationShareErrorArtifactOutsideWorkspace =>
      'ملف معاين خارج مساحة العمل الحالية. أعد إنشاءه أو انقله ثم أعد المحاولة.';

  @override
  String get conversationShareErrorArtifactChanged =>
      'تغيّر ملف معاين قبل المشاركة. أعد إنشاء ملف المعاينة وأعد المحاولة.';

  @override
  String get conversationShareErrorArtifactReadFailed =>
      'تعذّرت قراءة ملف معاين. تحقق من أنه لا يزال موجودًا ويمكن الوصول إليه، ثم أعد المحاولة.';

  @override
  String get conversationShareErrorArtifactSizeLimit =>
      'يتجاوز ملف حدّ الحجم لكل ملف. ألغِ تحديد تلك الدورة أو استخدم ملفًا أصغر، ثم أعد المحاولة.';

  @override
  String get conversationShareErrorArtifactManifest =>
      'بيان ملفات المعاينة غير مكتمل. أعد إنشاء الملف وحدّث لوحة المشاركة.';

  @override
  String get conversationShareErrorPayloadLimit =>
      'تتجاوز المحادثة أو الملفات المحددة حد المشاركة. حدّد أقل وأعد المحاولة.';

  @override
  String get conversationShareErrorDisclosureRequired =>
      'راجع المحتوى المشارَك وأكّده قبل إنشاء الرابط.';

  @override
  String get conversationShareErrorUploadFailed =>
      'الرفع غير مكتمل أو تغيّرت حالة المشاركة. حاول مرة أخرى.';

  @override
  String get conversationShareErrorConnectionUnavailable =>
      'اتصال سطح المكتب غير جاهز. أعد فتح لوحة المشاركة وحاول مرة أخرى.';

  @override
  String get conversationShareErrorNoShareableContent =>
      'لا يوجد في التحديد الحالي محتوى قابل للمشاركة. حدّد دورات مختلفة.';

  @override
  String conversationShareErrorSummary(num count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'فشلت المشاركة: تم العثور على $count مشكلة. راجع لوحة المشاركة للتفاصيل.',
      many:
          'فشلت المشاركة: تم العثور على $count مشكلة. راجع لوحة المشاركة للتفاصيل.',
      few:
          'فشلت المشاركة: تم العثور على $count مشكلات. راجع لوحة المشاركة للتفاصيل.',
      two: 'فشلت المشاركة: تم العثور على مشكلتين. راجع لوحة المشاركة للتفاصيل.',
      one:
          'فشلت المشاركة: تم العثور على مشكلة واحدة. راجع لوحة المشاركة للتفاصيل.',
      zero: 'فشلت المشاركة: لم يتم العثور على مشكلات. راجع لوحة المشاركة.',
    );
    return '$_temp0';
  }

  @override
  String conversationShareIssueArtifactTypeNotAllowed(String allowedFormats,
      String artifactDisplayName, String artifactType, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: لا يمكن مشاركة ⁨$artifactDisplayName⁩ (⁨$artifactType⁩) وسيتم تخطيه. الأنواع المدعومة: ⁨$allowedFormats⁩.';
  }

  @override
  String conversationShareIssueArtifactExtensionMissing(String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: ملف المعاينة ليس له امتداد صالح. تحقق من اسم الملف وحاول مرة أخرى.';
  }

  @override
  String conversationShareIssueArtifactOutsideWorkspace(String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: ملف المعاينة خارج مساحة العمل الحالية. انقله أو أعد إنشاءه وحاول مرة أخرى.';
  }

  @override
  String conversationShareIssueArtifactChanged(
      String artifactDisplayName, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: تغيّر ⁨$artifactDisplayName⁩ أثناء قراءته. أعد إنشاء الملف وحاول مرة أخرى.';
  }

  @override
  String get conversationShareIssueContentUnavailable =>
      'تتم مشاركة بعض محتوى مسار العمل كملخص. راجع ملاحظات التوفر في المشاركة.';

  @override
  String conversationShareIssueArtifactReadFailed(
      String artifactDisplayName, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: تعذّرت قراءة ⁨$artifactDisplayName⁩. تحقق من أنه لا يزال موجودًا ويمكن الوصول إليه.';
  }

  @override
  String conversationShareIssueInputAttachment(String turnOrdinal) {
    return 'تحتوي الدورة ⁨$turnOrdinal⁩ على مرفق أدخله المستخدم، وهو غير مدعوم في هذا الإصدار. ألغِ تحديد هذه الدورة.';
  }

  @override
  String conversationShareIssueInputAttachmentUnavailable(String turnOrdinal) {
    return 'تحتوي الدورة ⁨$turnOrdinal⁩ على مرفق أدخله المستخدم لم يعد موجودًا أو تتعذّر قراءته.';
  }

  @override
  String conversationShareIssueInlineToolImage(String turnOrdinal) {
    return 'تحتوي الدورة ⁨$turnOrdinal⁩ على صورة أداة مضمّنة لا يمكن تضمينها في مشاركة عامة.';
  }

  @override
  String conversationShareIssueRunningTurn(String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩ لا تزال قيد التشغيل. انتظر انتهاءها أو ألغِ تحديدها.';
  }

  @override
  String conversationShareIssueStreamingRow(String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩ لا تزال قيد الإنشاء. انتظر انتهاءها أو ألغِ تحديدها.';
  }

  @override
  String conversationShareIssueActiveToolCall(String turnOrdinal) {
    return 'في الدورة ⁨$turnOrdinal⁩ استدعاء أداة لم ينتهِ. ألغِ تحديد هذه الدورة.';
  }

  @override
  String conversationShareIssueActiveSubagent(String turnOrdinal) {
    return 'في الدورة ⁨$turnOrdinal⁩ مهمة فرعية قيد التشغيل. انتظر انتهاءها أو ألغِ تحديدها.';
  }

  @override
  String conversationShareIssueUnsupportedTimeline(String turnOrdinal) {
    return 'تحتوي الدورة ⁨$turnOrdinal⁩ على سجل خط زمني لا يمكن تضمينه في مشاركة عامة.';
  }

  @override
  String get conversationShareIssueNoShareableContent =>
      'لا يوجد في التحديد الحالي محتوى قابل للمشاركة. حدّد دورات مختلفة.';

  @override
  String conversationShareIssueUnsafeUrl(String turnOrdinal) {
    return 'تحتوي الدورة ⁨$turnOrdinal⁩ على عنوان ملف محلي أو مضمّن، وهو غير مدعوم. أزله وحاول مرة أخرى.';
  }

  @override
  String get conversationShareIssueMissingProductTurn =>
      'التحديد يفتقر إلى هوية دورة كاملة. أعد تحديد المحادثة.';

  @override
  String get conversationShareIssueInvalidSelection =>
      'تغيّرت الدورات المحددة. ارجع إلى التحديد واختر مرة أخرى.';

  @override
  String get conversationShareIssueInvalidConversation =>
      'المحادثة المحددة غير مكتملة. ألغِ تحديد الدورات المتأثرة وحاول مرة أخرى.';

  @override
  String get conversationShareIssueStaleConversation =>
      'تغيّرت المحادثة أثناء تجهيز المشاركة. ارجع إلى التحديد وحاول مرة أخرى.';

  @override
  String conversationShareIssueRowsLimit(String actual, num limit) {
    return 'تحتوي المحادثة على ⁨$actual⁩ صفًا، وهو أعلى من الحد $limit. قلّل الدورات المحددة.';
  }

  @override
  String conversationShareIssueArtifactCountLimit(String actual, num limit) {
    return 'تحتوي المحادثة على ⁨$actual⁩ ناتجًا، وهو أعلى من الحد $limit. قلّل الدورات المحددة.';
  }

  @override
  String conversationShareIssueArtifactSizeLimit(
      String actual, String artifactDisplayName, String limit) {
    return 'حجم ⁨$artifactDisplayName⁩ هو ⁨$actual⁩، وهو أعلى من حد الملف $limit. ألغِ تحديد الدورة أو أعد إنشاء ملف أصغر.';
  }

  @override
  String conversationShareIssueArtifactTotalSizeLimit(
      String actual, String limit) {
    return 'مجموع النواتج ⁨$actual⁩، وهو أعلى من الحد $limit. قلّل النواتج أو ألغِ تحديد الدورات المتأثرة.';
  }

  @override
  String conversationShareIssuePayloadSizeLimit(String actual, num limit) {
    return 'حجم طلب المشاركة ⁨$actual⁩، وهو أعلى من الحد $limit. قلّل الدورات أو النواتج المحددة.';
  }

  @override
  String get conversationShareIssueArtifactManifest =>
      'بيان نواتج المعاينة مكرر أو غير مكتمل. أعد إنشاء الملفات وحدّث لوحة المشاركة.';

  @override
  String conversationShareIssueArtifactProtocolNotReady(String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: تعذّر فتح ملف في هذه الدورة للمشاركة. أعد إنشاء الملف أو ألغِ تحديد الدورة.';
  }

  @override
  String conversationShareIssueUploadIncomplete(String artifactDisplayName) {
    return 'إقرار الرفع الخاص بـ ⁨$artifactDisplayName⁩ لا يطابق الملف. تأكد من أنه لم يتغير وحاول مرة أخرى.';
  }

  @override
  String get conversationShareIssueInvalidServiceResponse =>
      'أعادت خدمة المشاركة استجابة غير مقروءة. حاول لاحقًا.';

  @override
  String get conversationShareIssueUnknown =>
      'فشلت المشاركة؛ تعذّر تحديد السبب. أعد المحاولة، وقدّم تفاصيل الخطأ إذا استمرت المشكلة.';

  @override
  String get conversationShareIssueDetails => 'تفاصيل الخطأ';

  @override
  String get conversationShareIssueRequestIdLabel => 'معرّف طلب الخادم';

  @override
  String conversationShareIssueRequestId(String requestId) {
    return 'معرّف طلب الخادم: ⁨$requestId⁩';
  }

  @override
  String get conversationShareIssueRequestIdMissing =>
      'لم يتم استلام معرّف طلب الخادم.';

  @override
  String get conversationShareIssueCopyRequestId => 'نسخ معرّف الطلب';

  @override
  String get conversationShareIssueDeselectTurn => 'إلغاء تحديد هذه الدورة';

  @override
  String get conversationShareIssueRetryPreflight => 'الفحص مرة أخرى';

  @override
  String conversationShareIssueMore(num count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مشكلة أخرى غير معروضة.',
      many: '$count مشكلة أخرى غير معروضة.',
      few: '$count مشكلات أخرى غير معروضة.',
      two: 'مشكلتان أخريان غير معروضتين.',
      one: 'مشكلة واحدة أخرى غير معروضة.',
      zero: 'لا مشكلات أخرى غير معروضة.',
    );
    return '$_temp0';
  }

  @override
  String conversationShareWarningSummary(num count) {
    return 'تمت المشاركة بنجاح. تم تخطي $count ملف ولم يُدرج في الرابط.';
  }

  @override
  String conversationShareWarningArtifactSkipped(
      String artifactDisplayName, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: تعذّرت قراءة ⁨$artifactDisplayName⁩ فتم تخطيه. إذا كان ينبغي مشاركته، فأعد إنشاء الملف وشارك مرة أخرى.';
  }

  @override
  String conversationShareWarningInputAttachmentSkipped(String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: مرفق الإدخال غير مدرج في المشاركة؛ لا يزال نص الدورة مشارَكًا.';
  }

  @override
  String conversationShareWarningInputAttachmentUnavailable(
      String artifactDisplayName, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: لم يعد ⁨$artifactDisplayName⁩ موجودًا أو تتعذّر قراءته فتم تخطيه.';
  }

  @override
  String conversationShareWarningArtifactTypeSkipped(String allowedFormats,
      String artifactDisplayName, String artifactType, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal: $artifactDisplayName⁩ (⁨$artifactType⁩) غير مدعوم فتم تخطيه. الأنواع المدعومة: ⁨$allowedFormats⁩.';
  }

  @override
  String conversationShareWarningArtifactChangedSkipped(
      String artifactDisplayName, String turnOrdinal) {
    return 'الدورة ⁨$turnOrdinal⁩: تغيّر ⁨$artifactDisplayName⁩ قبل المشاركة فتم تخطيه.';
  }

  @override
  String get conversationSharePartialPanelLabel => 'حدّد المحادثات للمشاركة';

  @override
  String get conversationSharePartialEmpty => 'لا توجد محادثات مكتملة للمشاركة';

  @override
  String get conversationSharePreflightReviewIssues => 'مراجعة مشكلات المشاركة';

  @override
  String get conversationSharePreflightReviewSkipped =>
      'سيتم تخطي ملفات · التفاصيل';

  @override
  String get conversationSharePreflightReviewDeferred =>
      'تحتاج بعض الملفات إلى فحص · التفاصيل';

  @override
  String get conversationSharePartialPreflightChecking =>
      'جارٍ فحص محتوى المشاركة…';

  @override
  String get conversationSharePartialPreflightUnavailable =>
      'تعذّر فحص هذه المشاركة. اتبع التعليمات أدناه.';

  @override
  String get conversationSharePartialPreflightBlocked =>
      'لا يمكن مشاركة بعض المحتوى. عالج المشكلات أدناه أولًا.';

  @override
  String conversationSharePartialPreflightSkipped(num count) {
    return 'لن يتم تضمين $count ملف في المشاركة. سيتم تخطيها إذا تابعت.';
  }

  @override
  String get conversationSharePartialPreflightDeferred =>
      'لا يمكن فحص بعض الملفات بعد. سيُتحقق منها مرة أخرى عند النشر.';

  @override
  String get conversationSharePublishFailedTitle => 'فشل نشر المشاركة';

  @override
  String get conversationSharePublishFailedDescription =>
      'راجع سبب الفشل وتفاصيل الخطأ أدناه.';

  @override
  String get conversationSharePublishRetry => 'إعادة محاولة الإنشاء';

  @override
  String conversationSharePublishFooterMeta(String access, String selected) {
    return 'مشاركة ⁨$selected⁩ من دورات المحادثة، ⁨$access⁩';
  }

  @override
  String get conversationSharePublishFailedFooter =>
      'تم الاحتفاظ بتحديدك. راجع الخطأ وأعد المحاولة.';

  @override
  String get conversationSharePartialSelectAll => 'تحديد الكل';

  @override
  String conversationSharePartialSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total';
  }

  @override
  String get conversationSharePartialCancel => 'إلغاء';

  @override
  String get conversationSharePartialConfirm => 'إنشاء رابط مشاركة';

  @override
  String get conversationSharePartialPublishing => 'جارٍ الإنشاء…';

  @override
  String get conversationShareProgressCollecting =>
      'جارٍ جمع المحادثة والنواتج…';

  @override
  String get conversationShareProgressUploading => 'جارٍ رفع النواتج…';

  @override
  String get conversationShareProgressChecking => 'جارٍ تأكيد النشر…';

  @override
  String get conversationShareProgressCollectingFailed =>
      'فشل جمع المحادثة والنواتج';

  @override
  String get conversationShareProgressUploadingFailed => 'فشل رفع النواتج';

  @override
  String get conversationShareProgressCheckingFailed => 'فشل تأكيد النشر';

  @override
  String get conversationSharePhaseCollecting => 'تجهيز المحتوى';

  @override
  String get conversationSharePhaseUploading => 'رفع النواتج';

  @override
  String get conversationSharePhaseChecking => 'تأكيد النشر';

  @override
  String get conversationSharePhaseCollectingComplete =>
      'المحادثة والنواتج جاهزة';

  @override
  String get conversationSharePhaseUploadingComplete => 'تم رفع النواتج';

  @override
  String conversationSharePhaseUploadingActive(String completed, num total) {
    return 'جارٍ الرفع ⁨$completed⁩ / $total';
  }

  @override
  String get conversationSharePhaseCollectingPending => 'بانتظار البدء';

  @override
  String get conversationSharePhaseUploadingPending => 'بانتظار التجهيز';

  @override
  String get conversationSharePhaseCheckingPending => 'بانتظار الرفع';

  @override
  String get conversationSharePhaseFailed => 'فشل';

  @override
  String get conversationShareDisclosureDescription => 'لا توجد فحوص تلقائية.';

  @override
  String get conversationShareDisclosureCheckbox =>
      'لقد تحققت: لا توجد معلومات حساسة.';

  @override
  String get conversationShareDisclosureScopeTrigger => 'ما الذي يجب فحصه';

  @override
  String get conversationShareDisclosureScopeTitle => 'نطاق المراجعة';

  @override
  String get conversationShareDisclosureScopeReviewLabel => 'راجع هذه المجالات';

  @override
  String get conversationShareDisclosureScopeConversation =>
      'محتوى المحادثة: رسائل المستخدم وردود المساعد وعناوين المهام';

  @override
  String get conversationShareDisclosureScopeTools =>
      'مدخلات الأدوات ومخرجاتها: الأوامر والمعاملات والنتائج';

  @override
  String get conversationShareDisclosureScopeGenerated =>
      'المحتوى المُنشأ: الشيفرة والملفات ومحتوى المعاينة';

  @override
  String get conversationShareDisclosureScopeSensitiveLabel => 'تحقق بعناية';

  @override
  String get conversationShareDisclosureScopeSensitive =>
      'بيانات الاعتماد والرموز وكلمات المرور والمفاتيح الخاصة والعناوين الداخلية والمعلومات الشخصية';

  @override
  String get conversationShareDisclosureScopeNote =>
      'لا يفحص النظام هذا المحتوى ولا يحجبه تلقائيًا. راجع كل عنصر قبل المشاركة.';

  @override
  String conversationShareImportSource(String title) {
    return 'مستورد من مشاركة: ⁨$title⁩';
  }

  @override
  String get conversationShareImportDividerLabel => 'مستورد من مشاركة';

  @override
  String conversationShareImportFallbackRemoteWorkspace(
      String title, String workspacePath) {
    return 'مستورد من مشاركة: ⁨$title⁩. مساحة العمل الحالية بعيدة ولا يدعم الاستيراد ذلك بعد، لذا أُنشئت الجلسة في مساحة العمل المحلية ⁨$workspacePath⁩.';
  }

  @override
  String conversationShareImportFallbackDefaultWorkspace(
      String title, String workspacePath) {
    return 'مستورد من مشاركة: ⁨$title⁩. لم تتوفر مساحة عمل مستهدفة، لذا أُنشئت الجلسة في مساحة العمل الافتراضية ⁨$workspacePath⁩.';
  }

  @override
  String conversationShareImportDownloading(String completed, num total) {
    return 'جارٍ تنزيل الملفات المشارَكة: ⁨$completed⁩/$total';
  }

  @override
  String get conversationShareImportInstalling =>
      'جارٍ تثبيت الملفات المشارَكة';

  @override
  String get conversationShareImportCommitting =>
      'جارٍ إنشاء المحادثة المشارَكة';

  @override
  String get conversationShareImportComplete => 'اكتمل استيراد المشاركة';

  @override
  String get conversationShareImportLoginRequired =>
      'لا يمكن استيراد هذه المشاركة دون تسجيل دخول. سجّل الدخول إلى Reev وحاول مرة أخرى';

  @override
  String get conversationShareImportNotFound =>
      'المشاركة غير موجودة أو الوصول مرفوض. تحقق من الرابط وحسابك.';

  @override
  String get conversationShareImportExpired =>
      'انتهت صلاحية المشاركة. اطلب من صاحبها إنشاء مشاركة جديدة';

  @override
  String get conversationShareImportIntegrityFailed =>
      'فشل التحقق من المشاركة. اطلب من صاحبها إنشاء رابط جديد.';

  @override
  String get conversationShareImportFailed =>
      'فشل استيراد المشاركة. حاول لاحقًا؛ وإذا استمر الأمر فتواصل مع الدعم.';

  @override
  String conversationShareImportIntegrityFailedWithArtifact(
      String artifactDisplayName) {
    return 'فشل التحقق من الملف المشارَك ⁨$artifactDisplayName⁩؛ توقف الاستيراد. اطلب من صاحبها إنشاء رابط جديد.';
  }

  @override
  String conversationShareImportFailedWithArtifact(String artifactDisplayName) {
    return 'فشل تنزيل الملف المشارَك ⁨$artifactDisplayName⁩. تحقق من الشبكة وأعد المحاولة.';
  }

  @override
  String get conversationShareImportRetry => 'إعادة المحاولة';

  @override
  String get pluginCreatorAdd => 'إضافة';

  @override
  String get pluginCreatorCreate => 'إنشاء إضافة';

  @override
  String get pluginCreatorAddMarketplace => 'إضافة سوق إضافات';

  @override
  String get pluginCreatorUnavailable =>
      'منشئ الإضافات غير متاح. تحقق من الاتصال، ثم فعّل منشئ الإضافات أو استعده في السوق وأعد المحاولة.';

  @override
  String get settingsCreateAction => 'جديد';

  @override
  String get settingsResourceActionsImport => 'استيراد';

  @override
  String get settingsResourceActionsExport => 'تصدير';

  @override
  String get settingsResourceActionsMore => 'المزيد من الإجراءات';

  @override
  String get carouselPreviousSlide => 'الشريحة السابقة';

  @override
  String get carouselNextSlide => 'الشريحة التالية';

  @override
  String get quickPickTitle => 'لوحة الأوامر';

  @override
  String get quickPickDescription =>
      'ابحث عن الأوامر المتاحة في مساحة العمل هذه ونفّذها.';

  @override
  String get quickPickPlaceholder => 'اكتب أمرًا';

  @override
  String get quickPickEmpty => 'لا توجد أوامر مطابقة.';

  @override
  String quickPickCommandFailed(String error) {
    return 'فشل الأمر: ⁨$error⁩';
  }

  @override
  String get quickPickFindTitle => 'بحث في المهمة';

  @override
  String get quickPickFindDescription =>
      'ابحث في الرسائل وتغييرات الملفات في المهمة الحالية.';

  @override
  String get quickPickFindPlaceholderConversation => 'بحث في الرسائل...';

  @override
  String get quickPickFindPlaceholderChanges => 'بحث في تغييرات الملفات...';

  @override
  String get quickPickFindNoResultsConversation => 'لم يُعثر على رسائل';

  @override
  String get quickPickFindNoResultsChanges => 'لم يُعثر على تغييرات ملفات';

  @override
  String get quickPickFindEmptyConversation => 'اكتب للبحث في الرسائل';

  @override
  String get quickPickFindEmptyChanges => 'اكتب للبحث في الملفات المتغيّرة';

  @override
  String get quickPickFindPrevious => 'النتيجة السابقة';

  @override
  String get quickPickFindNext => 'النتيجة التالية';

  @override
  String get quickPickFindScopeConversation => 'بحث في الرسائل';

  @override
  String get quickPickFindScopeChanges => 'بحث في تغييرات الملفات';

  @override
  String get quickPickFindScopeTooltip =>
      'تبديل نطاق البحث بين الرسائل والملفات';

  @override
  String get quickPickSectionSuggested => 'مقترح';

  @override
  String get quickPickSectionRecommended => 'موصى به';

  @override
  String get quickPickSectionChat => 'المحادثة';

  @override
  String get quickPickSectionNavigation => 'التنقل';

  @override
  String get quickPickSectionPanels => 'اللوحات';

  @override
  String get quickPickSectionConfigure => 'الإعداد';

  @override
  String get quickPickSectionPanel => 'اللوحات';

  @override
  String get quickPickSectionConfig => 'الإعدادات';

  @override
  String get quickPickSectionApp => 'التطبيق';

  @override
  String get quickPickCommandNewTask => 'مهمة جديدة';

  @override
  String get quickPickCommandOpenWorkspace => 'فتح مساحة عمل';

  @override
  String get quickPickCommandOpenFile => 'بحث في الملفات';

  @override
  String get quickPickCommandSettings => 'الإعدادات';

  @override
  String get quickPickCommandPreviousConversation => 'المهمة السابقة';

  @override
  String get quickPickCommandNextConversation => 'المهمة التالية';

  @override
  String get quickPickCommandFind => 'بحث في المهام';

  @override
  String get quickPickCommandGoBack => 'رجوع';

  @override
  String get quickPickCommandGoForward => 'إلى الأمام';

  @override
  String get quickPickCommandSwitchThemeToDark => 'التبديل إلى السمة الداكنة';

  @override
  String get quickPickCommandSwitchThemeToLight => 'التبديل إلى السمة الفاتحة';

  @override
  String get quickPickCommandMcpServers => 'خوادم MCP';

  @override
  String get quickPickCommandPersonalization => 'التخصيص';

  @override
  String get quickPickCommandSkills => 'المهارات';

  @override
  String get quickPickCommandToggleSidebar => 'تبديل الشريط الجانبي';

  @override
  String get quickPickCommandToggleTerminal => 'تبديل الطرفية';

  @override
  String get quickPickCommandTogglePreview => 'تبديل المعاينة';

  @override
  String get quickPickCommandAddTerminalTab => 'إضافة تبويب طرفية';

  @override
  String get quickPickCommandAddBrowserTab => 'إضافة تبويب متصفح';

  @override
  String get quickPickCommandAddReviewTab => 'إضافة تبويب مراجعة';

  @override
  String get quickPickCommandToggleSidePane => 'تبديل اللوحة';

  @override
  String get quickPickCommandToggleBrowserPanel => 'إظهار/إخفاء لوحة المتصفح';

  @override
  String get quickPickCommandToggleDiffPanel => 'التبديل إلى لوحة الفروقات';

  @override
  String get quickPickCommandFeedback => 'ملاحظات';

  @override
  String get quickPickCommandMyTickets => 'ملاحظاتي';

  @override
  String get quickPickCommandCommunity => 'المجتمع';

  @override
  String get quickPickCommandProductDocs => 'وثائق المنتج';

  @override
  String get quickPickCommandLogin => 'اتصال';

  @override
  String get quickPickCommandLogout => 'قطع الاتصال';

  @override
  String get commandCenterPlaceholder => 'ابحث عن إجراءات أو مهام أو ملفات';

  @override
  String get commandCenterOpen => 'بحث';

  @override
  String get commandCenterNoResults => 'لا توجد نتائج ذات صلة';

  @override
  String get commandCenterScopeTabs => 'أقسام مركز الأوامر';

  @override
  String get commandCenterScopeAll => 'الكل';

  @override
  String get commandCenterScopeCommands => 'الإجراءات';

  @override
  String get commandCenterScopeConversations => 'المهام';

  @override
  String get commandCenterScopeFiles => 'الملفات';

  @override
  String get commandCenterHistory => 'سجل البحث';

  @override
  String get commandCenterClearHistory => 'مسح سجل البحث';

  @override
  String get commandCenterExpandHistory => 'توسيع سجل البحث';

  @override
  String get commandCenterCollapseHistory => 'طيّ سجل البحث';

  @override
  String get commandCenterSectionRecentChanges => 'التغييرات الأخيرة';

  @override
  String get commandCenterSectionRecentTasks => 'المهام الأخيرة';

  @override
  String get commandCenterSectionCommands => 'إجراءات سريعة';

  @override
  String get commandCenterSectionConversations => 'المهام';

  @override
  String get commandCenterSectionFiles => 'الملفات';

  @override
  String get commandCenterEmptyRecentChanges =>
      'لا توجد تغييرات حديثة في المهمة الحالية';

  @override
  String get commandCenterEmptyRecentTasks => 'لا توجد مهام حديثة';

  @override
  String get commandCenterMoreResults => 'عرض المزيد من النتائج';

  @override
  String get confirmDialogTaskDeleteTitle => 'حذف هذه المهمة؟';

  @override
  String confirmDialogTaskDeleteDescription(String taskTitle) {
    return 'ستتم إزالة المهمة «⁨$taskTitle⁩» من مساحة العمل هذه ولا يمكن استعادة السجل الحالي.';
  }

  @override
  String get confirmDialogArchivedTaskDeleteTitle => 'حذف هذه المهمة المؤرشفة؟';

  @override
  String get confirmDialogArchivedTaskDeleteDescription =>
      'ستتم إزالة المهام من قائمة المهام والأرشيف.';

  @override
  String get taskListDeleteAllArchived => 'حذف كل المهام المؤرشفة';

  @override
  String get taskListArchivedActions => 'إجراءات الأرشيف';

  @override
  String get taskListDeleteAllArchivedMenu => 'حذف كل المهام المؤرشفة…';

  @override
  String get taskListDeleteAllArchivedBusy => 'جارٍ المعالجة…';

  @override
  String taskListDeleteAllArchivedUnavailable(String projects) {
    return 'لا يمكن معالجة هذه المشاريع الآن: ⁨$projects⁩. حاول مرة أخرى بعد إعادة الاتصال.';
  }

  @override
  String taskListDeleteAllArchivedResult(
      String deleted, String failed, String skipped) {
    return 'تم حذف ⁨$deleted⁩، وتخطي ⁨$skipped⁩، وفشل ⁨$failed⁩.';
  }

  @override
  String get taskListDeleteAllArchivedError =>
      'فشلت العملية أو تحديث القائمة. حدّث للتحقق من المهام المتبقية.';

  @override
  String get confirmDialogTaskArchiveTitle => 'أرشفة هذه المهمة؟';

  @override
  String confirmDialogTaskArchiveDescription(String taskTitle) {
    return 'ستنتقل المهمة «⁨$taskTitle⁩» إلى قائمة الأرشيف ويمكن استعادتها لاحقًا.';
  }

  @override
  String get botsTitle => 'البوتات';

  @override
  String get botsDescription =>
      'اربط المحادثات الخارجية وخطافات الويب ببوتات Reev.';

  @override
  String get botsListTitle => 'البوتات';

  @override
  String get botsAddBot => 'بوت جديد';

  @override
  String get botsAddBinding => 'إضافة ربط';

  @override
  String get botsSetupChooseBot => 'اختيار البوت';

  @override
  String get botsSetupCreateBot => 'إنشاء بوت';

  @override
  String get botsSetupCreateAndTest => 'اختبار ومتابعة';

  @override
  String get botsSetupBindBot => 'ربط البوت';

  @override
  String get botsSetupSetBot => 'إعداد البوت';

  @override
  String get botsSetupNext => 'التالي';

  @override
  String get botsSetupFinish => 'إنهاء';

  @override
  String get botsSetupBindDescription =>
      'أنشئ رمز ربط، ثم أرسل أمر الربط في المحادثة الخاصة بالبوت.';

  @override
  String get botsSetupBindCodeCreating => 'جارٍ إنشاء رمز الربط...';

  @override
  String botsSetupBindExpiresIn(String time) {
    return 'ينتهي رمز الربط خلال ⁨$time⁩';
  }

  @override
  String get botsSetupBindRegenerating =>
      'انتهت صلاحية رمز الربط. جارٍ إنشاء رمز جديد...';

  @override
  String get botsSetupRefreshBindCode => 'تحديث الرمز';

  @override
  String botsSetupBound(num count) {
    return 'تم ربط $count مستخدم. تابع لإعداد هذا البوت.';
  }

  @override
  String botsSetupBindAdvanceIn(num seconds) {
    return 'المتابعة خلال $seconds ث.';
  }

  @override
  String get botsSetupAllowedWorkspaces => 'مساحات العمل المسموح بها';

  @override
  String get botsSetupAllowedAll => 'السماح بكل مساحات العمل (*)';

  @override
  String get botsSetupAllowedSelected => 'السماح بمساحات العمل المحددة فقط';

  @override
  String get botsSetupAllowedAllShort => 'الكل';

  @override
  String get botsSetupAllowedSelectedShort => 'المحددة';

  @override
  String get botsSetupAllowedAllDescription =>
      'يمكن لهذا البوت استخدام كل مساحات العمل المُعدّة.';

  @override
  String get botsSetupDescriptionChooseBot =>
      'اختر بوت المحادثة التابع لجهة خارجية لربطه.';

  @override
  String get botsSetupDescriptionCreateBot =>
      'أدخل بيانات اعتماد البوت أو خطاف الويب. تختبر الخطوة التالية الاتصال أولًا.';

  @override
  String get botsSetupDescriptionBindBot =>
      'أنشئ رمز ربط واربط الحساب في المحادثة الخاصة بالبوت.';

  @override
  String get botsSetupDescriptionSetBot =>
      'اضبط السياق الافتراضي ومساحات العمل المسموح بها وتفصيل الردود لدى الجهة الخارجية.';

  @override
  String get botsSetupGuideCreateTitle => 'دليل التحضير';

  @override
  String get botsSetupGuideBindTitle => 'دليل الربط';

  @override
  String get botsSetupGuideCreateNote =>
      'جهّز جانب الجهة الخارجية أولًا، ثم عد واضغط «اختبار ومتابعة».';

  @override
  String get botsSetupCallbackUrlTitle => 'عنوان رد النداء';

  @override
  String get botsSetupCallbackUrlDescriptionWebhook =>
      'ينبغي أن يرسل نظامك الخارجي ردود نداء الرسائل الواردة إلى هذا العنوان. لا تزال الردود الصادرة غير المتزامنة تستخدم عنوان خطاف الويب المُدخل على اليسار.';

  @override
  String get botsSetupCallbackUrlDescriptionWebhookBind =>
      'يستخدم ربط خطاف الويب نقطة النهاية نفسها: أرسل طلب رد نداء خاصًا إلى هنا مع text = /bind <code>.';

  @override
  String get botsSetupGuideTelegramCreate1 =>
      'افتح @BotFather في Telegram وأنشئ بوتًا جديدًا.';

  @override
  String get botsSetupGuideTelegramCreate2 =>
      'انسخ رمز HTTP API الذي يعيده BotFather والصقه في هذا النموذج.';

  @override
  String get botsSetupGuideTelegramCreate3 =>
      'من المفيد فتح المحادثة الخاصة بالبوت الآن لأن أمر الربط يجب إرساله هناك.';

  @override
  String get botsSetupGuideTelegramBind1 =>
      'ارجع إلى Telegram وافتح المحادثة الخاصة مع البوت الذي أنشأته.';

  @override
  String botsSetupGuideTelegramBind2(String command) {
    return 'إذا لم تبدأ المحادثة قط، فاضغط Start أو أرسل أي رسالة أولًا، ثم أرسل ⁨$command⁩.';
  }

  @override
  String get botsSetupGuideTelegramBind3 =>
      'عد إلى هنا بعد أن يؤكد Telegram نجاح الربط.';

  @override
  String get botsSetupGuideWeixinCreate1 =>
      'ابدأ تسجيل الدخول برمز QR في Weixin، وامسح الرمز بتطبيق Weixin، ثم أكّد على هاتفك.';

  @override
  String get botsSetupGuideWeixinCreate2 =>
      'يحفظ Reev تلقائيًا bot_token الذي يعيده iLink؛ بعد المسح، أرسل أي رسالة إلى البوت في Weixin لتفعيل المحادثة.';

  @override
  String get botsSetupGuideWeixinCreate3 =>
      'يستخدم Reev عميل iLink مدمجًا: `/⁠ilink/⁠bot/⁠getupdates` للاستطلاع الطويل و`/⁠ilink/⁠bot/⁠sendmessage` للردود.';

  @override
  String get botsSetupGuideWeixinBind1 =>
      'افتح محادثة Weixin المباشرة التي تريد ربطها.';

  @override
  String botsSetupGuideWeixinBind2(String command) {
    return 'أرسل ⁨$command⁩.';
  }

  @override
  String get botsSetupGuideWeixinBind3 =>
      'عد إلى هنا بعد نجاح الربط لإنهاء إعدادات مساحة العمل وCLI الافتراضية.';

  @override
  String get botsSetupGuideFeishuCreate1 =>
      'أنشئ تطبيقًا ذاتي البناء في وحدة تحكم مطوري Feishu/Lark وفعّل إمكانية البوت.';

  @override
  String get botsSetupGuideFeishuCreate2 =>
      'انسخ App ID وApp Secret، ثم فعّل أحداث الاتصال الدائم لـ `im.message.receive_v1` وإجراءات البطاقات.';

  @override
  String get botsSetupGuideFeishuCreate3 =>
      'اختر نطاق Feishu أو Lark المطابق هنا، ثم الصق بيانات الاعتماد في النموذج.';

  @override
  String get botsSetupGuideFeishuBind1 =>
      'ثبّت التطبيق في مستأجرك وافتح محادثة مباشرة مع البوت.';

  @override
  String botsSetupGuideFeishuBind2(String command) {
    return 'أرسل ⁨$command⁩ في تلك المحادثة المباشرة.';
  }

  @override
  String get botsSetupGuideFeishuBind3 =>
      'عد إلى هنا بعد نجاح الربط لإنهاء إعدادات مساحة العمل وCLI الافتراضية.';

  @override
  String get botsSetupGuideWebhookCreate1 =>
      'لا يتطلب وضع خطاف الويب بوتًا أصليًا في منتج الجهة الخارجية؛ يكفي أن يرسل تكاملك الرسائل إلى Reev عبر POST.';

  @override
  String get botsSetupGuideWebhookCreate2 =>
      'اضبط سرًّا مشتركًا أولًا؛ وأضف عنوان خطاف ويب صادرًا أيضًا إذا أردت دفع الردود غير المتزامنة.';

  @override
  String get botsSetupGuideWebhookCreate3 =>
      'أبقِ userId ثابتًا واحدًا لكل مستخدم خارجي ليتحول الربط والسياق المستقبلي إلى الشخص نفسه.';

  @override
  String get botsSetupGuideWebhookBind1 =>
      'أرسل رد نداء رسالة خاصة بـ POST إلى نقطة نهاية Reev `/⁠api/⁠bots/⁠webhook`.';

  @override
  String botsSetupGuideWebhookBind2(String command) {
    return 'ينبغي أن تتضمن الحمولة على الأقل botId هذا وuserId ثابتًا و`chatType: private` وأن يكون text هو ⁨$command⁩.';
  }

  @override
  String get botsSetupGuideWebhookBind3 =>
      'إذا كان البوت يستخدم سرًّا، فأرسل أيضًا `x-zcode-bot-secret`؛ ثم عد إلى هنا بعد نجاح الربط.';

  @override
  String get botsSetupFooterChoose => 'اختر بوتًا مدعومًا للمتابعة.';

  @override
  String get botsSetupFooterCreate => 'يجب أن ينجح اختبار الاتصال قبل الربط.';

  @override
  String get botsSetupTestSuccess => 'نجح اختبار الاتصال';

  @override
  String get botsSetupTestFailed => 'فشل اختبار الاتصال';

  @override
  String get botsSetupFooterBind =>
      'يسمح رمز الربط في البداية بكل مساحات العمل؛ يُحفظ النطاق النهائي بعد ذلك.';

  @override
  String get botsSetupFooterSet =>
      'يفعّل «إنهاء» البوت ويعيده إلى قائمة المضافة.';

  @override
  String get botsSetupDiscardTitle => 'تجاهل هذا البوت؟';

  @override
  String get botsSetupDiscardDescription =>
      'لم تنتهِ عملية الإعداد هذه. سيتم حذف البوت المؤقت.';

  @override
  String get botsSetupDiscardConfirm => 'تجاهل الإعداد';

  @override
  String get botsRefresh => 'تحديث البوتات';

  @override
  String get botsNamePlaceholder => 'اسم البوت';

  @override
  String get botsCredentialPlaceholder => 'ربط البوت';

  @override
  String get botsWeixinBotTokenPlaceholder =>
      'يُحفظ بعد تسجيل الدخول برمز QR؛ ويمكنك أيضًا لصق bot_token يدويًا';

  @override
  String get botsWebhookSecretPlaceholder => 'سر Webhook';

  @override
  String get botsWebhookUrlPlaceholder => 'عنوان Webhook الصادر';

  @override
  String get botsFeishuAppIdPlaceholder => 'Feishu App ID';

  @override
  String get botsFeishuAppSecretPlaceholder => 'Feishu App Secret';

  @override
  String get botsCallbackSecretPlaceholder => 'سر رد النداء';

  @override
  String get botsFeishuRegistrationTitle => 'امسح لإنشاء تطبيق';

  @override
  String get botsFeishuRegistrationDescription =>
      'امسح الرمز لإنشاء تطبيق وحفظ بيانات الاعتماد.';

  @override
  String get botsFeishuRegistrationButton => 'مسح';

  @override
  String get botsFeishuRegistrationQrAlt => 'رمز QR لتسجيل تطبيق Feishu';

  @override
  String get botsFeishuRegistrationScanHint =>
      'امسح بتطبيق Feishu/Lark وأكّد إنشاء التطبيق.';

  @override
  String get botsFeishuRegistrationScanHintFeishu =>
      'امسح بتطبيق Feishu وأكّد إنشاء التطبيق.';

  @override
  String get botsFeishuRegistrationScanHintLark =>
      'امسح بتطبيق Lark وأكّد إنشاء التطبيق.';

  @override
  String get botsFeishuRegistrationStarted => 'بدأ تسجيل Feishu';

  @override
  String get botsFeishuRegistrationSuccess =>
      'تمت تعبئة بيانات اعتماد تطبيق Feishu';

  @override
  String botsFeishuRegistrationFailed(String error) {
    return 'فشل بدء تسجيل Feishu: ⁨$error⁩';
  }

  @override
  String get botsFeishuRegistrationExpired =>
      'انتهت صلاحية رمز QR. ابدأ من جديد.';

  @override
  String get botsFeishuRegistrationAccessDenied => 'رُفض التسجيل.';

  @override
  String get botsFeishuRegistrationExpiredAlt2 =>
      'انتهت صلاحية رمز QR. ابدأ من جديد.';

  @override
  String get botsFeishuRegistrationError => 'فشل التسجيل.';

  @override
  String botsEnabledToggle(String name) {
    return 'تفعيل ⁨$name⁩';
  }

  @override
  String get botsReplyGranularity => 'مستوى تفصيل ردود البوت';

  @override
  String get botsReplyGranularityDescription => 'مستوى تفصيل الرسائل.';

  @override
  String get botsReplyGranularityAssistantChanges => 'رد قياسي';

  @override
  String get botsReplyGranularityAssistantChangesDescription =>
      'إرسال نص المساعد وتغييرات الملفات، دون تقدم استدعاءات الأدوات.';

  @override
  String get botsReplyGranularityAssistantToolcallsChanges => 'رد كامل';

  @override
  String get botsReplyGranularityAssistantToolcallsChangesDescription =>
      'إرسال نص المساعد وتقدم استدعاءات الأدوات وتغييرات الملفات.';

  @override
  String get botsReplyGranularitySummaryChanges => 'رد ملخص';

  @override
  String get botsReplyGranularitySummaryChangesDescription =>
      'إرسال النتيجة النهائية وملخص التغييرات فقط لإشعارات أهدأ.';

  @override
  String get botsReplyGranularityStreamingCard => 'بطاقة متدفقة';

  @override
  String get botsReplyGranularityStreamingCardDescription =>
      'يدعم Feishu/Lark بطاقات Card JSON 2.0 المتدفقة فقط، وتُعرض استدعاءات الأدوات كملخصات مطوية فقط.';

  @override
  String get botsAdd => 'إضافة';

  @override
  String get botsChannelTelegram => 'Telegram';

  @override
  String get botsChannelWeixin => 'Weixin';

  @override
  String get botsChannelFeishu => 'Feishu';

  @override
  String get botsChannelLark => 'Lark';

  @override
  String get botsChannelDingding => 'DingTalk';

  @override
  String get botsChannelDiscord => 'Discord';

  @override
  String get botsChannelWecom => 'WeCom';

  @override
  String get botsChannelWebhook => 'Webhook';

  @override
  String get botsNewBotTitle => 'بوت جديد';

  @override
  String get botsNewBotChooseChannel => 'اختر القناة';

  @override
  String get botsNewBotDescription =>
      'اختر أين سيستقبل هذا البوت الرسائل. بعد اختيار القناة، اضبط بيانات الاعتماد والربط ومساحات العمل المسموحة والإعدادات الافتراضية.';

  @override
  String get botsNewBotSelectProviderHint => 'اختر قناة على اليمين لإنشاء بوت.';

  @override
  String get botsNewBotFallbackName => 'بوت جديد';

  @override
  String get botsNewBotComingSoon => 'قريبًا';

  @override
  String get botsNewBotProviderDescriptionTelegram =>
      'أنشئ بوتًا ثم اربطه برسالة.';

  @override
  String get botsNewBotProviderDescriptionWeixin =>
      'امسح لتسجيل الدخول؛ وتفعّله أول رسالة.';

  @override
  String get botsNewBotProviderDescriptionFeishu =>
      'امسح لإنشاء تطبيق ثم اربطه برسالة.';

  @override
  String get botsNewBotProviderDescriptionLark =>
      'امسح لإنشاء تطبيق ثم اربطه برسالة.';

  @override
  String get botsNewBotProviderDescriptionDingding =>
      'تكامل بوت DingTalk مخطط له.';

  @override
  String get botsNewBotProviderDescriptionWebhook =>
      'استقبل ردود النداء من نظامك وادفع الردود إليه اختياريًا.';

  @override
  String get botsNewBotProviderDescriptionDiscord =>
      'تكامل بوت Discord مخطط له.';

  @override
  String get botsNewBotProviderDescriptionWecom => 'تكامل بوت WeCom مخطط له.';

  @override
  String get botsEmpty => 'لا بوتات مُعدّة.';

  @override
  String get botsName => 'اسم البوت';

  @override
  String get botsProvider => 'القناة';

  @override
  String get botsEnabled => 'مفعّل';

  @override
  String get botsEnabledDescription =>
      'شغّل هذا البوت أو أوقفه وامسح حالة التشغيل الخاصة به.';

  @override
  String get botsCredential => 'بيانات الاعتماد';

  @override
  String get botsWebhookSecret => 'سر Webhook';

  @override
  String get botsWebhookUrl => 'عنوان Webhook';

  @override
  String get botsProviderSettings => 'إعدادات القناة';

  @override
  String get botsProviderSettingsTelegram => 'احفظ رمز BotFather.';

  @override
  String get botsProviderSettingsWeixin =>
      'تُحفظ بيانات الاعتماد بعد المسح؛ وتفعّل أول رسالة Weixin المحادثة.';

  @override
  String get botsProviderSettingsFeishu =>
      'امسح للحصول على بيانات اعتماد التطبيق.';

  @override
  String get botsProviderSettingsLark =>
      'امسح للحصول على بيانات اعتماد التطبيق.';

  @override
  String get botsProviderSettingsWebhook =>
      'يستخدم Webhook سرًّا للنداء للطلبات الواردة وعنوانًا صادرًا اختياريًا للردود.';

  @override
  String get botsProviderSettingsDiscord => 'دعم Discord غير متاح بعد.';

  @override
  String get botsProviderSettingsWecom => 'دعم WeCom غير متاح بعد.';

  @override
  String get botsTelegramBotToken => 'ربط البوت';

  @override
  String get botsWeixinRegistrationTitle => 'تسجيل الدخول إلى Weixin برمز QR';

  @override
  String get botsWeixinRegistrationDescription =>
      'امسح لتسجيل الدخول، ثم أرسل أي رسالة في Weixin لتفعيل المحادثة.';

  @override
  String get botsWeixinRegistrationButton => 'مسح';

  @override
  String get botsWeixinRegistrationQrAlt => 'رمز QR لتسجيل الدخول إلى Weixin';

  @override
  String get botsWeixinRegistrationScanHint =>
      'امسح بتطبيق Weixin وأكّد تسجيل الدخول.';

  @override
  String get botsWeixinRegistrationStarted =>
      'بدأ تسجيل الدخول إلى Weixin برمز QR';

  @override
  String get botsWeixinRegistrationSuccess =>
      'تم ربط بوت Weixin. أرسل أي رسالة في Weixin لتفعيله.';

  @override
  String get botsWeixinActivationHint =>
      'أرسل أي رسالة إلى البوت في Weixin؛ وستتلقى الرسالة الأولى ترحيبًا ودليل أوامر.';

  @override
  String botsWeixinRegistrationFailed(String error) {
    return 'فشل بدء تسجيل الدخول إلى Weixin برمز QR: ⁨$error⁩';
  }

  @override
  String get botsWeixinRegistrationPending => 'بانتظار المسح';

  @override
  String get botsWeixinRegistrationScanned => 'تم المسح، بانتظار التأكيد';

  @override
  String get botsWeixinRegistrationSuccessAlt2 => 'نجح تسجيل الدخول';

  @override
  String get botsWeixinRegistrationExpired =>
      'انتهت صلاحية رمز QR. ابدأ من جديد.';

  @override
  String get botsWeixinRegistrationError => 'فشل تسجيل الدخول.';

  @override
  String get botsWeixinBotToken => 'bot_token لـ Weixin';

  @override
  String get botsFeishuAppSecret => 'سر تطبيق Feishu';

  @override
  String get botsCallbackSecret => 'سر رد النداء';

  @override
  String get botsWebhookOutboundUrl => 'عنوان Webhook الصادر';

  @override
  String get botsWebhookAuthHeaderName => 'اسم ترويسة المصادقة';

  @override
  String get botsFeishuAppId => 'معرّف تطبيق Feishu';

  @override
  String get botsSaveSecrets => 'حفظ الأسرار';

  @override
  String get botsSaveSecret => 'حفظ';

  @override
  String get botsRemoveSecret => 'إزالة السر';

  @override
  String botsRemoveSecretFailed(String error) {
    return 'فشلت إزالة السر: ⁨$error⁩';
  }

  @override
  String get botsBotToken => 'ربط البوت';

  @override
  String get botsBotTokenDescriptionTelegram => 'احفظ رمز BotFather.';

  @override
  String get botsBotTokenDescriptionFeishu =>
      'امسح للحصول على بيانات اعتماد التطبيق.';

  @override
  String get botsBotTokenDescriptionLark =>
      'امسح للحصول على بيانات اعتماد التطبيق.';

  @override
  String get botsBotTokenDescriptionWeixin =>
      'تُحفظ بيانات الاعتماد بعد المسح.';

  @override
  String get botsBotTokenDescriptionWebhook => 'يُستخدم لربط بوت Webhook هذا.';

  @override
  String get botsTelegramBotFatherQrAlt => 'رمز QR لـ Telegram BotFather';

  @override
  String get botsTelegramBotFatherScanHint =>
      'امسح لفتح BotFather وإنشاء بوت ولصق الرمز.';

  @override
  String get botsOpenBotFather => 'فتح BotFather';

  @override
  String get botsConnected => 'متصل';

  @override
  String get botsNotConnected => 'غير متصل';

  @override
  String get botsRuntimeTelegramLongPollingRunning =>
      'الاستعلام الطويل لـ Telegram قيد التشغيل.';

  @override
  String get botsRuntimeTelegramLongPollingStarting =>
      'الاستعلام الطويل لـ Telegram قيد البدء.';

  @override
  String get botsRuntimeTelegramLongPollingStopped =>
      'الاستعلام الطويل لـ Telegram متوقف.';

  @override
  String get botsRuntimeTelegramLongPollingHandledElsewhere =>
      'تتولى نافذة Reev أخرى الاستعلام الطويل لـ Telegram.';

  @override
  String get botsRuntimeTelegramTokenMissing =>
      'بيانات اعتماد بوت Telegram مفقودة.';

  @override
  String get botsRuntimeTelegramPollingFailedRetrying =>
      'فشل استعلام Telegram؛ جارٍ إعادة المحاولة.';

  @override
  String get botsRuntimeFeishuWebSocketStarting =>
      'WebSocket لـ Feishu قيد البدء.';

  @override
  String get botsRuntimeFeishuWebSocketConnecting =>
      'WebSocket لـ Feishu قيد الاتصال.';

  @override
  String get botsRuntimeFeishuWebSocketRunning =>
      'WebSocket لـ Feishu قيد التشغيل.';

  @override
  String get botsRuntimeFeishuWebSocketStopped => 'WebSocket لـ Feishu متوقف.';

  @override
  String get botsRuntimeConnectionFailed => 'فشل اتصال البوت';

  @override
  String get botsRuntimeFeishuConnectionFailed => 'فشل الاتصال بـ Feishu';

  @override
  String get botsRuntimeLarkConnectionFailed => 'فشل الاتصال بـ Lark';

  @override
  String get botsRuntimeCannotConnectFeishu => 'تعذّر الاتصال بـ Feishu';

  @override
  String get botsRuntimeCannotConnectLark => 'تعذّر الاتصال بـ Lark';

  @override
  String get botsRuntimeFeishuConnectionInterrupted =>
      'انقطع الاتصال بـ Feishu';

  @override
  String get botsRuntimeLarkConnectionInterrupted => 'انقطع الاتصال بـ Lark';

  @override
  String get botsRuntimeBoundConnectionInterrupted => 'غير متصل';

  @override
  String get botsRuntimeBoundConnectionInterruptedDescription =>
      'البوت مربوط، لكن اتصاله الدائم منقطع.';

  @override
  String get botsRuntimeCredentialsSavedConnectionFailedDescription =>
      'حُفظت بيانات اعتماد التطبيق، لكن فشل الاتصال الدائم.';

  @override
  String get botsRuntimeConnectionBlocksBinding =>
      'لا يستطيع البوت استقبال الرسائل، لذا الربط غير متاح مؤقتًا.';

  @override
  String get botsRuntimeFeishuConnectionRecoverySuggestion =>
      'ربما بُلغ حد الاتصالات الطويلة، أو أن Feishu مشغول. حاول لاحقًا؛ وإذا استمرت المشكلة فاربط بوتًا جديدًا.';

  @override
  String get botsRuntimeLarkConnectionRecoverySuggestion =>
      'ربما بُلغ حد الاتصالات الطويلة، أو أن Lark مشغول. حاول لاحقًا؛ وإذا استمرت المشكلة فاربط بوتًا جديدًا.';

  @override
  String get botsRuntimeErrorCode => 'رمز الخطأ';

  @override
  String get botsRuntimeErrorDetail => 'التفاصيل';

  @override
  String get botsRuntimeUnknownError => 'خطأ اتصال غير معروف';

  @override
  String get botsRuntimeWeixinLongPollingRunning =>
      'الاستعلام الطويل لـ Weixin قيد التشغيل.';

  @override
  String get botsRuntimeWeixinLongPollingStarting =>
      'الاستعلام الطويل لـ Weixin قيد البدء.';

  @override
  String get botsRuntimeWeixinLongPollingStopped =>
      'الاستعلام الطويل لـ Weixin متوقف.';

  @override
  String get botsRuntimeBotDisabled => 'البوت معطّل.';

  @override
  String get botsScanQrCode => 'مسح رمز QR';

  @override
  String get botsAuthorizationQr => 'رمز QR للتفويض';

  @override
  String get botsBindCommand => 'أمر الربط';

  @override
  String get botsBinding => 'الربط';

  @override
  String get botsAllowedCommands => 'الأوامر المسموحة';

  @override
  String get botsUnbound => 'غير مربوط';

  @override
  String get botsGenerateBindCode => 'توليد رمز الربط';

  @override
  String get botsResetState => 'إعادة ضبط الحالة';

  @override
  String get botsAllowedWorkspaces => 'الوصول إلى المشاريع';

  @override
  String get botsAllowedWorkspacesAll => 'الكل';

  @override
  String get botsAllowedWorkspacesModeAll => 'كل المشاريع';

  @override
  String get botsAllowedWorkspacesModeSelected => 'مشاريع محددة';

  @override
  String get botsAllowedWorkspacesAllDescription =>
      'يمكن لهذا البوت استخدام أي مشروع مُعدّ.';

  @override
  String botsBotMeta(String users, String workspace) {
    return '⁨$users⁩ مستخدمين مربوطين · مساحة العمل ⁨$workspace⁩';
  }

  @override
  String botsBotSummary(String users, String workspace, String workspaces) {
    return '⁨$users⁩ مستخدمين · ⁨$workspaces⁩ مساحات عمل · ⁨$workspace⁩';
  }

  @override
  String get botsEditDescription =>
      'راجع حالة التشغيل والسياق الافتراضي وتفصيل الرد والمستخدمين المربوطين.';

  @override
  String get botsEditBasicSettings => 'الإعدادات الأساسية';

  @override
  String get botsEditBinding => 'المستخدمون المربوطون';

  @override
  String get botsEditEmptyUsers =>
      'لا مستخدمين مربوطين بعد. أنشئ رمز ربط ثم أرسل أمر الربط في الدردشة الخاصة مع البوت.';

  @override
  String botsEditUserWorkspaces(num count) {
    return '$count مساحات عمل مسموحة';
  }

  @override
  String get botsTest => 'اختبار';

  @override
  String get botsBind => 'ربط';

  @override
  String get botsUnbind => 'إلغاء الربط';

  @override
  String get botsDelete => 'حذف البوت';

  @override
  String get botsDeleteDescription => 'إزالة هذا البوت.';

  @override
  String botsDeleteConfirmTitle(String name) {
    return 'حذف البوت «⁨$name⁩»؟';
  }

  @override
  String get botsDeleteConfirmDescription =>
      'سيزيل هذا إعدادات البوت وبيانات اعتماده وحالة الربط. لا يمكن التراجع عن هذا.';

  @override
  String get botsBindCode => 'رمز الربط';

  @override
  String botsBindHint(String command) {
    return 'أرسل ⁨$command⁩ في دردشة خاصة مع البوت.';
  }

  @override
  String botsBindCodeExpires(String time) {
    return 'ينتهي رمز الربط خلال ⁨$time⁩';
  }

  @override
  String get botsBindCodeExpired =>
      'انتهت صلاحية رمز الربط. أنشئ رمزًا جديدًا.';

  @override
  String get botsBindSuccess => 'تم الربط بنجاح';

  @override
  String get botsCopyBindCommand => 'نسخ أمر الربط';

  @override
  String get botsBindCommandGuide =>
      'انسخ أمر الربط أدناه ثم أرسله إلى البوت في دردشة خاصة.';

  @override
  String get botsBindCommandStepCopy => 'انسخ أمر الربط';

  @override
  String get botsBindCommandStepOpenChat => 'افتح الدردشة الخاصة مع البوت';

  @override
  String get botsBindCommandStepSend => 'الصقه وأرسله لربط مساحة العمل الحالية';

  @override
  String get botsBindCommandCopied =>
      'تم نسخ أمر الربط. افتح الدردشة الخاصة مع البوت ثم الصقه وأرسله.';

  @override
  String botsBindCommandCopyFailed(String error) {
    return 'تعذّر نسخ أمر الربط: ⁨$error⁩';
  }

  @override
  String botsLoadFailed(String error) {
    return 'فشل تحميل البوتات: ⁨$error⁩';
  }

  @override
  String get botsSaveSuccess => 'تم حفظ البوت';

  @override
  String botsSaveFailed(String error) {
    return 'فشل حفظ البوت: ⁨$error⁩';
  }

  @override
  String botsTestFailed(String error) {
    return 'فشل اختبار البوت: ⁨$error⁩';
  }

  @override
  String get botsBindCodeCreated => 'تم إنشاء رمز الربط';

  @override
  String botsBindCodeFailed(String error) {
    return 'فشل إنشاء رمز الربط: ⁨$error⁩';
  }

  @override
  String get botsUnbindSuccess => 'تم إلغاء ربط البوت';

  @override
  String botsUnbindFailed(String error) {
    return 'فشل إلغاء ربط البوت: ⁨$error⁩';
  }

  @override
  String botsDeleteFailed(String error) {
    return 'فشل حذف البوت: ⁨$error⁩';
  }

  @override
  String get welcomeTitle => 'مرحبًا بك في Reev';

  @override
  String get welcomeUsername => 'اسم المستخدم';

  @override
  String get welcomePassword => 'كلمة المرور';

  @override
  String get welcomeLogin => 'تسجيل الدخول';

  @override
  String get welcomeLoggingIn => 'جارٍ تسجيل الدخول...';

  @override
  String get welcomeLoginFailed => 'فشل تسجيل الدخول';

  @override
  String get loginTitle => 'مرحبًا بك في Reev';

  @override
  String get loginDescription => 'اربط حسابك لبدء استخدام Reev';

  @override
  String loginOauthActiveProviderHint(String provider) {
    return 'المزوّد النشط حاليًا: ⁨$provider⁩. تسجيل الدخول مرة أخرى يستبدل الهوية الحالية.';
  }

  @override
  String get loginOauthLoadingProviders => 'جارٍ تحميل مزوّدي الحسابات...';

  @override
  String get loginOauthNoProviders =>
      'لا يوجد مزوّدو حسابات متاحون الآن. حاول لاحقًا.';

  @override
  String loginOauthButton(String provider) {
    return 'المتابعة باستخدام ⁨$provider⁩';
  }

  @override
  String get loginOauthButtonZai => 'الاتصال بـ Z.ai';

  @override
  String get loginOauthButtonBigmodel => 'الاتصال بـ BigModel';

  @override
  String get loginOauthRegionTagZai => 'عام';

  @override
  String get loginOauthRegionTagBigmodel => 'CN';

  @override
  String loginOauthWaiting(String provider) {
    return 'بانتظار مصادقة ⁨$provider⁩...';
  }

  @override
  String get loginOauthLoginFailure => 'فشل تسجيل الدخول، حاول مرة أخرى';

  @override
  String get loginOauthCancel => 'إلغاء';

  @override
  String get loginOauthRetry => 'إعادة محاولة تسجيل الدخول';

  @override
  String get loginExpiredTitle => 'انتهت جلستك';

  @override
  String get loginExpiredDescription =>
      'للحفاظ على أمان حسابك، سجّل الدخول مرة أخرى.';

  @override
  String get loginExpiredAction => 'تسجيل الدخول مرة أخرى';

  @override
  String get loginExpiredRestart => 'تأكيد وإعادة التشغيل';

  @override
  String get loginUseApiKey => 'استخدام مفتاح API';

  @override
  String get loginApiKeyTitle => 'مفتاح API';

  @override
  String get loginApiKeyPlaceholder => 'أدخل مفتاح API';

  @override
  String get loginApiKeyProviderLabel => 'مزوّد مفتاح API';

  @override
  String get loginApiKeyProviderZai => 'Z.ai';

  @override
  String get loginApiKeyProviderBigmodel => 'BigModel';

  @override
  String get loginApiKeyGetApiKey => 'الحصول على مفتاح API';

  @override
  String get loginApiKeyCancel => 'إلغاء';

  @override
  String get loginApiKeyContinue => 'متابعة';

  @override
  String get loginApiKeyEmptyError => 'أدخل مفتاح API.';

  @override
  String loginApiKeyProviderMissingError(String provider) {
    return 'لم يُعثر على الإعداد المضمّن للمزوّد ⁨$provider⁩. حاول لاحقًا.';
  }

  @override
  String loginApiKeySaveError(String error) {
    return 'فشل حفظ مفتاح API: ⁨$error⁩';
  }

  @override
  String loginApiKeySkipError(String error) {
    return 'فشل تخطي إعداد مفتاح API: ⁨$error⁩';
  }

  @override
  String get loginSkip => 'تخطي الآن';

  @override
  String get settingsOnboarding => 'التهيئة';

  @override
  String get settingsOnboardingDescription =>
      'اختر دورك ووضع الواجهة وتفضيلاتك مرة أخرى. استخدم إعدادات الترحيل لاستيراد البيانات.';

  @override
  String get settingsOnboardingOpen => 'فتح التهيئة';

  @override
  String appCurrentTheme(String theme) {
    return 'الحالي: ⁨$theme⁩';
  }

  @override
  String get appLogin => 'وكيل Reev';

  @override
  String get appLogout => 'قطع الاتصال';

  @override
  String get logoutConfirmTitle => 'قطع الاتصال وإعادة تشغيل Reev؟';

  @override
  String logoutConfirmDescriptionWithRunningSessions(num count) {
    return 'توجد $count جلسات قيد التشغيل. سيؤدي قطع الاتصال إلى مقاطعتها وإعادة تشغيل التطبيق.';
  }

  @override
  String get logoutConfirmDescriptionDefault =>
      'سيُعاد تشغيل التطبيق بعد قطع الاتصال. ستحتاج إلى ربط حسابك مرة أخرى.';

  @override
  String get logoutConfirmOk => 'قطع الاتصال وإعادة التشغيل';

  @override
  String get logoutConfirmCancel => 'إلغاء';

  @override
  String sidebarProfileAccountId(String id) {
    return 'المعرّف: ⁨$id⁩';
  }

  @override
  String get sidebarProfileCopyUserId => 'انقر لنسخ معرّف المستخدم';

  @override
  String get sidebarProfileUserIdCopied => 'تم نسخ معرّف المستخدم';

  @override
  String get sidebarProfileUserIdCopyFailed => 'فشل النسخ. حاول مرة أخرى';

  @override
  String get sidebarProfileNotLoggedIn => 'وكيل Reev';

  @override
  String get appSelectFile => 'اختر ملفًا للبدء';

  @override
  String get appWorkspace => 'مساحة العمل';

  @override
  String get browserTitle => 'المتصفح';

  @override
  String get browserAddressPlaceholder => 'أدخل عنوان URL واضغط Enter';

  @override
  String get browserPermissionPromptAriaLabel => 'طلب إذن الموقع';

  @override
  String get browserPermissionWantsToUse => 'يريد استخدام';

  @override
  String get browserPermissionSiteInfo => 'عرض معلومات الموقع';

  @override
  String get browserPermissionSettings => 'أذونات الموقع';

  @override
  String get browserPermissionClose => 'إغلاق';

  @override
  String get browserPermissionSaved =>
      'تم تحديث الأذونات. أعد تحميل الصفحة لتطبيق التغييرات على الموارد النشطة.';

  @override
  String get browserPermissionReadError => 'تعذّر تحميل الأذونات.';

  @override
  String get browserPermissionSaveError => 'تعذّر حفظ تغييرات الأذونات.';

  @override
  String get browserPermissionResetError => 'تعذّر إكمال إعادة ضبط الأذونات.';

  @override
  String get browserPermissionRetry => 'إعادة المحاولة';

  @override
  String get browserPermissionUnsupported =>
      'أذونات الموقع متاحة في متصفح سطح المكتب.';

  @override
  String get browserPermissionReset => 'إعادة ضبط أذونات الموقع';

  @override
  String get browserPermissionResetDone =>
      'تمت إعادة ضبط الأذونات. أعد تحميل الصفحة لطلب الوصول مرة أخرى.';

  @override
  String get browserPermissionAllowOnce => 'السماح مرة واحدة';

  @override
  String get browserPermissionAllowAlways => 'السماح في هذا الموقع';

  @override
  String get browserPermissionBlockAlways => 'حظر';

  @override
  String get browserPermissionCancel => 'إلغاء';

  @override
  String get browserPermissionShare => 'مشاركة';

  @override
  String get browserPermissionMedia => 'الكاميرا والميكروفون';

  @override
  String get browserPermissionMediaVideo => 'الكاميرا';

  @override
  String get browserPermissionMediaAudio => 'الميكروفون';

  @override
  String get browserPermissionMediaBoth => 'الكاميرا والميكروفون';

  @override
  String get browserPermissionClipboardRead => 'قراءة الحافظة';

  @override
  String get browserPermissionGeolocation => 'الموقع';

  @override
  String get browserPermissionNotifications => 'الإشعارات';

  @override
  String get browserPermissionMidi => 'أجهزة MIDI';

  @override
  String get browserPermissionIdleDetection => 'اكتشاف الخمول';

  @override
  String get browserPermissionSpeakerSelection => 'اختيار مخرج الصوت';

  @override
  String get browserPermissionWindowManagement => 'إدارة النوافذ';

  @override
  String get browserPermissionStorageAccess => 'الوصول إلى التخزين';

  @override
  String get browserPermissionKeyboardLock => 'قفل لوحة المفاتيح';

  @override
  String get browserPermissionFileSystem => 'الوصول إلى الملفات';

  @override
  String get browserPermissionDeviceHid => 'أجهزة HID';

  @override
  String get browserPermissionDeviceUsb => 'أجهزة USB';

  @override
  String get browserPermissionDeviceSerial => 'الأجهزة التسلسلية';

  @override
  String get browserPermissionDeviceBluetooth => 'أجهزة Bluetooth';

  @override
  String get browserPermissionUnknownCapability => 'قدرة غير معروفة';

  @override
  String browserPermissionScreenShareTitle(String origin) {
    return 'يريد ⁨$origin⁩ مشاركة شاشتك';
  }

  @override
  String get browserPermissionScreenShareDescription =>
      'اختر الشاشة أو النافذة للمشاركة. ينطبق هذا الاختيار على هذه الجلسة فقط.';

  @override
  String browserPermissionDeviceTitle(String origin) {
    return 'يريد ⁨$origin⁩ توصيل جهاز';
  }

  @override
  String get browserPermissionConnect => 'اتصال';

  @override
  String get browserPermissionScreenGroupScreen => 'الشاشة بالكامل';

  @override
  String get browserPermissionScreenGroupWindow => 'نافذة';

  @override
  String get browserPermissionStateAllow => 'سماح';

  @override
  String get browserPermissionStateDeny => 'حظر';

  @override
  String get browserPermissionStateAsk => 'سؤال';

  @override
  String get browserBack => 'رجوع';

  @override
  String get browserForward => 'إلى الأمام';

  @override
  String get browserReload => 'تحديث';

  @override
  String get browserMore => 'المزيد من إجراءات المتصفح';

  @override
  String get browserOpenExternal => 'فتح في المتصفح الافتراضي';

  @override
  String get browserDevtools => 'فتح أدوات المطور';

  @override
  String get browserResponsiveEnter => 'إطار عرض حر الحجم';

  @override
  String get browserResponsiveExit => 'الخروج من إطار العرض حر الحجم';

  @override
  String get browserResponsiveViewport => 'إطار عرض المتصفح حر الحجم';

  @override
  String get browserResponsiveResizeWidth => 'تغيير عرض إطار عرض المتصفح';

  @override
  String get browserResponsiveResizeHeight => 'تغيير ارتفاع إطار عرض المتصفح';

  @override
  String get browserResponsiveWidth => 'عرض إطار عرض المتصفح';

  @override
  String get browserResponsiveHeight => 'ارتفاع إطار عرض المتصفح';

  @override
  String get browserResponsiveZoom => 'تكبير معاينة المتصفح';

  @override
  String get browserResponsiveFitToWindow => 'ملاءمة النافذة';

  @override
  String browserResponsiveDimensionRangeError(String max, String min) {
    return 'أدخل عددًا صحيحًا بين ⁨$min⁩ و⁨$max⁩';
  }

  @override
  String get browserElementPickerStart => 'تحديد عنصر من الصفحة للمحادثة';

  @override
  String get browserElementPickerCancel => 'إلغاء تحديد العنصر';

  @override
  String browserElementPickerFailed(String message) {
    return 'فشل تحديد عنصر الصفحة: ⁨$message⁩';
  }

  @override
  String get browserElementPickerPopoverBackground => 'الخلفية';

  @override
  String get browserElementPickerPopoverColor => 'اللون';

  @override
  String get browserElementPickerPopoverFont => 'الخط';

  @override
  String get browserShow => 'تبديل المتصفح';

  @override
  String get browserHide => 'تبديل المتصفح';

  @override
  String get browserToggle => 'تبديل المتصفح';

  @override
  String get browserClose => 'إغلاق لوحة المتصفح';

  @override
  String get browserDesktopOnly => 'لوحة المتصفح متاحة على سطح المكتب فقط';

  @override
  String get browserEmpty => 'الصق عنوان URL أو اكتبه لفتح صفحة.';

  @override
  String get browserGuestFailedTitle => 'فشل تشغيل المتصفح المدمج';

  @override
  String get browserGuestFailedDescription =>
      'انتهت عملية المتصفح قبل أن تتمكن من عرض الصفحة. يمكنك إعادة المحاولة بعد فحص بيئة النظام.';

  @override
  String browserGuestFailedDetail(String exitCode, String reason) {
    return 'المُصيِّر: ⁨$reason⁩ (رمز الخروج ⁨$exitCode⁩)';
  }

  @override
  String get browserGuestFailedRetry => 'إعادة تشغيل المتصفح';

  @override
  String get browserInvalidUrl =>
      'المدعوم فقط هو عناوين http وhttps وfile وabout وdata';

  @override
  String browserLoadFailed(String message) {
    return 'فشل تحميل الصفحة: ⁨$message⁩';
  }

  @override
  String get browserLoadErrorTitle => 'تعذّر فتح هذه الصفحة';

  @override
  String get browserLoadErrorCertTitle => 'شهادة HTTPS لهذا الموقع غير موثوقة';

  @override
  String get browserLoadErrorCertHint =>
      'إذا كنت تثق بهذا العنوان، فعّل «تجاهل أخطاء الشهادات» ضمن الإعدادات ثم المتصفح ثم الأمان، ثم أعد تشغيل التطبيق للوصول إليه.';

  @override
  String get browserLoadErrorRetry => 'إعادة التحميل';

  @override
  String get browserResizeDuringOperationWarning =>
      'تغيّر حجم المتصفح وقد يؤثر ذلك على الإجراء الآلي الجاري';

  @override
  String get diffTitle => 'الفروقات';

  @override
  String get diffToggle => 'تبديل لوحة الفروقات';

  @override
  String get diffClose => 'إغلاق لوحة الفروقات';

  @override
  String get sidePaneExpand => 'توسيع اللوحة الجانبية';

  @override
  String get sidePaneCollapse => 'طي اللوحة الجانبية';

  @override
  String get sidePaneTogglePanel => 'تبديل اللوحة';

  @override
  String get sidePaneFullViewEnter => 'دخول العرض الكامل';

  @override
  String get sidePaneFullViewExit => 'الخروج من العرض الكامل';

  @override
  String get sidePaneFullViewOpenAnswer => 'عرض الرسائل';

  @override
  String get sidePaneFullViewMinimize => 'تصغير المحرر';

  @override
  String get sidePaneFullViewRestore => 'استعادة المحرر';

  @override
  String get sidePaneFullViewOpenConversation => 'فتح في العرض الكامل';

  @override
  String get sidePaneFullViewHandle => 'اسحب للتحريك · انقر للخيارات';

  @override
  String get sidePaneFullViewExpandMessages => 'توسيع الرسائل';

  @override
  String get sidePaneFullViewCollapseMessages => 'طي الرسائل';

  @override
  String get sidePaneFullViewStatusRunning => 'قيد التشغيل';

  @override
  String get sidePaneFullViewStatusIdle => 'خامل';

  @override
  String get sidePaneMaximize => 'توسيع اللوحة';

  @override
  String get sidePaneRestoreSize => 'استعادة عرض اللوحة';

  @override
  String get sidePaneAddTab => 'إضافة تبويب';

  @override
  String get sidePaneNewTab => 'تبويب جديد';

  @override
  String get sidePaneOpenTab => 'تبويب جديد';

  @override
  String get sidePaneSubagent => 'وكيل فرعي';

  @override
  String get sidePaneSubagentDirectory => 'الوكلاء الفرعيون';

  @override
  String get sidePaneSelectionChat => 'محادثة جانبية';

  @override
  String get sidePaneWorkflowRun => 'تشغيل مسار عمل';

  @override
  String get sidePaneWorkflowDirectory => 'تشغيلات مسار العمل';

  @override
  String get sidePaneWorkflowActor => 'وكيل فرعي لمسار العمل';

  @override
  String get sidePaneWorkflowScript => 'خطوات السكربت';

  @override
  String get sidePaneWorkflowArtifact => 'ناتج';

  @override
  String get subagentDirectoryTitle => 'الوكلاء الفرعيون';

  @override
  String get subagentDirectoryRunning => 'قيد التشغيل';

  @override
  String get subagentDirectoryRunningEmpty => 'لا وكلاء فرعيين قيد التشغيل';

  @override
  String get subagentDirectoryEnded => 'انتهت';

  @override
  String get subagentDirectoryShowMore => 'عرض 20 أخرى';

  @override
  String get subagentDirectoryLoadFailed => 'تعذّر تحميل الوكلاء الفرعيين.';

  @override
  String get subagentDirectoryPhasePrewarming => 'جارٍ البدء';

  @override
  String get subagentDirectoryPhaseRunning => 'قيد العمل';

  @override
  String get subagentDirectoryPhaseCompletedSuccess => 'اكتمل';

  @override
  String get subagentDirectoryPhaseCompletedInterrupted => 'قُوطع';

  @override
  String get subagentDirectoryPhaseError => 'فشل';

  @override
  String get subagentDirectoryPhaseDraft => 'مسودة';

  @override
  String get subagentDirectoryPhaseIdle => 'خامل';

  @override
  String subagentDirectoryQueued(int count) {
    return '$count في الانتظار';
  }

  @override
  String get subagentDirectoryStatusRunning => 'قيد التشغيل';

  @override
  String get subagentDirectoryStatusWaiting => 'في الانتظار';

  @override
  String get subagentDirectoryStatusBlocked => 'محظور';

  @override
  String get subagentDirectoryStatusSuccess => 'اكتمل';

  @override
  String get subagentDirectoryStatusFailed => 'فشل';

  @override
  String get subagentDirectoryStatusCancelled => 'أُلغي';

  @override
  String get subagentDirectoryStatusLost => 'مفقود';

  @override
  String get chatStatusPanelEndedAgents => 'المنتهية';

  @override
  String get chatStatusPanelEndedWorkflows => 'مسارات العمل المنتهية';

  @override
  String chatStatusPanelWorkflowsLive(num count) {
    return '$count قيد التشغيل';
  }

  @override
  String get workflowDirectoryTitle => 'تشغيلات مسار العمل';

  @override
  String get workflowDirectoryRunning => 'قيد التشغيل';

  @override
  String get workflowDirectoryRunningEmpty => 'لا مسارات عمل قيد التشغيل';

  @override
  String get workflowDirectoryEnded => 'انتهت';

  @override
  String get workflowDirectoryEndedEmpty => 'لم ينتهِ أي مسار عمل بعد';

  @override
  String get workflowDirectoryEmpty =>
      'لم يُشغَّل أي مسار عمل في هذه المحادثة بعد';

  @override
  String get workflowDirectoryUnavailable =>
      'تعذّر سرد تشغيلات مسار العمل لهذه المحادثة';

  @override
  String get chatSelectionsAddToTask => 'إضافة إلى المحادثة';

  @override
  String get chatSelectionsAskInSideChat => 'إضافة في المحادثة الجانبية';

  @override
  String get chatSelectionsSideBlocked =>
      'عالج طلب المحادثة الجانبية قبل إضافة تحديد آخر.';

  @override
  String get chatSelectionsRemove => 'إزالة تحديد المحادثة';

  @override
  String get chatSelectionsTypeUser => 'رسالة المستخدم';

  @override
  String get chatSelectionsTypeAssistant => 'رسالة المساعد';

  @override
  String get chatSelectionsTypeReasoning => 'الاستدلال';

  @override
  String get chatSelectionsTypeTool => 'نتيجة الأداة';

  @override
  String get chatSelectionsLimitSingle =>
      'يمكن أن يحتوي التحديد الواحد على 8,000 حرف كحد أقصى.';

  @override
  String get chatSelectionsLimitCount =>
      'يمكنك إرفاق 8 تحديدات من المحادثة كحد أقصى.';

  @override
  String get chatSelectionsLimitTotal =>
      'يمكن أن تحتوي تحديدات المحادثة على 16,000 حرف كحد أقصى في المجموع.';

  @override
  String get sidePaneLauncherSelectionSideConversation =>
      'تابع محادثة في اللوحة الجانبية.';

  @override
  String get sidePaneLauncherReview => 'راجع تغييرات الشيفرة والفروقات.';

  @override
  String get sidePaneLauncherTerminal => 'شغّل الأوامر واعرض المخرجات.';

  @override
  String get sidePaneLauncherBrowser => 'تصفح المواقع وعاين التطبيقات.';

  @override
  String get sidePaneLauncherDeveloperTools => 'افحص التطبيق وصحّح أخطاءه.';

  @override
  String get sidePaneLauncherViewAllPlugins => 'عرض كل الإضافات';

  @override
  String get sidePaneLauncherEmpty => 'لا إضافات تطبيقات موصى بها بعد';

  @override
  String get sidePaneOpenFile => 'فتح الملف';

  @override
  String get sidePaneOpenFileDescription =>
      'افتح ملفًا من مساحة العمل الحالية في اللوحة الجانبية.';

  @override
  String get sidePaneOpenFilePlaceholder =>
      'ابحث عن الملفات في مساحة العمل الحالية...';

  @override
  String get sidePaneOpenFileLoading => 'جارٍ تحميل الملفات...';

  @override
  String get sidePaneOpenFileEmpty => 'لم يُعثر على ملفات.';

  @override
  String get sidePaneOpenFileCategory => 'الملفات';

  @override
  String get sidePaneOpenFileEmptyQuery => 'اكتب للبحث عن الملفات';

  @override
  String get sidePaneReview => 'مراجعة';

  @override
  String get pluginUiLoading => 'جارٍ تحميل واجهة الإضافة...';

  @override
  String get pluginUiLoadFailed => 'فشل تحميل واجهة الإضافة.';

  @override
  String get pluginUiRetry => 'إعادة التحميل';

  @override
  String get pluginUiPin => 'إبقاء موسَّعة';

  @override
  String get pluginUiUnpin => 'إيقاف الإبقاء موسَّعة';

  @override
  String get pluginUiOpenInSidePane => 'فتح في اللوحة الجانبية';

  @override
  String get pluginUiOpenedInSidePane => 'فُتحت في اللوحة الجانبية';

  @override
  String get genUiCopyImage => 'نسخ الصورة';

  @override
  String get genUiTitle => 'عرض تفاعلي';

  @override
  String get genUiDesktopOnly => 'افتح هذا العرض التفاعلي في تطبيق سطح المكتب';

  @override
  String get genUiOpenPreview => 'فتح المعاينة التفاعلية';

  @override
  String get genUiFinalPreview => 'معاينة النتيجة النهائية';

  @override
  String get sidePaneWebViewTitle => 'معاينة تفاعلية';

  @override
  String get sidePaneWebViewReload => 'إعادة تحميل المعاينة';

  @override
  String get sidePaneWebViewEmpty =>
      'لا معاينة تفاعلية بعد، اطلب من الوكيل إنشاء واحدة (مثلًا بمهارة visualize).';

  @override
  String get sidePaneWebViewLauncherHint =>
      'العروض التفاعلية ومعاينات HTML من الوكيل';

  @override
  String get sidePaneWebViewAddressPlaceholder => 'اكتب عنوان URL مثل Chrome';

  @override
  String get sidePaneWebViewOpenExternal => 'فتح في متصفح النظام';

  @override
  String get sidePaneWebViewConsole => 'رسائل وحدة التحكم';

  @override
  String get sidePaneWebViewViewport => 'عرض إطار العرض';

  @override
  String get sidePaneWebViewViewportAuto => 'تلقائي';

  @override
  String sidePaneWebViewConsoleCount(num count) {
    return '$count رسائل وحدة تحكم، انقر للتبديل';
  }

  @override
  String get sidePaneWebViewConsoleExternalUnavailable =>
      'التقاط وحدة التحكم متاح فقط لمعاينات الوكيل. لا تستطيع المواقع الخارجية إتاحة وحدة التحكم لأسباب أمنية، انسخ صفحة قابلة لإعادة الإنتاج إلى مساحة العمل لتصحيحها مع الوكيل.';

  @override
  String get sidePaneWebViewInspectCopy => 'نسخ';

  @override
  String get sidePaneWebViewInspectDismiss => 'إغلاق';

  @override
  String get genUiOffline =>
      'مساحة العمل غير متصلة. أعد الاتصال وحاول مرة أخرى';

  @override
  String get genUiFailed => 'تعذّر تحميل العرض التفاعلي';

  @override
  String get genUiLoading => 'جارٍ التحميل…';

  @override
  String get genUiRetry => 'إعادة المحاولة';

  @override
  String get genUiTweak => 'تعديل التصميم';

  @override
  String get genUiExpand => 'توسيع';

  @override
  String get genUiCollapse => 'طيّ';

  @override
  String get genUiExpanded => 'معروض في العرض الموسَّع';

  @override
  String get genUiConfirm => 'يريد العرض التفاعلي إرسال رسالة';

  @override
  String get genUiCancel => 'إلغاء';

  @override
  String get genUiSend => 'إرسال';

  @override
  String get genUiIncomplete => 'لم يكتمل هذا الرد. لم يُحمَّل العرض التفاعلي.';

  @override
  String get genUiWaiting => 'سيظهر العرض التفاعلي عند اكتمال التوليد';

  @override
  String get genUiInvalid => 'مرجع عرض تفاعلي غير صالح';

  @override
  String get genUiInvalidDetail =>
      'تعذّر تحليل مرجع هذا العرض التفاعلي. اطلب من الوكيل إعادة توليد الملف وإنهاء الرد بـ ::visualize /absolute/path/file.html (المسار المطلق مطلوب).';

  @override
  String get genUiReset => 'إعادة ضبط';

  @override
  String get genUiOriginal => 'معاينة الأصل';

  @override
  String get genUiSubmit => 'إرسال تغييرات التصميم';

  @override
  String genUiFrom(String name) {
    return 'من العرض التفاعلي ⁨$name⁩';
  }

  @override
  String pluginUiFromPlugin(String name) {
    return 'من الإضافة ⁨$name⁩';
  }

  @override
  String get pluginUiFollowUpTitle => 'تريد إضافة إرسال رسالة باسمك';

  @override
  String pluginUiFollowUpDescription(String name) {
    return 'من الإضافة ⁨$name⁩. يمكنك تعديلها قبل الإرسال.';
  }

  @override
  String get pluginUiFollowUpSend => 'إرسال';

  @override
  String get pluginUiFollowUpCancel => 'إلغاء';

  @override
  String get pluginUiModelContextLabel => 'سياق الإضافة';

  @override
  String get pluginUiModelContextRemove => 'إزالة سياق الإضافة';

  @override
  String get sidePanePluginUi => 'إضافة';

  @override
  String get whiteboardTitle => 'السبورة';

  @override
  String get whiteboardDefaultName => 'سبورة';

  @override
  String get whiteboardNameLabel => 'اسم السبورة';

  @override
  String get whiteboardCanvasLabel => 'لوحة السبورة';

  @override
  String get whiteboardToolPen => 'قلم';

  @override
  String get whiteboardToolEraser => 'ممحاة';

  @override
  String get whiteboardColor => 'اللون';

  @override
  String get whiteboardStrokeWidth => 'سُمك الخط';

  @override
  String get whiteboardAddToChat => 'إضافة إلى المحادثة';

  @override
  String get whiteboardUndo => 'تراجع';

  @override
  String get whiteboardRedo => 'إعادة';

  @override
  String get whiteboardClear => 'مسح';

  @override
  String get whiteboardMissing => 'هذه السبورة لم تعد متاحة.';

  @override
  String get whiteboardExportMissing => 'هذه السبورة لم تعد متاحة.';

  @override
  String whiteboardExportFailed(String message) {
    return 'فشل تصدير السبورة: ⁨$message⁩';
  }

  @override
  String get treemappingTitle => 'الخريطة الشجرية';

  @override
  String get modelTrajectoryTitle => 'مسار النموذج';

  @override
  String modelTrajectoryUsageInput(num count) {
    return 'دخل $count';
  }

  @override
  String modelTrajectoryUsageOutput(num count) {
    return 'خرج $count';
  }

  @override
  String get chatToolbarModelLoadFailedRetry =>
      'فشل تحميل النماذج. إعادة المحاولة';

  @override
  String get chatToolbarModelRemoteWaiting => 'بانتظار النماذج البعيدة';

  @override
  String get chatToolbarModelTargetMissing => 'لا يوجد نموذج مستهدف';

  @override
  String get settingsSubagentsModelLoadFailed => 'فشل تحميل قائمة النماذج.';

  @override
  String get rootModelSelectionLoadFailed => 'فشل تحميل إعدادات النموذج.';

  @override
  String get modelTrajectoryEmpty =>
      'لا استدعاءات نماذج مسجلة (وكيل Reev وحده يكتب model-io)';

  @override
  String get modelTrajectorySummaryTokens => 'إجمالي استخدام الرموز';

  @override
  String get modelTrajectoryFinishStop => 'توقف';

  @override
  String get modelTrajectoryFinishToolCalls => 'استدعاء أداة';

  @override
  String get modelTrajectoryFinishLength => 'حد الطول';

  @override
  String get modelTrajectoryFinishContentFilter => 'رُشِّح المحتوى';

  @override
  String get modelTrajectorySourceMain => 'الجلسة الرئيسية';

  @override
  String get modelTrajectorySourceSessionTitle => 'توليد العنوان';

  @override
  String get modelTrajectorySourceCompact => 'الضغط';

  @override
  String get modelTrajectorySourcePromptEnhance => 'تحسين التعليمات';

  @override
  String get modelTrajectorySourceTargetCompletion => 'فحص الهدف';

  @override
  String get modelTrajectorySourceSubagent => 'وكيل فرعي';

  @override
  String get modelTrajectorySourceSidecar => 'المساعد الجانبي';

  @override
  String get modelTrajectorySourceUnknown => 'مصدر غير معروف';

  @override
  String get modelTrajectoryInputSection => 'المدخلات';

  @override
  String get modelTrajectoryOutputSection => 'المخرجات';

  @override
  String get modelTrajectoryReasoning => 'الاستدلال';

  @override
  String get modelTrajectorySearchPlaceholder => 'ابحث في محتوى المسار…';

  @override
  String get modelTrajectoryToolCall => 'استدعاء أداة';

  @override
  String get modelTrajectoryToolId => 'المعرّف';

  @override
  String get modelTrajectoryToolInput => 'المدخلات';

  @override
  String get modelTrajectoryToolOutput => 'المخرجات';

  @override
  String get modelTrajectoryToolResult => 'نتيجة الأداة';

  @override
  String get modelTrajectoryRoleSystem => 'النظام';

  @override
  String get modelTrajectoryRoleUser => 'المستخدم';

  @override
  String get modelTrajectoryRoleAssistant => 'المساعد';

  @override
  String get modelTrajectoryRoleTool => 'نتيجة الأداة';

  @override
  String get treemappingBadgeLive => 'مباشر';

  @override
  String get treemappingBadgeSnapshot => 'لقطة';

  @override
  String get treemappingScopeCurrent => 'نشاط أدوات الدورة الحالية';

  @override
  String treemappingScopeTurn(String turn) {
    return 'نشاط أدوات الدورة ⁨$turn⁩';
  }

  @override
  String get treemappingSummaryFiles => 'الملفات';

  @override
  String get treemappingSummaryDiff => 'الفروقات';

  @override
  String get treemappingSummaryViews => 'المشاهدات';

  @override
  String get treemappingEmptyTitle => 'لا نشاط ملفات بعد';

  @override
  String get treemappingEmptyDescription =>
      'تظهر الخريطة الشجرية بعد أن تقرأ هذه الدورة ملفات أو تبحث فيها أو تعدّلها أو تنشئها أو تحذفها.';

  @override
  String treemappingEmptyRunning(num count) {
    return '$count استدعاءات أدوات قيد التشغيل بلا مسار ملف بعد.';
  }

  @override
  String get treemappingChangeWritten => 'مكتوب';

  @override
  String get treemappingChangeModified => 'معدَّل';

  @override
  String get treemappingChangeDeleted => 'محذوف';

  @override
  String get treemappingChangeViewed => 'للعرض فقط';

  @override
  String get diffPlaceholderBadge => 'نائب واجهة';

  @override
  String get diffPlaceholderDescription =>
      'تركز هذه المرحلة أولًا على هيكل لوحة الفروقات على اليمين. ستُربط خدمات Git الحقيقية وتنفيذ الأوامر لاحقًا.';

  @override
  String get diffPlaceholderToast =>
      'لا تزال لوحة الفروقات تستخدم وضع النائب لأن خدمة Git لم تُربط بالكامل بعد.';

  @override
  String get gitReadonly => 'للقراءة فقط';

  @override
  String get gitHeadDetached => 'HEAD منفصل';

  @override
  String gitSummaryAheadBehind(String ahead, String behind) {
    return 'متقدم ⁨$ahead⁩ / متأخر ⁨$behind⁩';
  }

  @override
  String get gitSummaryScopeWorkspace => 'الشجرة الفرعية لمساحة العمل الحالية';

  @override
  String get gitSourceUnstaged => 'غير مجهَّزة';

  @override
  String get gitSourceStaged => 'مجهَّزة';

  @override
  String get gitSourceBranch => 'كل تغييرات الفرع';

  @override
  String get gitSourceLastTurn => 'الدورة الأخيرة';

  @override
  String get gitSourceWorkspaceScope =>
      'يُعرض افتراضيًا نطاق مساحة العمل الحالية فقط.';

  @override
  String gitSourceLastTurnTurn(String turn) {
    return 'لقطة ملفات المهمة من الدورة ⁨$turn⁩';
  }

  @override
  String get gitSectionStaged => 'مجهَّزة';

  @override
  String get gitSectionUnstaged => 'غير مجهَّزة';

  @override
  String get gitSectionUntracked => 'غير متتبَّعة';

  @override
  String get gitSectionConflicted => 'متعارضة';

  @override
  String get gitSectionBranch => 'مقارنة الفرع';

  @override
  String get gitSectionLastTurn => 'الدورة الأخيرة';

  @override
  String get gitKindModified => 'معدَّل';

  @override
  String get gitKindAdded => 'مضاف';

  @override
  String get gitKindDeleted => 'محذوف';

  @override
  String get gitKindRenamed => 'أُعيدت تسميته';

  @override
  String get gitKindConflicted => 'متعارض';

  @override
  String get gitDiffTitle => 'معاينة الفروقات';

  @override
  String get gitDiffSelectFile => 'اختر ملفًا لمعاينة فروقاته';

  @override
  String get gitDiffSelectFileDescription =>
      'بدّل المصادر ووسّع المجلدات واختر ملفًا من الجانب لمعاينة فروقاته هنا.';

  @override
  String get gitDiffBinaryTitle => 'معاينة الفروقات الثنائية غير متاحة';

  @override
  String get gitDiffTruncatedTitle => 'اقتُطعت الفروقات';

  @override
  String get gitDiffUnavailableTitle => 'هذه الفروقات غير متاحة حاليًا';

  @override
  String get gitDiffUnavailableDescription =>
      'تحتفظ البيانات النائبة حاليًا بمعلومات الملخص فقط. ستظهر النتائج الكاملة بعد ربط الخدمة الحقيقية.';

  @override
  String get diffLoadingDescription =>
      'جارٍ تحميل بيانات الفروقات الحقيقية من البيئة التي تملك مساحة العمل هذه.';

  @override
  String get diffErrorTitle => 'فشل تحميل بيانات الفروقات';

  @override
  String diffErrorDescription(String message) {
    return 'يرجى المحاولة لاحقًا. الخطأ الحالي: ⁨$message⁩';
  }

  @override
  String get sidePaneTabOverview => 'البحث في التبويبات';

  @override
  String get sidePaneSearchTabs => 'ابحث في التبويبات...';

  @override
  String get sidePaneOpenTabs => 'التبويبات المفتوحة';

  @override
  String get sidePaneRecentlyClosedTabs => 'التبويبات المغلقة مؤخرًا';

  @override
  String get sidePaneNoTabsFound => 'لم يُعثر على تبويبات.';

  @override
  String sidePaneCloseTab(String title) {
    return 'إغلاق ⁨$title⁩';
  }

  @override
  String get sidePaneCloseCurrentTab => 'إغلاق التبويب';

  @override
  String get sidePaneCloseOtherTabs => 'إغلاق التبويبات الأخرى';

  @override
  String get sidePaneCloseAllTabs => 'إغلاق كل التبويبات';

  @override
  String sidePaneOpenedRelativeTime(String time) {
    return 'فُتح ⁨$time⁩';
  }

  @override
  String sidePaneClosedRelativeTime(String time) {
    return 'أُغلق ⁨$time⁩';
  }

  @override
  String get sidePaneTimeJustNow => 'الآن';

  @override
  String sidePaneTimeMinutesAgo(num count) {
    return 'منذ $count د';
  }

  @override
  String sidePaneTimeHoursAgo(num count) {
    return 'منذ $count س';
  }

  @override
  String sidePaneTimeDaysAgo(num count) {
    return 'منذ $count يوم';
  }

  @override
  String get gitActionRefresh => 'تحديث';

  @override
  String get gitActionStage => 'تجهيز';

  @override
  String get gitActionUnstage => 'إلغاء التجهيز';

  @override
  String get gitActionDiscard => 'تجاهل التغييرات';

  @override
  String get gitActionCommit => 'إيداع';

  @override
  String get gitActionShowTree => 'إظهار شجرة الملفات';

  @override
  String get gitActionHideTree => 'إخفاء شجرة الملفات';

  @override
  String get gitChangeContextRevealInFileManager => 'فتح في مدير الملفات';

  @override
  String get gitChangeContextRevealInFileTree => 'إظهار في شجرة الملفات';

  @override
  String get gitClose => 'إغلاق لوحة Git';

  @override
  String get gitTreeToggleFolder => 'تبديل المجلد';

  @override
  String get gitTreeSearchPlaceholder => 'تصفية الملفات...';

  @override
  String get gitTreeClearSearch => 'مسح تصفية الملفات';

  @override
  String get gitTreeEmptyTitle => 'لا مجلدات متاحة هنا';

  @override
  String get gitTreeEmptyDescription =>
      'لا يعرض هذا المصدر حاليًا أي بنية مجلدات للتنقل.';

  @override
  String get gitTreeEmptySearchTitle => 'لا ملفات تطابق هذه التصفية';

  @override
  String get gitTreeEmptySearchDescription =>
      'عدّل نص البحث، أو امسح التصفية لعرض كل الملفات في الشجرة الحالية.';

  @override
  String get gitTreeEmptyDirectoryTitle => 'لا ملفات متغيرة في هذا المجلد';

  @override
  String get gitTreeEmptyDirectoryDescription =>
      'انتقل إلى مجلد آخر، أو انقر المجلد الحالي مرة أخرى للعودة إلى القائمة الكاملة.';

  @override
  String gitSelectionCount(num count) {
    return '$count محدد';
  }

  @override
  String gitSelectionToggle(String file) {
    return 'تبديل تحديد ⁨$file⁩';
  }

  @override
  String get gitEmptyTitle => 'لا تغييرات متاحة في هذا المصدر';

  @override
  String get gitEmptyDescription =>
      'انتقل إلى مصدر آخر، أو انتظر حتى تظهر تغييرات Git جديدة في مساحة العمل هذه لفحصها.';

  @override
  String get gitLoadingDescription =>
      'جارٍ قراءة حالة Git والملفات المتغيرة لمساحة العمل الحالية.';

  @override
  String get gitErrorTitle => 'تعذّر تحميل تغييرات Git';

  @override
  String gitErrorDescription(String message) {
    return 'أعاد Git خطأ: ⁨$message⁩';
  }

  @override
  String get gitEmptyGitUnavailableTitle => 'Git غير متاح في هذه البيئة';

  @override
  String get gitEmptyGitUnavailableDescription =>
      'ثبّت Git أولًا، أو تأكد من قدرة بيئة التشغيل الحالية على تنفيذ الأمر git.';

  @override
  String get gitEmptyNotRepositoryTitle =>
      'مساحة العمل هذه ليست داخل مستودع Git';

  @override
  String get gitEmptyNotRepositoryDescription =>
      'افتح مجلد مستودع Git وستعرض هذه اللوحة التغييرات ضمن نطاق مساحة العمل الحالية.';

  @override
  String get gitEmptyLastTurnTitle =>
      'لا تغييرات ملفات في الدورة الأخيرة للمهمة الحالية بعد';

  @override
  String get gitEmptyLastTurnDescription =>
      'بمجرد أن يكتب الوكيل ملفات، سيعيد هذا العرض استخدام لقطة المهمة الحالية كواجهة مراجعة للقراءة فقط.';

  @override
  String get gitCommitIdentityTitle => 'هوية الإيداع';

  @override
  String get gitCommitIdentityMissing =>
      'تحميل user.name / user.email الحقيقيين غير مربوط بعد، لذا يبقى زر الإيداع معطلًا حاليًا.';

  @override
  String get gitCommitNoStagedChanges =>
      'لا تغييرات مجهَّزة بعد. حدّد ملفات من الجانب وجهّزها أولًا.';

  @override
  String get gitCommitEnterMessage => 'أدخل رسالة إيداع.';

  @override
  String get gitCommitReady =>
      'استُوفي التحقق في الواجهة. سيعمل الإيداع الحقيقي بعد ربط طبقة الخدمة.';

  @override
  String get gitCommitPlaceholder =>
      'أدخل رسالة إيداع (نائب في الواجهة فقط، لن يُنفَّذ إيداع git حقيقي بعد)';

  @override
  String get gitActionMenuTrigger => 'إيداع أو دفع';

  @override
  String get gitActionMenuTriggerAriaLabel => 'إيداع أو دفع';

  @override
  String get gitActionMenuPush => 'دفع';

  @override
  String get gitActionMenuCommitDialogTitle => 'إيداع التغييرات';

  @override
  String get gitActionMenuCommitDialogDescription =>
      'احفظ تغييرات مساحة العمل الحالية غير المودعة كإيداع.';

  @override
  String get gitActionMenuCommitDialogCurrentBranchLabel => 'الفرع الحالي';

  @override
  String get gitActionMenuCommitDialogChangesLabel => 'التغييرات';

  @override
  String get gitActionMenuCommitDialogMessageLabel => 'رسالة الإيداع';

  @override
  String get gitActionMenuCommitDialogMessagePlaceholder =>
      'رسالة الإيداع (اتركها فارغة للتوليد)';

  @override
  String get gitActionMenuCommitDialogMessageHelper =>
      'يملأ التوليد الرسالة قبل الإيداع.';

  @override
  String get gitActionMenuCommitDialogGenerate => 'توليد الرسالة';

  @override
  String get gitActionMenuCommitDialogRegenerate => 'إعادة التوليد';

  @override
  String get gitActionMenuCommitDialogIncludeUnstaged =>
      'تضمين التغييرات غير المجهَّزة';

  @override
  String get gitActionMenuCommitDialogActionCommit => 'إيداع';

  @override
  String get gitActionMenuCommitDialogActionCommitAndPush => 'إيداع ودفع';

  @override
  String get gitActionMenuCommitDialogConfirm => 'إيداع';

  @override
  String get gitActionMenuCommitDialogIdentityMissing =>
      'لا تتوفر هوية إيداع Git بعد. اضبط user.name وuser.email أولًا.';

  @override
  String get gitActionMenuCommitDialogErrorNoChanges =>
      'لا توجد تغييرات متاحة للإيداع.';

  @override
  String get gitActionMenuCommitDialogErrorMessageRequired =>
      'أدخل رسالة إيداع أو ولّدها قبل الإيداع.';

  @override
  String get gitActionMenuCommitDialogErrorGenerateFailed =>
      'فشل توليد رسالة الإيداع. حاول مرة أخرى أو أدخلها يدويًا.';

  @override
  String gitActionMenuCommitDialogErrorRequestFailed(String error) {
    return 'فشل الإيداع: ⁨$error⁩';
  }

  @override
  String gitActionMenuCommitDialogErrorPushAfterCommitFailed(String error) {
    return 'تم الإيداع لكن فشل الدفع: ⁨$error⁩';
  }

  @override
  String get gitActionMenuCommitDialogToastSuccess =>
      'تم إيداع التغييرات الحالية';

  @override
  String get gitActionMenuCommitDialogToastCommitAndPushSuccess =>
      'تم إيداع التغييرات الحالية ودفعها';

  @override
  String get gitActionMenuPushDialogTitle => 'دفع التغييرات';

  @override
  String get gitActionMenuPushDialogDescriptionTracked =>
      'ادفع أحدث الإيداعات في الفرع الحالي إلى الفرع البعيد.';

  @override
  String get gitActionMenuPushDialogDescriptionUntracked =>
      'سيُنشر الدفع الأول الفرع الحالي عن بُعد ويضبط الفرع الأعلى منه.';

  @override
  String get gitActionMenuPushDialogCurrentBranchLabel => 'الفرع';

  @override
  String get gitActionMenuPushDialogUpstreamLabel => 'الفرع البعيد';

  @override
  String get gitActionMenuPushDialogAheadBehindLabel => 'حالة المزامنة';

  @override
  String gitActionMenuPushDialogAheadBehindValue(String ahead, String behind) {
    return 'متقدم ⁨$ahead⁩ / متأخر ⁨$behind⁩';
  }

  @override
  String get gitActionMenuPushDialogUpstreamPending =>
      'سينشئ الدفع الأول تلقائيًا الفرع الأعلى للفرع الحالي.';

  @override
  String get gitActionMenuPushDialogPushLabel => 'الخطوة التالية';

  @override
  String get gitActionMenuPushDialogPushValue => 'دفع';

  @override
  String get gitActionMenuPushDialogUpToDate =>
      'لا إيداعات للدفع في الفرع الحالي.';

  @override
  String get gitActionMenuPushDialogConfirm => 'دفع';

  @override
  String get gitActionMenuPushDialogErrorSummary =>
      'فشل الدفع. راجع تفاصيل الخطأ أدناه.';

  @override
  String get gitActionMenuPushDialogErrorDetailsLabel => 'تفاصيل الخطأ';

  @override
  String get gitActionMenuPushDialogErrorCopy => 'نسخ الخطأ';

  @override
  String get gitActionMenuPushDialogErrorCopyCopied => 'تم النسخ';

  @override
  String gitActionMenuPushDialogErrorCopyFailed(String error) {
    return 'فشل نسخ تفاصيل الخطأ: ⁨$error⁩';
  }

  @override
  String gitActionMenuPushDialogErrorRequestFailed(String error) {
    return 'فشل الدفع: ⁨$error⁩';
  }

  @override
  String gitActionMenuPushDialogToastSuccess(String target) {
    return 'تم الدفع إلى ⁨$target⁩';
  }

  @override
  String get gitBranchSwitcherLabel => 'الفرع';

  @override
  String get gitBranchSwitcherTriggerAriaLabel => 'تبديل فرع Git';

  @override
  String get gitBranchSwitcherSearchPlaceholder => 'ابحث في الفروع';

  @override
  String get gitBranchSwitcherSectionBranches => 'الفروع';

  @override
  String get gitBranchSwitcherEmpty => 'لا فروع مطابقة';

  @override
  String get gitBranchSwitcherCreateAction => 'إنشاء فرع جديد والتبديل إليه...';

  @override
  String get gitBranchSwitcherCreateDialogTitle =>
      'إنشاء فرع جديد والتبديل إليه';

  @override
  String get gitBranchSwitcherCreateDialogDescription =>
      'أنشئ فرعًا محليًا جديدًا من HEAD الحالي وبدّل إليه فور نجاح الإنشاء.';

  @override
  String get gitBranchSwitcherCreateDialogNameLabel => 'اسم الفرع';

  @override
  String get gitBranchSwitcherCreateDialogPlaceholder =>
      'مثل feature/git-branch-switcher';

  @override
  String get gitBranchSwitcherCreateDialogHelper =>
      'يُدعم الإنشاء والتبديل من HEAD الحالي فقط.';

  @override
  String get gitBranchSwitcherCreateDialogConfirm => 'إنشاء وتبديل';

  @override
  String get gitBranchSwitcherBlockedDialogTitle =>
      'أودِع التغييرات لتبديل الفروع';

  @override
  String get gitBranchSwitcherBlockedDialogDescriptionTracked =>
      'ستُستبدل تغييراتك في الملفات التالية عند تنفيذ checkout:';

  @override
  String get gitBranchSwitcherBlockedDialogDescriptionUntracked =>
      'ستُستبدل الملفات غير المتتبَّعة التالية عند تنفيذ checkout:';

  @override
  String get gitBranchSwitcherBlockedDialogFilesLabel => 'الملفات المتأثرة';

  @override
  String get gitBranchSwitcherBlockedDialogHelper =>
      'أودِع التغييرات الحالية أولًا ثم تابع تبديل الفروع.';

  @override
  String get gitBranchSwitcherBlockedDialogSubmitAction =>
      'إيداع وتبديل الفرع...';

  @override
  String get gitBranchSwitcherCommitDialogTitle => 'إيداع التغييرات';

  @override
  String gitBranchSwitcherCommitDialogDescription(String branchName) {
    return 'بعد انتهاء الإيداع سيتابع التبديل إلى ⁨$branchName⁩ تلقائيًا.';
  }

  @override
  String get gitBranchSwitcherCommitDialogCurrentBranchLabel => 'الفرع الحالي';

  @override
  String get gitBranchSwitcherCommitDialogTargetBranchLabel => 'الفرع الهدف';

  @override
  String get gitBranchSwitcherCommitDialogChangesLabel => 'التغييرات';

  @override
  String get gitBranchSwitcherCommitDialogMessageLabel => 'رسالة الإيداع';

  @override
  String get gitBranchSwitcherCommitDialogMessagePlaceholder =>
      'اتركها فارغة لتوليد رسالة الإيداع تلقائيًا';

  @override
  String get gitBranchSwitcherCommitDialogMessageHelper =>
      'سيُودع هذا افتراضيًا كل التغييرات غير المودعة داخل مساحة العمل الحالية.';

  @override
  String get gitBranchSwitcherCommitDialogConfirm => 'إيداع وتبديل الفرع';

  @override
  String get gitBranchSwitcherCommitDialogIdentityMissing =>
      'لا تتوفر هوية إيداع Git بعد. اضبط user.name وuser.email أولًا.';

  @override
  String gitBranchSwitcherCommitDialogErrorRequestFailed(String error) {
    return 'فشل الإيداع: ⁨$error⁩';
  }

  @override
  String gitBranchSwitcherToastSwitchSuccess(String branchName) {
    return 'تم التبديل إلى الفرع ⁨$branchName⁩';
  }

  @override
  String gitBranchSwitcherToastCreateSuccess(String branchName) {
    return 'تم إنشاء الفرع ⁨$branchName⁩ والتبديل إليه';
  }

  @override
  String get gitBranchSwitcherErrorInvalidBranchName =>
      'اسم الفرع غير صالح. أدخل اسمًا آخر.';

  @override
  String get gitBranchSwitcherErrorBranchAlreadyExists =>
      'هذا الفرع موجود بالفعل. اختر اسمًا آخر.';

  @override
  String get gitBranchSwitcherErrorTargetBranchNotFound =>
      'الفرع الهدف غير موجود محليًا بعد.';

  @override
  String gitBranchSwitcherErrorTrackedOverwrite(
      String extraPaths, String paths) {
    return 'حُجب التبديل لأن ملفات متتبَّعة ستُستبدل: ⁨$paths⁩⁨$extraPaths⁩.';
  }

  @override
  String gitBranchSwitcherErrorUntrackedOverwrite(
      String extraPaths, String paths) {
    return 'حُجب التبديل لأن ملفات غير متتبَّعة ستُستبدل: ⁨$paths⁩⁨$extraPaths⁩.';
  }

  @override
  String get gitBranchSwitcherErrorConflictsPresent =>
      'لا يزال في المستودع تعارضات غير محلولة. حلّها قبل تبديل الفروع.';

  @override
  String get gitBranchSwitcherErrorOperationInProgress =>
      'عملية Git أخرى لا تزال جارية. أنهِها قبل تبديل الفروع.';

  @override
  String get gitBranchSwitcherErrorBranchInOtherWorktree =>
      'هذا الفرع مسحوب بالفعل في شجرة عمل أخرى.';

  @override
  String get gitBranchSwitcherErrorUnknown =>
      'فشل تبديل الفروع. حاول مرة أخرى.';

  @override
  String gitBranchSwitcherErrorRequestFailed(String error) {
    return 'فشلت عملية الفرع: ⁨$error⁩';
  }

  @override
  String get gitGraphTitle => 'مخطط Git';

  @override
  String gitGraphSubtitle(String commits, String lanes) {
    return '⁨$commits⁩ عبر ⁨$lanes⁩';
  }

  @override
  String gitGraphSubtitleHasMore(String commits, String lanes) {
    return '⁨$commits⁩ عبر ⁨$lanes⁩';
  }

  @override
  String get gitGraphGraphAriaLabel => 'مخطط إيداعات Git';

  @override
  String get gitGraphSelectedCommit => 'الإيداع المحدد';

  @override
  String get gitGraphInspectAction => 'فحص الإيداع';

  @override
  String get gitGraphMenuAction => 'مخطط Git';

  @override
  String get gitGraphDialogDescription => 'اعرض مخطط إيداعات المستودع الحالي.';

  @override
  String get gitGraphColumnGraph => 'المخطط';

  @override
  String get gitGraphColumnDescription => 'الوصف';

  @override
  String get gitGraphColumnDate => 'التاريخ';

  @override
  String get gitGraphColumnAuthor => 'المؤلف';

  @override
  String get gitGraphColumnCommit => 'إيداع';

  @override
  String get gitGraphDetailSubject => 'الموضوع';

  @override
  String get gitGraphDetailCommit => 'إيداع';

  @override
  String get gitGraphDetailAuthor => 'المؤلف';

  @override
  String get gitGraphDetailDate => 'التاريخ';

  @override
  String get gitGraphDetailParents => 'الآباء';

  @override
  String get gitGraphEmptyTitle => 'لا إيداعات';

  @override
  String get gitGraphEmptyDescription =>
      'لا يوجد سجل إيداعات لهذا المستودع بعد.';

  @override
  String gitGraphErrorRequestFailed(String error) {
    return 'فشل تحميل مخطط Git: ⁨$error⁩';
  }

  @override
  String get gitGraphRefresh => 'تحديث مخطط Git';

  @override
  String gitGraphRefreshFailed(String error) {
    return 'فشل تحديث مخطط Git: ⁨$error⁩';
  }

  @override
  String get gitGraphLoadMore => 'تحميل مزيد من الإيداعات';

  @override
  String get gitGraphLoadMoreLoading => 'جارٍ تحميل المزيد...';

  @override
  String get fileManagerResizeNavigation => 'تغيير حجم قائمة الملفات';

  @override
  String get fileManagerTitle => 'الملفات';

  @override
  String get fileManagerShowNavigation => 'إظهار التنقل بين الملفات';

  @override
  String get fileManagerHideNavigation => 'إخفاء التنقل بين الملفات';

  @override
  String get fileManagerEmpty => 'اختر ملفًا من قائمة التنقل';

  @override
  String get codeViewerTitle => 'عارض الشيفرة';

  @override
  String get codeViewerClose => 'إغلاق عارض الشيفرة';

  @override
  String get codeViewerLoadingFile => 'جارٍ تحميل الملف...';

  @override
  String get codeViewerLoadingImage => 'جارٍ تحميل معاينة الصورة...';

  @override
  String get codeViewerFileMissing =>
      'الملف غير موجود، أو لا يمكن لهذه البيئة الوصول إلى هذا المسار.';

  @override
  String get codeViewerBinary =>
      'يبدو أن هذا الملف بيانات ثنائية ولا يمكن عرضه كشيفرة بعد.';

  @override
  String get codeViewerEdit => 'تعديل الملف';

  @override
  String get codeViewerSave => 'حفظ';

  @override
  String get codeViewerSaveConfirmTitle => 'حفظ التغييرات؟';

  @override
  String codeViewerSaveConfirmDescription(String path) {
    return 'ستُكتب تعديلاتك إلى ⁨$path⁩';
  }

  @override
  String get codeViewerSaveConfirmCancel => 'متابعة التعديل';

  @override
  String get codeViewerDiscard => 'تجاهل';

  @override
  String get codeViewerEditConflict =>
      'تغيّر هذا الملف في مكان آخر. أعد تحميله قبل الحفظ.';

  @override
  String codeViewerTooLargeToEdit(String size) {
    return 'هذا الملف أكبر من أن يُحرَّر هنا. تم تحميل أول ⁨$size⁩ فقط.';
  }

  @override
  String get codeViewerUnsavedChanges => 'تجاهل التغييرات غير المحفوظة؟';

  @override
  String get codeViewerDiscardUnsavedTitle => 'تجاهل التغييرات غير المحفوظة؟';

  @override
  String get codeViewerDiscardUnsavedDescription =>
      'ستفقد تغييراتك غير المحفوظة في هذا الملف.';

  @override
  String get codeViewerSaving => 'جارٍ الحفظ…';

  @override
  String get codeViewerSaved => 'تم الحفظ';

  @override
  String get codeViewerImageUnavailable => 'معاينة الصورة غير متاحة حاليًا.';

  @override
  String get codeViewerLoadingMedia => 'جارٍ تحميل معاينة الوسائط...';

  @override
  String get codeViewerMediaUnavailable =>
      'معاينة هذه الوسائط غير متاحة حاليًا.';

  @override
  String get codeViewerMediaUnsupported =>
      'لا تستطيع هذه البيئة تشغيل صيغة الوسائط هذه.';

  @override
  String get codeViewerMediaLoadFailed =>
      'فشل تحميل الوسائط. حاول لاحقًا أو افتحها في تطبيق خارجي.';

  @override
  String get codeViewerLoadingPdf => 'جارٍ تحميل معاينة PDF...';

  @override
  String get codeViewerPdfUnavailable => 'معاينة PDF هذه غير متاحة حاليًا.';

  @override
  String get codeViewerPdfLoading => 'جارٍ تحميل PDF...';

  @override
  String get codeViewerPdfLoadError => 'فشل تحميل PDF';

  @override
  String get codeViewerPdfNoData => 'لا بيانات PDF';

  @override
  String get codeViewerPdfPreviousPage => 'الصفحة السابقة';

  @override
  String get codeViewerPdfNextPage => 'الصفحة التالية';

  @override
  String get codeViewerPdfPageInput => 'رقم الصفحة';

  @override
  String get codeViewerPdfZoomIn => 'تكبير';

  @override
  String get codeViewerPdfZoomOut => 'تصغير';

  @override
  String get codeViewerOfficeUnavailable => 'لا يمكن معاينة ملف Office هذا.';

  @override
  String get codeViewerOfficeTooLarge =>
      'ملف Office هذا كبير جدًا للمعاينة (الحد الأقصى 25 ميجابايت).';

  @override
  String get codeViewerExcelSheetTabs => 'أوراق المصنف';

  @override
  String get codeViewerLoadingPptx => 'جارٍ تحميل معاينة العرض التقديمي...';

  @override
  String get codeViewerPptxUnavailable =>
      'معاينة هذا العرض التقديمي غير متاحة حاليًا.';

  @override
  String get codeViewerPptxLoading => 'جارٍ تحميل العرض التقديمي...';

  @override
  String get codeViewerPptxLoadError => 'فشل تحميل العرض التقديمي';

  @override
  String get codeViewerPptxNoSlides => 'لا شرائح في هذا العرض التقديمي';

  @override
  String get codeViewerPptxFileTooLarge =>
      'يتجاوز هذا العرض التقديمي حد المعاينة البالغ 64 ميجابايت.';

  @override
  String get codeViewerPptxLegacyFileTooLarge =>
      'تستطيع هذه البيئة البعيدة معاينة عروض تقديمية حتى 8 ميجابايت.';

  @override
  String get codeViewerPptxIncomplete =>
      'تغيّر هذا العرض التقديمي أو اقتُطع أثناء قراءته، لذا لا يمكن معاينته. حاول مرة أخرى.';

  @override
  String get codeViewerPptxPreviousPage => 'الشريحة السابقة';

  @override
  String get codeViewerPptxNextPage => 'الشريحة التالية';

  @override
  String get codeViewerPptxPageInput => 'رقم الشريحة';

  @override
  String get codeViewerPptxZoomIn => 'تكبير';

  @override
  String get codeViewerPptxSelectElement => 'تحديد عنصر';

  @override
  String get codeViewerPptxExitElementSelection => 'الخروج من التحديد';

  @override
  String get codeViewerPptxAiEdit => 'تعديل بالذكاء الاصطناعي';

  @override
  String get codeViewerPptxCommentPlaceholder => 'أضف تعليقًا لهذا العنصر';

  @override
  String get codeViewerPptxCancelAiEdit => 'إلغاء';

  @override
  String get codeViewerPptxAddToConversation => 'إضافة إلى المحادثة';

  @override
  String get codeViewerPptxZoomOut => 'تصغير';

  @override
  String get codeViewerPptxThumbnails => 'الصور المصغرة للشرائح';

  @override
  String codeViewerPptxThumbnail(String pageNumber) {
    return 'الشريحة ⁨$pageNumber⁩';
  }

  @override
  String get codeViewerPptxExportPdf => 'تصدير بصيغة PDF';

  @override
  String get codeViewerPptxExportingPdf => 'جارٍ تصدير PDF...';

  @override
  String codeViewerPptxExportPdfSuccess(String path) {
    return 'حُفظ PDF في ⁨$path⁩';
  }

  @override
  String get codeViewerPptxExportPdfFailed => 'فشل تصدير PDF';

  @override
  String get codeViewerEmpty => 'الملف فارغ';

  @override
  String get codeViewerFileTooLarge =>
      'يتجاوز هذا الملف حد المعاينة البالغ 256 كيلوبايت. افتحه في محرر آخر لعرض محتواه كاملًا.';

  @override
  String get codeViewerFileTooLargeHint =>
      'للتعديل، اطلب من الوكيل في المحادثة (مثلًا: «اعرض آخر 100 سطر من هذا الملف»)، أو افتحه من تبويب الملفات بأداة خارجية.';

  @override
  String get codeViewerViewCode => 'عرض الشيفرة';

  @override
  String get codeViewerViewDiff => 'عرض الفروقات';

  @override
  String get codeViewerOpenSourcePreview => 'معاينة المصدر';

  @override
  String get codeViewerMarkdownMode => 'Markdown';

  @override
  String get codeViewerMarkdownPreview => 'معاينة';

  @override
  String get codeViewerMarkdownSource => 'المصدر';

  @override
  String get codeViewerSvgMode => 'SVG';

  @override
  String get codeViewerSvgPreview => 'معاينة';

  @override
  String get codeViewerSvgSource => 'الشيفرة';

  @override
  String get codeViewerWrapLines => 'التفاف الأسطر';

  @override
  String get codeBlockMermaidAriaLabel => 'مخطط Mermaid';

  @override
  String get codeBlockWrapLines => 'التفاف الأسطر';

  @override
  String get codeBlockCopyCode => 'نسخ الشيفرة';

  @override
  String get codeBlockMermaidEmpty => 'مصدر Mermaid فارغ.';

  @override
  String get codeBlockMermaidError => 'فشل عرض مخطط Mermaid';

  @override
  String get codeBlockMermaidOpenPreview => 'فتح المعاينة';

  @override
  String get codeBlockMermaidPreviewDescription =>
      'معاينة مخطط Mermaid قابلة للتكبير والتحريك.';

  @override
  String get codeBlockMermaidZoomIn => 'تكبير';

  @override
  String get codeBlockMermaidZoomOut => 'تصغير';

  @override
  String get codeBlockMermaidZoomLevel => 'مستوى التكبير';

  @override
  String codeBlockMermaidZoomToPercent(num percent) {
    return 'تكبير إلى ⁨$percent%⁩';
  }

  @override
  String get codeBlockMermaidZoomToFit => 'ملاءمة الحجم';

  @override
  String get codeBlockMermaidFit => 'ملاءمة النافذة';

  @override
  String get codeBlockMermaidResetZoom => 'إعادة ضبط التكبير';

  @override
  String get codeBlockMermaidReset => 'إعادة ضبط التكبير';

  @override
  String get codeBlockMermaidClose => 'إغلاق المعاينة';

  @override
  String get codeBlockMermaidLoading => 'جارٍ عرض المخطط...';

  @override
  String get codeBlockMermaidSource => 'المصدر';

  @override
  String get markdownTableCopyMarkdown => 'نسخ Markdown';

  @override
  String get markdownTableDownloadCsv => 'تنزيل CSV';

  @override
  String get markdownTableOpenPreview => 'معاينة الجدول';

  @override
  String get markdownTableExpandScrollMode => 'توسيع منطقة تمرير الجدول';

  @override
  String get markdownTableCollapseScrollMode => 'طي منطقة تمرير الجدول';

  @override
  String get markdownTablePreviewTitle => 'معاينة الجدول';

  @override
  String get markdownTablePreviewDescription =>
      'راجع الجدول في عرض أكبر قابل للتمرير.';

  @override
  String get markdownTableCopySucceeded => 'تم نسخ جدول Markdown';

  @override
  String markdownTableCopyFailed(String error) {
    return 'فشل نسخ الجدول: ⁨$error⁩';
  }

  @override
  String get markdownTableDownloadFailed => 'فشل تنزيل الجدول';

  @override
  String get codeViewerCommentAdd => 'إضافة تعليق';

  @override
  String get codeViewerCommentAddTooltip => 'انقر أو اسحب للتعليق';

  @override
  String get codeViewerCommentPlaceholder => 'تعليق اختياري على هذا الشيفرة...';

  @override
  String get codeViewerCommentSubmit => 'إضافة إلى المحادثة';

  @override
  String get codeViewerCommentDelete => 'حذف التعليق';

  @override
  String codeViewerCommentLine(String line) {
    return 'تعليق على السطر ⁨$line⁩';
  }

  @override
  String codeViewerCommentRange(String endLine, String startLine) {
    return 'تعليق على الأسطر من ⁨$startLine⁩ إلى ⁨$endLine⁩';
  }

  @override
  String get codeViewerCommentContextLabel => 'سياق الشيفرة';

  @override
  String get codeViewerCommentCommentLabel => 'التعليق';

  @override
  String get codeViewerReviewTargetLineMissing =>
      'السطر الهدف غير موجود. يظهر التعليق أعلى الملف.';

  @override
  String get chatCodeCommentsRemove => 'إزالة تعليقات الشيفرة';

  @override
  String get chatCodeCommentCardsCollapseAll => 'طيّ التعليقات';

  @override
  String chatCodeCommentCardsOpenReview(String title) {
    return 'فتح مراجعة الشيفرة لـ ⁨$title⁩';
  }

  @override
  String get chatPptxElementsRemove => 'إزالة عنصر الشريحة';

  @override
  String get chatPptxElementsPreviewFileMissing =>
      'العرض التقديمي المشار إليه لم يعد موجودًا.';

  @override
  String chatPptxElementsPreviewPageMissing(String pageNumber) {
    return 'الشريحة ⁨$pageNumber⁩ لم تعد موجودة. تم فتح العرض التقديمي بدلًا منها.';
  }

  @override
  String chatPptxElementsPreviewSourceChanged(String pageNumber) {
    return 'تغيّر العرض التقديمي. تم فتح الشريحة ⁨$pageNumber⁩، لكن محتواها قد يختلف.';
  }

  @override
  String get chatPptxElementsPreviewScopeUnavailable =>
      'مرجع هذا العرض التقديمي غير متاح في مساحة العمل الحالية.';

  @override
  String get chatWebElementsRemove => 'إزالة سياق عنصر الويب';

  @override
  String get appHeaderOpenInFinder => 'فتح في Finder';

  @override
  String get appHeaderOpenInFileExplorer => 'فتح في مستكشف الملفات';

  @override
  String get appHeaderOpenInFileManager => 'فتح في مدير الملفات';

  @override
  String get appHeaderOpenInFileManagerFailed =>
      'تعذّر الفتح في مدير ملفات النظام';

  @override
  String appHeaderOpenInEditor(String editor) {
    return 'فتح في ⁨$editor⁩';
  }

  @override
  String get appHeaderSelectOpenApp => 'اختر تطبيقًا';

  @override
  String get appHeaderCopyPath => 'نسخ المسار';

  @override
  String get fileActionsCopyAbsolutePath => 'نسخ المسار الكامل';

  @override
  String get fileActionsCopyRelativePath => 'نسخ المسار النسبي';

  @override
  String get appHeaderCopyTaskPath => 'نسخ مسار المهمة';

  @override
  String get appHeaderCopyClaudeJsonlPath => 'نسخ مسار JSONL';

  @override
  String get appHeaderCopySessionId => 'نسخ معرّف الجلسة';

  @override
  String get appHeaderReloadSession => 'إعادة تحميل الجلسة';

  @override
  String get appHeaderReloadSessionSuccess => 'أُعيد تحميل الجلسة';

  @override
  String get appHeaderReloadSessionFailed => 'تعذّرت إعادة تحميل الجلسة';

  @override
  String get appHeaderWorkspaceSessionActionLoading =>
      'جارٍ تطبيق تغييرات الجلسة...';

  @override
  String get appHeaderCopyLogPath => 'نسخ مسار السجل';

  @override
  String get appHeaderGoToProviderConfig => 'الانتقال إلى الإعداد';

  @override
  String get appHeaderGoToProviderConfigPrefix => 'الانتقال إلى إعداد ';

  @override
  String get appHeaderGoToProviderConfigSuffix => 'config';

  @override
  String get appHeaderOpenProviderConfigWithEditorPrefix => 'استخدم ';

  @override
  String get appHeaderOpenProviderConfigWithEditorMiddle => ' لفتح ';

  @override
  String get appHeaderOpenProviderConfigWithEditorSuffix => ' ملف الإعداد';

  @override
  String appHeaderOpenProviderConfigInEditorFailed(String editor) {
    return 'تعذّر فتح إعداد المزوّد في ⁨$editor⁩';
  }

  @override
  String get workspaceHeaderHelpMenu => 'المساعدة';

  @override
  String get workspaceHeaderHelpIssueReport => 'الإبلاغ عن مشكلة';

  @override
  String get workspaceHeaderHelpReportVulnerability => 'الإبلاغ عن ثغرة';

  @override
  String get workspaceHeaderHelpProductRequest => 'طلب ميزة';

  @override
  String get workspaceHeaderHelpProductRequestDraft => 'أود أن أقترح: ';

  @override
  String get workspaceHeaderHelpCommunity => 'مجتمع المستخدمين';

  @override
  String get workspaceHeaderHelpDocs => 'وثائق المنتج';

  @override
  String get titleBarMenuFile => 'ملف';

  @override
  String get titleBarMenuView => 'عرض';

  @override
  String get titleBarMenuHelp => 'مساعدة';

  @override
  String get titleBarMenuFileNewTask => 'مهمة جديدة';

  @override
  String get titleBarMenuFileOpenWorkspace => 'فتح مساحة عمل';

  @override
  String get titleBarMenuFileCloseWindow => 'إغلاق النافذة';

  @override
  String get titleBarWindowMenu => 'قائمة النافذة';

  @override
  String get titleBarWindowMinimize => 'تصغير النافذة';

  @override
  String get titleBarWindowToggleMaximize => 'تكبير النافذة أو استعادتها';

  @override
  String get titleBarMenuViewToggleFullScreen => 'تبديل ملء الشاشة';

  @override
  String get titleBarMenuViewActualSize => 'الحجم الفعلي';

  @override
  String get titleBarMenuViewZoomIn => 'تكبير';

  @override
  String get titleBarMenuViewZoomOut => 'تصغير';

  @override
  String get titleBarMenuHelpAbout => 'حول Reev';

  @override
  String get titleBarMenuHelpCheckForUpdates => 'التحقق من التحديثات';

  @override
  String get titleBarMenuHelpFeedback => 'ملاحظات';

  @override
  String get sidebarMenuCommunity => 'المجتمع';

  @override
  String get titleBarMenuHelpExportLogs => 'تصدير السجلات';

  @override
  String get titleBarMenuHelpToggleDevTools => 'تبديل أدوات المطوّر';

  @override
  String get titleBarMenuHelpResourceManager => 'مدير الموارد';

  @override
  String get titleBarMenuHelpToggleReevStdioTap => 'التقاط حركة stdio للوكيل';

  @override
  String get titleBarMenuHelpClearAllData => 'مسح كل البيانات';

  @override
  String get directoryBrowserErrorUnavailable =>
      'تعذّر فتح هذا المجلد. تحقق من وجوده ومن صلاحية الوصول إليه، أو اختر مجلدًا آخر.';

  @override
  String remoteDirectoryWillOpen(String path) {
    return 'سيتم فتح ⁨$path⁩';
  }

  @override
  String get directoryBrowserTitle => 'اختيار مجلد';

  @override
  String get directoryBrowserPathPlaceholder => 'أدخل المسار';

  @override
  String get directoryBrowserGo => 'انتقال';

  @override
  String get directoryBrowserShowHidden => 'إظهار المجلدات المخفية';

  @override
  String get directoryBrowserHideHidden => 'إخفاء المجلدات المخفية';

  @override
  String get directoryBrowserNoSubdirs => 'لا توجد مجلدات فرعية';

  @override
  String get directoryBrowserSelectDir => 'فتح مساحة العمل هنا';

  @override
  String get directoryBrowserOpening => 'جارٍ الفتح…';

  @override
  String get directoryBrowserErrorSystem => 'فشل الحصول على معلومات النظام';

  @override
  String directoryBrowserErrorReadDir(String error) {
    return 'فشلت قراءة المجلد: ⁨⁨$error⁩⁩';
  }

  @override
  String get updateReadyShortTitle => 'تحديث';

  @override
  String updateReadyTitle(String version) {
    return 'تحديث v⁨$version⁩';
  }

  @override
  String updateReadyReleaseNotesTitle(String version) {
    return 'ملاحظات إصدار v⁨$version⁩';
  }

  @override
  String updateReadyTooltip(String version) {
    return 'الإصدار v⁨$version⁩ جاهز، انقر لإعادة التشغيل والتحديث';
  }

  @override
  String updateAvailableTooltip(String version) {
    return 'إصدار جديد v⁨$version⁩ متاح. انقر للمراجعة.';
  }

  @override
  String updateReadyConfirmTitle(String version) {
    return 'التحديث إلى v⁨$version⁩؟';
  }

  @override
  String get updateReadyConfirmDescription =>
      'سيُغلق التطبيق ويُعاد تشغيله للتحديث. ستتوقف المهام الجارية.';

  @override
  String get updateReadyConfirmOk => 'إعادة التشغيل والتحديث الآن';

  @override
  String get updateReadyConfirmCancel => 'لاحقًا';

  @override
  String updateDialogAvailableTitle(String version) {
    return 'إصدار جديد v⁨$version⁩';
  }

  @override
  String updateDialogDownloadingTitle(String version) {
    return 'جارٍ تنزيل v⁨$version⁩';
  }

  @override
  String updateDialogReadyTitle(String version) {
    return 'الإصدار v⁨$version⁩ جاهز';
  }

  @override
  String updateDialogReleaseDate(String date) {
    return '⁨$date⁩';
  }

  @override
  String get updateDialogReleaseNotesExpand => 'عرض';

  @override
  String get updateDialogReleaseNotesCollapse => 'إخفاء';

  @override
  String get updateDialogDownloadAndUpdate => 'تنزيل التحديث';

  @override
  String get updateDialogCancelDownload => 'إلغاء التنزيل';

  @override
  String get updateDialogAutoDownloadAndInstall =>
      'تنزيل التحديثات وتثبيتها تلقائيًا في المرة القادمة';

  @override
  String get updateDialogDownloadingAction => 'جارٍ التنزيل';

  @override
  String get updateDialogDownloadProgress => 'تقدم التنزيل';

  @override
  String get updateDialogRestartToUpdate => 'إعادة التشغيل للتحديث';

  @override
  String get updateDialogSkipVersion => 'تخطي هذا الإصدار';

  @override
  String get updateDialogLater => 'لاحقًا';

  @override
  String updateToastUpToDate(String version) {
    return 'أنت على أحدث إصدار (v⁨$version⁩)';
  }

  @override
  String updateToastAvailable(String version) {
    return 'إصدار جديد v⁨$version⁩ متاح';
  }

  @override
  String updateToastDownloading(String version) {
    return 'جارٍ تنزيل الإصدار الجديد v⁨$version⁩';
  }

  @override
  String updateToastAlreadyDownloading(String progress) {
    return 'جارٍ تنزيل الإصدار الجديد (⁨$progress%⁩)';
  }

  @override
  String updateToastReady(String version) {
    return 'تم تنزيل v⁨$version⁩، أعد التشغيل للتثبيت';
  }

  @override
  String get updateToastDevSkipped => 'التحديثات معطلة في إصدارات التطوير';

  @override
  String updateToastError(String error) {
    return 'فشل التحقق من التحديث: ⁨$error⁩';
  }

  @override
  String get forceUpdateTitle => 'حدّث Reev للمتابعة';

  @override
  String forceUpdateDescription(String currentVersion, String minimalVersion) {
    return 'إصدارك الحالي v⁨$currentVersion⁩ أقدم من الحد الأدنى المدعوم v⁨$minimalVersion⁩. حدّث أولًا قبل متابعة استخدام هذا العميل.';
  }

  @override
  String get forceUpdateCurrentVersion => 'الإصدار الحالي';

  @override
  String get forceUpdateMinimalVersion => 'الحد الأدنى للإصدار';

  @override
  String get forceUpdateActionCheck => 'التحقق من التحديث وتنزيله';

  @override
  String get forceUpdateActionRestart => 'إعادة التشغيل لتثبيت التحديث';

  @override
  String get forceUpdateActionReload => 'إعادة تحميل الصفحة';

  @override
  String get desktopMenuHelpCheckingForUpdates => 'جارٍ التحقق من التحديثات...';

  @override
  String desktopMenuHelpUpdateAvailableVersion(String version) {
    return 'تحديث متاح ⁨$version⁩';
  }

  @override
  String desktopMenuHelpDownloadingUpdateVersion(String version) {
    return 'جارٍ تنزيل التحديث ⁨$version⁩...';
  }

  @override
  String desktopMenuHelpDownloadingUpdateProgress(String progress) {
    return 'جارٍ تنزيل التحديث... ⁨$progress⁩';
  }

  @override
  String get desktopMenuHelpRestartUpdateAction => 'إعادة التشغيل للتحديث';

  @override
  String desktopMenuHelpRestartToUpdate(String version) {
    return 'إعادة التشغيل للتحديث (⁨$version⁩)';
  }

  @override
  String get postUpdateReleaseNotesTitle => 'ملاحظات الإصدار';

  @override
  String get postUpdateReleaseNotesAcknowledge => 'فهمت';

  @override
  String get projectSelectorHeroTitle => 'افتح بسرعة. وابقَ مركّزًا.';

  @override
  String get projectSelectorHeroDescription =>
      'اختر مساحة عمل، وعُد للعمل، وأبقِ الواجهة نظيفة.';

  @override
  String get appErrorTitle => 'واجه التطبيق مشكلة';

  @override
  String get appErrorDescription =>
      'تم رصد خطأ في الصفحة، فلا داعي لعرض شاشة فارغة. جرّب مرة أخرى أولًا، وأعد تحميل التطبيق إذا استمرت المشكلة.';

  @override
  String get appErrorRetry => 'حاول مرة أخرى';

  @override
  String get appErrorReload => 'إعادة تحميل التطبيق';

  @override
  String get appErrorHint => 'تم تسجيل تفاصيل التشخيص للمساعدة في التحقيق.';

  @override
  String get appErrorDetails => 'عرض مكدّس المكوّنات';

  @override
  String get appErrorUnknown => 'خطأ غير معروف';

  @override
  String get appErrorSectionTitle => 'واجه هذا القسم مشكلة';

  @override
  String get appErrorSectionDescription =>
      'الخطأ محصور في هذا القسم، لذا يمكن لبقية التطبيق متابعة العمل. جرّب هذا القسم مرة أخرى أولًا، وأعد تحميل التطبيق إذا استمرت المشكلة.';

  @override
  String get appErrorSectionRetry => 'أعد محاولة هذا القسم';

  @override
  String get appErrorSectionHint =>
      'تم تسجيل تفاصيل التشخيص للمساعدة في التحقيق.';

  @override
  String get workspaceOpenWorkspace => 'فتح مساحة عمل';

  @override
  String get workspaceOpenFolder => 'فتح مجلد';

  @override
  String get workspaceOpenPluginsSettings => 'سوق الإضافات';

  @override
  String get workspaceBackToWorkspace => 'العودة إلى مساحة العمل';

  @override
  String get workspaceWslUncPromptTitle => 'فتح هذا عبر اتصال WSL البعيد؟';

  @override
  String workspaceWslUncPromptDescription(String path) {
    return 'اخترت مسار WSL:\n⁨$path⁩\n\nنوصي بفتحه عبر اتصال WSL، لكن يمكنك المتابعة بالمسار.';
  }

  @override
  String get workspaceWslUncPromptOpenWsl => 'فتح اتصال WSL';

  @override
  String get workspaceWslUncPromptContinuePath => 'المتابعة بالمسار';

  @override
  String taskListCodexConnectivityUnavailable(String host) {
    return 'تعذّر على التهيئة المسبقة الوصول إلى ⁨$host⁩. قد يفشل بدء المحادثة حتى تتوفر الشبكة.';
  }

  @override
  String get workspaceSidebarWorkspaces => 'المهام';

  @override
  String get workspaceSidebarArchivedTasks => 'المؤرشفة';

  @override
  String get workspaceSidebarTaskViewOptions => 'التصفية والترتيب';

  @override
  String get workspaceSidebarOrganize => 'العرض';

  @override
  String get workspaceSidebarOrganizeGrouped => 'المجموعة';

  @override
  String get workspaceSidebarOrganizeByProject => 'المشروع';

  @override
  String get workspaceSidebarConversationsSection => 'المهام';

  @override
  String get workspaceSidebarProjectsSection => 'المشاريع';

  @override
  String get workspaceSidebarNewConversation => 'مهمة جديدة';

  @override
  String workspaceSidebarReorderSection(String section) {
    return 'نقل قسم ⁨$section⁩';
  }

  @override
  String get workspaceSidebarSortBy => 'ترتيب حسب';

  @override
  String get workspaceSidebarSortByCreated => 'الإنشاء';

  @override
  String get workspaceSidebarSortByManual => 'مخصص';

  @override
  String get workspaceSidebarSortByUpdated => 'التحديث';

  @override
  String get workspaceSidebarReconnect => 'إعادة الاتصال';

  @override
  String get workspaceSidebarSourceTaskUnavailable =>
      'هذا الجهاز غير جاهز. أعد الاتصال به أولًا.';

  @override
  String get workspaceSidebarConnectIdentifyTitle => 'توصيل هذا الجهاز';

  @override
  String get workspaceSidebarConnectionOffline => 'غير متصل';

  @override
  String get workspaceSidebarOpenRemoteProject => 'فتح مشروع بعيد';

  @override
  String get workspaceSidebarRemoteProject => 'مشروع بعيد';

  @override
  String workspaceSidebarConnectionDetails(String device) {
    return 'عرض تفاصيل الاتصال لـ ⁨$device⁩';
  }

  @override
  String get workspaceSidebarOpenProjectHint => 'انقر اسم المشروع لفتحه';

  @override
  String get workspaceSidebarReconnectProjectHint =>
      'انقر اسم المشروع لإعادة الاتصال وفتح هذا المجلد';

  @override
  String get workspaceSidebarProjectPath => 'المجلد';

  @override
  String get workspaceSidebarProjectDevice => 'الجهاز';

  @override
  String get workspaceSidebarProjectLine => 'الاتصال';

  @override
  String get settingsSourcePending => 'غير متصل';

  @override
  String get settingsSourcePendingDescription =>
      'تتحدث تفاصيل الجهاز تلقائيًا بعد الاتصال';

  @override
  String get workspaceSidebarConnecting => 'جارٍ الاتصال';

  @override
  String get workspaceSidebarRecoveringAutomatic =>
      'جارٍ استعادة الاتصال تلقائيًا';

  @override
  String get connectionHealthDegraded =>
      'الاتصال غير مستقر — تتم إعادة الاتصال تلقائيًا';

  @override
  String workspaceSidebarRecoveringAutomaticShort(String attempt, num limit) {
    return 'جارٍ الاستعادة ⁨$attempt⁩/$limit';
  }

  @override
  String get workspaceSidebarManageDevice => 'الإدارة في الإعدادات';

  @override
  String get workspaceSidebarNewRemoteConnection => 'اتصال بعيد جديد…';

  @override
  String workspaceSidebarRecoveringAutomaticAttempt(String attempt, num limit) {
    return 'جارٍ استعادة الاتصال تلقائيًا (⁨$attempt⁩/$limit)';
  }

  @override
  String get workspaceSidebarReconnectingManual => 'جارٍ إعادة الاتصال يدويًا';

  @override
  String get workspaceSidebarNotConnected => 'غير متصل';

  @override
  String get remoteErrorSourceServerInstallRequired =>
      'الجهاز البعيد غير مثبّت. أكّد التثبيت للمتابعة.';

  @override
  String get remoteErrorSourceServerIdentityChangePending =>
      'تغيّرت هوية هدف الاتصال. أكّد ما إذا كنت تريد استخدامه كجهاز جديد.';

  @override
  String get remoteErrorCredentialsRequired =>
      'لا توجد بيانات اعتماد SSH صالحة (كلمة مرور أو مفتاح خاص). ارجع إلى الإعدادات لإضافتها.';

  @override
  String get remoteErrorSourceServerUpgradeRequired =>
      'الجهاز البعيد غير متوافق مع إصدار Reev لسطح المكتب هذا ويجب ترقيته.';

  @override
  String get remoteErrorSourceServerRunningTasks =>
      'ما زالت هناك مهام قيد التشغيل على الجهاز البعيد. انتظر انتهاءها أو أكّد التحديث القسري.';

  @override
  String get remoteErrorWorkspaceTaskIdentityConflict =>
      'يحتوي هذا المجلد البعيد على تعارضات في هوية المهام لا يمكن دمجها تلقائيًا.';

  @override
  String get remoteErrorWorkspaceConfigConflict =>
      'يحتوي هذا المجلد البعيد على تعارضات في الإعدادات لا يمكن دمجها تلقائيًا.';

  @override
  String get remoteErrorBindCanceled => 'أُلغي ربط مساحة العمل البعيدة.';

  @override
  String get remoteErrorBindSessionMissing =>
      'جلسة مساحة العمل البعيدة لم تعد متاحة. أعد الاتصال وحاول مرة أخرى.';

  @override
  String get remoteErrorWorkspaceDirectoryUnavailable =>
      'مجلد المشروع البعيد غير موجود أو ليس مجلدًا أو يتعذّر الوصول إليه. تحقق من المجلد والصلاحيات ثم حاول مرة أخرى.';

  @override
  String remoteErrorRecoveryBudgetExhausted(String attempt, num limit) {
    return 'توقفت الاستعادة التلقائية بعد ⁨$attempt⁩/$limit محاولات. أعد الاتصال يدويًا للمحاولة مرة أخرى.';
  }

  @override
  String get remoteErrorWorkspaceMigrationPlanDiverged =>
      'ظهرت هوية جديدة لمساحة عمل أثناء إيقاف النقل مؤقتًا. راجع تقرير النقل قبل إعادة المحاولة.';

  @override
  String get remoteErrorWorkspaceSessionGenerationChanged =>
      'تغيّرت قاعدة بيانات الجلسات أثناء إيقاف النقل مؤقتًا. استعد الجيل المسجّل قبل إعادة المحاولة.';

  @override
  String get remoteErrorHostUnreachable => 'تعذّر الاتصال بالمضيف';

  @override
  String get remoteErrorConnectionTimeout => 'انتهت مهلة الاتصال';

  @override
  String get remoteErrorHostNotFound => 'المضيف غير موجود';

  @override
  String get remoteErrorHostKeyChanged => 'تغيّرت هوية المضيف';

  @override
  String get remoteErrorDownloadFailed => 'فشل التنزيل';

  @override
  String get remoteErrorUploadFailed => 'فشل الرفع';

  @override
  String get remoteErrorPreflightFailed => 'فشل فحص البيئة البعيدة';

  @override
  String get remoteErrorInstallFailed => 'فشل التثبيت عن بُعد';

  @override
  String get remoteErrorSpaceInsufficient =>
      'لا توجد مساحة كافية على الجهاز البعيد';

  @override
  String get remoteErrorPermissionDenied => 'رُفضت صلاحية الكتابة عن بُعد';

  @override
  String get remoteErrorConnectionCanceled => 'أُلغي الاتصال';

  @override
  String get remoteErrorUnknown => 'فشل الاتصال';

  @override
  String get settingsSourceRecentLog => 'عرض السجلات الأخيرة';

  @override
  String get remoteErrorRetryableHint => 'يمكنك المحاولة مرة أخرى لاحقًا.';

  @override
  String get remoteErrorConnectionClosed => 'أُغلق الاتصال البعيد';

  @override
  String get workspaceSidebarUnavailableLocalDirectory =>
      'مجلد مساحة العمل غير موجود أو لا يمكن الوصول إليه. يمكنك عرض السجل فقط حاليًا. استعد المجلد وأعد تشغيل Reev للمتابعة.';

  @override
  String get workspaceSidebarToggleSidebar => 'تبديل الشريط الجانبي';

  @override
  String get workspaceSidebarResizeSidebar => 'تغيير حجم الشريط الجانبي';

  @override
  String get workspaceSidebarShowFileTree => 'عرض الملفات';

  @override
  String get workspaceFileTreeTitle => 'مساحة العمل';

  @override
  String get workspaceFileTreeBackToTasks => 'العودة إلى المهام';

  @override
  String get workspaceFileTreeRefresh => 'تحديث شجرة الملفات';

  @override
  String get workspaceFileTreeEmpty => 'هذا المجلد فارغ.';

  @override
  String get workspaceFileTreeNoResults => 'لا توجد ملفات مطابقة.';

  @override
  String get workspaceFileTreeSearchLabel => 'البحث في الملفات';

  @override
  String get workspaceFileTreeSearchPlaceholder => 'ابحث في الملفات...';

  @override
  String get workspaceFileTreeClearSearch => 'مسح بحث الملفات';

  @override
  String get workspaceFileTreeShowChangedFiles => 'عرض الملفات المتغيرة فقط';

  @override
  String get workspaceFileTreeShowAllFiles => 'عرض كل الملفات';

  @override
  String get workspaceFileTreeReadFailed => 'تعذّرت قراءة المجلد';

  @override
  String get workspaceFileTreeOpenWith => 'فتح باستخدام';

  @override
  String get workspaceFileTreeOpenInBrowser => 'فتح في المتصفح المدمج';

  @override
  String get workspaceFileTreeOpenFailed => 'تعذّر فتح هذا العنصر';

  @override
  String get workspaceFileTreeAddToChat => 'إضافة إلى المحادثة';

  @override
  String get workspaceFileTreeGitStatusIgnored => 'متجاهَل';

  @override
  String get sshTrigger => 'اتصال SSH';

  @override
  String get sshTitle => 'اتصال SSH عن بُعد';

  @override
  String get sshHost => 'المضيف';

  @override
  String get sshHostPlaceholder => 'أدخل عنوان المضيف أو IP، مثل 192.168.1.100';

  @override
  String get sshPort => 'المنفذ';

  @override
  String get sshUsername => 'اسم المستخدم';

  @override
  String get sshUsernamePlaceholder => 'أدخل اسم المستخدم، مثل root';

  @override
  String get sshAuthMethod => 'طريقة المصادقة';

  @override
  String get sshAuthPassword => 'كلمة المرور';

  @override
  String get sshAuthPrivateKey => 'المفتاح الخاص';

  @override
  String get sshAssetInstallMode => 'طريقة تنزيل الموارد';

  @override
  String get sshAdvancedOptions => 'خيارات متقدمة';

  @override
  String get sshAssetInstallModeLocalDownloadUpload =>
      'التنزيل محليًا ثم الرفع';

  @override
  String get sshAssetInstallModeRemoteDownload => 'التنزيل على الخادم البعيد';

  @override
  String get sshAssetInstallModeDescription =>
      'التنزيل على الخادم البعيد يقلل انتظار الرفع، لكن يجب أن يصل الخادم إلى شبكة توزيع Reev (CDN) وأن تتوفر عليه أدوات التنزيل وفك الضغط والتحقق من المجموع الاختباري.';

  @override
  String get sshPassword => 'كلمة المرور';

  @override
  String get sshPasswordPlaceholder => 'أدخل كلمة مرور SSH';

  @override
  String get sshPrivateKey => 'المفتاح الخاص';

  @override
  String get sshPrivateKeyPlaceholder => 'اختر مسار ملف المفتاح الخاص أو أدخله';

  @override
  String get sshPrivateKeyPassphrase => 'عبارة مرور المفتاح الخاص (اختياري)';

  @override
  String get sshPrivateKeyPassphrasePlaceholder =>
      'أدخل عبارة مرور المفتاح الخاص';

  @override
  String get sshPrivateKeySelect => 'اختيار ملف المفتاح الخاص';

  @override
  String get sshConfigAlias => 'اسم مستعار في إعدادات SSH (اختياري)';

  @override
  String get sshConfigAliasPlaceholder => 'لم يُختر اسم مستعار';

  @override
  String get sshConfigAliasSearchPlaceholder =>
      'ابحث عن اسم مستعار في إعدادات SSH';

  @override
  String get sshConfigAliasEmpty =>
      'لا توجد أسماء مستعارة لإعدادات SSH على هذا الجهاز.';

  @override
  String get sshConfigAliasLoadFailed =>
      'تعذّر تحميل الأسماء المستعارة لإعدادات SSH. ما زال بإمكانك إدخال بيانات الاتصال يدويًا.';

  @override
  String get sshConfigAliasDescription =>
      'تُعبَّأ مسبقًا قيم المضيف والمنفذ واسم المستخدم والمفتاح الخاص من ~/.ssh/config، وتعديل أي حقل يفصل الاسم المستعار.';

  @override
  String get sshConnect => 'اتصال';

  @override
  String get sshCancel => 'إلغاء';

  @override
  String get sshConnecting => 'جارٍ الاتصال...';

  @override
  String get sshSuccess => 'تم الاتصال. فُتح في نافذة جديدة.';

  @override
  String get sshValidationHostRequired => 'أدخل المضيف';

  @override
  String get sshValidationUsernameRequired => 'أدخل اسم المستخدم';

  @override
  String get sshImportFromConfig => 'الاستيراد من إعدادات SSH';

  @override
  String get sshImportEmpty => 'لم يُعثر على مضيفين في إعدادات SSH';

  @override
  String sshConfigAliasLinked(String alias) {
    return 'مرتبط بالمضيف ⁨$alias⁩';
  }

  @override
  String get sshConfigAliasUnlink => 'فك الارتباط';

  @override
  String get sshConfigAliasLinkedHint => 'تعديل أي حقل يفك الارتباط';

  @override
  String sshPasteRecognized(String target) {
    return 'تم التعرّف على ⁨$target⁩';
  }

  @override
  String get sshValidationPasswordRequired => 'كلمة المرور مطلوبة';

  @override
  String get sshValidationPrivateKeyRequired => 'مسار المفتاح الخاص مطلوب';

  @override
  String get commonBack => 'رجوع';

  @override
  String get commonNext => 'التالي';

  @override
  String get remoteSelectionStep => 'اختيار الجهاز';

  @override
  String get remoteSelectionConnect => 'اتصال';

  @override
  String get remoteSelectionSearch => 'ابحث عن أجهزة أو مضيفين أو حاويات';

  @override
  String get remoteSelectionSaved => 'الأجهزة المحفوظة';

  @override
  String get remoteSelectionAliases => 'مضيفون من إعدادات SSH';

  @override
  String get remoteSelectionWsl => 'توزيعات WSL';

  @override
  String get remoteSelectionDocker => 'الحاويات قيد التشغيل';

  @override
  String get remoteSelectionEmpty =>
      'لا توجد أجهزة مطابقة. أنشئ اتصالًا أدناه.';

  @override
  String get remoteSelectionNewSsh => 'اتصال SSH جديد';

  @override
  String get remoteSelectionNewWsl => 'إدخال WSL يدويًا';

  @override
  String get remoteSelectionNewDocker => 'إدخال Docker يدويًا';

  @override
  String get remoteSelectionNewServer => 'خادم التطوير';

  @override
  String get remoteSelectionKeyboard =>
      'Tab أو مفاتيح الأسهم للتحديد · Enter للاتصال · انقر على مجلد حديث لفتحه';

  @override
  String get remoteSelectionBack => 'العودة إلى القائمة';

  @override
  String get remoteBackgroundReady => 'اكتمل الاتصال';

  @override
  String get remoteBackgroundContinue => 'متابعة';

  @override
  String get remoteBackgroundReview => 'عرض أو حل';

  @override
  String get remoteBackgroundCancel => 'إلغاء الاتصال';

  @override
  String get remoteMinimizedDevice => 'متابعة اختيار الجهاز';

  @override
  String get remoteMinimizedKind => 'متابعة اختيار الجهاز';

  @override
  String get remoteMinimizedSettings => 'متابعة إعداد الاتصال';

  @override
  String remoteMinimizedDirectory(String device) {
    return 'اختر مجلدًا على ⁨$device⁩';
  }

  @override
  String get remoteMinimizedResume => 'انقر لاستئناف معالج الاتصال';

  @override
  String remoteMinimizedConnecting(String device) {
    return 'جارٍ الاتصال بـ ⁨$device⁩…';
  }

  @override
  String remoteMinimizedFailed(String device) {
    return 'فشل الاتصال بـ ⁨$device⁩';
  }

  @override
  String get remoteMinimizedWaiting => 'بانتظار التأكيد أو المعلومات';

  @override
  String get sshValidationPort =>
      'يجب أن يكون المنفذ عددًا صحيحًا من 1 إلى 65535';

  @override
  String get sshShowPassword => 'إظهار كلمة المرور';

  @override
  String get sshHidePassword => 'إخفاء كلمة المرور';

  @override
  String get dockerInputModeSelect => 'اختيار حاوية قيد التشغيل';

  @override
  String get dockerInputModeManual => 'إدخال حاوية يدويًا';

  @override
  String get remoteTrigger => 'اتصال عن بُعد';

  @override
  String get remoteWizard => 'اتصال عن بُعد';

  @override
  String get remoteConnectionFeedback => 'ملاحظات';

  @override
  String get remoteStepDirectory => 'اختيار مجلد';

  @override
  String get remoteDeviceStepTitle => 'الاتصال عن بُعد';

  @override
  String get remoteDeviceStepDescription =>
      'اختر اتصالًا محفوظًا أو أضف اتصالًا جديدًا.';

  @override
  String get remoteDeviceChat => 'المحادثة على هذا الجهاز';

  @override
  String get remoteDeviceConnectChat => 'اتصال ومحادثة';

  @override
  String get remoteDeviceReconnect => 'اتصال';

  @override
  String get remoteDeviceReinstall => 'إعادة التثبيت والاتصال';

  @override
  String get remoteDeviceIdentify => 'اتصال';

  @override
  String get remoteDirectServer => 'خادم مباشر';

  @override
  String get remoteManage => 'إدارة';

  @override
  String get remoteSettingsStepTitle => 'اتصال جديد';

  @override
  String get remoteHistoryEmpty => 'لا توجد اتصالات محفوظة مطابقة';

  @override
  String get remoteConnectingStepTitle => 'إنشاء الرابط';

  @override
  String remoteConnectingStepDescription(String method) {
    return 'جارٍ الاتصال عبر ⁨$method⁩…';
  }

  @override
  String remoteConnectingSubtitleConnected(String device) {
    return 'متصل بـ ⁨$device⁩ · جاهز لاختيار مجلد';
  }

  @override
  String get remoteConnectingSubtitleUpdating => 'جارٍ تحديث الخادم البعيد';

  @override
  String get remotePhaseSubUploading => 'جارٍ رفع الأرشيف';

  @override
  String get remotePhaseSubExtracting => 'جارٍ فك ضغط ملفات الخادم';

  @override
  String get remotePhaseSubVerifyingArchive => 'جارٍ التحقق من الأرشيف';

  @override
  String get remotePhaseSubVerifyingFiles => 'جارٍ التحقق من ملفات الخادم';

  @override
  String get remotePhaseSubRestarting => 'جارٍ إعادة تشغيل الخادم البعيد';

  @override
  String get remoteConnectingSubtitleFailed =>
      'فشل الاتصال · أعد المحاولة أو عدّل الإعدادات وحاول مرة أخرى';

  @override
  String get remotePhaseChannel => 'الاتصال بالجهاز';

  @override
  String get remotePhaseIdentify => 'تحديد هوية الجهاز';

  @override
  String get remotePhaseDeploy => 'تثبيت خادم Reev';

  @override
  String get remotePhaseHandshake => 'التشغيل وفحص التوافق';

  @override
  String remoteProgressStep(String current, num total) {
    return 'الخطوة ⁨$current⁩/$total';
  }

  @override
  String remoteProgressElapsedSeconds(num seconds) {
    return 'مضت $seconds ث';
  }

  @override
  String remoteProgressElapsedMinutesSeconds(num minutes, num seconds) {
    return 'مضت $minutes د $seconds ث';
  }

  @override
  String get remoteProgressCopyError => 'نسخ تفاصيل الخطأ';

  @override
  String get remoteProgressCopied => 'تم النسخ';

  @override
  String get remoteLinkLocal => 'هذا الجهاز';

  @override
  String remoteLinkLocalVersion(String version) {
    return 'Reev v⁨$version⁩';
  }

  @override
  String get remoteLinkDeviceHint => 'تظهر تفاصيل الجهاز بعد الاتصال';

  @override
  String get remoteLinkDevicePending => 'الجهاز البعيد';

  @override
  String remoteRecognizedDevice(String device) {
    return 'متصل بالجهاز ⁨$device⁩';
  }

  @override
  String remoteRecognizedDeviceBody(String profile) {
    return 'هذا الاتصال (⁨$profile⁩) جاهز، ويبقى سجل المهام ومساحات العمل دون تغيير.';
  }

  @override
  String remoteConnectedBanner(String device, String profile, String version) {
    return 'متصل ⁨$device⁩ · ⁨$profile⁩ · ⁨$version⁩';
  }

  @override
  String remoteConnectedSummary(String device) {
    return 'الاتصال جاهز: ⁨$device⁩';
  }

  @override
  String get remoteRemoteRecord => 'السجل البعيد';

  @override
  String get remoteQuickOpenWithHistory =>
      'فتح سريع: مساحات العمل البعيدة الأخيرة والمعروفة';

  @override
  String get remoteSyncAll => 'مزامنة الكل';

  @override
  String get remoteSyncSkills => 'مزامنة المهارات إلى هذا الجهاز';

  @override
  String get remoteSyncMcp => 'مزامنة إعدادات MCP';

  @override
  String get remoteSyncPlugins => 'مزامنة الإضافات';

  @override
  String get remoteCollapseContinues => 'يستمر الاتصال في الخلفية عند الطي';

  @override
  String get remoteGoToDirectory => 'الانتقال إلى اختيار المجلد';

  @override
  String get remoteOpenWorkspaceHere => 'فتح مساحة العمل هنا';

  @override
  String get remoteUseRemoteDownload => 'التنزيل مباشرة على الجهاز';

  @override
  String get remoteErrorRetry => 'إعادة المحاولة';

  @override
  String get remoteRenameDevice => 'اسم الجهاز';

  @override
  String get remoteRenameDeviceHint =>
      'امنحه اسمًا يسهل تذكره عند أول اتصال، ويمكنك تغييره في أي وقت من الإعدادات ثم الأجهزة البعيدة';

  @override
  String get remoteQuickOpen => 'فتح سريع';

  @override
  String remoteConnectionLogLines(num count) {
    return '$count سطر';
  }

  @override
  String get remoteErrorPanelUploadFailedTitle => 'فشل رفع الموارد';

  @override
  String get remoteErrorPanelUploadFailedHint =>
      'إذا كان للخادم الهدف وصول إلى الإنترنت، فعادةً يكون «التنزيل على الخادم البعيد» أسرع.';

  @override
  String get remotePhaseSubChannelEstablishedSsh => 'تم الاتصال بمضيف SSH';

  @override
  String get remotePhaseSubChannelEstablishedWsl => 'تم الاتصال بالتوزيعة';

  @override
  String get remotePhaseSubChannelEstablishedDocker => 'تم الاتصال بالحاوية';

  @override
  String get remotePhaseSubChannelEstablished => 'تم الاتصال بالجهاز';

  @override
  String remotePhaseSubIdentifyExisting(String device) {
    return 'تم الاتصال بالجهاز ⁨$device⁩';
  }

  @override
  String get remotePhaseSubIdentifyNew => 'جهاز جديد · خادم Reev غير مثبّت';

  @override
  String remotePhaseSubDeploySkipped(String version) {
    return 'الجهاز البعيد على v⁨$version⁩ بالفعل · تم تخطي النشر';
  }

  @override
  String get remotePhaseSubDeployWaitingConfirm => 'بانتظار تأكيد التثبيت…';

  @override
  String remotePhaseSubDeployUploading(String file, String sent, num total) {
    return 'جارٍ رفع ⁨$file⁩ · ⁨$sent⁩ / $total';
  }

  @override
  String get remotePhaseSubInstalled => 'تم التثبيت؛ جارٍ بدء الاتصال';

  @override
  String remotePhaseSubUploadFailed(String reason) {
    return 'فشل التثبيت: ⁨$reason⁩';
  }

  @override
  String remotePhaseSubHandshakeDone(String port) {
    return 'systemd --user · المنفذ ⁨$port⁩';
  }

  @override
  String get remotePhaseSubReadyOnline => 'الجهاز متصل؛ سجل مساحات العمل جاهز';

  @override
  String get remoteSourceServerInstallCancelled =>
      'أُلغي التثبيت. يمكنك إعادة المحاولة عندما تكون جاهزًا.';

  @override
  String get webRemoteControlTrigger => 'التحكم عن بُعد من الجوال';

  @override
  String get webRemoteControlTriggerStatusIdle => 'التحكم عن بُعد متوقف';

  @override
  String get webRemoteControlTriggerStatusStarting => 'جارٍ بدء التحكم عن بُعد';

  @override
  String get webRemoteControlTriggerStatusWaiting => 'بانتظار الهاتف';

  @override
  String get webRemoteControlTriggerStatusConnecting => 'جارٍ توصيل الهاتف';

  @override
  String get webRemoteControlTriggerStatusConnected => 'الهاتف متصل';

  @override
  String get webRemoteControlTriggerStatusError => 'فشل التحكم عن بُعد';

  @override
  String get webRemoteControlAuthRequiredTitle => 'تسجيل الدخول مطلوب';

  @override
  String get webRemoteControlAuthRequiredDescription =>
      'سجّل الدخول للتحكم في هذا الحاسوب من هاتفك. استخدم الحساب نفسه على الجهازين.';

  @override
  String get webRemoteControlAuthRequiredLogin => 'تسجيل الدخول';

  @override
  String get webRemoteControlTitle => 'التحكم عن بُعد من الجوال';

  @override
  String get webRemoteControlDescription =>
      'امسح رمز QR أو افتح الرابط على هاتفك للتحكم في مساحة العمل هذه.';

  @override
  String get webRemoteControlStatusLabel => 'حالة الجلسة';

  @override
  String get webRemoteControlStatusIdle => 'خامل';

  @override
  String get webRemoteControlStatusStarting => 'جارٍ البدء';

  @override
  String get webRemoteControlStatusRunning => 'بانتظار الهاتف';

  @override
  String get webRemoteControlStatusConnecting => 'جارٍ توصيل الهاتف';

  @override
  String get webRemoteControlStatusActive => 'الهاتف متصل';

  @override
  String get webRemoteControlStatusError => 'فشل الاتصال';

  @override
  String get webRemoteControlThemeMenuTrigger => 'اختيار السمة';

  @override
  String get webRemoteControlStatusDetailIdle => 'جاهز للاتصال.';

  @override
  String get webRemoteControlStatusDetailStarting =>
      'جارٍ بدء التحكم عن بُعد...';

  @override
  String get webRemoteControlStatusDetailRunning =>
      'امسح رمز QR أو افتح الرابط على هاتفك.';

  @override
  String get webRemoteControlStatusDetailConnecting => 'الهاتف قيد الاتصال...';

  @override
  String get webRemoteControlStatusDetailActive =>
      'يمكن لهاتفك التحكم في مساحة العمل هذه.';

  @override
  String get webRemoteControlStatusDetailError =>
      'تعذّر بدء التحكم عن بُعد من الجوال.';

  @override
  String get webRemoteControlGenerating => 'جارٍ تجهيز رمز QR...';

  @override
  String get webRemoteControlQrAlt => 'رمز QR للتحكم عن بُعد عبر الويب';

  @override
  String get webRemoteControlMobileQrTitle => 'امسح من الهاتف';

  @override
  String get webRemoteControlMobileQrDescription =>
      'استخدم كاميرا هاتفك لفتح مساحة العمل هذه عن بُعد.';

  @override
  String get webRemoteControlStatusTagPhone => 'الهاتف';

  @override
  String get webRemoteControlStatusTagReady => 'جاهز';

  @override
  String get webRemoteControlBotChannelTitle => 'استخدام قناة بوت';

  @override
  String get webRemoteControlBotChannelDescription =>
      'اربط بوت محادثة لوصول أطول عبر الجوال.';

  @override
  String get webRemoteControlBotChannelWeixinTitle => 'Weixin';

  @override
  String get webRemoteControlBotChannelWeixinDescription =>
      'افتح مساحة العمل هذه من محادثة Weixin.';

  @override
  String get webRemoteControlBotChannelFeishuTitle => 'Feishu';

  @override
  String get webRemoteControlBotChannelFeishuDescription =>
      'افتح مساحة العمل هذه من Feishu.';

  @override
  String get webRemoteControlBotChannelLarkTitle => 'Lark';

  @override
  String get webRemoteControlBotChannelLarkDescription =>
      'افتح مساحة العمل هذه من Lark.';

  @override
  String get webRemoteControlBotChannelTelegramTitle => 'Telegram';

  @override
  String get webRemoteControlBotChannelTelegramDescription =>
      'افتح مساحة العمل هذه من Telegram.';

  @override
  String get webRemoteControlBotChannelConfigure => 'الإعداد في قنوات البوت';

  @override
  String get webRemoteControlBotChannelManageBots => 'إدارة البوتات';

  @override
  String get webRemoteControlLinkLabel => 'رابط التحكم عن بُعد';

  @override
  String get webRemoteControlLinkPending =>
      'سيظهر رابط التحكم عن بُعد هنا عندما يكون جاهزًا.';

  @override
  String get webRemoteControlSinglePageNote =>
      'يدعم هذا الاقتران عبر الوسيط صفحة هاتف واحدة في كل مرة. إذا كانت مفتوحة في مكان آخر، فأغلق الصفحة القديمة أولًا.';

  @override
  String get webRemoteControlCopyLinkDescription =>
      'تعذّر المسح؟ افتح الرابط على هاتفك.';

  @override
  String get webRemoteControlFailureSessionNotFound =>
      'رابط التحكم عن بُعد عبر الويب هذا لم يعد صالحًا. ابدأه مرة أخرى من سطح المكتب.';

  @override
  String get webRemoteControlFailureSessionExpired =>
      'انتهت جلسة التحكم عن بُعد عبر الويب هذه بالفعل. أنشئ رابطًا جديدًا من سطح المكتب للمتابعة.';

  @override
  String get webRemoteControlFailureSessionConflict =>
      'هذا الرابط مستخدم بالفعل في صفحة أخرى. أغلق الصفحة الأخرى وامسح الرمز مرة أخرى.';

  @override
  String get webRemoteControlFailureKicked =>
      'أنهى الوسيط هذا الاقتران. أغلق الصفحة الأخرى وأنشئ رمز QR جديدًا من سطح المكتب.';

  @override
  String get webRemoteControlFailureWorkspaceClosed =>
      'أُغلقت نافذة سطح المكتب المشاركة. ارجع إلى سطح المكتب وابدأ التحكم عن بُعد عبر الويب مرة أخرى.';

  @override
  String get webRemoteControlFailureDesktopDisconnected =>
      'انقطع اتصال جانب سطح المكتب، لذا لا يمكن لجلسة التحكم عن بُعد عبر الويب هذه الاستمرار.';

  @override
  String get webRemoteControlFailureInvalidMobileConnection =>
      'اتصال الجوال الحالي لم يعد صالحًا. أعد تحميل الصفحة وأعد الاتصال.';

  @override
  String get webRemoteControlFailureDesktopBootstrapTimeout =>
      'لم تستجب نافذة سطح المكتب في الوقت المناسب. تأكد من أنها لا تزال تعمل ثم أعد التحميل.';

  @override
  String get webRemoteControlFailureConnectionRecoveryTimeout =>
      'لم يُستعد اتصال الجوال في الوقت المناسب، لذا لا يمكن للتحكم عن بُعد عبر الويب مواصلة المزامنة بعد.';

  @override
  String get webRemoteControlFailureRelayUnavailable =>
      'اتصال الوسيط الخارجي غير متاح. تأكد من أن سطح المكتب متصل ثم حاول مرة أخرى.';

  @override
  String get webRemoteControlFailureUnsupportedAction =>
      'لا يمكن لوضع التحكم عن بُعد عبر الويب فتح سوى مساحات العمل المفتوحة بالفعل في نافذة سطح المكتب الحالية.';

  @override
  String get webRemoteControlFailureUnexpectedError =>
      'تعذّر بدء التحكم عن بُعد من الجوال. حاول مرة أخرى من سطح المكتب.';

  @override
  String get webRemoteControlCopyLink => 'نسخ الرابط';

  @override
  String get webRemoteControlCopyLinkCopied => 'تم نسخ رابط التحكم عن بُعد';

  @override
  String webRemoteControlCopyLinkFailed(String error) {
    return 'تعذّر نسخ رابط التحكم عن بُعد: ⁨$error⁩';
  }

  @override
  String get webRemoteControlRefreshQr => 'تحديث رمز QR';

  @override
  String get webRemoteControlRefreshQrConfirmTitle => 'تحديث رمز QR؟';

  @override
  String get webRemoteControlRefreshQrConfirmDescription =>
      'سيؤدي التحديث إلى إبطال أي روابط تحكم عن بُعد نُسخت أو مُسحت سابقًا. ستحتاج الهواتف المتصلة إلى مسح رمز QR الجديد.';

  @override
  String get webRemoteControlRefreshQrSuccess =>
      'تم تحديث رمز QR للتحكم عن بُعد';

  @override
  String webRemoteControlRefreshQrFailed(String error) {
    return 'تعذّر تحديث رمز QR للتحكم عن بُعد: ⁨$error⁩';
  }

  @override
  String get webRemoteControlStop => 'إيقاف';

  @override
  String get webRemoteControlSwitchWorkspace => 'تبديل مساحة العمل';

  @override
  String get webRemoteControlExpandNavigation => 'توسيع المهام ومساحات العمل';

  @override
  String get webRemoteControlCollapseNavigation => 'طي المهام ومساحات العمل';

  @override
  String get webRemoteControlHomeOnlyWorkspaces => 'مساحات العمل';

  @override
  String get webRemoteControlNoSwitchableWorkspaces =>
      'لا مساحات عمل قابلة للتبديل';

  @override
  String get webRemoteControlNoTasks =>
      'لا مهام متاحة في نافذة سطح المكتب الحالية';

  @override
  String webRemoteControlOpenTask(String title) {
    return 'فتح المهمة ⁨$title⁩';
  }

  @override
  String get webRemoteControlTaskStatusIdle => 'خامل';

  @override
  String get webRemoteControlTaskStatusRunning => 'قيد التشغيل';

  @override
  String get webRemoteControlTaskStatusCompleted => 'تم';

  @override
  String get webRemoteControlTaskStatusError => 'خطأ';

  @override
  String get webRemoteControlSwitchDevice => 'تبديل الجهاز';

  @override
  String get webRemoteControlUnnamedDevice => 'جهاز بلا اسم';

  @override
  String get webRemoteControlMobileShellBackHome =>
      'العودة إلى الصفحة الرئيسية للمهام';

  @override
  String get webRemoteControlMobileShellChatTitle => 'محادثة المهمة';

  @override
  String get webRemoteControlMobileShellReconnecting =>
      'جارٍ إعادة الاتصال تلقائيًا...';

  @override
  String get webRemoteControlStopSuccess => 'تم إيقاف التحكم عن بُعد عبر الويب';

  @override
  String webRemoteControlStartFailed(String error) {
    return 'فشل بدء التحكم عن بُعد عبر الويب: ⁨$error⁩';
  }

  @override
  String webRemoteControlStopFailed(String error) {
    return 'فشل إيقاف التحكم عن بُعد عبر الويب: ⁨$error⁩';
  }

  @override
  String get remoteSelectDirectoryTitle => 'اختيار مجلد';

  @override
  String remoteSelectDirectoryDescription(String method) {
    return 'اختر مجلدًا على ⁨$method⁩ ليكون مساحة العمل.';
  }

  @override
  String get remoteBackToConnection => 'العودة إلى الإعدادات';

  @override
  String get remoteSelectedMethod => 'الطريقة المختارة';

  @override
  String get remoteMethods => 'طريقة الاتصال';

  @override
  String get remoteConnectionType => 'نوع الاتصال';

  @override
  String get remoteKindSsh => 'SSH';

  @override
  String get remoteKindServer => 'خادم';

  @override
  String get remoteKindWsl => 'WSL';

  @override
  String get remoteKindDocker => 'Docker';

  @override
  String get remoteKindServerNote =>
      'الخادم (اتصال مباشر بخدمة Reev قيد التشغيل) يظهر في إصدارات التطوير فقط.';

  @override
  String get remoteAddAndConnect => 'إضافة واتصال';

  @override
  String get remoteConnect => 'اتصال';

  @override
  String get remoteConnecting => 'جارٍ الاتصال...';

  @override
  String get remoteMinimize => 'طي: سيستمر الاتصال';

  @override
  String get remoteStartConnection => 'إنشاء الرابط';

  @override
  String get remoteRetryConnection => 'إعادة محاولة الاتصال';

  @override
  String remoteConnectingHint(String method) {
    return 'جارٍ الاتصال عبر ⁨$method⁩.';
  }

  @override
  String get remoteConnectionLog => 'سجل الاتصال';

  @override
  String get remoteConnectionLogEmpty => 'بانتظار مخرجات الاتصال...';

  @override
  String get remoteConnectingConfirmTitle => 'إيقاف الاتصال الحالي؟';

  @override
  String get remoteSourceServerInstallTitle => 'يلزم تثبيت خادم Reev';

  @override
  String get remoteSourceServerInstallDescription =>
      'سيرفع Reev الإصدار المطابق ويثبّته ضمن ~/.zcode/server ويشغّل الخدمة في الخلفية. ستُحفظ ملفات الجهاز البعيد القديمة الموجودة.';

  @override
  String get remoteSourceServerInstallConfirm => 'تثبيت ومتابعة';

  @override
  String get remoteInstallTarget => 'الحساب الهدف';

  @override
  String get remoteInstallVersion => 'إصدار التثبيت';

  @override
  String get remoteInstallLocation => 'موقع التثبيت';

  @override
  String get remoteSourceServerBoundaryTitle =>
      'المحلي غير متصل والمهام مستمرة';

  @override
  String get remoteSourceServerBoundaryDescription =>
      'تستمر المهام البعيدة في العمل حتى عند إغلاق Reev أو إسبات الحاسوب.';

  @override
  String get remoteSourceServerBoundaryEyebrow => 'اتصال بعيد جديد';

  @override
  String get remoteSourceServerBoundaryLocalDevice => 'هذا الحاسوب';

  @override
  String get remoteSourceServerBoundaryLocalStatus => 'في وضع السكون / مغلق';

  @override
  String get remoteSourceServerBoundaryRemoteTask => 'المهام البعيدة';

  @override
  String get remoteSourceServerBoundaryRemoteStatus => 'ما زالت تعمل';

  @override
  String get settingsSourceLabel => 'المصدر';

  @override
  String get settingsSourceOffline => 'غير متصل';

  @override
  String get settingsSourceUninstalled => 'تم إلغاء التثبيت';

  @override
  String get settingsSourceOperationFailed => 'فشلت العملية. حاول لاحقًا.';

  @override
  String settingsSourceVersionDetails(String current, String minimum) {
    return 'الحالي v⁨$current⁩ · الحد الأدنى المتوافق v⁨$minimum⁩ · تتوقف المهام البعيدة لحظات أثناء التحديث';
  }

  @override
  String get settingsSourceManagementTitle => 'الاتصالات البعيدة';

  @override
  String get settingsRemoteDevicesTitle => 'الأجهزة البعيدة';

  @override
  String get settingsRemoteDevicesDescription =>
      'أدر خوادمك وتوزيعات WSL وحاويات Docker.';

  @override
  String get settingsSourceNewConnection => 'اتصال جديد';

  @override
  String get settingsSourceAddRoute =>
      'إضافة اتصال: استخدم هدف SSH آخر لهذا الجهاز';

  @override
  String settingsSourceArchivedAt(String time) {
    return 'أُرشف ⁨$time⁩';
  }

  @override
  String get settingsSourceRetiredReasonReinstalled =>
      'أُرشف بعد تغيّر هوية هدف الاتصال؛ محفوظ للسجلات';

  @override
  String get settingsSourceRetiredEntryNote =>
      'تغيّر هدف الاتصال؛ تأكدت الهوية الجديدة';

  @override
  String get settingsSourceRetiredNameSuffix => ' (قديم)';

  @override
  String get settingsSourceReinstallRequired =>
      'أُلغي تثبيت Reev Server عن بُعد؛ تبقى سجلات الاتصال والمهام على هذا الجهاز.';

  @override
  String get settingsSourceReinstallAndConnect => 'إعادة التثبيت والاتصال';

  @override
  String get settingsSourceCopyDeviceId => 'نسخ معرّف الجهاز';

  @override
  String get commonJustNow => 'الآن';

  @override
  String commonMinutesAgo(num count) {
    return 'منذ $count د';
  }

  @override
  String commonHoursAgo(num count) {
    return 'منذ $count س';
  }

  @override
  String get commonYesterday => 'أمس';

  @override
  String get settingsSourceProfileName => 'اسم الاتصال';

  @override
  String get settingsSourceLinesTitle => 'الاتصالات';

  @override
  String get settingsSourceEditConnection => 'تعديل';

  @override
  String get settingsSourceEditConnectionTitle => 'تعديل الاتصال';

  @override
  String get settingsSourceEditConnectionDescription =>
      'تسري تغييرات الاتصال عند الاتصال التالي. لا تتغير المشاريع والمهام الحالية.';

  @override
  String get settingsSourceDeviceName => 'اسم الجهاز';

  @override
  String get settingsSourceRemoveSourceServer => 'إزالة الجهاز';

  @override
  String settingsSourceRemoveOpenProjects(String projects) {
    return 'ستُفصل هذه المشاريع المفتوحة:\n⁨$projects⁩';
  }

  @override
  String get settingsSourceNoOpenProjects =>
      'لا توجد مشاريع مفتوحة على هذا الجهاز.';

  @override
  String get settingsSourceDisconnectHint =>
      'ستستمر المهام البعيدة بالعمل بعد قطع الاتصال.';

  @override
  String get settingsMachineLocal => 'هذا الحاسوب';

  @override
  String settingsMachineRemote(String name) {
    return '⁨$name⁩ (بعيد)';
  }

  @override
  String get settingsMachineUnknownRemote => 'جهاز بعيد';

  @override
  String settingsMachineScope(String machine, String scope) {
    return '⁨$scope⁩ · ⁨$machine⁩';
  }

  @override
  String get settingsSourceConnectionName => 'اسم الاتصال';

  @override
  String get settingsSourceConnectionAddress => 'العنوان';

  @override
  String get settingsSourceConnectionNameHint =>
      'يُستخدم فقط للتمييز بين هذا الاتصال في Reev.';

  @override
  String get settingsSourceDeviceNameRequired => 'اسم الجهاز مطلوب.';

  @override
  String get settingsSourceErrorConnectionProfileUnavailable =>
      'لم يعد هذا الاتصال متاحًا. حدّث وأعد المحاولة.';

  @override
  String get settingsSourceErrorRecentProjectUnresolved =>
      'تعذّر تحديد المشروع الأصلي. اختر مشروعًا من الشريط الجانبي.';

  @override
  String get settingsSourceConnectionNameRequired => 'اسم الاتصال مطلوب.';

  @override
  String get settingsSourceKeepSavedSecret =>
      'اتركه فارغًا للإبقاء على بيانات الاعتماد المحفوظة';

  @override
  String get settingsSourceOtherSavedConnections => 'اتصالات محفوظة أخرى';

  @override
  String settingsSourceOtherSavedConnectionsCount(num count) {
    return 'اتصالات محفوظة أخرى ($count)';
  }

  @override
  String get settingsSourceRetry => 'إعادة المحاولة';

  @override
  String settingsSourceLastConnected(String time) {
    return 'آخر نجاح ⁨$time⁩';
  }

  @override
  String settingsSourceLastConnectError(String error) {
    return 'آخر فشل: ⁨$error⁩';
  }

  @override
  String get settingsSourceDevicesHeading => 'الأجهزة';

  @override
  String get settingsSourceRecentProjects => 'المشاريع الأخيرة';

  @override
  String settingsSourceShowAllProjects(num count) {
    return 'عرض الكل ($count)';
  }

  @override
  String get settingsSourceShowLessProjects => 'عرض أقل';

  @override
  String get settingsSourceProjectOpened => 'مفتوح';

  @override
  String settingsSourceProjectCount(num count) {
    return '$count مشروع';
  }

  @override
  String settingsSourceLastOnline(String time) {
    return 'آخر اتصال ⁨$time⁩';
  }

  @override
  String get settingsSourceLastOnlineNow => 'متصل الآن';

  @override
  String get settingsSourceNeverOnline => 'لم يتصل قط';

  @override
  String get settingsSourceMigrationConnectRequired => 'متاح بعد الاتصال';

  @override
  String get settingsSourceConnectionHistoryNeedsAttention =>
      'سجل الاتصال يحتاج إلى انتباه';

  @override
  String get settingsSourceShowMigrationReport => 'تقرير الترحيل';

  @override
  String get settingsSourceHideMigrationReport => 'إخفاء تقرير الترحيل';

  @override
  String get settingsSourceOnline => 'متصل';

  @override
  String get settingsSourceUnknownDevice => 'جهاز بعيد';

  @override
  String get settingsSourceUpdateAvailable => 'يتوفر تحديث للمكوّن البعيد.';

  @override
  String get settingsSourceUpdateRequired => 'حدّث المكوّن البعيد قبل الاتصال.';

  @override
  String get settingsSourceUpdateInProgress => 'جارٍ تحديث المكوّن البعيد…';

  @override
  String get settingsSourceUpdateProgress => 'تقدّم تحديث المكوّن البعيد';

  @override
  String get settingsSourceUpdatePhasePreparing => 'جارٍ تجهيز التحديث';

  @override
  String get settingsSourceUpdatePhaseChecking =>
      'جارٍ فحص الجهاز وملفات التحديث';

  @override
  String get settingsSourceUpdatePhaseDownloading => 'جارٍ تنزيل ملفات التحديث';

  @override
  String get settingsSourceUpdatePhaseUploading => 'جارٍ رفع ملفات التحديث';

  @override
  String get settingsSourceUpdatePhaseInstalling => 'جارٍ تثبيت Reev Server';

  @override
  String get settingsSourceUpdatePhaseReconnecting =>
      'جارٍ تشغيل الخدمة وإعادة الاتصال';

  @override
  String get settingsSourceUpdatePhaseCompleted => 'اكتمل التحديث';

  @override
  String settingsSourceUpdateLog(num count) {
    return 'سجل التحديث ($count)';
  }

  @override
  String get settingsSourceUpdateLogWaiting => 'بانتظار سجلات التحديث…';

  @override
  String get settingsSourceDefaultProfile => 'الافتراضي';

  @override
  String get settingsSourceDefaultProfileMenuItem => 'الاتصال الافتراضي';

  @override
  String get settingsSourceSetDefault => 'تعيين كاتصال افتراضي';

  @override
  String get settingsSourceRemoveProfile => 'إزالة الاتصال';

  @override
  String get settingsSourceRenameProfile => 'إعادة تسمية الاتصال';

  @override
  String get settingsSourceAssetInstallModeMenu => 'طريقة تنزيل الموارد';

  @override
  String get settingsSourceAssetInstallModeShortLocalDownloadUpload =>
      'رفع محلي';

  @override
  String get settingsSourceAssetInstallModeShortRemoteDownload => 'تنزيل بعيد';

  @override
  String get settingsSourceShowInSidebar => 'إظهار في الشريط الجانبي';

  @override
  String get settingsSourceRenameSource => 'إعادة تسمية';

  @override
  String get settingsSourceConnectAndIdentify => 'اتصال';

  @override
  String get settingsSourceDeleteProfileRecord => 'حذف سجل الاتصال';

  @override
  String get settingsSourceDeleteConnectionRecord => 'حذف سجل الاتصال';

  @override
  String settingsSourcePendingMigrationCount(num count) {
    return '$count معلّق';
  }

  @override
  String get settingsSourceRemoveAllLines => 'إزالة كل الاتصالات';

  @override
  String get settingsSourceRemoveSourceServerTitle => 'إزالة هذا الجهاز؟';

  @override
  String get settingsSourceRemoveSourceServerDescription =>
      'يزيل هذا كل الاتصالات المحلية وبيانات الاعتماد وسجلات المشاريع. لا تتأثر الخدمات والبيانات البعيدة.';

  @override
  String get settingsSourceConnectionPreferences => 'تفضيلات الاتصال';

  @override
  String get settingsSourceStartupAutoReconnect =>
      'إعادة الاتصال تلقائيًا عند البدء';

  @override
  String get settingsSourceStartupAutoReconnectDescription =>
      'يعيد الاتصال بالأجهزة التي كانت متصلة خلال آخر 7 أيام عند البدء. تسري التغييرات عند البدء التالي.';

  @override
  String settingsSourceUpdateAvailableVersion(String version) {
    return 'التحديث إلى v⁨$version⁩';
  }

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackMissing =>
      'لا يمكن إزالة الجهاز لأن تنظيف اتصال سطح المكتب غير جاهز.';

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackFailed =>
      'لا يمكن إزالة الجهاز لأن تنظيف الاتصال فشل. لم يُحذف شيء.';

  @override
  String get settingsSourceErrorSourceServerRemovePersistFailed =>
      'انقطع اتصال الجهاز لكن تعذّر حذف السجلات المحلية بالكامل. حاول لاحقًا.';

  @override
  String get settingsSourceIdentityChangeTitle => 'تغيّرت هوية هدف الاتصال';

  @override
  String get settingsSourceIdentityChangeDescription =>
      'أكّد لإنشاء سجل جهاز جديد وسجل اتصال مستقل. يبقى سجل المهام الحالي مع الجهاز السابق.';

  @override
  String get settingsSourceIdentityChangeConfirm => 'استخدامه كجهاز جديد';

  @override
  String get settingsSourceRemoveProfileTitle => 'إزالة هذا الاتصال؟';

  @override
  String settingsSourceRemoveProfileDescription(String name) {
    return 'ستُزال ⁨$name⁩ وبيانات اعتمادها المحفوظة من هذا الجهاز.';
  }

  @override
  String get settingsSourceConnect => 'اتصال';

  @override
  String get settingsSourceReconnect => 'إعادة الاتصال';

  @override
  String get settingsSourceDisconnect => 'قطع الاتصال';

  @override
  String get settingsSourceNewTask => 'مهمة جديدة';

  @override
  String get settingsSourceUpdate => 'تحديث';

  @override
  String get settingsSourceUpdateNow => 'التحديث الآن';

  @override
  String sourceServerUpdateAvailableToast(
      String available, String current, String source) {
    return 'يتوفر تحديث لـ ⁨$source⁩\nالجهاز ⁨$current⁩ إلى ⁨$available⁩.';
  }

  @override
  String sourceServerUpdateRequiredToast(
      String available, String current, String source) {
    return 'يجب تحديث ⁨$source⁩ قبل أن يتمكن من الاتصال\nالحالي ⁨$current⁩؛ المطلوب ⁨$available⁩.';
  }

  @override
  String sourceServerUpdateStartedToast(String source) {
    return 'جارٍ تحديث ⁨$source⁩…';
  }

  @override
  String sourceServerUpdateCompletedToast(String source) {
    return 'تم تحديث ⁨$source⁩ وإعادة الاتصال.';
  }

  @override
  String sourceServerUpdateFailedToast(String source) {
    return 'تعذّر تحديث ⁨$source⁩. راجع السجل ضمن الأجهزة البعيدة وحاول مرة أخرى.';
  }

  @override
  String sourceServerControllerUpdateAvailableToast(
      String available, String current, String source) {
    return 'يتوفر تحديث لـ Reev لأجل ⁨$source⁩\nسطح المكتب ⁨$current⁩ إلى ⁨$available⁩؛ حدّث Reev ليطابق هذا المصدر.';
  }

  @override
  String get settingsSourceForceUpdate => 'تحديث إجباري';

  @override
  String get settingsSourceForceUpdateTitle => 'فرض تحديث هذا الجهاز؟';

  @override
  String get settingsSourceForceUpdateDescription =>
      'يوقف التحديث الإجباري المهام التي لا تزال تعمل على هذا الجهاز. أكّد أنه يجوز مقاطعتها.';

  @override
  String get settingsSourceControllerUpdateRequired =>
      'حدّث Reev Desktop هذا أولًا؛ لا يمكن تحديث الخادم من هنا.';

  @override
  String get settingsSourceNeverConnected => 'غير متصل';

  @override
  String get settingsSourceUnidentifiedProfiles => 'غير متصل';

  @override
  String get settingsSourceUnidentifiedProfilesDescription =>
      'سجلات محفوظة من إصدارات أقدم أو لم تتصل بنجاح بعد. تتحدث تفاصيل الجهاز بعد اتصال ناجح.';

  @override
  String get settingsSourceRetiredProfiles => 'اتصالات مؤرشفة';

  @override
  String settingsSourceRetiredProfilesWithCount(num count) {
    return 'اتصالات مؤرشفة ($count)';
  }

  @override
  String get settingsSourceRetiredProfilesDescription =>
      'أُرشفت بعد تغيّر هوية هدف الاتصال؛ محفوظة للسجلات';

  @override
  String get settingsSourceEmpty => 'لا اتصالات بأجهزة بعيدة بعد.';

  @override
  String get settingsSourceMigrationCountsRequireConnection =>
      'صِل هذا الجهاز لفحص أعداد الترحيل.';

  @override
  String get settingsSourceMigrationReport => 'تقرير الترحيل';

  @override
  String get settingsSourceLoginUnavailable =>
      'يجب إكمال تسجيل دخول الحساب على هذا الجهاز وهو غير متاح من الإعدادات.';

  @override
  String get settingsSourceExportMigrationReport => 'تصدير JSON';

  @override
  String get settingsSourceExportMigrationJson =>
      'تصدير تفاصيل الترحيل بصيغة JSON';

  @override
  String get settingsSourceNoMigrationIssues => 'لا مشكلات في الترحيل.';

  @override
  String get settingsSourceAbandonMigration => 'التخلي عن الدمج';

  @override
  String get settingsSourceAbandonMigrationTitle =>
      'الإبقاء على السجل الحالي وإيقاف الدمج التلقائي؟';

  @override
  String get settingsSourceAbandonMigrationDescription =>
      'سيُؤرشف السجل الآخر. يحتفظ هذا المجلد بالسجل الحالي؛ يمكنك إعادة محاولة الدمج لاحقًا.';

  @override
  String get settingsSourceRetryMigration => 'إعادة محاولة الدمج';

  @override
  String settingsSourceMigrationConflictCount(num count) {
    return '$count تعارض';
  }

  @override
  String settingsSourceMigrationMergedHistory(num count) {
    return 'سجل مدموج من $count اتصال';
  }

  @override
  String get settingsSourceMigrationDetailUnavailable => 'التفاصيل غير متاحة';

  @override
  String get settingsSourceStateAbsent => 'غير مهيأ';

  @override
  String get settingsSourceStateBootstrapping => 'جارٍ البدء';

  @override
  String get settingsSourceStateNeedsInstall => 'التثبيت مطلوب';

  @override
  String get settingsSourceStateNeedsUpgrade => 'الترقية مطلوبة';

  @override
  String get settingsSourceStateUpdating => 'جارٍ التحديث';

  @override
  String get settingsSourceStateOnline => 'متصل';

  @override
  String get settingsSourceStateRetrying => 'جارٍ الاسترداد';

  @override
  String get settingsSourceStateOffline => 'غير متصل';

  @override
  String get settingsSourceStateIdentityChangePending => 'استبدال الهوية معلّق';

  @override
  String get settingsSourceStateFailed => 'فشل الاتصال';

  @override
  String get settingsSourceMigrationStatusRunning => 'قيد الترحيل';

  @override
  String get settingsSourceMigrationStatusCompleted => 'اكتمل';

  @override
  String get settingsSourceMigrationStatusFailed => 'فشل';

  @override
  String get settingsSourceMigrationStatusAbandoned => 'مؤرشف';

  @override
  String get settingsSourceMigrationStatusAbandonedDiverged =>
      'مؤرشف (تغيّر لاحقًا)';

  @override
  String get settingsSourceMigrationPhasePreflight => 'الفحص المسبق';

  @override
  String get settingsSourceMigrationPhaseBackupsCreated =>
      'أُنشئت النسخ الاحتياطية';

  @override
  String get settingsSourceMigrationPhaseTaskDbMerged => 'دُمجت بيانات المهام';

  @override
  String get settingsSourceMigrationPhaseSessionDbMerged =>
      'دُمجت بيانات الجلسات';

  @override
  String get settingsSourceMigrationPhaseConfigDirsMerged =>
      'دُمجت مجلدات الإعدادات';

  @override
  String get settingsSourceMigrationPhaseAliasPublished =>
      'نُشر اسم مساحة العمل البديل';

  @override
  String get settingsSourceMigrationPhaseCompleted => 'اكتمل الترحيل';

  @override
  String get remoteConnectingConfirmDescription =>
      'الاتصال البعيد ما زال جاريًا. إذا رجعت أو أغلقت هذه النافذة الآن فسيُلغى طلب الاتصال الحالي.';

  @override
  String get remoteStopConnecting => 'إيقاف الاتصال';

  @override
  String get remoteConnectedConfirmTitle => 'مغادرة هذه الجلسة المتصلة؟';

  @override
  String get remoteConnectedConfirmDescription =>
      'الاتصال البعيد جاهز لكن لم يُفتح أي مجلد بعد. إذا رجعت أو أغلقت هذه النافذة الآن فستُتجاهل الجلسة البعيدة الحالية.';

  @override
  String get remoteLeaveConnectedSession => 'مغادرة الجلسة';

  @override
  String get remoteOptionsLoadFailed =>
      'تعذّر تحميل خيارات بيئة التشغيل المحلية. ما زال بإمكانك إدخال القيم يدويًا.';

  @override
  String get remoteLogPrepare =>
      'تم التحقق من معاملات المعالج. جارٍ تجهيز طلب الاتصال.';

  @override
  String remoteLogSshTarget(String host, String port, String username) {
    return 'هدف SSH: ⁨$username@$host:$port⁩';
  }

  @override
  String remoteLogDockerTarget(String container) {
    return 'هدف حاوية Docker: ⁨$container⁩';
  }

  @override
  String get remoteLogRequestingSession =>
      'جارٍ طلب إنشاء جلسة بعيدة من عملية المضيف...';

  @override
  String get remoteLogSessionReady =>
      'تم إنشاء الجلسة البعيدة بنجاح. يمكنك اختيار مجلد الآن.';

  @override
  String get serverDescription => 'اتصل بخادم Reev يعمل بالفعل.';

  @override
  String get serverUrl => 'عنوان URL للخادم';

  @override
  String get serverUrlPlaceholder => 'مثل https://studio.example.com:3030';

  @override
  String get serverName => 'الاسم المعروض';

  @override
  String get serverNamePlaceholder => 'مثل Studio';

  @override
  String get serverToken => 'الرمز (اختياري)';

  @override
  String get serverTokenPlaceholder => 'أدخل رمز الاتصال';

  @override
  String get serverWorkspacePath => 'المجلد الافتراضي (اختياري)';

  @override
  String get serverWorkspacePathPlaceholder => 'مثل /srv/project';

  @override
  String get serverWorkspacePathDescription =>
      'اتركه فارغًا لاختيار مجلد على الخادم بعد الاتصال.';

  @override
  String get serverValidationUrlRequired => 'عنوان URL للخادم مطلوب';

  @override
  String get serverValidationInvalidUrl => 'عنوان URL للخادم غير صالح';

  @override
  String get wslDistro => 'التوزيعة';

  @override
  String get wslDefaultDistro => 'التوزيعة الافتراضية';

  @override
  String get wslUser => 'مستخدم Linux';

  @override
  String get wslDefaultUser => 'المستخدم الافتراضي';

  @override
  String get wslUserDescription =>
      'اتركه فارغًا لاستخدام المستخدم الافتراضي للتوزيعة. أدخل root أو مستخدم Linux آخر موجود لتشغيل أوامر WSL بصفته.';

  @override
  String get wslRootWarning =>
      'وضع root يشغّل المضيف البعيد والوكيل والطرفية بصلاحيات root. قد تكون الملفات المنشأة أثناء الجلسة مملوكة لـ root.';

  @override
  String get wslValidationInvalidUser =>
      'لا يجوز أن تحتوي أسماء مستخدمي Linux على أحرف تحكم أو نقطتين رأسيتين أو شرطات مائلة، ويجب ألا تتجاوز 64 حرفًا.';

  @override
  String get wslLoading => 'جارٍ رصد توزيعات WSL...';

  @override
  String wslDetectedCount(num count) {
    return 'تم رصد $count توزيعة على هذا الجهاز.';
  }

  @override
  String get wslNoDistros =>
      'لم يتم رصد أي توزيعة WSL. ما زال بإمكانك الاتصال بالتوزيعة الافتراضية إذا كان WSL مثبّتًا.';

  @override
  String get dockerContainer => 'الحاوية';

  @override
  String get dockerContainerPlaceholder =>
      'أدخل اسم الحاوية أو معرّفها، مثل my-container';

  @override
  String get dockerManualContainerHint =>
      'إذا كانت قائمة الحاويات العاملة غير مكتملة، فأدخل اسم الحاوية أو معرّفها يدويًا للاتصال.';

  @override
  String get dockerSelectContainer => 'اختيار حاوية قيد التشغيل';

  @override
  String get dockerLoading => 'جارٍ رصد الحاويات العاملة...';

  @override
  String get dockerUnavailable => 'Docker غير متاح';

  @override
  String get dockerNoContainers => 'لا توجد حاويات قيد التشغيل';

  @override
  String get dockerValidationRequired => 'اسم الحاوية أو معرّفها مطلوب';

  @override
  String get localeSwitchLanguage => 'تغيير اللغة';

  @override
  String get fileTreeLoading => 'جارٍ التحميل...';

  @override
  String get fileTreeError => 'فشل التحميل';

  @override
  String get terminalExited => '[انتهت العملية]';

  @override
  String get terminalTitle => 'الطرفية';

  @override
  String get terminalShow => 'تبديل الطرفية';

  @override
  String get terminalHide => 'تبديل الطرفية';

  @override
  String get terminalToggle => 'تبديل الطرفية';

  @override
  String get terminalClose => 'إغلاق لوحة الطرفية';

  @override
  String get terminalNew => 'طرفية جديدة';

  @override
  String terminalCloseTab(String title) {
    return 'إغلاق ⁨$title⁩';
  }

  @override
  String get terminalContextMenuCopy => 'نسخ';

  @override
  String get terminalContextMenuPaste => 'لصق';

  @override
  String get chatHistoryLoadingOlderMessages => 'جارٍ تحميل الرسائل الأقدم...';

  @override
  String get chatHistoryLoadOlderMessages => 'تحميل الرسائل الأقدم';

  @override
  String get chatPendingCommandDiscarded =>
      'لم يصل إدخال أُرسل قبل إعادة تشغيل CLI إلى المحادثة. أكّد ما إذا كنت تريد إرساله مرة أخرى.';

  @override
  String get chatPendingCommandResend => 'إرسال مرة أخرى';

  @override
  String get chatPendingCommandDismiss => 'لاحقًا';

  @override
  String chatWorkspaceHookPendingMessage(num count) {
    return '$count خطاف لمساحة العمل بانتظار المراجعة؛ معطّل لهذه الجلسة';
  }

  @override
  String get chatWorkspaceHookPendingReview => 'مراجعة';

  @override
  String get chatWorkspaceHookPendingDismiss => 'إغلاق';

  @override
  String get taskListTitle => 'قائمة المهام';

  @override
  String get taskListNewThread => 'مهمة جديدة';

  @override
  String get taskListForkedUntitled => 'مهمة جديدة';

  @override
  String get taskListNoTasks => 'لا توجد مهام بعد';

  @override
  String get taskListLoading => 'جارٍ تحميل المهام...';

  @override
  String get taskListRemoteConnectionUnknown => 'الاتصال البعيد غير متاح';

  @override
  String get taskListWaitingForApproval => 'بانتظار موافقتك';

  @override
  String get taskListShowMore => 'عرض المزيد';

  @override
  String get taskListShowLess => 'عرض أقل';

  @override
  String get taskListPinnedSection => 'المثبّتة';

  @override
  String get taskListPin => 'تثبيت المهمة';

  @override
  String get taskListUnpin => 'إلغاء تثبيت المهمة';

  @override
  String get taskListRename => 'إعادة تسمية المهمة';

  @override
  String get taskListArchive => 'أرشفة المهمة';

  @override
  String get taskListArchiveFailed => 'تعذّرت أرشفة المهمة';

  @override
  String get taskListUnarchive => 'إلغاء أرشفة المهمة';

  @override
  String get taskListRenamePlaceholder => 'اسم المهمة';

  @override
  String get taskListRenameFailed => 'تعذّرت إعادة تسمية المهمة';

  @override
  String get taskListPinFailed => 'تعذّر تحديث حالة التثبيت';

  @override
  String get taskListMarkAsUnread => 'تحديد كغير مقروءة';

  @override
  String get chatToolCallAgentOpenInSidePane => 'فتح في اللوحة الجانبية';

  @override
  String get v4PaneRenamePlaceholder => 'إعادة تسمية الجلسة…';

  @override
  String get v4PaneRenameSession => 'إعادة تسمية الجلسة';

  @override
  String get v4PaneDeleteSession => 'حذف الجلسة';

  @override
  String get v4PaneClosePane => 'إغلاق اللوحة';

  @override
  String get v4PaneClosePaneTitle => 'إغلاق اللوحة (تستمر الجلسة في العمل)';

  @override
  String get v4PaneRemote => 'بعيد';

  @override
  String get taskListMarkAsUnreadFailed => 'تعذّر تحديد المهمة كغير مقروءة';

  @override
  String get taskListFeedback => 'الإبلاغ عن مشكلة';

  @override
  String get taskListViewModelTrajectory => 'عرض مسار النموذج';

  @override
  String get taskListFeedbackOpened =>
      'فُتحت الملاحظات مع إرفاق سياق المهمة الحالية';

  @override
  String get taskListUntitled => 'مهمة جديدة';

  @override
  String get taskListJustNow => 'الآن';

  @override
  String taskListMinutesAgo(num minutes) {
    return '$minutes د';
  }

  @override
  String taskListHoursAgo(String hours) {
    return '⁨$hours⁩ س';
  }

  @override
  String taskListDaysAgo(num days) {
    return '$days ي';
  }

  @override
  String get taskListOpenSettings => 'الإعدادات';

  @override
  String get taskListPermissionTag => 'بانتظار الموافقة';

  @override
  String get taskListUserInputTag => 'بانتظار الموافقة';

  @override
  String get taskListStopCountdown => 'إيقاف المؤقت';

  @override
  String taskListAttentionCount(num count, String label) {
    return '⁨$label⁩ · $count';
  }

  @override
  String get taskListMobileActive => 'الهاتف يستخدم هذه المهمة';

  @override
  String taskListChangeStats(String added, String removed) {
    return '⁨+$added -$removed⁩';
  }

  @override
  String get taskSearchButton => 'بحث';

  @override
  String get taskSearchTitle => 'بحث في المهام';

  @override
  String get taskSearchDescription =>
      'ابحث في المهام الأخيرة بالعنوان أو المحتوى.';

  @override
  String get taskSearchPlaceholder => 'بحث في المهام';

  @override
  String get taskSearchRecent => 'المهام الأخيرة';

  @override
  String get taskSearchLoading => 'جارٍ البحث...';

  @override
  String get taskSearchNoRecent => 'لا توجد مهام حديثة';

  @override
  String get taskSearchNoResults => 'لم يُعثر على مهام';

  @override
  String get taskTimelineToday => 'اليوم';

  @override
  String get taskTimelineYesterday => 'أمس';

  @override
  String get taskTimelineThisWeek => 'هذا الأسبوع';

  @override
  String get taskTimelineLastWeek => 'الأسبوع الماضي';

  @override
  String get taskTimelineThisMonth => 'هذا الشهر';

  @override
  String get taskTimelineLastMonth => 'الشهر الماضي';

  @override
  String get taskTimelineOlder => 'أقدم';

  @override
  String get chatChangeSummaryExpand => 'توسيع الملفات المتغيّرة';

  @override
  String get chatChangeSummaryCollapse => 'طيّ الملفات المتغيّرة';

  @override
  String get chatChangeSummaryDiffUnavailable =>
      'معاينة الفروقات غير متاحة حاليًا.';

  @override
  String get chatChangeSummaryReview => 'مراجعة';

  @override
  String get chatChangeSummaryOpenInEditor => 'فتح في المحرر';

  @override
  String get chatChangeSummaryRewind => 'تراجع';

  @override
  String get chatChangeSummaryReapply => 'إعادة التطبيق';

  @override
  String get chatChangeSummaryReverted => 'تم التراجع';

  @override
  String get chatChangeSummaryRewindDialogTitle => 'التراجع عن تغييرات الملفات';

  @override
  String get chatChangeSummaryRewindDialogDescription =>
      'يفحص Reev محتوى الملف الحالي مرة أخرى قبل الكتابة. إذا غيّرت عملية أخرى ملفًا، فلن تُكتب أي ملفات.';

  @override
  String get chatChangeSummaryRewindDialogLoading =>
      'جارٍ فحص الملفات القابلة للتراجع…';

  @override
  String chatChangeSummaryRewindDialogSafeTitle(num count) {
    return 'آمن للتراجع $count';
  }

  @override
  String chatChangeSummaryRewindDialogUnsafeTitle(num count) {
    return 'غير آمن للتراجع $count';
  }

  @override
  String chatChangeSummaryRewindDialogIgnoredTitle(num count) {
    return 'تم تجاهل $count';
  }

  @override
  String get chatChangeSummaryRewindDialogNoSafeFiles =>
      'لا يمكن التراجع عن أي ملفات بأمان.';

  @override
  String get chatChangeSummaryRewindDialogNoUnsafeFiles =>
      'لم يُعثر على ملفات غير آمنة.';

  @override
  String get chatChangeSummaryRewindDialogNoPreview => 'لا تتوفر معاينة بعد.';

  @override
  String get chatChangeSummaryRewindDialogConfirm => 'التراجع عن الملفات';

  @override
  String get chatChangeSummaryRewindDialogCannotApply =>
      'ملف واحد على الأقل غير آمن، لذا لم تُكتب أي ملفات.';

  @override
  String get chatChangeSummaryRewindDialogError =>
      'فشل طلب التراجع عن الملفات. حاول مرة أخرى.';

  @override
  String get chatChangeSummaryRewindDialogHostUnavailable =>
      'التراجع عن الملفات غير متاح على هذا الجهاز.';

  @override
  String chatChangeSummaryRewindDialogOperationCount(num count) {
    return '$count تغيير';
  }

  @override
  String get chatChangeSummaryRewindDialogReasonBashIgnored =>
      'تم تجاهل تغيير bash/shell';

  @override
  String get chatChangeSummaryRewindDialogReasonCheckpointMissing =>
      'نقطة الحفظ مفقودة';

  @override
  String get chatChangeSummaryRewindDialogReasonCheckpointUnreadable =>
      'نقطة الحفظ غير قابلة للقراءة';

  @override
  String get chatChangeSummaryRewindDialogReasonExternalModified =>
      'تغيّر الملف من خارج Reev';

  @override
  String get chatChangeSummaryRewindDialogReasonFileReadFailed =>
      'تعذّرت قراءة الملف الحالي';

  @override
  String get chatChangeSummaryRewindDialogReasonUnsupportedCheckpoint =>
      'لا يمكن استعادة نقطة حفظ قديمة بأمان';

  @override
  String get chatEditResetConversationAndFiles => 'إعادة ضبط المحادثة والملفات';

  @override
  String get chatEditResetConversationAndFilesTooltip =>
      'إعادة الضبط مع الملفات';

  @override
  String get chatEditResetConversationAndFilesAvailable =>
      'استعد ملفات هذه الدورة، وأعد ضبط المحادثة، ثم أرسل';

  @override
  String get chatEditResetConversationAndFilesNoFiles =>
      'لا توجد في هذه الدورة تغييرات ملفات قابلة للتراجع';

  @override
  String get chatEditResetConversationAndFilesReverted =>
      'تم التراجع عن تغييرات ملفات هذه الدورة بالفعل';

  @override
  String get chatEditResetConversationAndFilesRunning =>
      'انتظر حتى يتوقف العمل الحالي';

  @override
  String get chatEditResetConversationAndFilesUnavailable =>
      'إعادة ضبط الملفات غير متاحة أثناء الضغط أو عند وجود تفاعل معلّق';

  @override
  String get chatEditWorkspaceConflictTitle => 'تعذّرت إعادة ضبط الملفات بأمان';

  @override
  String get chatEditWorkspaceConflictDescription =>
      'لم يتغير أي سجل للمحادثة. راجع الملفات المتعارضة أو المتجاهلة، ثم أعد ضبط المحادثة فقط أو ألغِ.';

  @override
  String get chatEditWorkspaceConflictConversationOnly =>
      'إعادة ضبط المحادثة فقط والإرسال';

  @override
  String get chatPreviewCardsWebsite => 'موقع ويب';

  @override
  String get chatPreviewCardsHtmlWebsite => 'موقع ويب · HTML';

  @override
  String get chatPreviewCardsMarkdown => 'مستند · MD';

  @override
  String get chatPreviewCardsText => 'نص · TXT';

  @override
  String get chatPreviewCardsDocx => 'مستند · DOCX';

  @override
  String get chatPreviewCardsXlsx => 'جدول بيانات · XLSX';

  @override
  String get chatPreviewCardsPptx => 'عرض تقديمي · PPTX';

  @override
  String get chatPreviewCardsPdf => 'مستند · PDF';

  @override
  String get chatPreviewCardsVideo => 'فيديو';

  @override
  String get chatPreviewCardsAudio => 'صوت';

  @override
  String get chatPreviewCardsOpenExternal => 'فتح في المتصفح';

  @override
  String get chatPreviewCardsPreviewInSidePane => 'معاينة';

  @override
  String get chatPreviewCardsOpenDefaultApp => 'فتح';

  @override
  String get chatPreviewCardsOpenWith => 'فتح باستخدام';

  @override
  String get chatPreviewCardsCopyLink => 'نسخ الرابط';

  @override
  String get chatPreviewCardsOpenFileFailed => 'تعذّر فتح هذا الملف';

  @override
  String get chatPreviewCardsNoOpenApps => 'لم يُعثر على تطبيقات';

  @override
  String get chatTurnNavigatorLabel => 'خريطة استعلامات المحادثة';

  @override
  String chatTurnNavigatorJumpToQuery(String index) {
    return 'الانتقال إلى الاستعلام ⁨$index⁩';
  }

  @override
  String get chatTurnNavigatorEmptyAssistant => 'لا يوجد نص من المساعد بعد';

  @override
  String get chatTurnNavigatorRunningAssistant => 'المساعد لا يزال يعمل';

  @override
  String get chatTurnNavigatorUserFallback => 'استعلام المستخدم';

  @override
  String chatRewindConflictConfirm(String paths) {
    return 'تغيّرت هذه الملفات خارج هذه الدورة. قد يسبب فرض التراجع تعارضات:\n\n⁨$paths⁩';
  }

  @override
  String get taskNavBack => 'رجوع';

  @override
  String get taskNavForward => 'تقدّم';

  @override
  String get taskNavNoMoreBack => 'لا توجد مهام سابقة';

  @override
  String get taskNavNoMoreForward => 'لا توجد مهام تالية';

  @override
  String get taskListSwitchBlockedByModelRestart =>
      'جارٍ تبديل مزوّد النموذج. تبديل المهام معطل مؤقتًا.';

  @override
  String get sidebarExportLogs => 'تصدير السجلات';

  @override
  String get sidebarExportLogsPending => 'جارٍ تصدير السجلات...';

  @override
  String sidebarExportLogsError(String error) {
    return 'فشل تصدير السجلات: ⁨$error⁩';
  }

  @override
  String get sidebarNewTask => 'مهمة جديدة';

  @override
  String get settingsTitle => 'الإعدادات';

  @override
  String get settingsBreadcrumbLabel => 'مسار الإعدادات';

  @override
  String get settingsSubtitle =>
      'بدّل بين الإعدادات الرئيسية على اليمين وعدّل التفاصيل في اللوحة المقابلة.';

  @override
  String get settingsNavLabel => 'الأقسام';

  @override
  String get settingsSidebarGroupBasics => 'الأساسيات';

  @override
  String get settingsSidebarGroupAgentCapabilities => 'إمكانات الوكيل';

  @override
  String get settingsSidebarGroupDataAndStats => 'البيانات والإحصاءات';

  @override
  String get settingsNavGeneralDescription => 'اللغة وتجربة النافذة الحالية';

  @override
  String get settingsNavAppearanceDescription =>
      'السمة وحجم خط الواجهة وعرض الشيفرة';

  @override
  String get settingsThemeCardTitle => 'السمة';

  @override
  String get settingsThemeCardDescription =>
      'استخدم الفاتح أو الداكن أو اتبع إعداد النظام';

  @override
  String get chatEmptyGreetingOffice =>
      'ما الذي على جدولك اليوم؟ اترك الأمر لي.';

  @override
  String get settingsInterfaceMode => 'وضع الواجهة';

  @override
  String get settingsInterfaceModeOffice => 'وضع المكتب';

  @override
  String get settingsInterfaceModeCoding => 'وضع البرمجة';

  @override
  String get settingsInterfaceModeDescription =>
      'يركّز وضع المكتب على الملخصات والنتائج. ويعرض وضع البرمجة الأوامر والمخرجات وتغييرات الشيفرة.';

  @override
  String get chatToolCallExecuteConciseCompleted => 'تم تشغيل أمر';

  @override
  String get chatContextOptimizationStarted => 'جارٍ تحسين المحادثة';

  @override
  String get chatContextOptimizationSkipped => 'لا حاجة إلى تحسين المحادثة';

  @override
  String get chatContextOptimizationInterrupted => 'توقف تحسين المحادثة';

  @override
  String get chatContextOptimizationFailed => 'فشل تحسين المحادثة';

  @override
  String get chatContextOptimizationCompleted => 'تم تحسين المحادثة';

  @override
  String get settingsThemeMode => 'سمة التطبيق';

  @override
  String get settingsThemeModeDescription =>
      'اختر الفاتح أو الداكن أو اتبع سمة النظام.';

  @override
  String get settingsThemeModeLight => 'فاتح';

  @override
  String get settingsThemeModeDark => 'داكن';

  @override
  String get settingsThemeModeZaiLight => 'فاتح';

  @override
  String get settingsThemeModeZaiDark => 'الداكن الافتراضي';

  @override
  String get settingsThemeModeOled => 'أسود OLED';

  @override
  String get settingsThemeModeMidnight => 'منتصف الليل';

  @override
  String get settingsThemeModeGraphite => 'جرافيت';

  @override
  String get settingsThemeModeNavy => 'كحلي داكن';

  @override
  String get settingsThemeModeDim => 'داكن خافت';

  @override
  String get settingsAppearanceDarkVariants => 'نمط السمة الداكنة';

  @override
  String get settingsAppearanceDarkVariantsDescription =>
      'اختر مظهرًا داكنًا مناسبًا لشاشتك وظروف الإضاءة.';

  @override
  String get settingsThemeModeSystem => 'النظام';

  @override
  String get settingsAppearanceTitle => 'المظهر';

  @override
  String get settingsShortcutsSaveFailed =>
      'تعذّر حفظ الاختصارات. حاول مرة أخرى.';

  @override
  String get settingsShortcutsTitle => 'اختصارات لوحة المفاتيح';

  @override
  String get settingsShortcutsSearchPlaceholder => 'ابحث في الاختصارات';

  @override
  String get settingsShortcutsKeySearchAria => 'البحث بتركيبة المفاتيح';

  @override
  String get settingsShortcutsKeySearchPlaceholder =>
      'اضغط تركيبة مفاتيح للبحث…';

  @override
  String get settingsShortcutsKeySearchClearAria => 'مسح البحث بالمفاتيح';

  @override
  String settingsShortcutsKeySearchEmpty(String keys) {
    return 'لا يوجد أمر مرتبط بـ ⁨$keys⁩';
  }

  @override
  String get settingsShortcutsSearchEmpty => 'لا توجد أوامر مطابقة';

  @override
  String get settingsShortcutsResetAll => 'إعادة الكل إلى الافتراضي';

  @override
  String get settingsShortcutsResetAllConfirmTitle =>
      'إعادة كل الاختصارات إلى الافتراضي؟';

  @override
  String get settingsShortcutsResetAllConfirmDescription =>
      'سيؤدي هذا إلى مسح كل التخصيصات وإعادة كل أمر إلى اختصاره الافتراضي.';

  @override
  String get settingsShortcutsColumnHeaderCommand => 'الأمر';

  @override
  String get settingsShortcutsColumnHeaderBinding => 'الاختصار';

  @override
  String get settingsShortcutsColumnHeaderActions => 'الإجراءات';

  @override
  String get settingsShortcutsColumnHeaderScope => 'النطاق';

  @override
  String get settingsShortcutsEmpty =>
      'لا يحتوي هذا الإصدار على اختصارات لوحة مفاتيح.';

  @override
  String get settingsShortcutsNotSet => 'غير مُسنَد';

  @override
  String get settingsShortcutsDesktopOnly => 'سطح المكتب فقط';

  @override
  String get settingsShortcutsScopeComposer => 'محرر الرسائل';

  @override
  String get settingsShortcutsScopeGlobal => 'عام';

  @override
  String get settingsShortcutsRecording => 'اضغط التركيبة الجديدة…';

  @override
  String get settingsShortcutsRecordingHint =>
      'Esc للإلغاء · Backspace للإعادة إلى الافتراضي · اضغط تركيبة جديدة بعد حدوث تعارض';

  @override
  String get settingsShortcutsConflictReserved => 'هذه التركيبة محجوزة للنظام';

  @override
  String settingsShortcutsConflictOccupied(String command) {
    return 'مستخدمة بالفعل في «⁨$command⁩»';
  }

  @override
  String settingsShortcutsClearConflict(String command) {
    return 'المفتاح الافتراضي مستخدم بالفعل في «⁨$command⁩»، وإعادته ستسبب تعارضًا. عدّل ذلك الأمر أولًا';
  }

  @override
  String get settingsShortcutsStealConfirm =>
      'إعادة الربط على أي حال (سيفقد الأمر الحالي الاختصار)';

  @override
  String get settingsShortcutsInvalidNoModifier =>
      'يلزم مفتاح معدّل واحد على الأقل (Ctrl / Cmd / Alt)';

  @override
  String get settingsShortcutsInvalidKey => 'مفتاح غير مدعوم';

  @override
  String settingsShortcutsRebindAria(String command) {
    return 'إعادة ربط اختصار «⁨$command⁩»';
  }

  @override
  String settingsShortcutsAddAria(String command) {
    return 'إضافة اختصار لـ «⁨$command⁩»';
  }

  @override
  String settingsShortcutsRemoveBindingAria(String command) {
    return 'إزالة هذا الاختصار لـ «⁨$command⁩»';
  }

  @override
  String get settingsShortcutsDuplicateBinding => 'مرتبط بهذا الأمر بالفعل';

  @override
  String settingsShortcutsClearAria(String command) {
    return 'مسح اختصار «⁨$command⁩»';
  }

  @override
  String get settingsShortcutsCommandNewTask => 'مهمة جديدة';

  @override
  String get settingsShortcutsCommandComposerSend => 'إرسال الرسالة';

  @override
  String get settingsShortcutsCommandComposerInsertNewline =>
      'إدراج سطر جديد في محرر الرسائل';

  @override
  String get settingsShortcutsCommandOpenWorkspace => 'فتح مساحة عمل';

  @override
  String get settingsShortcutsCommandCloseActiveContext =>
      'إغلاق السياق الحالي';

  @override
  String get settingsShortcutsCommandToggleSidebar => 'تبديل الشريط الجانبي';

  @override
  String get settingsShortcutsCommandSwitchTheme =>
      'تبديل السمة الفاتحة/الداكنة';

  @override
  String get settingsShortcutsCommandToggleSidePane => 'تبديل اللوحة الجانبية';

  @override
  String get settingsShortcutsCommandToggleSidePaneFullView =>
      'الدخول إلى العرض الكامل أو الخروج منه';

  @override
  String get settingsShortcutsCommandToggleTerminal => 'تبديل الطرفية';

  @override
  String get settingsShortcutsCommandPreviousConversation => 'المهمة السابقة';

  @override
  String get settingsShortcutsCommandNextConversation => 'المهمة التالية';

  @override
  String get settingsShortcutsCommandToggleInterfaceMode =>
      'تبديل وضع البرمجة/المكتب';

  @override
  String get settingsShortcutsCommandOpenOnboarding => 'تبديل الإرشاد التمهيدي';

  @override
  String get settingsShortcutsCommandNavigateBack => 'الرجوع';

  @override
  String get settingsShortcutsCommandNavigateForward => 'التقدّم';

  @override
  String get settingsShortcutsCommandOpenModelMenu => 'فتح قائمة النماذج';

  @override
  String get settingsShortcutsCommandCycleSessionMode =>
      'التنقل بين أوضاع الجلسة';

  @override
  String get settingsShortcutsCommandCycleThoughtLevel =>
      'التنقل بين مستويات التفكير';

  @override
  String get settingsShortcutsCommandFindInTask => 'بحث في المهمة';

  @override
  String get settingsShortcutsCommandOpenCommandCenter => 'فتح مركز الأوامر';

  @override
  String get settingsShortcutsCommandOpenSettings => 'فتح الإعدادات';

  @override
  String get settingsShortcutsCommandZoomIn => 'تكبير';

  @override
  String get settingsShortcutsCommandZoomOut => 'تصغير';

  @override
  String get settingsShortcutsCommandResetZoom => 'إعادة ضبط التكبير';

  @override
  String get settingsAppearanceInterfaceTitle => 'إعدادات الواجهة';

  @override
  String get settingsAppearanceInterfaceDescription =>
      'اختر سمة التطبيق وحجم نص الواجهة.';

  @override
  String get settingsAppearanceCodeTitle => 'إعدادات الشيفرة';

  @override
  String get settingsAppearanceCodeDescription =>
      'اختر سمات الشيفرة وحجم الخط وخيارات العرض بشكل مستقل عن حجم خط الواجهة.';

  @override
  String get settingsUiFontSize => 'حجم خط الواجهة';

  @override
  String get settingsUiFontSizeDescription =>
      'اضبط نص الواجهة دون تغيير الأيقونات أو أبعاد التخطيط.';

  @override
  String get settingsSystemTitle => 'عام';

  @override
  String get settingsSystemDescription =>
      'تؤثر هذه التفضيلات في تجربة النافذة الحالية.';

  @override
  String get settingsLocale => 'اللغة';

  @override
  String get settingsLocaleDescription =>
      'اختر لغة العرض المستخدمة في واجهة التطبيق.';

  @override
  String get settingsTerminalProfile => 'وراثة ملف الطرفية في النظام';

  @override
  String get settingsTerminalProfileDescription =>
      'عند تشغيل الطرفية المدمجة، ترث بيئة صدفة تسجيل الدخول والوكيل ومتغيرات Kubernetes وخط الطرفية المحلي قدر الإمكان.';

  @override
  String get settingsTerminalFontFamily => 'خط الطرفية';

  @override
  String get settingsTerminalFontFamilyDescription =>
      'اتركه فارغًا للكشف التلقائي عن إعدادات طرفية النظام؛ أو حدد قيمة لتجاوز خط طرفية Reev.';

  @override
  String get settingsTerminalFontFamilyPlaceholder =>
      'اتركه فارغًا للوراثة، مثل MesloLGS NF, monospace';

  @override
  String get settingsIntegratedTerminalShell => 'صدفة الطرفية المدمجة';

  @override
  String get settingsIntegratedTerminalShellDescription =>
      'تنطبق على الجلسات الجديدة فقط. في Windows يستخدم ⁨Bash⁩ هذه الصدفة؛ والتلقائي يجرب Git ⁨Bash⁩ ثم cmd.exe.';

  @override
  String get settingsIntegratedTerminalShellAuto => 'تلقائي';

  @override
  String get settingsToolSearch => 'البحث في الأدوات';

  @override
  String get settingsToolSearchDescription =>
      'يختار التلقائي البحث الأصلي أو المحلي للنموذج. يحمّل المحلي الأدوات عند الطلب. ويرسل المتوقف فهرس الأدوات كاملًا. يُطبَّق على الجلسات الجديدة والجلسات المستعادة بعد إعادة تشغيل التطبيق؛ وتحتفظ الجلسات النشطة بإعداداتها.';

  @override
  String get settingsToolSearchExperimentalNotice =>
      'ميزة تجريبية. قد يؤدي استخدام الوضع الأصلي مع مزوّد نماذج لا يدعم ToolSearch الأصلي بالكامل إلى إبطال التخزين المؤقت للتعليمات وزيادة استهلاك الرموز.';

  @override
  String get settingsToolSearchAuto => 'تلقائي';

  @override
  String get settingsToolSearchLocal => 'محلي';

  @override
  String get settingsToolSearchOff => 'متوقف';

  @override
  String get settingsNativeSearchEnhancements => '⁨Find⁩ و ⁨Grep⁩ المحسّنان';

  @override
  String get settingsNativeSearchEnhancementsDescription =>
      'استخدم ⁨Find⁩ و ⁨Grep⁩ المحسّنين في الجلسات الجديدة والجلسات المستعادة بعد إعادة تشغيل التطبيق. تحتفظ الجلسات النشطة بإعدادها الحالي؛ ويبقى ⁨Find⁩ دون تغيير على Windows.';

  @override
  String get settingsMemory => 'الذاكرة';

  @override
  String get settingsMemoryWorkspaceMemory => 'ذاكرة مساحة العمل';

  @override
  String get settingsMemoryDescription =>
      'احفظ السياق طويل الأمد وأعد استخدامه في مساحات العمل. يُطبَّق على الجلسات الجديدة وقد يزيد طلبات النموذج وتكلفة الرموز.';

  @override
  String get settingsMemoryViewerDisabled =>
      'فعّل ذاكرة مساحة العمل لعرض الذكريات المحفوظة.';

  @override
  String get settingsMemoryViewerLocalOnly =>
      'تفاصيل الذاكرة متاحة فقط في تطبيق سطح المكتب المحلي. افتح إعدادات الذاكرة هناك لعرضها.';

  @override
  String get settingsMemoryViewerTitle => 'ذكريات مساحة العمل المحفوظة';

  @override
  String get settingsMemoryViewerDescription =>
      'تصفح الذكريات المحفوظة حسب مساحة العمل على هذا الجهاز.';

  @override
  String get settingsMemoryViewerProjectsDescription =>
      'اختر مشروعًا لعرض كل ذكرياته المحفوظة.';

  @override
  String get settingsMemoryViewerRefresh => 'تحديث';

  @override
  String get settingsMemoryViewerLoading => 'جارٍ تحميل الذكريات…';

  @override
  String get settingsMemoryViewerEmpty => 'لا توجد ذكريات محفوظة لمساحات العمل';

  @override
  String get settingsMemoryViewerWorkspaces => 'مساحات العمل';

  @override
  String get settingsMemoryViewerFiles => 'الملفات';

  @override
  String get settingsMemoryViewerSearchPlaceholder => 'ابحث في ملفات الذاكرة…';

  @override
  String get settingsMemoryViewerSearchEmpty => 'لم يُعثر على ملفات ذاكرة.';

  @override
  String get settingsMemoryViewerWorkspaceSearchPlaceholder =>
      'ابحث في مساحات العمل…';

  @override
  String get settingsMemoryViewerWorkspaceSearchEmpty =>
      'لم يُعثر على مساحات عمل.';

  @override
  String get settingsMemoryViewerUpdatedJustNow => 'الآن';

  @override
  String settingsMemoryViewerUpdatedMinutesAgo(num count) {
    return 'قبل $count د';
  }

  @override
  String settingsMemoryViewerUpdatedToday(String time) {
    return 'اليوم ⁨$time⁩';
  }

  @override
  String settingsMemoryViewerUpdatedYesterday(String time) {
    return 'أمس ⁨$time⁩';
  }

  @override
  String settingsMemoryViewerUpdatedWeekday(String time, String weekday) {
    return '⁨$weekday⁩ ⁨$time⁩';
  }

  @override
  String settingsMemoryViewerUpdatedDate(String date, String time) {
    return '⁨$date⁩ ⁨$time⁩';
  }

  @override
  String settingsMemoryViewerUpdatedDateMonthDay(String day, String month) {
    return '⁨$day/$month⁩';
  }

  @override
  String settingsMemoryViewerUpdatedDateYearMonthDay(
      String day, String month, String year) {
    return '⁨$day/$month/$year⁩';
  }

  @override
  String get settingsMemoryViewerTree => 'ملفات الذاكرة';

  @override
  String get settingsMemoryViewerIndexMissing => 'MEMORY.md (لم يُنشأ)';

  @override
  String get settingsMemoryViewerCollapse => 'طي عناصر الذاكرة';

  @override
  String get settingsMemoryViewerExpand => 'توسيع عناصر الذاكرة';

  @override
  String get settingsMemoryViewerFileLoading => 'جارٍ تحميل الملف…';

  @override
  String get settingsMemoryViewerFileDeleted =>
      'حُذف ملف الذاكرة هذا. حدّث قائمة الملفات.';

  @override
  String get settingsMemoryViewerFileTooLarge =>
      'يتجاوز ملف الذاكرة هذا حد المعاينة البالغ 5 ميبي بايت.';

  @override
  String get settingsMemoryViewerFileChanged =>
      'تغيّر ملف الذاكرة هذا أثناء قراءته. أعد فتحه أو حدّث قائمة الملفات.';

  @override
  String get settingsMemoryViewerNoSelection => 'اختر ملف ذاكرة لمعاينته.';

  @override
  String get settingsHttpProxy => 'وكيل HTTP';

  @override
  String get settingsHttpProxyDescription =>
      'يوجّه حركة المرور الصادرة للنموذج وMCP وأدوات الأوامر وواجهة التطبيق عبر هذا الوكيل؛ لا تُقرأ متغيرات بيئة النظام. اتركه فارغًا لتتصل هذه الحركة مباشرة، بينما يتبع المتصفح المدمج إعدادات وكيل النظام. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsHttpProxyPlaceholder =>
      'الفراغ يعني أن المتصفح المدمج يتبع وكيل النظام، مثل http://127.0.0.1:7890';

  @override
  String get settingsHttpProxyNoProxy => 'بدون وكيل';

  @override
  String get settingsHttpProxyNoProxyDescription =>
      'تتصل الطلبات المطابقة لهذه المضيفات مباشرة بدل استخدام وكيل HTTP. افصل القواعد بفواصل. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsHttpProxyNoProxyPlaceholder =>
      'مثل localhost,127.0.0.1,::1,.example.com,*.corp.com';

  @override
  String get settingsHttpProxyCaCertPath => 'شهادة مخصصة';

  @override
  String get settingsHttpProxyCaCertPathDescription =>
      'اختياري. حدد مسار شهادة جذر PEM لحقنها كـ NODE_EXTRA_CA_CERTS للنماذج وMCP وأدوات الأوامر، وللوثوق بها في التحقق من الشهادات في الواجهة. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsHttpProxyCaCertPathPlaceholder =>
      'مثل /Users/name/certs/root-ca.pem';

  @override
  String get settingsHttpProxySavedHint =>
      'حُفظت إعدادات وكيل الشبكة. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsDesktopChromiumHardwareAcceleration =>
      'تسريع Chrome بالعتاد';

  @override
  String get settingsDesktopChromiumHardwareAccelerationDescription =>
      'أوقفه لتجاوز النوافذ الفارغة أو الأعطال أو مشكلات العرض التي تسببها بعض وحدات المعالجة الرسومية أو برامج تشغيلها. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsDesktopChromiumHardwareAccelerationSavedHint =>
      'حُفظ إعداد تسريع Chrome بالعتاد. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsReceivePreviewUpdates => 'تلقي التحديثات التجريبية مبكرًا';

  @override
  String get settingsReceivePreviewUpdatesDescription =>
      'عند التفعيل ستحصل على أبكر وصول إلى الميزات والتحسينات الجديدة. وعند الإيقاف ستصلك التحديثات وفق جدول الإصدارات المعتاد.';

  @override
  String get settingsAutoDownloadAndInstallUpdates =>
      'تنزيل التحديثات وتثبيتها تلقائيًا';

  @override
  String get settingsAutoDownloadAndInstallUpdatesDescription =>
      'عند التفعيل يبدأ تنزيل التحديثات فور العثور عليها. وتظل إعادة التشغيل تتطلب تأكيدًا عند وجود مهام قيد التشغيل.';

  @override
  String get settingsNotification => 'إشعارات المهام';

  @override
  String get settingsNotificationDescription =>
      'إرسال إشعارات سطح المكتب عند اكتمال المهمة أو فشلها أو حاجتها إلى موافقة.';

  @override
  String get settingsNotificationSound => 'صوت الإشعار';

  @override
  String get settingsNotificationSoundDescription =>
      'عند تفعيل الإشعارات يمكنك كتم صوت إشعار المهام على حدة.';

  @override
  String notificationTaskWithTitle(String title) {
    return 'المهمة: ⁨$title⁩';
  }

  @override
  String get notificationTaskWaiting => 'مهمة بانتظار تأكيدك';

  @override
  String get notificationCompleted => 'اكتملت المهمة';

  @override
  String get notificationCompletedBody => 'اكتملت المهمة';

  @override
  String get notificationRunningTitle => 'REEV قيد التشغيل';

  @override
  String get notificationStopLabel => 'إيقاف';

  @override
  String get notificationChannelRun => 'قيد التشغيل';

  @override
  String get notificationChannelApproval => 'الموافقات';

  @override
  String get notificationChannelDone => 'اكتمل';

  @override
  String get notificationError => 'حدث خطأ في المهمة';

  @override
  String get notificationPermissionRequired => 'مطلوب تأكيدك';

  @override
  String get notificationInputRequired => 'مطلوب ردّك';

  @override
  String get notificationPlanApprovalRequired => 'الخطة بانتظار الموافقة';

  @override
  String get notificationPlanApprovalBody => 'راجع الخطة للمتابعة.';

  @override
  String notificationCommand(String command) {
    return 'الأمر: ⁨$command⁩';
  }

  @override
  String get notificationDeniedHint =>
      'الإشعارات متوقفة لهذا التطبيق. شغّلها من إعدادات أندرويد.';

  @override
  String get notificationOpenSettings => 'فتح الإعدادات';

  @override
  String notificationFile(String paths) {
    return 'الملف: ⁨$paths⁩';
  }

  @override
  String get settingsCloseToTrayOnWindows =>
      'الإخفاء إلى الدرج عند إغلاق النافذة';

  @override
  String get settingsCloseToTrayOnWindowsDescription =>
      'يخفي زر الإغلاق واختصار إغلاق النافذة النافذة، بينما يظل «إنهاء» من الدرج يغلق التطبيق. مفعّل افتراضيًا على Windows؛ وعلى Linux يعتمد على توفر درج نظام في بيئة سطح المكتب.';

  @override
  String get settingsCloseToTrayUnavailable =>
      'لا توجد في بيئة سطح المكتب لديك منطقة إشعارات للنظام، لذا لا يمكن تفعيل الإغلاق إلى الدرج.';

  @override
  String get settingsCloseToTrayGnomeHint =>
      'في GNOME ثبّت إضافة AppIndicator وأعد تشغيل التطبيق لتفعيل ذلك.';

  @override
  String get settingsKeepAwakeWhileRunning => 'إبقاء الحاسوب يعمل';

  @override
  String get settingsKeepAwakeWhileRunningDescription =>
      'يمنع النظام من النوم بسبب الخمول. لا يزال بإمكانك إدخاله في النوم يدويًا أو بإغلاق الغطاء. لسطح المكتب فقط.';

  @override
  String get settingsMessageStreamShowReasoning => 'إظهار الاستدلال';

  @override
  String get settingsMessageStreamShowReasoningDescription =>
      'إظهار الاستدلال كاملًا داخل تدفق الرسائل. عند الإيقاف يظل أول عنصر استدلال في كل دورة ظاهرًا.';

  @override
  String get settingsMessageStreamShowTodos => 'إظهار المهام المطلوبة';

  @override
  String get settingsMessageStreamShowTodosDescription =>
      'إظهار بطاقات أداة المهام المطلوبة داخل تدفق الرسائل. ';

  @override
  String get settingsToolGroupingExplore => 'تجميع أدوات الاستكشاف';

  @override
  String get settingsToolGroupingExploreDescription =>
      'تجميع القراءات وعمليات البحث المتتالية في قسم استكشاف.';

  @override
  String get settingsToolGroupingTerminal => 'تجميع أوامر الطرفية';

  @override
  String get settingsToolGroupingTerminalDescription =>
      'تجميع أوامر الصدفة المتتالية غير المقتصرة على القراءة في قسم طرفية.';

  @override
  String get settingsToolGroupingChanges => 'تجميع تغييرات الملفات';

  @override
  String get settingsToolGroupingChangesDescription =>
      'تجميع استدعاءات ⁨Write⁩ و ⁨Edit⁩ و ⁨ApplyPatch⁩ المتتالية في قسم تغييرات.';

  @override
  String get settingsZcodeInteractionBehavior => 'سلوك التفاعل';

  @override
  String get settingsZcodeInteractionBehaviorDescription =>
      'أثناء عمل Reev، أضف الإجراءات اللاحقة إلى الطابور أو وجّهها لتعمل بعد استدعاء الأداة التالي.';

  @override
  String get settingsZcodeInteractionBehaviorOptionQueue => 'طابور';

  @override
  String get settingsZcodeInteractionBehaviorOptionGuide => 'توجيه';

  @override
  String get settingsAskUserQuestionAutoResolution => 'متابعة الأسئلة تلقائيًا';

  @override
  String get settingsAskUserQuestionAutoResolutionDescription =>
      'عند التفعيل تتابع أسئلة الوكيل تلقائيًا بعد 5 دقائق دون إجابة. وعند الإيقاف تنتظر الأسئلة الحالية والمستقبلية ردك.';

  @override
  String get settingsDynamicWorkflow => 'مسارات العمل الديناميكية';

  @override
  String get settingsDynamicWorkflowDescription =>
      'دع النموذج ينسّق عدة وكلاء فرعيين يعملون بالتوازي، ليتمكن من مهام معقدة ويقدم نتائج متقنة.';

  @override
  String get settingsDynamicWorkflowOptionDisabled => 'متوقف';

  @override
  String get settingsDynamicWorkflowOptionDisabledDescription =>
      'إيقاف مسارات العمل. لا يستطيع النموذج بدء مسارات جديدة، ويختفي تبويب مسارات العمل من صفحة الأتمتة. تبقى مسارات العمل الموجودة في محادثاتك مقروءة.';

  @override
  String get settingsDynamicWorkflowOptionOnDemand => 'بالأمر';

  @override
  String get settingsDynamicWorkflowOptionOnDemandDescription =>
      'يبدأ النموذج مسار عمل فقط عندما تكتب /workflow.';

  @override
  String get settingsDynamicWorkflowOptionAlwaysOn => 'دائمًا';

  @override
  String get settingsDynamicWorkflowOptionAlwaysOnDescription =>
      'يمكنك كتابة /workflow، ويمكن للنموذج أيضًا بدء مسار عمل من تلقاء نفسه عندما يستدعي طلبك ذلك.';

  @override
  String get settingsDynamicWorkflowDefaultTag => 'الافتراضي';

  @override
  String get settingsDynamicWorkflowSaveError =>
      'تعذّر حفظ إعداد مسار العمل الديناميكي';

  @override
  String get settingsPerformanceMode => 'وضع الأداء';

  @override
  String get settingsPerformanceModeDescription =>
      'تبسيط المخرجات المعروضة لتحسين الأداء.';

  @override
  String get settingsTaskAutoArchive => 'أرشفة الجلسات القديمة تلقائيًا';

  @override
  String get settingsTaskAutoArchiveDescription =>
      'أرشفة الجلسات التي مضى على آخر نشاط فيها أكثر من مدة الاحتفاظ دوريًا؛ ولا تتأثر الجلسات المثبّتة أو قيد التشغيل أبدًا.';

  @override
  String get settingsTaskAutoArchiveDays => 'مدة الاحتفاظ قبل الأرشفة';

  @override
  String get settingsTaskAutoArchiveDaysDescription =>
      'لا تصبح الجلسة مؤهلة للأرشفة التلقائية إلا بعد أن يتجاوز عمر آخر تحديث لها هذه المدة.';

  @override
  String get settingsTaskAutoArchiveDaysOption3 => 'الأرشفة بعد 3 أيام';

  @override
  String get settingsTaskAutoArchiveDaysOption7 => 'الأرشفة بعد 7 أيام';

  @override
  String get settingsTaskAutoArchiveDaysOption14 => 'الأرشفة بعد 14 يومًا';

  @override
  String get settingsTaskAutoArchiveDaysOption30 => 'الأرشفة بعد 30 يومًا';

  @override
  String get settingsTaskAutoDeleteDays => 'حذف الجلسات المؤرشفة';

  @override
  String get settingsTaskAutoDeleteDaysDescription =>
      'تحدث الأرشفة أولًا؛ ثم تُزال الجلسة المؤرشفة من القائمة بعد هذه المدة. «أبدًا» تُبقي كل الجلسات المؤرشفة.';

  @override
  String get settingsTaskAutoDeleteDaysOptionNever => 'أبدًا';

  @override
  String get settingsTaskAutoDeleteDaysOption7 => 'الحذف بعد 7 أيام';

  @override
  String get settingsTaskAutoDeleteDaysOption30 => 'الحذف بعد 30 يومًا';

  @override
  String get settingsTaskAutoDeleteDaysOption90 => 'الحذف بعد 90 يومًا';

  @override
  String get settingsTaskAutoDeleteDaysOption365 => 'الحذف بعد 365 يومًا';

  @override
  String get settingsDataBaseDir => 'مسار تخزين البيانات';

  @override
  String settingsDeveloperCredit(String name) {
    return '⁨$name⁩ — تطوير ahmed abdulrahman';
  }

  @override
  String get settingsDataBaseDirDescription =>
      'المجلد الجذر لبيانات التطبيق (الافتراضي مجلد المنزل للمستخدم). تُنسخ البيانات الحالية إلى الموقع الجديد. لا يمكن تغيير اللاحقة .zcode/v2.';

  @override
  String get settingsDataBaseDirPlaceholder =>
      'الافتراضي: مجلد المنزل للمستخدم';

  @override
  String get settingsDataBaseDirBrowse => 'اختيار مجلد';

  @override
  String get settingsDataBaseDirSave => 'حفظ';

  @override
  String get settingsDataBaseDirCopying =>
      'جارٍ نسخ البيانات، لا تُغلق التطبيق...';

  @override
  String get settingsDataBaseDirCopyFailed =>
      'فشل نسخ البيانات. لم يتغير المسار.';

  @override
  String get settingsDataBaseDirForbiddenInstallDir =>
      'لا يمكن أن يكون مجلد البيانات مجلد تثبيت Reev على Windows. اختر مجلدًا خارج موقع تثبيت التطبيق.';

  @override
  String get settingsDataBaseDirRestartRequired =>
      'حُفظت البيانات. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsLocaleSystem => 'افتراضي النظام';

  @override
  String get settingsLocaleEnUS => 'English';

  @override
  String get sidebarSettingsSystemDefault => 'افتراضي النظام';

  @override
  String get sidebarSettingsLocaleEnUS => 'English';

  @override
  String get sidebarSettingsInterfaceZoom => 'تكبير الواجهة';

  @override
  String get sidebarSettingsThemeLight => 'سمة فاتحة';

  @override
  String get sidebarSettingsThemeZaiLight => 'سمة فاتحة';

  @override
  String get sidebarSettingsThemeZaiDark => 'سمة داكنة';

  @override
  String get sidebarSettingsThemeDark => 'سمة داكنة';

  @override
  String get settingsMigrationTitle => 'الترحيل';

  @override
  String get settingsMigrationSectionTitle => 'ترحيل سجل Claude';

  @override
  String get settingsMigrationSectionDescription =>
      'افحص سجل Claude Code الأصلي على هذا الجهاز، وصفِّه اختياريًا حسب مساحة العمل ونافذة النشاط، ثم استورد الجلسات المحددة إلى قوائم مهام Reev المطابقة.';

  @override
  String get settingsMigrationBadgeLocalOnly => 'سجلات Claude المحلية';

  @override
  String get settingsMigrationBadgeManualOnly => 'يدوي فقط';

  @override
  String get settingsMigrationCurrentWorkspace => 'مساحة العمل الحالية';

  @override
  String get settingsMigrationCurrentWorkspaceDescription =>
      'هذا مجرد مرشح اختياري. إذا لم تختر مساحة العمل الحالية فسيشمل الفحص كل سجلات Claude.';

  @override
  String get settingsMigrationWorkspaceEmpty =>
      'لا توجد مساحة عمل نشطة في هذه الصفحة. لا يزال بإمكانك فحص كل السجلات.';

  @override
  String get settingsMigrationSourceDirectory => 'المجلد المصدر';

  @override
  String get settingsMigrationSourceMissing =>
      'تعذّر العثور على أي سجل من Claude Code على هذا الجهاز. يبحث Reev في ~/.claude/projects داخل المجلد الرئيسي.';

  @override
  String get settingsMigrationHostUnreachable =>
      'يحتاج الترحيل إلى المضيف على هذا الجهاز، والتطبيق غير متصل به.';

  @override
  String get settingsMigrationNoticeTitle => 'كيف يعمل الترحيل';

  @override
  String get settingsMigrationNoticeDescription =>
      'ينسخ الترحيل ملفات jsonl الأصلية وينشئ لقطات مهام مصغّرة. وبدون مرشح مساحة العمل يشمل الفحص كل سجلات Claude ويعيد استيراد كل جلسة إلى مساحة عملها المصدر.';

  @override
  String get settingsMigrationUnsupportedTitle => 'الترحيل غير متاح هنا';

  @override
  String get settingsMigrationUnsupportedDesktopOnly =>
      'الترحيل متاح حاليًا على سطح المكتب فقط.';

  @override
  String get settingsMigrationFiltersTitle => 'المرشحات';

  @override
  String get settingsMigrationFiltersDescription =>
      'صفِّ حسب مساحة العمل والنشاط الأخير وحجم النتائج، ثم اجلب الجلسات المرشحة يدويًا.';

  @override
  String get settingsMigrationWorkspaceFilterLabel => 'مرشح مساحة العمل';

  @override
  String get settingsMigrationWorkspaceFilterAll => 'كل مساحات العمل';

  @override
  String get settingsMigrationWorkspaceFilterCurrent =>
      'مساحة العمل الحالية فقط';

  @override
  String get settingsMigrationRangeLabel => 'النشاط الأخير';

  @override
  String get settingsMigrationRange7d => 'آخر 7 أيام';

  @override
  String get settingsMigrationRange30d => 'آخر 30 يومًا';

  @override
  String get settingsMigrationRange90d => 'آخر 90 يومًا';

  @override
  String get settingsMigrationRangeAll => 'كل الأوقات';

  @override
  String get settingsMigrationLimitLabel => 'أقصى عدد للنتائج';

  @override
  String settingsMigrationLimitHint(String max) {
    return 'سيعيد هذا الفحص حتى ⁨$max⁩ جلسات.';
  }

  @override
  String get settingsMigrationScan => 'فحص الجلسات';

  @override
  String get settingsMigrationScanFailedTitle => 'فشل الفحص';

  @override
  String settingsMigrationScanFailedDescription(String error) {
    return 'فشلت قراءة سجل Claude الأصلي: ⁨$error⁩';
  }

  @override
  String get settingsMigrationCandidatesTitle => 'المرشحات';

  @override
  String get settingsMigrationCandidatesDescription =>
      'اختر جلسة أو أكثر للاستيراد. تُكتب كل جلسة مستوردة في قائمة مهام مساحة عملها.';

  @override
  String settingsMigrationSelectedCount(num count) {
    return '$count محددة';
  }

  @override
  String get settingsMigrationSelectAll => 'تحديد الكل';

  @override
  String get settingsMigrationClearSelection => 'مسح';

  @override
  String get settingsMigrationImportSelected => 'استيراد المحدد';

  @override
  String get settingsMigrationImportFailedTitle => 'فشل الاستيراد';

  @override
  String settingsMigrationImportFailedDescription(String error) {
    return 'فشل الترحيل: ⁨$error⁩';
  }

  @override
  String get settingsMigrationResultTitle => 'نتيجة آخر ترحيل';

  @override
  String settingsMigrationResultSummary(
      String failed, String imported, String skipped) {
    return 'استُورد ⁨$imported⁩، وتم تخطي ⁨$skipped⁩، وفشل ⁨$failed⁩.';
  }

  @override
  String get settingsMigrationEmptyTitle => 'لا جلسات مرشحة بعد';

  @override
  String get settingsMigrationEmptyDescription =>
      'عدّل المرشحات ثم انقر «فحص الجلسات» لتحميل النتائج المطابقة.';

  @override
  String get settingsMigrationWorkspacePathLabel => 'مساحة العمل';

  @override
  String settingsMigrationUpdatedAt(String time) {
    return 'آخر نشاط: ⁨$time⁩';
  }

  @override
  String get settingsMigrationSkippedTitle => 'المتخطّيات';

  @override
  String get settingsMigrationFailedTitle => 'الإخفاقات';

  @override
  String get settingsMigrationReasonSessionNotFoundOrWorkspaceMismatch =>
      'لم تُعثر على الجلسة المصدر، أو لم تعد تطابق مرشح مساحة العمل الحالي.';

  @override
  String get settingsUsageTitle => 'إحصاءات الاستخدام';

  @override
  String get settingsUsageTopSessionsTitle => 'الجلسات الأعلى كلفة';

  @override
  String get settingsUsageWhyLowCacheHit =>
      'معدل إصابة منخفض في الذاكرة المؤقتة';

  @override
  String get settingsUsageWhyRetryLoops => 'حلقات إعادة محاولة أو أخطاء';

  @override
  String get settingsUsageWhyLargePrompts => 'مطالبات كبيرة جدًا';

  @override
  String get settingsUsageRetentionNote =>
      'تُحفظ السجلات الخام لمدة 90 يومًا، وتحتفظ الأيام الأقدم بإجمالي الرموز والكلفة فقط.';

  @override
  String get settingsUsageDescription =>
      'راجع النشاط التقريبي واستخدام النماذج المجمَّع من الجلسات المحلية.';

  @override
  String get resourceManagerStorageSummaryTotal =>
      'الإجمالي المستخدم بواسطة Reev';

  @override
  String get resourceManagerStorageScanning => 'جارٍ الحساب…';

  @override
  String resourceManagerStorageLastScanned(String time) {
    return 'آخر حساب ⁨$time⁩';
  }

  @override
  String get resourceManagerStorageIdle => 'لم يُحسب بعد';

  @override
  String get resourceManagerStorageFailed => 'فشل الحساب';

  @override
  String get resourceManagerStorageRescan => 'إعادة الحساب';

  @override
  String get resourceManagerStorageDisk => 'القرص';

  @override
  String resourceManagerStorageDiskUsage(String used) {
    return 'يستخدم Reev ⁨$used⁩';
  }

  @override
  String resourceManagerStorageDiskFree(String free, num total) {
    return '⁨$free⁩ متاحة من $total';
  }

  @override
  String get resourceManagerStorageDiskUnknown => 'سعة القرص غير متاحة';

  @override
  String get resourceManagerStorageRoots => 'مجلدات البيانات';

  @override
  String get resourceManagerStorageEstimate =>
      'الأحجام تقديرية؛ وقد تُحتسب الروابط الصلبة والملفات المستنسخة مرتين.';

  @override
  String get resourceManagerStorageReveal => 'إظهار في مدير الملفات';

  @override
  String get resourceManagerStorageDetailBack => 'رجوع';

  @override
  String get resourceManagerStorageClean => 'تنظيف';

  @override
  String get resourceManagerStorageCleaning => 'جارٍ التنظيف…';

  @override
  String resourceManagerStorageCleanSuccess(num size) {
    return 'تم تحرير $size';
  }

  @override
  String get resourceManagerStorageCleanNothing => 'لا شيء للتنظيف';

  @override
  String get resourceManagerStorageCleanFailed => 'فشل التنظيف';

  @override
  String resourceManagerStorageConfirmTitle(String category) {
    return 'تنظيف «⁨$category⁩»؟';
  }

  @override
  String resourceManagerStorageConfirmSize(num size) {
    return 'سيُحذف نحو $size.';
  }

  @override
  String get resourceManagerStorageCategorySessionStore =>
      'الجلسات وقواعد البيانات';

  @override
  String get resourceManagerStorageCategorySubagentTranscripts =>
      'نصوص الوكلاء الفرعيين';

  @override
  String get resourceManagerStorageCategoryToolOutputs =>
      'مخرجات الأدوات والذاكرات المؤقتة';

  @override
  String get resourceManagerStorageCategoryModelTrajectory =>
      'مسارات استدعاءات النموذج';

  @override
  String get resourceManagerStorageCategoryDevTraces => 'آثار التطوير';

  @override
  String get resourceManagerStorageCategoryLogs => 'السجلات وتقارير الأعطال';

  @override
  String get resourceManagerStorageCategoryBackups => 'النسخ الاحتياطية';

  @override
  String get resourceManagerStorageCategoryExports => 'الصادرات وحزم الملاحظات';

  @override
  String get resourceManagerStorageCategoryRuntimes =>
      'بيئات تشغيل الوكلاء والإضافات';

  @override
  String get resourceManagerStorageCategoryConfig =>
      'الإعدادات وبيانات الاعتماد ومساحة العمل';

  @override
  String get resourceManagerStorageCategoryOther => 'أخرى';

  @override
  String get resourceManagerStorageCategoryDescriptionSessionStore =>
      'فهرس المهام ولقطات الجلسات ونقاط الحفظ؛ وتُنظَّف بحذف المهام أو أرشفتها.';

  @override
  String get resourceManagerStorageCategoryDescriptionSubagentTranscripts =>
      'سجلات المحادثة الكاملة لتشغيلات الوكلاء الفرعيين (transcript.jsonl) وقد تبلغ عشرات الميجابايت لكل منها؛ وتُحفظ الجلسات النشطة خلال آخر 24 ساعة.';

  @override
  String get resourceManagerStorageCategoryDescriptionToolOutputs =>
      'نتائج الأدوات المؤرشفة ومخرجات الأوامر الكاملة وذاكرات الصور المؤقتة والملفات المؤقتة؛ ولا يمكن تنظيفها بعد.';

  @override
  String get resourceManagerStorageCategoryDescriptionModelTrajectory =>
      'سجلات طلبات النموذج واستجاباته الكاملة التي يستخدمها عارض المسار.';

  @override
  String get resourceManagerStorageCategoryDescriptionDevTraces =>
      'التقاطات بروتوكول التطوير ومجلدات التشخيص المتقاعدة.';

  @override
  String get resourceManagerStorageCategoryDescriptionLogs =>
      'سجلات التطبيق والوكيل وتقارير الأعطال؛ وتُحفظ ملفات اليوم.';

  @override
  String get resourceManagerStorageCategoryDescriptionBackups =>
      'نسخ من قاعدة البيانات والإعدادات أُنشئت قبل الترقيات أو عمليات الترحيل.';

  @override
  String get resourceManagerStorageCategoryDescriptionExports =>
      'حزم السجلات المصدّرة ومرفقات الملاحظات.';

  @override
  String get resourceManagerStorageCategoryDescriptionRuntimes =>
      'بيئات تشغيل الوكلاء المضمّنة ومكونات استخدام الحاسوب والإضافات.';

  @override
  String get resourceManagerStorageCategoryDescriptionConfig =>
      'الإعدادات وبيانات الاعتماد والذكريات وملفات مساحة العمل الافتراضية.';

  @override
  String get resourceManagerStorageCategoryDescriptionOther =>
      'ملفات غير مصنفة ونسخ قديمة متبقية بعد تغيير مجلد البيانات.';

  @override
  String get resourceManagerStorageConfirmDescriptionBackups =>
      'تتيح هذه النسخ الاسترداد إذا حدث خطأ في ترقية أو ترحيل؛ ولا يمكن التراجع عن حذفها.';

  @override
  String get settingsBrowserTitle => 'Browser Use';

  @override
  String get settingsBrowserControlTitle => 'تفعيل التحكم بالمتصفح المدمج';

  @override
  String get settingsBrowserControlDescription =>
      'فعّل إضافة Browser Use الرسمية لتتمكن الجلسات الجديدة من الوصول إلى صفحات الويب والتحكم بها في المتصفح المدمج.';

  @override
  String get settingsBrowserControlEnabledToast =>
      'تم تفعيل التحكم بالمتصفح المدمج';

  @override
  String get settingsBrowserControlDisabledToast =>
      'تم إيقاف التحكم بالمتصفح المدمج';

  @override
  String get settingsBrowserSecuritySection => 'الأمان';

  @override
  String get settingsEmbeddedBrowserAllowInsecureCertificates =>
      'تجاهل أخطاء الشهادات';

  @override
  String get settingsEmbeddedBrowserAllowInsecureCertificatesDescription =>
      'عند التفعيل يتوقف المتصفح المدمج عن التحقق من شهادات HTTPS. يؤثر في المتصفح المدمج فقط. أعد التشغيل ليسري.';

  @override
  String get settingsEmbeddedBrowserAllowInsecureCertificatesSavedHint =>
      'حُفظ إعداد الشهادات. أعد تشغيل التطبيق ليسري.';

  @override
  String get settingsBrowserDataSection => 'بيانات المتصفح';

  @override
  String get settingsBrowserDesktopOnly =>
      'لا يمكن إدارة بيانات المتصفح إلا في تطبيق Reev لسطح المكتب.';

  @override
  String get settingsBrowserImportTitle =>
      'استيراد حالة تسجيل الدخول من Chrome';

  @override
  String get settingsBrowserImportDescription =>
      'انقل حالة تسجيل دخولك في Chrome إلى المتصفح المدمج مرة واحدة، ليتمكن الذكاء الاصطناعي من فتح المواقع التي سجّلت دخولك إليها بالفعل والعمل بسلاسة أكبر.';

  @override
  String get settingsBrowserImportAction => 'استيراد بيانات المتصفح';

  @override
  String get settingsBrowserImportNotFound =>
      'لم يُعثر على ملف Chrome قابل للاستيراد. افتح Chrome وتأكد من أن الملف يحتوي على بيانات تصفح.';

  @override
  String get settingsBrowserImportAmbiguous =>
      'عُثر على عدة ملفات Chrome لكن تعذّر تحديد الأحدث استخدامًا. افتح الملف الذي تريد استيراده وحاول مرة أخرى.';

  @override
  String get settingsBrowserImportExecutableNotFound =>
      'لم يُعثر على Chrome. ثبّت Chrome وحاول مرة أخرى.';

  @override
  String get settingsBrowserImportAccessDenied =>
      'أُلغي الاستيراد: لم يُسمح بالوصول إلى Chrome Safe Storage في سلسلة مفاتيح macOS. لم تُستورد أي بيانات Chrome.';

  @override
  String get settingsBrowserImportElevationRequired =>
      'أكّد صلاحية المسؤول قبل استيراد ملفات تعريف الارتباط في Chrome المحمية بتشفير App-Bound.';

  @override
  String get settingsBrowserImportElevationCancelled =>
      'أُلغيت صلاحية مسؤول Windows. لم تُستورد أي ملفات تعريف ارتباط.';

  @override
  String get settingsBrowserImportHelperVerificationFailed =>
      'تعذّر على Reev التحقق من مكوّن الاستيراد الآمن في Windows. أعد تثبيت Reev أو حدّثه قبل استيراد ملفات تعريف الارتباط.';

  @override
  String get settingsBrowserImportAppBoundFailed =>
      'تعذّر على Windows فك قفل ملفات تعريف ارتباط App-Bound في Chrome. لم تُستورد أي ملفات تعريف ارتباط.';

  @override
  String get settingsBrowserImportAdminConfirmTitle =>
      'السماح بصلاحية المسؤول لاستيراد ملفات تعريف الارتباط من Chrome؟';

  @override
  String get settingsBrowserImportAdminConfirmDescription =>
      'يحمي Chrome ملفات تعريف الارتباط بتشفير App-Bound على Windows. لهذا الاستيراد فقط سيطلب Reev صلاحية المسؤول ويشغّل خدمة نظام مؤقتة ويحذفها فور الانتهاء. لا تُقرأ كلمات مرور Chrome ولا تُستورد أبدًا.';

  @override
  String get settingsBrowserImportAdminConsent =>
      'أؤكد صلاحية المسؤول لاستيراد ملفات تعريف الارتباط هذا فقط';

  @override
  String get settingsBrowserImportAdminConfirmAction =>
      'المتابعة وطلب الصلاحية';

  @override
  String get settingsBrowserImportCookieProtected =>
      'ملفات تعريف الارتباط في Chrome محمية بتشفير مرتبط بالتطبيق ولا يمكن استيرادها بأمان. لم تتوفر بيانات LocalStorage للاستيراد.';

  @override
  String get settingsBrowserImportProfileLocked =>
      'ملف Chrome قيد الاستخدام وتعذّر إنشاء لقطة متسقة. أغلق Chrome وحاول مرة أخرى.';

  @override
  String get settingsBrowserImportLocalStorageFailed =>
      'تعذّرت قراءة لقطة LocalStorage في Chrome. أغلق Chrome وحاول مرة أخرى.';

  @override
  String get settingsBrowserImportFailed => 'فشل استيراد بيانات متصفح Chrome.';

  @override
  String settingsBrowserImportSuccess(
      String cookies, String entries, String origins) {
    return 'استُوردت ⁨$cookies⁩ من ملفات تعريف الارتباط و⁨$entries⁩ من مدخلات LocalStorage من ⁨$origins⁩ موقعًا.';
  }

  @override
  String settingsBrowserImportSuccessWithSkipped(
      String cookies, String entries, String origins, String skipped) {
    return 'استُوردت ⁨$cookies⁩ من ملفات تعريف الارتباط و⁨$entries⁩ من مدخلات LocalStorage من ⁨$origins⁩ موقعًا؛ ولم تُستورد ⁨$skipped⁩ من ملفات تعريف الارتباط.';
  }

  @override
  String settingsBrowserImportPartialCookieProtected(
      String cookies, String entries, String origins, String skipped) {
    return 'استُوردت ⁨$cookies⁩ من ملفات تعريف الارتباط و⁨$entries⁩ من مدخلات LocalStorage من ⁨$origins⁩ موقعًا؛ و⁨$skipped⁩ من ملفات تعريف الارتباط كانت محمية من Chrome ولم تُستورد.';
  }

  @override
  String settingsBrowserImportPartialAppBound(String entries, String origins) {
    return 'استُوردت ⁨$entries⁩ من مدخلات LocalStorage من ⁨$origins⁩ موقعًا، لكن لم تُستورد ملفات تعريف ارتباط App-Bound في Windows.';
  }

  @override
  String settingsBrowserImportPartialLocalStorage(String cookies) {
    return 'استُوردت ⁨$cookies⁩ من ملفات تعريف الارتباط، لكن لم تُستورد بعض بيانات LocalStorage. قد يحسّن إغلاق Chrome قبل إعادة المحاولة النتيجة.';
  }

  @override
  String get settingsBrowserClearCacheTitle =>
      'مسح ذاكرة المتصفح المدمج المؤقتة';

  @override
  String get settingsBrowserClearCacheDescription =>
      'مسح ذاكرة HTTP المؤقتة وCache Storage وخدمات العمل (service workers) مع الإبقاء على ملفات تعريف الارتباط وبيانات المواقع المحلية.';

  @override
  String get settingsBrowserClearCacheAction => 'مسح الذاكرة المؤقتة';

  @override
  String get settingsBrowserClearCacheSuccess =>
      'تم مسح الذاكرة المؤقتة للمتصفح المدمج';

  @override
  String get settingsBrowserClearAllTitle => 'مسح كل بيانات المتصفح';

  @override
  String get settingsBrowserClearAllDescription =>
      'حذف ملفات تعريف الارتباط وبيانات المواقع والذاكرة المؤقتة من المتصفح المدمج. لا يمكن التراجع عن ذلك.';

  @override
  String get settingsBrowserClearAllAction => 'مسح الكل';

  @override
  String get settingsBrowserClearAllSuccess =>
      'تم مسح كل بيانات المتصفح المدمج';

  @override
  String get settingsBrowserClearFailed => 'فشل مسح بيانات المتصفح المدمج.';

  @override
  String get settingsBrowserClearAllConfirmTitle =>
      'مسح كل بيانات المتصفح المدمج؟';

  @override
  String get settingsBrowserClearAllConfirmDescription =>
      'يسجّل هذا خروجك من المواقع في المتصفح المدمج ويحذف ملفات تعريف الارتباط وبيانات المواقع والذاكرة المؤقتة. لا يمكن التراجع عن ذلك.';

  @override
  String get settingsBrowserClearAllConfirmAction => 'مسح البيانات';

  @override
  String get settingsLightTheme => 'سمة الشيفرة الفاتحة';

  @override
  String get settingsLightThemeDescription =>
      'سمة التلوين المستخدمة لمحتوى الشيفرة في الواجهة الفاتحة.';

  @override
  String get settingsDarkTheme => 'سمة الشيفرة الداكنة';

  @override
  String get settingsDarkThemeDescription =>
      'سمة التلوين المستخدمة لمحتوى الشيفرة في الواجهة الداكنة.';

  @override
  String get settingsShowLineNumbers => 'إظهار أرقام الأسطر';

  @override
  String get settingsShowLineNumbersDescription =>
      'عرض أرقام الأسطر في الشيفرة وعروض الفروقات.';

  @override
  String get settingsWrapLongLines => 'التفاف الأسطر الطويلة';

  @override
  String get settingsWrapLongLinesDescription =>
      'التفاف أسطر الشيفرة الطويلة تلقائيًا.';

  @override
  String get settingsFontSize => 'حجم خط الشيفرة';

  @override
  String get settingsFontSizeDescription =>
      'اضبط حجم الخط الافتراضي لكتل الشيفرة ومعاينات الملفات وعروض الفروقات.';

  @override
  String get settingsPreviewSectionTitle => 'معاينة الشيفرة';

  @override
  String get settingsPreviewLight => 'معاينة فاتحة';

  @override
  String get settingsPreviewDark => 'معاينة داكنة';

  @override
  String get settingsPreviewDescription =>
      'عاين سمتي الشيفرة الفاتحة والداكنة معًا. تُعلَّم السمة المستخدمة في الواجهة الحالية بأنها نشطة.';

  @override
  String get settingsPreviewBadgeActive => 'نشطة';

  @override
  String get settingsPreviewBadgeLight => 'فاتحة';

  @override
  String get settingsPreviewBadgeDark => 'داكنة';

  @override
  String get settingsModelProviderTitle => 'إعدادات النموذج';

  @override
  String get settingsMcpTitle => 'خوادم MCP';

  @override
  String get settingsMcpDescription =>
      'أدر إعدادات خوادم MCP التي يستخدمها وكيل Reev.';

  @override
  String get settingsMcpCreateOpen => 'إضافة خادم MCP';

  @override
  String get settingsMcpImportOpen => 'استيراد خوادم MCP من وكلاء خارجيين';

  @override
  String get settingsMcpImportAction => 'استيراد';

  @override
  String get settingsMcpEmptyTitle => 'لا خوادم MCP بعد';

  @override
  String get settingsMcpEmptyDescription =>
      'أضف خادم MCP لمنح الوكيل إمكانات إضافية.';

  @override
  String get settingsMcpSearchPlaceholder => 'ابحث في خوادم MCP…';

  @override
  String get settingsMcpGroupLocal => 'خوادم MCP المُعدّة';

  @override
  String get settingsMcpGroupPlugin => 'خوادم MCP للإضافات';

  @override
  String get settingsRemoteSyncOpen => 'مزامنة';

  @override
  String get settingsRemoteSyncPreflighting =>
      'جارٍ فحص صلاحية الكتابة البعيدة...';

  @override
  String settingsRemoteSyncPreflightTimeout(num seconds) {
    return 'انتهت مهلة فحص الكتابة البعيدة بعد $seconds ث. تحقق من الاتصال البعيد وحاول مرة أخرى.';
  }

  @override
  String settingsRemoteSyncPreflightFailed(String error, String path) {
    return 'الهدف البعيد غير قابل للكتابة: ⁨$path⁩. ⁨$error⁩';
  }

  @override
  String get settingsMcpRemoteSyncOpen => 'مزامنة MCP';

  @override
  String get settingsMcpRemoteSyncTitle => 'مزامنة خوادم MCP إلى الهدف البعيد';

  @override
  String get settingsMcpRemoteSyncWarningTitle => 'توفر بيانات MCP والبيئة';

  @override
  String get settingsMcpRemoteSyncWarningDescription =>
      'تنسخ المزامنة إعدادات خوادم MCP المحلية للمستخدم إلى المضيف البعيد. تُنسخ عناوين MCP عبر HTTP، وتُعاد كتابة مسارات MCP لنظام الملفات لتناسب مساحة العمل البعيدة المحددة، لكن لا يمكن ضمان كل البيانات التابعة وإمكانات بيئة النظام. إذا تعذّر تشغيل خادم MCP بسبب البيئة البعيدة أو الأذونات أو اعتماديات ناقصة، فثبّته أو أضف الاعتماديات على الخادم البعيد.';

  @override
  String settingsMcpRemoteSyncTarget(String target) {
    return 'الهدف: ⁨$target⁩';
  }

  @override
  String get settingsMcpRemoteSyncLoading => 'جارٍ تحميل خوادم MCP المحلية...';

  @override
  String get settingsMcpRemoteSyncEmpty =>
      'لم يُعثر على خوادم MCP محلية للمستخدم.';

  @override
  String get settingsMcpRemoteSyncFilteredEmpty =>
      'كل خوادم MCP المحلية للمستخدم موجودة بالفعل على المضيف البعيد.';

  @override
  String get settingsMcpRemoteSyncShowExisting =>
      'عرض خوادم MCP البعيدة الموجودة';

  @override
  String get settingsMcpRemoteSyncSelectAll => 'تحديد الكل';

  @override
  String get settingsMcpRemoteSyncStart => 'مزامنة المحدد';

  @override
  String get settingsMcpRemoteSyncSyncing => 'جارٍ مزامنة خوادم MCP...';

  @override
  String get settingsMcpRemoteSyncExisting => 'موجود بالفعل على الجهاز البعيد';

  @override
  String get settingsMcpRemoteSyncSynced => 'تمت المزامنة';

  @override
  String get settingsMcpRemoteSyncSkipped => 'تم التخطي';

  @override
  String get settingsMcpRemoteSyncFailed => 'فشل';

  @override
  String get settingsMcpRemoteSyncResultEmpty =>
      'لم تُعد المزامنة أي نتائج لـ MCP.';

  @override
  String settingsMcpRemoteSyncSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsMcpRemoteSyncNoSelection =>
      'اختر خادم MCP ناقصًا واحدًا على الأقل.';

  @override
  String settingsPluginsRemoteContext(String target) {
    return 'مساحة العمل البعيدة الحالية: ⁨$target⁩';
  }

  @override
  String get settingsPluginsRemoteSyncOpen => 'مزامنة الإضافات';

  @override
  String get settingsPluginsRemoteSyncTitle =>
      'مزامنة الإضافات إلى الهدف البعيد';

  @override
  String get settingsPluginsRemoteSyncWarningTitle => 'تذكير بالتنفيذ عن بُعد';

  @override
  String get settingsPluginsRemoteSyncWarningDescription =>
      'يمكن للإضافات المزامَنة تحميل أو تشغيل المهارات والأوامر والخطافات وخوادم MCP في البيئة البعيدة. وتُعاد تثبيت إضافات المتجر على الهدف البعيد وتتطلب وصولًا بعيدًا إلى مصدر متجرها.';

  @override
  String settingsPluginsRemoteSyncTarget(String target) {
    return 'الهدف: ⁨$target⁩';
  }

  @override
  String get settingsPluginsRemoteSyncLoading =>
      'جارٍ تحميل الإضافات المحلية...';

  @override
  String get settingsPluginsRemoteSyncEmpty =>
      'لا توجد إضافات محلية متاحة للمزامنة البعيدة.';

  @override
  String get settingsPluginsRemoteSyncFilteredEmpty =>
      'كل الإضافات المحلية موجودة بالفعل على المضيف البعيد.';

  @override
  String get settingsPluginsRemoteSyncShowExisting =>
      'عرض الإضافات البعيدة الموجودة';

  @override
  String get settingsPluginsRemoteSyncSelectAll => 'تحديد الكل';

  @override
  String get settingsPluginsRemoteSyncStart => 'مزامنة المحدد';

  @override
  String get settingsPluginsRemoteSyncSyncing => 'جارٍ مزامنة الإضافات...';

  @override
  String get settingsPluginsRemoteSyncQueued => 'في الطابور';

  @override
  String get settingsPluginsRemoteSyncExisting =>
      'موجود بالفعل على الجهاز البعيد';

  @override
  String get settingsPluginsRemoteSyncSynced => 'تمت المزامنة';

  @override
  String get settingsPluginsRemoteSyncSkipped => 'تم التخطي';

  @override
  String get settingsPluginsRemoteSyncFailed => 'فشل';

  @override
  String get settingsPluginsRemoteSyncStopped => 'متوقف';

  @override
  String get settingsPluginsRemoteSyncStop => 'إيقاف المزامنة';

  @override
  String get settingsPluginsRemoteSyncLogTooltip => 'سجل المزامنة';

  @override
  String settingsPluginsRemoteSyncOptionsSummary(
      String manual, String syncable) {
    return 'الخيارات: ستُجرَّب مزامنة ⁨$syncable⁩؛ ويتطلب ⁨$manual⁩ إعدادًا يدويًا على الجهاز البعيد';
  }

  @override
  String get settingsPluginsRemoteSyncResultEmpty =>
      'لم تُعد المزامنة أي نتائج للإضافات.';

  @override
  String settingsPluginsRemoteSyncSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsPluginsRemoteSyncNoSelection =>
      'اختر إضافة ناقصة واحدة على الأقل.';

  @override
  String settingsMcpRemoteContext(String target) {
    return 'مساحة العمل البعيدة الحالية: ⁨$target⁩';
  }

  @override
  String get settingsMcpPluginActive => 'مدمج';

  @override
  String get settingsMcpPluginActiveDescription =>
      'يوفّر خادم MCP هذا إضافة مفعّلة وتديره تلك الإضافة.';

  @override
  String get settingsMcpPluginConnecting => 'جارٍ الاتصال';

  @override
  String get settingsMcpPluginConnectingDescription =>
      'يتصل خادم MCP لهذه الإضافة ببيئة التشغيل.';

  @override
  String get settingsMcpPluginConnected => 'متصل';

  @override
  String get settingsMcpPluginConnectedDescription =>
      'خادم MCP لهذه الإضافة متصل ومتاح.';

  @override
  String get settingsMcpPluginDisconnected => 'غير متصل';

  @override
  String get settingsMcpPluginDisconnectedDescription =>
      'خادم MCP لهذه الإضافة محمّل لكنه غير متصل حاليًا.';

  @override
  String get settingsMcpHostActive => 'مدمج في المضيف';

  @override
  String settingsMcpHostActiveDescription(String pluginName) {
    return 'يوفّر Reev خادم MCP هذا لإضافة ⁨$pluginName⁩. تُدار هويته التشغيلية بواسطة المضيف.';
  }

  @override
  String get settingsMcpPluginDisabled => 'الإضافة معطّلة';

  @override
  String get settingsMcpPluginDisabledDescription =>
      'خادم MCP هذا مدمج في إضافة. فعّل الإضافة لتحميله.';

  @override
  String get settingsMcpPluginUnavailable => 'غير محمّل';

  @override
  String get settingsMcpPluginUnavailableDescription =>
      'تعلن هذه الإضافة عن خادم MCP لكنه غير محمّل حاليًا. راجع تشخيصات الإضافة.';

  @override
  String get settingsMcpPluginAuthorizationRequired => 'التفويض مطلوب';

  @override
  String get settingsMcpPluginAuthorizationRequiredDescription =>
      'افتح التفويض لإكمال ربط خادم MCP لهذه الإضافة.';

  @override
  String get settingsMcpOauthOpenAuthorization => 'فتح التفويض';

  @override
  String get settingsMcpStatusOnlyUnsupported =>
      'لا يستطيع وكيل Reev هذا تحديث حالة OAuth. رقِّ Reev أو أعد تشغيله ثم أعد فتح إعدادات MCP لإجراء تحديث كامل.';

  @override
  String settingsMcpRefreshFailed(String error) {
    return 'فشل تحديث حالة MCP: ⁨$error⁩';
  }

  @override
  String get settingsMcpStatusConnectedReason => 'متصل ومتاح.';

  @override
  String get settingsMcpStatusConnectingReason =>
      'جارٍ الاتصال ببيئة تشغيل MCP.';

  @override
  String get settingsMcpStatusErrorReason => 'فشل اتصال خادم MCP.';

  @override
  String get settingsMcpStatusDisconnectedReason => 'خادم MCP غير متصل.';

  @override
  String get settingsMcpStatusUnknownReason => 'حالة خادم MCP غير متاحة.';

  @override
  String get settingsMcpFailureConfigInvalid =>
      'إعداد MCP غير صالح. تحقق من إعدادات الخادم.';

  @override
  String get settingsMcpFailureRuntimeUnavailable =>
      'بيئة تشغيل MCP غير متاحة. تحقق من الإضافة والاعتماديات المحلية.';

  @override
  String get settingsMcpFailureProcessStartFailed => 'فشل بدء عملية MCP.';

  @override
  String get settingsMcpFailureNetworkUnreachable =>
      'تعذّر الاتصال بخادم MCP. تحقق من الشبكة والوكيل وعنوان الخادم.';

  @override
  String get settingsMcpFailureConnectionTimeout =>
      'انتهت مهلة الاتصال بخادم MCP. حاول لاحقًا.';

  @override
  String get settingsMcpFailureProtocolNegotiationFailed =>
      'فشل التفاوض على بروتوكول MCP. قد يكون إصدار الخادم غير متوافق. جرّب تعديل هذا الخادم وتبديل إصدار البروتوكول إلى التوافق القديم.';

  @override
  String get settingsMcpFailureToolListFailed =>
      'تم الاتصال بخادم MCP لكن فشل جلب قائمة أدواته.';

  @override
  String get settingsMcpFailureUnexpectedDisconnect =>
      'أُغلق اتصال MCP بشكل غير متوقع.';

  @override
  String get settingsMcpFailureOauthAuthorizationFailed =>
      'لم يكتمل تفويض MCP أو انتهت مهلته. فوّض مرة أخرى.';

  @override
  String get settingsMcpFailureOfficialOriginUntrusted =>
      'لم يجتز عنوان خادم MCP الفحص الأمني. حُجب الاتصال.';

  @override
  String get settingsMcpFailureNotAuthenticated =>
      'لم تسجّل الدخول. سجّل الدخول إلى Reev لاستخدام خادم MCP هذا.';

  @override
  String get settingsMcpFailureCodingPlanRequired =>
      'لا يوجد Coding Plan لهذا الحساب. اشترِ Coding Plan أو اضبطه لاستخدام خادم MCP هذا.';

  @override
  String get settingsMcpFailureServerNotFound =>
      'لم يُعثر على خادم MCP. تحقق من إعداد الإضافة أو الخادم.';

  @override
  String get settingsMcpFailureServerUnavailable =>
      'خدمة MCP غير متاحة مؤقتًا. حاول لاحقًا.';

  @override
  String get settingsMcpFailureRateLimited =>
      'طلبات MCP كثيرة جدًا. حاول لاحقًا.';

  @override
  String get settingsMcpFailureServerInternalError =>
      'واجهت خدمة MCP خطأً داخليًا. حاول لاحقًا.';

  @override
  String get settingsMcpFailureProtocolError =>
      'فشل طلب بروتوكول MCP. قد يكون العميل والخادم غير متوافقين.';

  @override
  String get settingsMcpFailureStatusUnavailable =>
      'تعذّر جلب حالة MCP. حدّث أو أعد تشغيل الوكيل.';

  @override
  String get settingsMcpFailureConnectionFailed =>
      'فشل الاتصال بخادم MCP. حاول لاحقًا.';

  @override
  String get settingsMcpFailureTechnicalDetails => 'التفاصيل';

  @override
  String settingsMcpDeleteConfirmTitle(String name) {
    return 'حذف خادم MCP «⁨$name⁩»؟';
  }

  @override
  String get settingsMcpDeleteConfirmDescription =>
      'لا يمكن التراجع عن هذا الإجراء. ستُزال إعدادات الخادم من الملف.';

  @override
  String get settingsMcpDeleteConfirmAction => 'حذف الخادم';

  @override
  String get settingsMcpFormBackToList => 'رجوع';

  @override
  String get settingsMcpFormCreateTitle => 'خادم MCP جديد';

  @override
  String get settingsMcpFormEditTitle => 'تعديل خادم MCP';

  @override
  String get settingsMcpFormCreateDescription =>
      'املأ إعدادات MCP الجديدة ثم احفظ للعودة إلى القائمة.';

  @override
  String get settingsMcpFormEditDescription =>
      'عدّل إعدادات MCP الحالية ثم احفظ للعودة إلى القائمة.';

  @override
  String get settingsMcpFormJsonParseError => 'فشل تحليل JSON';

  @override
  String get settingsMcpFormEnvOptional => 'متغيرات البيئة (اختياري)';

  @override
  String get settingsMcpFormHeadersOptional => 'الترويسات (اختياري)';

  @override
  String get settingsMcpFormModeForm => 'نموذج';

  @override
  String get settingsMcpFormFullConfig => 'الإعداد الكامل';

  @override
  String get settingsMcpFormPasteHintPrefix => 'يمكنك لصق';

  @override
  String get settingsMcpFormPasteHintMiddle => 'أو';

  @override
  String get settingsMcpFormPasteHintSuffix => '.';

  @override
  String get settingsMcpFormName => 'الاسم';

  @override
  String get settingsMcpFormType => 'النوع';

  @override
  String get settingsMcpFormTimeoutMs => 'المهلة (مللي ثانية)';

  @override
  String get settingsMcpFormProtocolVersion => 'إصدار البروتوكول';

  @override
  String get settingsMcpFormProtocolVersionAuto => 'تلقائي (موصى به)';

  @override
  String get settingsMcpFormProtocolVersionLegacy => 'التوافق القديم';

  @override
  String get settingsMcpFormProtocolVersionModern => 'v2';

  @override
  String get settingsMcpFormTypeStdio => 'stdio (أمر محلي)';

  @override
  String get settingsMcpFormTypeSse => 'SSE (أحداث يرسلها الخادم)';

  @override
  String get settingsMcpFormCommand => 'الأمر';

  @override
  String get settingsMcpFormArgs => 'المعاملات (مفصولة بمسافات)';

  @override
  String get settingsMcpFormAdd => 'إضافة';

  @override
  String get settingsMcpServersImportOpen =>
      'استيراد خوادم MCP من وكلاء خارجيين';

  @override
  String get settingsMcpServersImportTitle => 'استيراد خوادم MCP لوكيل خارجي';

  @override
  String get settingsMcpServersImportScanning =>
      'جارٍ فحص خوادم MCP القابلة للاستيراد...';

  @override
  String get settingsMcpServersImportEmpty =>
      'لم يُعثر على خوادم MCP قابلة للاستيراد. تحقق من ملفات إعداد MCP للوكيل الخارجي وأعد الفحص.';

  @override
  String get settingsMcpServersImportScopeLabel => 'النطاق';

  @override
  String get settingsMcpServersImportScopeGlobal => 'عام';

  @override
  String get settingsMcpServersImportScopeProject => 'المشروع';

  @override
  String get settingsMcpServersImportScopeEmpty =>
      'لا خوادم MCP في هذا النطاق.';

  @override
  String get settingsMcpServersImportSelectAll => 'تحديد الكل';

  @override
  String get settingsMcpServersImportClearAll => 'مسح الكل';

  @override
  String settingsMcpServersImportSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsMcpServersImportExpandSource => 'عرض خوادم MCP';

  @override
  String get settingsMcpServersImportCollapseSource => 'إخفاء خوادم MCP';

  @override
  String get settingsMcpServersImportSelectSource =>
      'تحديد كل خوادم MCP من هذا المصدر';

  @override
  String get settingsMcpServersImportDeselectSource =>
      'إلغاء تحديد كل خوادم MCP من هذا المصدر';

  @override
  String get settingsMcpServersImportSkipReasonSameNameExists => 'الخادم موجود';

  @override
  String get settingsMcpServersImportStart => 'استيراد خوادم MCP المحددة';

  @override
  String get settingsMcpServersImportTargetLabel => 'وجهة الاستيراد';

  @override
  String get settingsMcpServersImportTargetGlobal => 'الاستيراد إلى العام';

  @override
  String get settingsMcpServersImportTargetProject => 'الاستيراد إلى المشروع';

  @override
  String get settingsMcpServersImportImporting =>
      'جارٍ استيراد خوادم MCP إلى Reev';

  @override
  String get settingsMcpServersImportImported => 'تم الاستيراد';

  @override
  String get settingsMcpServersImportSkipped => 'تم التخطي';

  @override
  String get settingsMcpServersImportFailed => 'فشل';

  @override
  String get settingsMcpServersImportResultList => 'نتائج خوادم MCP';

  @override
  String get settingsMcpServersImportResultEmpty =>
      'لم تُعد العملية أي نتائج لخوادم MCP.';

  @override
  String get settingsMcpServersImportFinish => 'تم';

  @override
  String get settingsScopeLabel => 'النطاق';

  @override
  String get settingsScopeUser => 'المستخدم';

  @override
  String get settingsScopeWorkspace => 'مساحة العمل';

  @override
  String get settingsScopeDefault => 'الافتراضي';

  @override
  String get settingsPluginsScopeInheritedUser => 'يرث افتراضي المستخدم';

  @override
  String get settingsPluginsScopeUserDefault => 'افتراضي المستخدم';

  @override
  String get settingsPluginsScopeWorkspaceOverride => 'تجاوز مساحة العمل';

  @override
  String get settingsPluginsScopeRestoreUserDefault =>
      'استعادة افتراضي المستخدم';

  @override
  String settingsPluginsScopeRestored(String plugin) {
    return 'أُعيدت ⁨$plugin⁩ إلى افتراضي المستخدم';
  }

  @override
  String get settingsPluginsScopeWorkspaceHint =>
      'التغييرات هنا تؤثر في مساحة العمل هذه فقط وتتجاوز افتراضي المستخدم.';

  @override
  String settingsPluginsToggleEnable(String plugin) {
    return 'تفعيل ⁨$plugin⁩';
  }

  @override
  String settingsPluginsToggleDisable(String plugin) {
    return 'تعطيل ⁨$plugin⁩';
  }

  @override
  String settingsPluginsTogglePending(String plugin) {
    return 'جارٍ تحديث ⁨$plugin⁩...';
  }

  @override
  String settingsPluginsToggleEnabled(String plugin) {
    return 'تم تفعيل ⁨$plugin⁩';
  }

  @override
  String settingsPluginsToggleDisabled(String plugin) {
    return 'تم تعطيل ⁨$plugin⁩';
  }

  @override
  String settingsPluginsToggleWorkspaceEnabled(String plugin) {
    return 'تم تفعيل ⁨$plugin⁩ في مساحة العمل هذه (تجاوز افتراضي المستخدم)';
  }

  @override
  String settingsPluginsToggleWorkspaceDisabled(String plugin) {
    return 'تم تعطيل ⁨$plugin⁩ في مساحة العمل هذه (تجاوز افتراضي المستخدم)';
  }

  @override
  String settingsPluginsToggleFailed(String plugin) {
    return 'تعذّر تحديث ⁨$plugin⁩. حاول مرة أخرى.';
  }

  @override
  String get settingsModelProviderDescription =>
      'أدر مزوّدي النماذج المخصصين. بعد إعدادهم يمكن اختيارهم أثناء المحادثة.';

  @override
  String get settingsModelProviderAdd => 'إضافة مزوّد';

  @override
  String get settingsModelProviderCreateCustomProvider => 'إنشاء مزوّد مخصص';

  @override
  String get settingsModelProviderTemplateCreateFailed =>
      'فشل إنشاء المزوّد: إعداد المزوّد الشخصي غير صالح';

  @override
  String get settingsModelProviderTemplateCreateRetry => 'إعادة المحاولة';

  @override
  String get settingsModelProviderEdit => 'تعديل';

  @override
  String get settingsModelProviderEditModel => 'تعديل إعدادات النموذج';

  @override
  String get settingsModelProviderEditModelDescription =>
      'عدّل نافذة السياق لهذا النموذج.';

  @override
  String get settingsModelProviderDelete => 'حذف';

  @override
  String get settingsModelProviderSave => 'حفظ';

  @override
  String settingsModelProviderProviderSaveSuccess(String provider) {
    return 'تم حفظ ⁨$provider⁩';
  }

  @override
  String settingsModelProviderProviderSaving(String provider) {
    return 'جارٍ حفظ ⁨$provider⁩';
  }

  @override
  String settingsModelProviderProviderSaveFailure(
      String error, String provider) {
    return 'فشل حفظ ⁨$provider: $error⁩';
  }

  @override
  String settingsModelProviderModelSaving(String model, String provider) {
    return 'جارٍ حفظ ⁨$provider / $model⁩';
  }

  @override
  String settingsModelProviderModelSaveSuccess(String model, String provider) {
    return 'تم حفظ ⁨$provider / $model⁩';
  }

  @override
  String settingsModelProviderModelDeleting(String model, String provider) {
    return 'جارٍ حذف ⁨$provider / $model⁩';
  }

  @override
  String settingsModelProviderModelDeleteSuccess(
      String model, String provider) {
    return 'تم حذف ⁨$provider / $model⁩';
  }

  @override
  String settingsModelProviderModelDeleteFailure(
      String error, String model, String provider) {
    return 'فشل حذف ⁨$provider / $model: $error⁩';
  }

  @override
  String settingsModelProviderModelSaveFailure(
      String error, String model, String provider) {
    return 'فشل حفظ ⁨$provider / $model: $error⁩';
  }

  @override
  String get settingsModelProviderCancel => 'إلغاء';

  @override
  String get settingsModelProviderName => 'الاسم';

  @override
  String get settingsModelProviderNamePlaceholder => 'مثل Z.ai GLM';

  @override
  String get settingsModelProviderAddProviderTitle => 'إضافة مزوّد نماذج';

  @override
  String get settingsModelProviderAddProviderDescription =>
      'اضبط نقطة نهاية API مخصصة ونموذجًا مبدئيًا.';

  @override
  String get settingsModelProviderAddFromCatalog => 'فهرس المزوّدين';

  @override
  String get settingsModelProviderAddPureCustom => 'نقطة نهاية مخصصة';

  @override
  String get settingsModelProviderCatalogProviderSelect => 'اختيار المزوّد';

  @override
  String get settingsModelProviderCatalogProviderSearch => 'البحث في المزوّدين';

  @override
  String get settingsModelProviderCatalogProviderEmpty =>
      'لم يُعثر على مزوّدين';

  @override
  String get settingsModelProviderAddProviderAction => 'إضافة مزوّد';

  @override
  String get settingsModelProviderEmptyState =>
      'لا مزوّدين بعد. استخدم «إضافة مزوّد» لربط أحدهم.';

  @override
  String get settingsModelProviderTemplatePickerTitle => 'إضافة مزوّد';

  @override
  String get settingsModelProviderTemplateGroupZhipu => 'Zhipu';

  @override
  String get settingsModelProviderTemplateGroupOther => 'أخرى';

  @override
  String get settingsModelProviderTemplatePickerBack =>
      'العودة إلى تفاصيل المزوّد';

  @override
  String get settingsModelProviderAddProviderModelReminder =>
      'أضف نموذجًا واحدًا على الأقل قبل إضافة المزوّد.';

  @override
  String get settingsModelProviderBaseUrl => 'عنوان URL الأساسي';

  @override
  String get settingsModelProviderBaseUrlPlaceholder =>
      'https://api.example.com/v1';

  @override
  String settingsModelProviderReadOnlyField(String field) {
    return '⁨$field⁩ (للقراءة فقط)';
  }

  @override
  String settingsModelProviderEndpointPath(String format) {
    return 'مسار نقطة النهاية: ⁨$format⁩';
  }

  @override
  String get settingsModelProviderApiFormat => 'صيغة API';

  @override
  String get settingsModelProviderApiFormatChatCompletions =>
      'Chat completions (/v1/chat/completions)';

  @override
  String get settingsModelProviderApiFormatResponses =>
      'Responses (/responses)';

  @override
  String get settingsModelProviderApiFormatAnthropicMessages =>
      'Anthropic messages (/anthropic/v1/messages)';

  @override
  String get settingsModelProviderApiFormatShortChatCompletions => 'Chat';

  @override
  String get settingsModelProviderApiFormatShortResponses => 'Responses';

  @override
  String get settingsModelProviderApiFormatShortAnthropicMessages =>
      'Anthropic';

  @override
  String get settingsModelProviderApiFormatTitleChatCompletions =>
      'Chat completions';

  @override
  String get settingsModelProviderApiFormatTitleResponses => 'Responses';

  @override
  String get settingsModelProviderApiFormatTitleAnthropicMessages =>
      'Anthropic messages';

  @override
  String get settingsModelProviderApiFormatTitleGoogleLiveApi =>
      'Google Live API';

  @override
  String get settingsModelProviderAudioTranscription => 'تحويل الصوت إلى نص';

  @override
  String get settingsModelProviderAudioTranscriptionHint =>
      'نسخ المدخلات الصوتية إلى نص. متوقف افتراضيًا. يُستخدم فقط مع مزودي Google Live API.';

  @override
  String get settingsModelProviderAnthropicEndpoint => 'نقطة نهاية Anthropic';

  @override
  String get settingsModelProviderAnthropicEndpointPlaceholder =>
      'مثل https://api.anthropic.com';

  @override
  String get settingsModelProviderOpenaiEndpoint => 'نقطة نهاية OpenAI';

  @override
  String get settingsModelProviderOpenaiEndpointPlaceholder =>
      'مثل https://api.openai.com/v1';

  @override
  String get settingsModelProviderGeminiEndpoint => 'نقطة نهاية Gemini';

  @override
  String get settingsModelProviderGeminiEndpointPlaceholder =>
      'مثل https://generativelanguage.googleapis.com';

  @override
  String get settingsModelProviderEndpointNoMatch =>
      'لا توجد نقطة نهاية مطابقة';

  @override
  String get settingsModelProviderDiscover => 'اكتشاف النماذج';

  @override
  String get settingsModelProviderDiscoveryTitle => 'اكتشاف نماذج المزوّد';

  @override
  String get settingsModelProviderDiscoveryDescription =>
      'حمّل معرّفات النماذج التي يعرضها هذا المزوّد، واختر ما تريد استخدامه ثم أضفه.';

  @override
  String get settingsModelProviderDiscoverySearch => 'البحث في النماذج';

  @override
  String get settingsModelProviderDiscoveryEmpty =>
      'اضغط «اكتشاف النماذج» لتحميل قائمة المزوّد.';

  @override
  String get settingsModelProviderDiscoveryAdd => 'إضافة المحدد';

  @override
  String get settingsModelProviderDiscoveryInputLabel => 'المدخلات';

  @override
  String get settingsModelProviderDiscoveryOutputLabel => 'المخرجات';

  @override
  String get settingsModelProviderDiscoveryContextLabel => 'السياق';

  @override
  String get settingsModelProviderDiscoveryUnknown => 'غير معروف';

  @override
  String get settingsModelProviderDiscoveryContextUnset => 'غير مُبلَّغ عنه';

  @override
  String get settingsModelProviderDiscoveryTest => 'اختبار';

  @override
  String get settingsModelProviderDiscoveryTesting => 'جارٍ الاختبار';

  @override
  String get settingsModelProviderDiscoveryPassed => 'نجح';

  @override
  String get settingsModelProviderDiscoveryFailed => 'فشل';

  @override
  String get settingsModelProviderApiKey => 'مفتاح API';

  @override
  String get settingsModelProviderApiKeyPlaceholder => 'أدخل مفتاح API';

  @override
  String get settingsModelProviderApiKeyDisabledHint =>
      'اضبط مفتاح API لتفعيل هذا المزوّد.';

  @override
  String get settingsModelProviderGetApiKey => 'الحصول على مفتاح API';

  @override
  String get settingsModelProviderViewUsage => 'عرض الاستخدام';

  @override
  String get settingsModelProviderUseSubscription => 'استخدام الاشتراك';

  @override
  String get settingsModelProviderOr => 'أو';

  @override
  String get settingsModelProviderConnectionMode => 'وضع الاتصال';

  @override
  String get settingsModelProviderConnectionModeOauth => 'OAuth';

  @override
  String get settingsModelProviderConnectionModeCodingPlan => 'الخطة الفردية';

  @override
  String get settingsModelProviderConnectionModeStartPlan => 'Start Plan';

  @override
  String settingsModelProviderConnectionModeStartPlanCount(num count) {
    return 'Start Plan × $count';
  }

  @override
  String get settingsModelProviderConnectionModeSwitchToStartPlanPrefix =>
      'التبديل إلى';

  @override
  String get settingsModelProviderConnectionModeTeamPlan => 'خطة الفريق';

  @override
  String get settingsModelProviderConnectionModeApiKeyBadge => 'API';

  @override
  String get settingsModelProviderConnectionModeUsageBasedApi =>
      'API بحسب الاستخدام';

  @override
  String get settingsModelProviderConnectionModeCodingPlanBadge => 'فردي';

  @override
  String get settingsModelProviderConnectionModeStartPlanBadge => 'مجاني';

  @override
  String get settingsModelProviderConnectionModeTeamPlanBadge => 'فريق';

  @override
  String get settingsModelProviderConnectionModeLoadFailed =>
      'فشل تحميل إعدادات الاتصال';

  @override
  String get settingsModelProviderConnectionModeNoAvailablePlan =>
      'لا توجد خطة متاحة';

  @override
  String get settingsModelProviderStartPlanLogin => 'تسجيل الدخول';

  @override
  String get settingsModelProviderStartPlanStatusLoginRequired =>
      'سجّل الدخول لعرض Start Plan واستخدامها';

  @override
  String get settingsModelProviderStartPlanStatusExpired =>
      'انتهت صلاحية Start Plan';

  @override
  String get settingsModelProviderStartPlanStatusNoPlan =>
      'لا توجد Start Plan متاحة';

  @override
  String get settingsModelProviderStartPlanStatusLoginExpired =>
      'انتهت صلاحية تسجيل دخولك. سجّل الدخول مرة أخرى.';

  @override
  String settingsModelProviderStartPlanTitle(String provider) {
    return '⁨$provider⁩ - Coding Plan';
  }

  @override
  String get settingsModelProviderStartPlanMetaToday => 'اليوم';

  @override
  String get settingsModelProviderStartPlanMetaTomorrow => 'غدًا';

  @override
  String get settingsModelProviderStartPlanQuotaSectionTitle =>
      'الخطة التجريبية';

  @override
  String get settingsModelProviderStartPlanEligibleNewUser => 'مستخدم جديد';

  @override
  String get settingsModelProviderStartPlanPreviewUnitTokens => 'رمز';

  @override
  String settingsModelProviderStartPlanPreviewPeriodDaily(String unit) {
    return '⁨$unit⁩ يوميًا';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementSummaryDaily(
      String details) {
    return 'حصة يومية · ⁨$details⁩';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementSummaryGeneric(
      String details) {
    return 'حصة · ⁨$details⁩';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementGroupSingle(
      String model, String quota) {
    return '⁨$model⁩ ⁨$quota⁩';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementGroupEach(
      String models, String quota) {
    return '⁨$models⁩ ⁨$quota⁩ لكل منها';
  }

  @override
  String get settingsModelProviderStartPlanBalanceTitle => 'رصيد اليوم';

  @override
  String settingsModelProviderStartPlanBalanceRemaining(String value) {
    return 'المتبقي ⁨$value⁩ رمز';
  }

  @override
  String settingsModelProviderStartPlanBalanceUsed(String value) {
    return 'المستخدم ⁨$value⁩';
  }

  @override
  String get settingsModelProviderStartPlanHighlightTrialLabel =>
      'فترة التجربة';

  @override
  String get settingsModelProviderStartPlanHighlightTrialValue =>
      '5 أيام تقويمية';

  @override
  String get settingsModelProviderStartPlanHighlightTrialDescription =>
      'يبدأ احتساب الوقت بعد تسجيل الدخول إلى Reev 3.x.';

  @override
  String get settingsModelProviderStartPlanHighlightQuotaLabel =>
      'الحصة اليومية';

  @override
  String get settingsModelProviderStartPlanHighlightQuotaValue =>
      '3 ملايين رمز يوميًا';

  @override
  String get settingsModelProviderStartPlanHighlightQuotaDescription =>
      'تتشارك نماذج GLM الرائدة في المنصة حصة تجريبية يومية قدرها 3 ملايين رمز.';

  @override
  String get settingsModelProviderStartPlanHighlightMeteringLabel => 'القياس';

  @override
  String get settingsModelProviderStartPlanHighlightMeteringValue =>
      'بعد استخدام نماذج المنصة';

  @override
  String get settingsModelProviderStartPlanHighlightMeteringDescription =>
      'لا يُحتسب إلا بعد استخدام نماذج GLM الرائدة في المنصة.';

  @override
  String get settingsModelProviderStartPlanCompatibility =>
      'يدعم BYOK وBYOA. يتولى Reev صيانة العنوان الأساسي وصيغة API ومفتاح API تلقائيًا.';

  @override
  String settingsModelProviderCodingPlanTitle(String provider) {
    return '⁨$provider⁩ - Coding Plan';
  }

  @override
  String get settingsModelProviderCodingPlanWebviewTitle => 'ترقية الخطة';

  @override
  String get settingsModelProviderCodingPlanWebviewAuthInjectFailed =>
      'تعذّر تسجيل دخولك إلى صفحة الخطة. أعد المحاولة.';

  @override
  String get settingsModelProviderCodingPlanWebviewRetry => 'إعادة المحاولة';

  @override
  String get settingsModelProviderCodingPlanWebviewLoadFailed =>
      'فشل تحميل صفحة الخطة.';

  @override
  String get settingsModelProviderCodingPlanWebviewOpenWebsite =>
      'الشراء من الموقع الرسمي';

  @override
  String get settingsModelProviderCodingPlanStatusLoginRequired =>
      'لم تسجّل الدخول';

  @override
  String get settingsModelProviderCodingPlanStatusDisconnected => 'غير متصل';

  @override
  String get settingsModelProviderCodingPlanStatusChecking => 'جارٍ الفحص';

  @override
  String get settingsModelProviderCodingPlanStatusNotPurchased =>
      'غير مشترك؛ يُفعَّل بعد الاشتراك';

  @override
  String get settingsModelProviderCodingPlanStatusPurchased => 'مشترك';

  @override
  String get settingsModelProviderCodingPlanStatusUnavailable => 'فشل الجلب';

  @override
  String get settingsModelProviderRemoteOAuthNotReady =>
      'لا يمكن بدء تسجيل الدخول عبر OAuth مباشرة على مصدر بعيد. اضبط مفتاح API أو زامن الحساب المسجَّل من المصدر المحلي.';

  @override
  String get settingsModelProviderCodingPlanStatusTeamExpired =>
      'انتهت صلاحية خطة الفريق. تواصل مع مسؤول فريقك.';

  @override
  String get settingsModelProviderCodingPlanStatusTeamUnavailable =>
      'لم تُعيَّن خطة فريق. تواصل مع مسؤول فريقك.';

  @override
  String get settingsModelProviderCodingPlanStatusUnsupported =>
      'غير مدعوم بعد';

  @override
  String get settingsModelProviderCodingPlanBigmodelUnregisteredHint =>
      'حساب BigModel هذا غير مسجَّل بعد. سجّل أولًا.';

  @override
  String get settingsModelProviderCodingPlanBigmodelRegisterAction => 'تسجيل';

  @override
  String get settingsModelProviderCodingPlanDescriptionDisconnected =>
      'اتصل لعرض استحقاقات Coding Plan.';

  @override
  String get settingsModelProviderCodingPlanDescriptionChecking =>
      'جارٍ فحص استحقاق Coding Plan بمفتاح API الحالي للمزوّد.';

  @override
  String get settingsModelProviderCodingPlanDescriptionNotPurchased =>
      'لم يُعثر على Coding Plan فعّالة لمفتاح API أو الحساب الحالي.';

  @override
  String get settingsModelProviderCodingPlanDescriptionPurchased =>
      'Coding Plan فعّالة ويمكن لهذا المزوّد استخدامها.';

  @override
  String get settingsModelProviderCodingPlanDescriptionCredentialFailed =>
      'فشل جلب خطتك. سجّل الدخول مرة أخرى وأعد المحاولة.';

  @override
  String get settingsModelProviderCodingPlanDescriptionUnavailable =>
      'تعذّر التحقق من استحقاق Coding Plan. اتصل مرة أخرى وأعد المحاولة.';

  @override
  String get settingsModelProviderCodingPlanDescriptionUnsupported =>
      'لا يدعم هذا المزوّد فحص حالة Coding Plan بعد.';

  @override
  String settingsModelProviderCodingPlanLogin(String provider) {
    return 'تسجيل الدخول إلى ⁨$provider⁩';
  }

  @override
  String settingsModelProviderCodingPlanConnect(String provider) {
    return 'الاتصال بـ ⁨$provider⁩';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseLoginRequiredShort =>
      'سجّل الدخول للشراء';

  @override
  String get settingsModelProviderCodingPlanPurchaseConnectRequiredShort =>
      'اتصل للشراء';

  @override
  String get settingsModelProviderCodingPlanDisconnect => 'فك الارتباط';

  @override
  String get settingsModelProviderCodingPlanSubscribe => 'اشتراك';

  @override
  String get settingsModelProviderCodingPlanUpgrade => 'ترقية';

  @override
  String get settingsModelProviderCodingPlanRenew => 'تجديد';

  @override
  String get settingsModelProviderCodingPlanCurrentPlan => 'الحالية';

  @override
  String get settingsModelProviderCodingPlanPurchased => 'تم الشراء';

  @override
  String get settingsModelProviderCodingPlanStartPlanExpiredBadge => 'منتهية';

  @override
  String get settingsModelProviderCodingPlanStartPlanExpiredAction => 'انتهت';

  @override
  String get settingsModelProviderCodingPlanCancelUpgrade => 'رجوع';

  @override
  String get settingsModelProviderCodingPlanPurchaseTitle =>
      'ترقية Coding Plan';

  @override
  String get settingsModelProviderCodingPlanPurchasePricingTitle => 'الأسعار';

  @override
  String get settingsModelProviderCodingPlanPurchasePricingDescription =>
      'اعثر على الخطة المثالية لك وابدأ رحلتك في البرمجة بالذكاء الاصطناعي.';

  @override
  String get settingsModelProviderCodingPlanPurchaseMoreInfo =>
      'مزيد من المعلومات';

  @override
  String get settingsModelProviderCodingPlanPurchaseBillingCycleTitle =>
      'اختر دورة الفوترة';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentConfirmTitle =>
      'تأكيد الدفع';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentTitle => 'الدفع';

  @override
  String get settingsModelProviderCodingPlanPurchasePersonal => 'الأفراد';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeam => 'الفرق';

  @override
  String get settingsModelProviderCodingPlanPurchaseIndividualsSectionTitle =>
      'للأفراد';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamsSectionTitle =>
      'للفرق';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerStartPlanTitle =>
      'Start Plan';

  @override
  String
      get settingsModelProviderCodingPlanPurchaseBannerStartPlanDescription =>
          'جرّب مجانًا حصة نماذج GLM الرائدة في المنصة.';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerPersonalTitle =>
      'للأفراد';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerPersonalDescription =>
      'لمطوّري الأفراد مع حصة Coding Plan مخصصة.';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTemporarilySoldOut =>
      'نفدت مؤقتًا';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTeamTitle => 'للفرق';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTeamDescription =>
      'للتعاون بين الفرق مع المقاعد والفوترة المركزية.';

  @override
  String
      get settingsModelProviderCodingPlanPurchaseBannerTeamStandardDescription =>
          'للفرق الصغيرة التي تحتاج حصة مشتركة وإدارة مقاعد.';

  @override
  String
      get settingsModelProviderCodingPlanPurchaseBannerTeamAdvancedDescription =>
          'لفرق الهندسة عالية الإنتاجية التي تحتاج حصة أكبر ومقاعد مرنة.';

  @override
  String get settingsModelProviderCodingPlanPurchaseChoosePlan => 'اختر خطة';

  @override
  String get settingsModelProviderCodingPlanPurchaseChoosePlanDescription =>
      'قارن سعة الخطط أولًا. تُؤكَّد دورة الفوترة والدفع النهائي لاحقًا.';

  @override
  String get settingsModelProviderCodingPlanPurchaseSelectPlan => 'اختيار';

  @override
  String get settingsModelProviderCodingPlanPurchaseSelect => 'اختيار';

  @override
  String get settingsModelProviderCodingPlanPurchaseSelected => 'تم الاختيار';

  @override
  String settingsModelProviderCodingPlanPurchaseFromPrice(String price) {
    return '⁨$price+⁩';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseFromPriceSuffix => '';

  @override
  String get settingsModelProviderCodingPlanPurchasePreviewLoading =>
      'جارٍ حساب مبلغ الدفع';

  @override
  String get settingsModelProviderCodingPlanPurchasePreviewLoadingDescription =>
      'يرجى الانتظار. يستخدم التأكيد والدفع تفاصيل الدفع نفسها.';

  @override
  String
      get settingsModelProviderCodingPlanPurchasePreviewUnavailableDescription =>
          'مبلغ الدفع غير متاح. ارجع واختر دورة الفوترة مرة أخرى.';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamTitle => 'خطط الفرق';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamDescription =>
      'المقاعد والحصة المشتركة والفوترة المركزية قادمة لاحقًا.';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamCardDescription =>
      'حصة مشتركة وإدارة مقاعد وفوترة مركزية.';

  @override
  String get settingsModelProviderCodingPlanPurchaseComingSoon => 'قريبًا';

  @override
  String settingsModelProviderCodingPlanPurchaseChooseBillingCycle(
      String plan) {
    return 'اختر دورة الفوترة لـ ⁨$plan⁩';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseBillingCycleDescription =>
      'تُحدَّث الأسعار والخصومات قبل الدفع. يُؤكَّد المبلغ النهائي في خطوة الدفع.';

  @override
  String get settingsModelProviderCodingPlanPurchaseContinueToPayment =>
      'المتابعة إلى الدفع';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryPlan => 'الخطة';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryBillingCycle =>
      'دورة الفوترة';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryDueToday =>
      'المستحق اليوم';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryStatus => 'الحالة';

  @override
  String get settingsModelProviderCodingPlanPurchaseServicePeriod =>
      'مدة الخدمة';

  @override
  String settingsModelProviderCodingPlanPurchaseDurationValue(
      num duration, String unit) {
    return '$duration ⁨$unit⁩';
  }

  @override
  String settingsModelProviderCodingPlanPurchaseAutoRenewPeriod(String period) {
    return 'يتجدد تلقائيًا كل ⁨$period⁩';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseRenewalPolicyTitle =>
      'سياسة التجديد';

  @override
  String settingsModelProviderCodingPlanPurchaseRenewalPolicyCharge(
      String price, String unit) {
    return 'يتجدد اشتراكك تلقائيًا بسعر ⁨$price⁩⁨$unit⁩ ما لم يُلغَ.';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseRenewalPolicyPreview =>
      'تُؤكَّد الخصومات والأرصدة النهائية ومبلغ الدفع في معاينة الدفع التالية.';

  @override
  String get settingsModelProviderCodingPlanPurchaseRenewalPolicyCancel =>
      'يمكنك إيقاف التجديد التلقائي من إدارة الخطة قبل التجديد التالي.';

  @override
  String get settingsModelProviderCodingPlanPurchaseTermsAccepted =>
      'أفهم سياسة التجديد وشروط الاشتراك وأوافق عليها.';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentPreparing =>
      'جارٍ تجهيز الدفع';

  @override
  String get settingsModelProviderCodingPlanPurchaseSecurityChecking =>
      'بانتظار التحقق الأمني';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentPolling =>
      'بانتظار تأكيد الدفع';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentStarted =>
      'أكمل الدفع في صفحة الدفع هذه';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentStartedDescription =>
      'أبقِ هذه اللوحة مفتوحة حتى تنهي قناة الدفع العملية. يمكنك الرجوع إلى صفحة تأكيد الدفع قبل نجاح الدفع.';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentInProgress =>
      'الدفع قيد التنفيذ';

  @override
  String get settingsModelProviderCodingPlanPurchaseSuccessTitle =>
      'تم الدفع بنجاح';

  @override
  String get settingsModelProviderCodingPlanPurchaseSuccessDescription =>
      'تم دفع Coding Plan بنجاح. ستتحدث حالة المزوّد بعد إغلاق هذه اللوحة.';

  @override
  String get settingsModelProviderCodingPlanPurchaseSuccessRefreshingDescription =>
      'تم الدفع بنجاح. نحدّث حالة الخطة؛ يمكنك إغلاق هذه اللوحة وستستمر صفحة المزوّد في التحديث.';

  @override
  String get settingsModelProviderCodingPlanPurchaseStatusSyncing =>
      'جارٍ المزامنة';

  @override
  String get settingsModelProviderCodingPlanPurchaseStatusActive => 'فعّالة';

  @override
  String get settingsModelProviderCodingPlanPurchaseRefreshNow => 'تحديث الآن';

  @override
  String get settingsModelProviderCodingPlanPurchaseDone => 'تم';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamMemberNoticeTitle =>
      'عيّن أعضاء لخطة فريقك';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamMemberNoticeDescription =>
      'أضف نفسك أو أعضاء آخرين في صفحة إدارة خطة فريق BigModel. بعد التعيين ستتوفر حصة الفريق في Reev.';

  @override
  String get settingsModelProviderCodingPlanPurchaseManageTeamPlan =>
      'إدارة خطة الفريق';

  @override
  String get settingsModelProviderCodingPlanManage => 'إدارة';

  @override
  String get settingsModelProviderPlanCardCodingPlan => 'Coding Plan';

  @override
  String get settingsModelProviderPlanCardStartPlan => 'Start Plan';

  @override
  String get settingsModelProviderPlanCardUsageFiveHour => 'استخدام 5 ساعات';

  @override
  String get settingsModelProviderPlanCardUsageWeek => 'استخدام أسبوع';

  @override
  String get settingsModelProviderPlanCardUsageTotalTokens => 'إجمالي الرموز';

  @override
  String get settingsModelProviderCodingPlanRecheck => 'إعادة الفحص';

  @override
  String get settingsModelProviderCodingPlanCheckingPlans => 'جارٍ الفحص...';

  @override
  String get settingsModelProviderCodingPlanSwitchAccount => 'تبديل الحساب';

  @override
  String get settingsModelProviderCodingPlanUseApiKeyProvider =>
      'استخدام مفتاح API';

  @override
  String settingsModelProviderCodingPlanNextResetAt(String date) {
    return 'تُعاد ضبط الحصة ⁨$date⁩';
  }

  @override
  String settingsModelProviderCodingPlanRenewsAt(String date) {
    return 'تتجدد ⁨$date⁩';
  }

  @override
  String settingsModelProviderCodingPlanExpiresAt(String date) {
    return 'تنتهي ⁨$date⁩';
  }

  @override
  String settingsModelProviderStartPlanPendingUntil(String date) {
    return 'معلّقة ⁨$date⁩';
  }

  @override
  String get settingsModelProviderStartPlanRefreshEntitlement =>
      'تحديث الصلاحية';

  @override
  String settingsModelProviderStartPlanExpiresAt(String date) {
    return 'تنتهي ⁨$date⁩';
  }

  @override
  String get settingsModelProviderCodingPlanOpenApiKeyProvider =>
      'فتح BigModel - مفتاح API';

  @override
  String get settingsModelProviderCodingPlanPlansTitle => 'Coding Plan';

  @override
  String get settingsModelProviderCodingPlanBillingDiscountInfoOpen =>
      'عرض تفاصيل حملة الحصة 150%';

  @override
  String get settingsModelProviderCodingPlanAudiencePersonal => 'الأفراد';

  @override
  String get settingsModelProviderCodingPlanAudienceEnterprise => 'المؤسسات';

  @override
  String get settingsModelProviderCodingPlanPeriodMonthly => 'شهريًا';

  @override
  String get settingsModelProviderCodingPlanPeriodQuarterly => 'ربع سنوي';

  @override
  String get settingsModelProviderCodingPlanPeriodYearly => 'سنويًا';

  @override
  String get settingsModelProviderCodingPlanUnitUsdMonth => '/شهر';

  @override
  String get settingsModelProviderCodingPlanUnitUsdQuarter => '/ربع سنة';

  @override
  String get settingsModelProviderCodingPlanUnitUsdYear => '/سنة';

  @override
  String get settingsModelProviderCodingPlanUnitCnyMonth => '/شهر';

  @override
  String get settingsModelProviderCodingPlanUnitCnyQuarter => '/ربع سنة';

  @override
  String get settingsModelProviderCodingPlanUnitCnyYear => '/سنة';

  @override
  String settingsModelProviderCodingPlanMonthlyEquivalent(String price) {
    return 'يعادل ⁨$price⁩/شهر';
  }

  @override
  String get settingsModelProviderCodingPlanMonthlyFlexibleBilling =>
      'فوترة شهرية مرنة';

  @override
  String get settingsModelProviderCodingPlanProviderFormDescription =>
      'تُدار هذه الإعدادات بواسطة Coding Plan. استخدم مدخل مفتاح API للمفاتيح اليدوية.';

  @override
  String get settingsModelProviderCodingPlanRetry => 'إعادة المحاولة';

  @override
  String get settingsModelProviderCodingPlanViewPrices => 'عرض الأسعار';

  @override
  String get settingsModelProviderCodingPlanProductsLoading =>
      'جارٍ تحميل Coding Plan';

  @override
  String settingsModelProviderCodingPlanProductsLoadingDescription(
      String provider) {
    return 'جارٍ جلب أحدث الخطط والأسعار من ⁨$provider⁩.';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseAuthStateError =>
      'فشلت قراءة حالة تسجيل دخولك. أعد المحاولة.';

  @override
  String get settingsModelProviderCodingPlanPurchaseAuthStateRetry =>
      'إعادة محاولة حالة تسجيل الدخول';

  @override
  String get settingsModelProviderCodingPlanProductsError =>
      'تعذّر تحميل الخطط';

  @override
  String get settingsModelProviderCodingPlanProductsReconnectTitle =>
      'اتصل لعرض الخطط';

  @override
  String get settingsModelProviderCodingPlanReconnectToViewPlans =>
      'إعادة الاتصال';

  @override
  String settingsModelProviderCodingPlanProductsLoginRequired(String provider) {
    return 'أعد ربط حسابك في ⁨$provider⁩ لتحديث الأسعار ومنتجات Coding Plan المتاحة.';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseLoginRequired =>
      'أعد ربط حسابك وحاول مرة أخرى.';

  @override
  String get settingsModelProviderCodingPlanProductsEmpty =>
      'لا توجد خطط متاحة';

  @override
  String settingsModelProviderCodingPlanProductsEmptyDescription(
      String provider) {
    return 'لم يُعد ⁨$provider⁩ أي منتجات Coding Plan قابلة للشراء لهذا الحساب.';
  }

  @override
  String get settingsModelProviderCodingPlanDynamicUnsupportedTitle =>
      'الخطط الديناميكية غير متاحة';

  @override
  String get settingsModelProviderCodingPlanDynamicUnsupportedDescription =>
      'الاشتراك داخل التطبيق مرتبط حاليًا بـ Z.ai / BigModel Coding Plan فقط.';

  @override
  String get settingsModelProviderCodingPlanPriceUnavailable =>
      'السعر غير متاح';

  @override
  String get settingsModelProviderCodingPlanSystemBusy =>
      'النظام مشغول. حاول لاحقًا.';

  @override
  String get settingsModelProviderCodingPlanSubscriptionBusy =>
      'الاشتراك مشغول';

  @override
  String get settingsModelProviderCodingPlanSubscriptionBusyButton =>
      'النظام مشغول';

  @override
  String get settingsModelProviderCodingPlanPendingOrder =>
      'يوجد طلب غير مكتمل. أكمله أو ألغِه قبل بدء عملية شراء أخرى.';

  @override
  String get settingsModelProviderCodingPlanPaymentTimeout =>
      'الدفع لا يزال معلّقًا. أعد فحص حالة Coding Plan بعد انتهاء صفحة الدفع.';

  @override
  String get settingsModelProviderCodingPlanZaiOverseasPaymentRequired =>
      'يجب دفع خطط Z.ai الخارجية عبر PayPal أو صفحة الدفع الرسمية لـ Z.ai، لا عبر تدفق توقيع Alipay.';

  @override
  String get settingsModelProviderCodingPlanPaypalSetupRequired =>
      'فوّض PayPal قبل متابعة الدفع.';

  @override
  String get settingsModelProviderCodingPlanPaypalApproveUrlMissing =>
      'لم يُعد PayPal رابط موافقة. حاول لاحقًا.';

  @override
  String get settingsModelProviderCodingPlanPaypalUnsupported =>
      'PayPal غير مدعوم لهذا الحساب أو هذه المنطقة.';

  @override
  String get settingsModelProviderCodingPlanPaypalCancelled =>
      'أُلغي تفويض PayPal. اختر PayPal مرة أخرى لإعادة المحاولة.';

  @override
  String get settingsModelProviderCodingPlanPaypalSubscribeFailed =>
      'تعذّر إنشاء اشتراك PayPal. تأكد من اكتمال تفويض PayPal ثم حاول مرة أخرى أو ادفع بالبطاقة.';

  @override
  String get settingsModelProviderCodingPlanSecurityVerificationRequired =>
      'أكمل التحقق الأمني قبل متابعة الشراء.';

  @override
  String get settingsModelProviderCodingPlanSecurityVerificationCancelled =>
      'أُلغي التحقق الأمني.';

  @override
  String get settingsModelProviderCodingPlanSecurityVerificationFailed =>
      'فشل التحقق الأمني. حاول مرة أخرى بعد قليل.';

  @override
  String get settingsModelProviderCodingPlanStartLoginEnable => 'اتصل للتفعيل';

  @override
  String get settingsModelProviderCodingPlanStartLoginTrial => 'ربط Z.ai';

  @override
  String get settingsModelProviderCodingPlanStartEnabled => 'مفعّلة';

  @override
  String get settingsModelProviderCodingPlanStartFreeBadge => 'مجانية';

  @override
  String get settingsModelProviderCodingPlanStartFreeEquityTitle =>
      'خطة البداية المجانية';

  @override
  String get settingsModelProviderCodingPlanStartFreeEquityDetails =>
      'تتوفر إمكانات البرمجة الأساسية بعد تسجيل الدخول.';

  @override
  String settingsModelProviderCodingPlanPaymentDialogTitle(String product) {
    return 'خطة التجديد التلقائي ⁨$product⁩';
  }

  @override
  String get settingsModelProviderCodingPlanPaymentDialogClose =>
      'إغلاق نافذة الدفع';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogOriginalAmount =>
      'سعر الخطة';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogDiscountActivity =>
      'الخصم';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogCurrentPlanCredit =>
      'القيمة المتبقية من الخطة الحالية';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogPayAmount =>
      'المبلغ المستحق';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogDeductions =>
      'الخصومات';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAlipayScan =>
      'امسح الرمز بـ Alipay للدفع';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogPolling =>
      'بانتظار تأكيد الدفع';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrAlt =>
      'رمز QR للدفع';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrLoading =>
      'جارٍ إنشاء رمز QR';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrError =>
      'تعذّر إنشاء رمز QR. حاول مرة أخرى.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrExpired =>
      'انتهت صلاحية رمز QR';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogRefreshQr =>
      'تحديث رمز QR';

  @override
  String settingsModelProviderCodingPlanPaymentDialogTipAutoRenew(
      String price) {
    return 'سيتجدد الاشتراك تلقائيًا بسعر ⁨$price⁩/شهر.';
  }

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipDeduction =>
      'أولوية الخصم: الأرصدة الترويجية أولًا، ثم الرصيد، ثم Alipay.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipPeriodic =>
      'تتجدد الخطة شهريًا حتى تلغيها وفق شروط الخدمة.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipCancel =>
      'يمكنك إيقاف التجديد التلقائي قبل موعد التجديد بـ 3 أيام على الأقل من نظرة عامة على الخطة.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipCancelPrefix =>
      'يمكنك إيقاف التجديد التلقائي قبل موعد التجديد بـ 3 أيام على الأقل من ';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogPlanOverviewLink =>
      'نظرة عامة على الخطة';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipCancelSuffix => '.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogRuleTitle =>
      'سياسة استخدام الحساب';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogRuleDescription =>
      'استخدم الحساب المشترك فيه ضمن نطاقات المنتجات المسموح بها رسميًا فقط. لا تُعره ولا تنقله ولا تمنحه لأطراف ثالثة، ولا تستخدمه في سلوك غير سليم أو مخالف للقواعد. إذا رُصدت مخالفات فقد تقيّد المنصة الحساب أو تحظره دون استرداد.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreement =>
      'الدفع يعني موافقتك على شروط الخدمة والتجديد التلقائي للاشتراك. المنتجات الافتراضية غير قابلة للاسترداد بعد الدفع.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePurchaseMethod =>
      'طريقة الخدمة';

  @override
  String
      get settingsModelProviderCodingPlanEnterprisePurchaseMethodTooltipTitle =>
          'تفاصيل طريقة الخدمة';

  @override
  String get settingsModelProviderCodingPlanEnterprisePurchaseMethodTooltipDescription =>
      '1. الشراء الشهري لمرة واحدة يدعم 1 أو 3 أو 6 أو 12 شهرًا فقط. وتحصل مدة 12 شهرًا على خصم 10%.\n2. الاشتراك المستمر: يخصم التجديد التلقائي بهذا الترتيب: رصيد الهدايا > الرصيد > Alipay.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTierLite => 'Lite';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTierPro => 'Pro';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTierMax => 'Max';

  @override
  String get settingsModelProviderCodingPlanEnterpriseConfigTitle =>
      'إعداد خطة الفريق';

  @override
  String get settingsModelProviderCodingPlanEnterprisePackageType =>
      'نوع الخطة';

  @override
  String get settingsModelProviderCodingPlanEnterprisePackageSeats =>
      'مقاعد الخطة';

  @override
  String get settingsModelProviderCodingPlanEnterpriseAutoRenewAuthorization =>
      'تفوّضنا بتفعيل التجديد التلقائي لك';

  @override
  String settingsModelProviderCodingPlanEnterpriseSeatMonthlyPrice(
      String price) {
    return '⁨$price⁩ / مقعد / شهر';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseRefresh => 'تحديث';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSingleSeatPrice =>
      'سعر المقعد الواحد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSingleSeatFrom =>
      'تسعير المقعد الواحد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitPrice =>
      'سعر المقعد الواحد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeats => 'المقاعد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeatInputUnit => 'مقاعد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeatsUnit => 'مقاعد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDuration => 'المدة';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationUnitMonth =>
      'شهر';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationUnitQuarter =>
      'ربع';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationUnitYear => 'سنة';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationInputUnitMonth =>
      'أشهر';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationInputUnitYear =>
      'سنوات';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationDiscountOption =>
      'خصم 10%';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCalculating =>
      'جارٍ الحساب';

  @override
  String
      get settingsModelProviderCodingPlanEnterpriseProductsLoadingDescription =>
          'جارٍ تحميل أسعار خطة الفريق من BigModel.';

  @override
  String
      get settingsModelProviderCodingPlanEnterpriseProductsEmptyDescription =>
          'لا توجد منتجات خطط فرق متاحة حاليًا.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseProductsError =>
      'تعذّر تحميل خطط الفرق';

  @override
  String get settingsModelProviderCodingPlanEnterpriseChoosePurchaseMethod =>
      'طريقة الخدمة';

  @override
  String get settingsModelProviderCodingPlanEnterprisePurchaseMethodDescription =>
      'تفوّضنا بتفعيل التجديد التلقائي لك. اختر طريقة الخدمة والمقاعد ومدة الشراء لمرة واحدة قبل تأكيد الدفع.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseContinuousDescription =>
      'يتجدد تلقائيًا لفترة الفوترة المحددة.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseOneTimeDescription =>
      'شراء لمرة واحدة للمدة المحددة.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitMonthly =>
      '/ مقعد / شهر';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitQuarterly =>
      '/ مقعد / ربع سنة';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitYearly =>
      '/ مقعد / سنة';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBenefitSeats =>
      'وصول الفريق بحسب المقاعد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBenefitBilling =>
      'فوترة ودفع مركزيان';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBenefitQuota =>
      'حصة برمجة للفريق';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBalanceTitle =>
      'الخصم من الرصيد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUseGiftBalance =>
      'استخدام رصيد الهدايا';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUseCashBalance =>
      'استخدام الرصيد';

  @override
  String settingsModelProviderCodingPlanEnterpriseCurrentGiftBalance(
      num amount) {
    return 'رصيد الهدايا الحالي $amount';
  }

  @override
  String settingsModelProviderCodingPlanEnterpriseCurrentCashBalance(
      num amount) {
    return 'رصيد الحساب الحالي $amount';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseRecharge => 'شحن';

  @override
  String get settingsModelProviderCodingPlanEnterpriseGiftBalance =>
      'رصيد الهدايا';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCashBalance =>
      'الرصيد النقدي';

  @override
  String settingsModelProviderCodingPlanEnterpriseBalanceAvailable(num amount) {
    return 'المتاح $amount';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseGiftBalanceDeduction =>
      'الخصم من رصيد الهدايا';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCashBalanceDeduction =>
      'الخصم من الرصيد النقدي';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCalculateDescription =>
      'سيتحدث مبلغ الدفع بعد جاهزية تقدير الطلب.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentNotesTitle =>
      'ملاحظات الدفع';

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentNotesDescription =>
      'تقدّر BigModel خصومات الرصيد والهدايا. يجب أن تُبقي الاشتراكات المستمرة على الحد الأدنى المطلوب من مبلغ الدفع عبر طرف ثالث.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseAmountDetails =>
      'تفاصيل المبلغ';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeatQuantity => 'المقاعد';

  @override
  String get settingsModelProviderCodingPlanEnterpriseOrderOriginalAmount =>
      'المبلغ الأصلي للطلب';

  @override
  String settingsModelProviderCodingPlanEnterpriseOrderDiscount(
      String discount) {
    return 'خصم ⁨$discount⁩';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseTeamAgreementPrefix =>
      'أوافق على ';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTeamAgreementLink =>
      'اتفاقية شراء خطة الفريق';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCancel => 'إلغاء';

  @override
  String get settingsModelProviderCodingPlanEnterpriseConfirmPay =>
      'تأكيد والدفع';

  @override
  String settingsModelProviderCodingPlanEnterpriseConfirmTitle(String product) {
    return 'شراء خطة المؤسسات ⁨$product⁩';
  }

  @override
  String settingsModelProviderCodingPlanEnterprisePaymentDialogTitle(
      String product) {
    return 'دفع خطة المؤسسات ⁨$product⁩';
  }

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentDialogTipTotal =>
      'مبلغ رمز QR هو الإجمالي المحسوب للمقاعد ومدة الشراء.';

  @override
  String
      get settingsModelProviderCodingPlanEnterprisePaymentDialogTipDeduction =>
          'تتبع خصومات الرصيد والهدايا التقدير المؤكد في صفحة تأكيد الدفع.';

  @override
  String
      get settingsModelProviderCodingPlanEnterprisePaymentDialogTipComplete =>
          'بعد نجاح الدفع تتحدث أسعار المؤسسات واستحقاق Coding Plan تلقائيًا.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderTitle =>
      'لديك طلب غير مدفوع';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderDescription =>
      'هل تريد المتابعة به؟ يمكنك إلغاء هذا الطلب واختيار خطة جديدة، أو متابعة دفع الطلب الأصلي.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderCancel =>
      'إلغاء الطلب';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderContinue =>
      'متابعة الدفع';

  @override
  String
      get settingsModelProviderCodingPlanEnterprisePendingOrderProductMissing =>
          'لم يُعثر على خطة هذا الطلب غير المدفوع. حدّث الخطط وحاول مرة أخرى.';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentTitle(String product) {
    return 'الدفع الخارجي لـ ⁨$product⁩';
  }

  @override
  String settingsModelProviderCodingPlanOverseasPaymentDescription(
      String price) {
    return 'المبلغ المستحق: ⁨$price⁩. اختر PayPal أو تابع في صفحة الدفع الرسمية لـ Z.ai.';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypal => 'PayPal';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypalDescription =>
      'افتح تفويض PayPal ثم عد إلى هنا للمتابعة.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypalAuthorize =>
      'المتابعة إلى PayPal';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypalContinue =>
      'فوّضت PayPal، تابع الدفع';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentSelectPaymentMethod =>
          'طريقة الدفع';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardPayment =>
      'بطاقة ائتمان / خصم';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentSavedCards =>
      'البطاقات المحفوظة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRefreshCards =>
      'تحديث البطاقات';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentDeleteCard =>
      'حذف البطاقة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardsLoading =>
      'جارٍ تحميل البطاقات المحفوظة...';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentNoSavedCards =>
      'لا بطاقات محفوظة بعد.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAddCard =>
      'إضافة بطاقة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentChangeCard =>
      'تغيير البطاقة';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentCardExpires(
      String month, String year) {
    return 'تنتهي ⁨$month/$year⁩';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardInformation =>
      'معلومات البطاقة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentNameOnCard =>
      'الاسم على البطاقة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentBillingAddress =>
      'عنوان الفوترة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCountry => 'البلد';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCountryRequired =>
      'اختر بلد الفوترة أو منطقتها.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAddressLine1 =>
      'سطر العنوان 1';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCity => 'المدينة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPostalCode =>
      'الرمز البريدي';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPayWithCard =>
      'الدفع بالبطاقة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentSaveCard =>
      'حفظ البطاقة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentConfirm => 'تأكيد';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAmountOriginalAmount =>
          'السعر الأصلي';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAmountDiscountActivity =>
          'الخصم';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAmountCurrentPlanCredit =>
          'رصيد الخطة الحالية';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAmountPayAmount =>
      'المبلغ المستحق';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAmountDeductions =>
      'الخصومات';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAddCardBeforeConfirm =>
          'أضف بطاقة قبل التأكيد.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentStripeNotReady =>
      'لا يزال Stripe قيد التحميل. حاول مرة أخرى بعد قليل.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardElementMissing =>
      'حقل البطاقة غير جاهز. حدّث وحاول مرة أخرى.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentStripe3dsFailed =>
      'فشل التحقق عبر Stripe 3DS.';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentStripePaymentMethodFailed =>
          'فشلت طريقة الدفع عبر Stripe.';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentStripePublishableKeyMissing =>
          'إدخال بطاقة Stripe غير مهيأ في هذا الإصدار.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentClose =>
      'ربما لاحقًا';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalPolicyTitle =>
      'سياسة التجديد';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyTitle =>
      'سياسة استخدام الحساب';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPeriodMonth => 'شهر';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPeriodQuarter =>
      'ربع سنة';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPeriodYear => 'سنة';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRecurringPeriodMonth =>
          'شهريًا';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRecurringPeriodQuarter =>
          'ربع سنوي';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRecurringPeriodYear =>
          'سنويًا';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentRenewalCharge(
      String period, String price) {
    return 'سيُخصم ⁨$price⁩ تلقائيًا كل ⁨$period⁩.';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalChargeFallback =>
      'ستتبع التجديدات المستقبلية دورة اشتراكك المحددة. يخضع مبلغ التجديد الفعلي لفاتورة التجديد.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalDeduction =>
      'تُخصم المدفوعات أولًا من أرصدة المكافآت، ثم من رصيد حسابك، وأخيرًا عبر بطاقة الائتمان.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalMinimum =>
      'يرجى ملاحظة أن حدًا أدنى صغيرًا ينطبق عند الخصم من بطاقة الائتمان. إذا كان المبلغ المتبقي أقل، فسنقرّب الخصم إلى الأعلى لبلوغ هذا الحد.';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentRenewalRecurring(
      String period) {
    return 'ستستمر رسوم ⁨$period⁩ بشكل متكرر حتى تلغيها وفق شروط الخدمة لدينا.';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalCancelPrefix =>
      'يمكنك إيقاف التجديد التلقائي قبل موعد التجديد بيوم واحد على الأقل في ';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentSubscriptionSettingLink =>
          'إعدادات الاشتراك';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRenewalCancelSuffix =>
          '.';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyPrefix =>
          'استخدام GLM Coding Plan مقصور بدقة على المشترك ضمن ';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentSupportedProductsLink =>
          'المنتجات المدعومة رسميًا';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyAfterSupportedProducts =>
      '. يُحظر تمامًا أي مشاركة أو إعادة بيع أو نقل أو وصول لأطراف ثالثة. وقد يؤدي أي استخدام غير سليم أو غير مصرح به أو مخالف للسياسة إلى تقييد الحساب أو تعليقه فورًا دون استرداد. يرجى الالتزام بـ ';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentTermsLink =>
      'الشروط';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyBetween =>
          ' و';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPolicyLink =>
      'السياسة';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAccountPolicySuffix =>
          '.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAuthorizationPrefix =>
      'توافق على أن Z.ai ستخصم من بطاقتك المبلغ أعلاه الآن وبشكل متكرر وفق خطة اشتراكك حتى تلغيه وفق ';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAuthorizationTermsLink =>
          'الشروط';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAuthorizationSuffix =>
          '.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreementPrefix =>
      'الدفع يعني موافقتك على ';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogServiceAgreementLink =>
      'اتفاقية الخدمة';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreementBetween =>
      ' و';

  @override
  String
      get settingsModelProviderCodingPlanPaymentDialogSubscriptionAgreementLink =>
          'اتفاقية الاشتراك والتجديد التلقائي';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreementSuffix =>
      '. المنتجات الافتراضية غير قابلة للاسترداد بعد الدفع.';

  @override
  String get settingsModelProviderCodingPlanProductSoldOut => 'نفدت';

  @override
  String get settingsModelProviderCodingPlanProductForbidden =>
      'غير متاحة لهذا الحساب';

  @override
  String get settingsModelProviderCodingPlanProductUnavailable => 'غير متاحة';

  @override
  String get settingsModelProviderCodingPlanProductSubscribeNow => 'اشترك الآن';

  @override
  String get settingsModelProviderCodingPlanProductUnavailableTooltipPrefix =>
      'هذه الخطة غير متاحة للشراء. ';

  @override
  String get settingsModelProviderCodingPlanProductUnavailableTooltipLink =>
      'عرض التفاصيل';

  @override
  String get settingsModelProviderCodingPlanProductIncluded => 'مشمول';

  @override
  String get settingsModelProviderCodingPlanProductFirstPromo =>
      'خصم الاشتراك الأول';

  @override
  String settingsModelProviderCodingPlanProductDelay(String time) {
    return 'يسري ⁨$time⁩';
  }

  @override
  String get settingsModelProviderCodingPlanZaiPlanLiteName => 'Lite';

  @override
  String get settingsModelProviderCodingPlanZaiPlanLiteSummary =>
      'حدود الاستخدام الأساسية';

  @override
  String get settingsModelProviderCodingPlanZaiPlanProName => 'Pro';

  @override
  String get settingsModelProviderCodingPlanZaiPlanProSummary =>
      'كل ما في Lite، مع استخدام يعادل 5 أضعاف Lite';

  @override
  String get settingsModelProviderCodingPlanZaiPlanMaxName => 'Max';

  @override
  String get settingsModelProviderCodingPlanZaiPlanMaxSummary =>
      'كل ما في Pro، مع استخدام يعادل 20 ضعف Lite';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanLiteName => 'Lite';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanLiteSummary =>
      'حصة الاستخدام الأساسية';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanProName => 'Pro';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanProSummary =>
      'حصة استخدام 5 أضعاف Lite + كل مزايا Lite';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanMaxName => 'Max';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanMaxSummary =>
      'حصة استخدام 20 ضعف Lite + كل مزايا Pro';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail0 =>
      'حصة استخدام أساسية';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail1 =>
      'تكرار خفيف للمستودعات الصغيرة';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail2 =>
      'أحدث النماذج تُطرح تدريجيًا';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail3 =>
      'أكثر من 20 أداة برمجة';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail0 =>
      'حصة استخدام 5 أضعاف Lite';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail1 =>
      'التطوير اليومي للمستودعات المتوسطة';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail2 =>
      'أولوية الوصول إلى أحدث النماذج';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail3 =>
      'أدوات MCP منتقاة';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail0 =>
      'حصة استخدام 20 ضعف Lite';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail1 =>
      'عمل معمّق على المستودعات المتوسطة والكبيرة';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail2 =>
      'أول من يصل إلى أحدث النماذج';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail3 =>
      'أولوية الموارد وقت الذروة';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail0 =>
      'استخدام أساسي مشمول';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail1 =>
      'تكرار على المستودعات الصغيرة';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail2 =>
      'أحدث النماذج مع الوقت';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail3 =>
      'أكثر من 20 أداة برمجة';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail0 =>
      'استخدام 5 أضعاف Lite';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail1 =>
      'تطوير المستودعات المتوسطة';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail2 =>
      'أولوية الوصول إلى النماذج';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail3 =>
      'أدوات MCP منتقاة';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail0 =>
      'استخدام 20 ضعف Lite';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail1 =>
      'عمل على المستودعات المتوسطة والكبيرة';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail2 =>
      'الوصول الأول إلى النماذج';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail3 =>
      'أولوية وقت الذروة';

  @override
  String get settingsModelProviderEnabledStatus => 'مفعّل';

  @override
  String get settingsModelProviderEnableModel => 'تفعيل';

  @override
  String get settingsModelProviderDisabledStatus => 'معطّل';

  @override
  String get settingsModelProviderUnavailableStatus => 'غير جاهز';

  @override
  String get settingsModelProviderReadyStatus => 'جاهز';

  @override
  String get settingsModelProviderEnableProvider => 'تفعيل المزوّد';

  @override
  String get settingsModelProviderDisableProvider => 'تعطيل المزوّد';

  @override
  String get settingsModelProviderRenameProvider => 'إعادة تسمية';

  @override
  String get settingsModelProviderEnableCurrentPlan => 'تفعيل الخطة الحالية';

  @override
  String get settingsModelProviderEnableAction => 'تفعيل';

  @override
  String get settingsModelProviderDisableAction => 'تعطيل';

  @override
  String get settingsModelProviderRestoreDefaultAction => 'استعادة الافتراضي';

  @override
  String get settingsModelProviderFollowRecommendedConfig => 'الإعداد الذكي';

  @override
  String get settingsModelProviderSmartConfigSignIn =>
      'سجّل الدخول إلى حساب لاستخدام القيم الموصى بها.';

  @override
  String get settingsModelProviderRestoreConfig => 'استعادة';

  @override
  String get settingsModelProviderResetForm => 'إعادة ضبط النموذج';

  @override
  String settingsModelProviderFieldHelp(String field) {
    return 'حول ⁨$field⁩';
  }

  @override
  String get settingsModelProviderHelpContextWindow =>
      'سعة السياق التي يستطيع النموذج معالجتها دفعة واحدة، بالرموز. يستخدمها Reev لإدارة السياق.\nلا تتجاوز الحد الفعلي للنموذج.';

  @override
  String get settingsModelProviderHelpMaxOutputTokens =>
      'أقصى عدد من الرموز يمكن أن يولّده طلب نموذج واحد.\nلا تتجاوز الحد الفعلي للنموذج.';

  @override
  String get settingsModelProviderHelpInputModalities =>
      'حدد أنواع المحتوى التي يستطيع النموذج استقبالها:\n\n- **النص**: يستقبل محتوى نصيًا. مطلوب.\n- **الصور**: يستقبل صورًا.\n- **الفيديو**: يستقبل فيديو.\n- **PDF**: يستقبل مستندات PDF مباشرة.';

  @override
  String get settingsModelProviderHelpOutputModalities =>
      'نوع محتوى ردود النموذج. النص فقط مدعوم حاليًا.';

  @override
  String get settingsModelProviderHelpCapabilities =>
      '- **المخرجات المنظمة**: يدعم قيود JSON Schema على حقول المخرجات وأنواعها وبنيتها.\n- **البحث الأصلي في الويب**: يدعم قدرة البحث المدمجة في واجهة API للنموذج.\n- **رسائل النظام أثناء المحادثة**: يدعم إدراج تعليمات النظام أثناء المحادثة.\n\nلا تفعّل إمكانات لا يدعمها النموذج.';

  @override
  String get settingsModelProviderHelpReasoningLevelsOrdered =>
      'حدد مستويات الاستدلال المتاحة في المحادثة. **يجب ترتيبها من أدنى جهد استدلال إلى أعلاه**.\nلا تضبط مستويات استدلال لا يدعمها النموذج.';

  @override
  String get settingsModelProviderHelpReasoningLevelMapping =>
      'استخدم تعبير CEL لربط مستوى الاستدلال الحالي `reasoningLevel` بحقول طلب واجهة API للنموذج. يُدمج كائن JSON الذي يعيده التعبير في متن الطلب الصادر.';

  @override
  String get settingsModelProviderHelpAdvanced =>
      '**مخطط أدوات MFJS**: يفعّل توافق Moonshot Flavored JSON Schema الشائع في واجهة API لنموذج Kimi من Moonshot. فعّله فقط عندما تتطلب واجهة API للنموذج هذه الصيغة.';

  @override
  String get settingsModelProviderHelpFollowRecommendedConfig =>
      'يطابق الإعداد الموصى به باستخدام معرّف النموذج وعنوان URL الأساسي وصيغة API. يحدّث Reev التوصيات باستمرار ويزامنها معك تلقائيًا.\nعندما تغيّر إعدادًا يدويًا يصبح هذا الإعداد مُدارًا يدويًا ويتوقف عن متابعة تحديثات التوصيات؛ وتبقى الإعدادات الأخرى مُدارة بالإعداد الذكي.';

  @override
  String get settingsModelProviderModelDefaultsLoaded =>
      'تمت مطابقة الإعداد الذكي لهذا النموذج';

  @override
  String get settingsModelProviderModelConfigIncomplete =>
      'إعداد النموذج غير مكتمل';

  @override
  String get settingsModelProviderModels => 'قائمة النماذج';

  @override
  String get settingsModelProviderModelsEmpty =>
      'لم يُعدّ أي نموذج. أضف نموذجًا لاستخدامه في المحادثة.';

  @override
  String get settingsModelProviderAddModel => 'إضافة نموذج';

  @override
  String get settingsModelProviderModelId => 'معرّف النموذج';

  @override
  String get settingsModelProviderModelDisplayName => 'الاسم المعروض';

  @override
  String get settingsModelProviderModelApiFormatAnthropic =>
      'Anthropic messages';

  @override
  String get settingsModelProviderModelApiFormatOpenaiCompatible =>
      'متوافق مع OpenAI';

  @override
  String get settingsModelProviderModelApiFormatOpenaiResponses =>
      'OpenAI Responses';

  @override
  String get settingsModelProviderContextWindow => 'نافذة السياق';

  @override
  String get settingsModelProviderCapabilities => 'إمكانات النموذج';

  @override
  String get settingsModelProviderSupportsToolCall => 'استدعاءات الأدوات';

  @override
  String get settingsModelProviderSupportsJsonSchemaOutput =>
      'المخرجات المنظمة';

  @override
  String get settingsModelProviderSupportsNativeWebSearch =>
      'البحث الأصلي في الويب';

  @override
  String get settingsModelProviderSupportsMidConversationSystem =>
      'رسائل النظام أثناء المحادثة';

  @override
  String get settingsModelProviderRequiresMfjsToolSchema => 'مخطط أدوات MFJS';

  @override
  String get settingsModelProviderOtherSettings => 'إعدادات أخرى';

  @override
  String get settingsModelProviderReasoningLevelOptionSpecJson =>
      'مواصفات خيار مستوى الاستدلال بصيغة JSON';

  @override
  String get settingsModelProviderReasoningLevelsOrdered => 'مستويات التفكير';

  @override
  String get chatModelReasoningLevelMissing =>
      'هذا الموديل لا يدعم مستوى التفكير المختار. اختر مستوى آخر أو موديلاً آخر.';

  @override
  String get chatModelReasoningLevelNotSupported =>
      'هذا الموديل لا يدعم مستويات التفكير. اختر موديلاً آخر.';

  @override
  String get settingsModelProviderReasoningLevelAdd => 'إضافة مستوى استدلال';

  @override
  String get settingsModelProviderReasoningLevelMapping =>
      'ربط معاملات الاستدلال';

  @override
  String get settingsModelProviderReasoningLevelMappingHint =>
      'مثال: {\"reasoning_effort\": reasoningLevel}';

  @override
  String get settingsModelProviderReasoningLevelDelete => 'حذف مستوى الاستدلال';

  @override
  String get settingsModelProviderModelMetadataInvalidReasoningLevelValues =>
      'لا يجوز أن تكون مستويات الاستدلال فارغة أو مكررة';

  @override
  String get settingsModelProviderModelMetadataInvalidReasoningLevelMap =>
      'ربط معاملات الاستدلال غير صالح';

  @override
  String settingsModelProviderContextWindowBadgeLabel(String value) {
    return 'نافذة السياق: ⁨$value⁩';
  }

  @override
  String get modelCapabilityVision => 'الرؤية';

  @override
  String get settingsModelProviderAdvanced => 'إعدادات متقدمة';

  @override
  String get settingsModelProviderAdvancedConfig => 'إعدادات متقدمة';

  @override
  String get settingsModelProviderReasoning => 'إعدادات الاستدلال';

  @override
  String get settingsHooksAdvanced => 'متقدم';

  @override
  String get settingsModelProviderMaxOutputTokens => 'أقصى رموز المخرجات';

  @override
  String get settingsModelProviderInputModalities => 'أنواع المدخلات';

  @override
  String get settingsModelProviderOutputModalities => 'أنواع المخرجات';

  @override
  String get settingsModelProviderModalityText => 'نص';

  @override
  String get settingsModelProviderModalityImage => 'صورة';

  @override
  String get settingsModelProviderModalityVideo => 'فيديو';

  @override
  String get settingsModelProviderModalityAudio => 'صوت';

  @override
  String get settingsModelProviderModalityPdf => 'PDF';

  @override
  String get settingsModelProviderModelMetadataInvalidId =>
      'معرّف النموذج مطلوب';

  @override
  String get settingsModelProviderModelMetadataInvalidKinds =>
      'اختر صيغة API واحدة على الأقل';

  @override
  String get settingsModelProviderModelMetadataInvalidContextWindow =>
      'يجب أن تكون نافذة السياق عددًا صحيحًا موجبًا';

  @override
  String get settingsModelProviderModelMetadataInvalidMaxOutputTokens =>
      'يجب أن يكون أقصى عدد لرموز المخرجات عددًا صحيحًا موجبًا';

  @override
  String get settingsModelProviderModelMetadataInvalidInputModalities =>
      'نوع المدخلات النصي مطلوب';

  @override
  String get settingsModelProviderNewProviderName => 'مزوّد جديد';

  @override
  String get settingsModelProviderModelsPlaceholder =>
      'اسم نموذج واحد في كل سطر';

  @override
  String get settingsModelProviderClaudeMapping => 'ربط نماذج Claude';

  @override
  String get settingsModelProviderClaudeMappingDescription =>
      'اختر نموذجًا مطابقًا لكل خانة من خانات نماذج Claude';

  @override
  String get settingsModelProviderSlotHaiku => 'Haiku (المهام الخفيفة)';

  @override
  String get settingsModelProviderSlotSonnet => 'Sonnet (المهام العامة)';

  @override
  String get settingsModelProviderSlotOpus => 'Opus (المهام المعقدة)';

  @override
  String get settingsModelProviderSlotReasoning => 'الاستدلال (مهام الاستدلال)';

  @override
  String get settingsModelProviderMappingNotSet => 'غير مضبوط';

  @override
  String get settingsModelProviderPresetTitle => 'المزوّدون';

  @override
  String get settingsUsageSectionTitle => 'إحصاءات الاستخدام';

  @override
  String get settingsUsageSectionDescription =>
      'مبنية على سجل جلسات التطبيق المحلي.';

  @override
  String get settingsUsageSectionDescriptionRemote =>
      'مزامنة من واجهة مراقبة المزوّد المحدد للحصول على استخدام الرموز والأدوات الفعلي.';

  @override
  String get settingsUsageCalls => 'الاستدعاءات';

  @override
  String get usageErrorEntitlementCredential =>
      'لم يُعثر على استحقاق Coding Plan. أعد ربط حساب Coding Plan أو تأكد من أن الحساب لديه خطة نشطة.';

  @override
  String get usageErrorEntitlementGeneric =>
      'تعذّر تحميل استحقاق Coding Plan. حاول لاحقًا أو تحقق من إعداد المزوّد.';

  @override
  String codingPlanQuotaResetCountdownDaysHours(num days, String hours) {
    return '$days ي ⁨$hours⁩ س';
  }

  @override
  String codingPlanQuotaResetCountdownDaysOnly(num days) {
    return '$days ي';
  }

  @override
  String codingPlanQuotaResetCountdownHoursMinutes(String hours, num minutes) {
    return '⁨$hours⁩ س $minutes د';
  }

  @override
  String codingPlanQuotaResetCountdownHoursOnly(String hours) {
    return '⁨$hours⁩ س';
  }

  @override
  String codingPlanQuotaResetCountdownMinutesSeconds(num minutes, num seconds) {
    return '$minutes د $seconds ث';
  }

  @override
  String get codingPlanQuotaResetDialogTitle => 'حصة قابلة لإعادة الضبط';

  @override
  String get codingPlanQuotaResetDialogRemaining => 'الحصة المتبقية';

  @override
  String get codingPlanQuotaResetDialogResettable =>
      'عمليات إعادة الضبط المتاحة';

  @override
  String get codingPlanQuotaResetDialogFiveHour => 'إعادة ضبط حصة الخمس ساعات';

  @override
  String get codingPlanQuotaResetDialogWeek => 'إعادة ضبط الحصة الأسبوعية';

  @override
  String codingPlanQuotaResetDialogExpiresIn(String time) {
    return 'تنتهي خلال ⁨$time⁩';
  }

  @override
  String codingPlanQuotaResetDialogExpiresInSoonest(String time) {
    return 'أقربها ينتهي خلال ⁨$time⁩';
  }

  @override
  String codingPlanQuotaResetDialogItemCount(num count) {
    return '×$count';
  }

  @override
  String codingPlanQuotaResetOpportunity(num count) {
    return '$count إعادة ضبط متاحة';
  }

  @override
  String codingPlanQuotaResetExpiresIn(String time) {
    return 'تنتهي خلال ⁨$time⁩';
  }

  @override
  String codingPlanQuotaResetContextReminderAvailable(num count) {
    return '$count إعادة ضبط متاحة';
  }

  @override
  String get codingPlanQuotaResetContextReminderExpiresIn =>
      'تنتهي إعادة الضبط خلال';

  @override
  String get codingPlanQuotaResetContextReminderDismiss => 'تجاهل التذكير';

  @override
  String get codingPlanQuotaResetReset => 'إعادة ضبط';

  @override
  String get codingPlanQuotaResetResetAria => 'إعادة ضبط حصة الخمس ساعات';

  @override
  String get codingPlanQuotaResetResetAriaWeek => 'إعادة ضبط الحصة الأسبوعية';

  @override
  String get codingPlanQuotaResetSuccess => 'تمت إعادة الضبط بنجاح';

  @override
  String get codingPlanQuotaResetFailed =>
      'فشلت إعادة الضبط. يرجى المحاولة مرة أخرى.';

  @override
  String get codingPlanQuotaResetProcessing =>
      'جارٍ إعادة ضبط حصة الخمس ساعات…';

  @override
  String get codingPlanQuotaResetProcessingWeek =>
      'جارٍ إعادة ضبط الحصة الأسبوعية…';

  @override
  String get codingPlanQuotaResetDone => 'أُعيد ضبط حصة الخمس ساعات';

  @override
  String get codingPlanQuotaResetDoneWeek => 'أُعيد ضبط الحصة الأسبوعية';

  @override
  String get codingPlanQuotaResetCompleted => 'تمت إعادة الضبط';

  @override
  String codingPlanQuotaResetCompletedAt(String time) {
    return 'أُعيد الضبط في ⁨$time⁩';
  }

  @override
  String get settingsUsageTrendsTitle => 'اتجاهات الاستخدام';

  @override
  String get sidebarUsageSummaryTitle => 'آخر 30 يومًا';

  @override
  String get sidebarUsagePlanTitle => 'الاستخدام المتبقي';

  @override
  String get sidebarUsagePlanUpgrade => 'ترقية';

  @override
  String get sidebarUsagePlanRenew => 'تجديد';

  @override
  String get sidebarUsagePlanCodingPlanTitle => 'Coding Plan';

  @override
  String get sidebarUsagePlanAudienceIndividual => 'فردي';

  @override
  String get sidebarUsagePlanAudienceTeam => 'فريق';

  @override
  String get sidebarUsagePlanOpen => 'المزيد';

  @override
  String get sidebarUsagePlanLoading => 'جارٍ المزامنة...';

  @override
  String get sidebarUsagePlanUnavailable => 'لا توجد بيانات استحقاق متاحة بعد.';

  @override
  String get sidebarUsagePlanLoginRequired => 'سجّل الدخول لعرض استخدام الخطة.';

  @override
  String get sidebarUsagePlanNotConfigured =>
      'لم يُعثر على حساب Coding Plan متصل.';

  @override
  String get sidebarUsagePlanNoPlanShort => 'لا توجد خطة';

  @override
  String sidebarUsagePlanRemainingShort(String value) {
    return 'متبقٍ ⁨$value⁩';
  }

  @override
  String sidebarUsagePlanPlanTypeValue(String plan) {
    return 'الخطة: ⁨$plan⁩';
  }

  @override
  String get sidebarUsagePlanTokensLimit => 'حصة الرموز';

  @override
  String get sidebarUsagePlanTimeLimit => 'حصة الوقت';

  @override
  String get sidebarUsagePlanOtherLimit => 'الحصة';

  @override
  String sidebarUsagePlanPercentUsed(num percent) {
    return 'تم استخدام ⁨$percent%⁩';
  }

  @override
  String get sidebarUsagePlanRemainingValue => 'المتبقي';

  @override
  String get sidebarUsagePlanTotal => 'الإجمالي';

  @override
  String sidebarUsagePlanResetAt(String time) {
    return 'تُعاد التهيئة ⁨$time⁩';
  }

  @override
  String get sidebarUsagePlanModelUsage => 'استخدام النماذج';

  @override
  String get sidebarUsagePlanOpenStats => 'إحصاءات الاستخدام';

  @override
  String get sidebarUsagePlanRefresh => 'تحديث الحصة';

  @override
  String get sidebarUsagePlanRefreshing => 'جارٍ تحديث الحصة';

  @override
  String get sidebarUsagePlanUpdateFailed => 'ربما توجد مشكلة في الشبكة';

  @override
  String get sidebarUsagePlanUpdated => 'تم تحديث الحصة';

  @override
  String get sidebarUsagePlanNoLimits => 'تفاصيل الحصة غير متاحة.';

  @override
  String get sidebarUsagePlanRemaining => 'حصة الأدوات المتبقية';

  @override
  String get sidebarUsagePlanRealtime => 'تمت المزامنة من واجهة الحصة';

  @override
  String get sidebarUsagePlanHidden => 'أخفى المزوّد هذا الرصيد';

  @override
  String get sidebarUsagePlanCurrentPlan => 'مستوى الخطة';

  @override
  String get sidebarUsagePlanNoPlan => 'لا توجد Coding Plan فعّالة';

  @override
  String get sidebarUsagePlanExpires => 'إعادة التهيئة';

  @override
  String get sidebarUsagePlanFiveHour => '5 ساعات';

  @override
  String get sidebarUsagePlanWeekly => 'أسبوعيًا';

  @override
  String get sidebarUsagePlanToolCalls => 'استدعاءات الأدوات';

  @override
  String get sidebarUsagePlanMcp => 'Reev MCP';

  @override
  String get sidebarUsagePlanZcodeMcp => 'Reev MCP';

  @override
  String get sidebarUsagePlanZcodeMcpDescription =>
      'الحصة اليومية المجمّعة لـ MCP الخاصة بإضافات Reev المضمّنة';

  @override
  String get chatPlanUsageTitle => 'استخدام الخطة';

  @override
  String chatPlanUsageTitleWithPlan(String plan) {
    return 'استخدام خطة ⁨$plan⁩';
  }

  @override
  String get chatPlanUsageProviderFallback => 'المزوّد الحالي';

  @override
  String get chatPlanUsageOpen => 'التفاصيل';

  @override
  String get chatPlanUsageNoPlan =>
      'لم يُعثر على Coding Plan نشطة لهذا الحساب. تأكد من أن الحساب المتصل مشترك.';

  @override
  String get chatPlanUsageContextWindow => 'نافذة السياق الحالية';

  @override
  String chatPlanUsageContextDetail(num total, String used) {
    return '⁨$used⁩ / $total';
  }

  @override
  String get chatPlanUsagePromptPool => 'حصة تعليمات 5 ساعات';

  @override
  String chatPlanUsagePromptReset(String time) {
    return 'تُعاد التهيئة ⁨$time⁩';
  }

  @override
  String get chatPlanUsageWeeklyQuota => 'الحصة الأسبوعية';

  @override
  String chatPlanUsageWeeklyReset(String time) {
    return 'تُعاد التهيئة ⁨$time⁩';
  }

  @override
  String get chatPlanUsageToolQuota => 'استخدام MCP / الأدوات الشهري';

  @override
  String chatPlanUsageToolRemaining(String remaining, String time, num total) {
    return 'المتبقي ⁨$remaining⁩ / $total · تُعاد التهيئة ⁨$time⁩';
  }

  @override
  String chatPlanUsageToolUsed(String time, num total, String used) {
    return 'المستخدم ⁨$used⁩ / $total · تُعاد التهيئة ⁨$time⁩';
  }

  @override
  String get chatPlanUsageNoQuotaLimits =>
      'لم يُعثر على حصة Coding Plan. تأكد من أن الحساب المتصل لديه Coding Plan نشطة.';

  @override
  String get usageErrorChatPlanCredential =>
      'تعذّرت قراءة حصة الخطة. أعد ربط حساب Coding Plan أو تأكد من أن الحساب لديه خطة نشطة.';

  @override
  String get usageErrorChatPlanGeneric =>
      'تعذّرت قراءة حصة الخطة. حاول لاحقًا أو تحقق من إعدادات المزوّد.';

  @override
  String get settingsUsageRangeAll => 'كل الأوقات';

  @override
  String get settingsUsageRange7d => 'آخر 7 أيام';

  @override
  String get settingsUsageRange30d => 'آخر 30 يومًا';

  @override
  String get settingsUsageAppUsageRangeTitle => 'النطاق الزمني';

  @override
  String get settingsUsageHealthTitle => 'صحة النظام';

  @override
  String get settingsUsageHealthRange7d => 'آخر 7 أيام';

  @override
  String get settingsUsageRefresh => 'تحديث';

  @override
  String get settingsUsageLoadingTitle => 'جارٍ حساب الاستخدام';

  @override
  String get settingsUsageAppUsageLoadingDescription =>
      'جارٍ قراءة سجل جلسات التطبيق المحلي، وقد يستغرق ذلك لحظة.';

  @override
  String settingsUsageLastRefreshTime(String time) {
    return 'آخر تحديث: ⁨$time⁩';
  }

  @override
  String get settingsUsageError =>
      'تعذّر تحميل إحصاءات الاستخدام. حاول لاحقًا أو تحقق من الشبكة وإعداد المزوّد.';

  @override
  String get usageErrorStatsCredential =>
      'تعذّر تحميل إحصاءات الاستخدام. أعد ربط حساب Coding Plan أو تأكد من أن الحساب لديه خطة نشطة.';

  @override
  String get usageErrorStatsGeneric =>
      'تعذّر تحميل إحصاءات الاستخدام. حاول لاحقًا أو تحقق من الشبكة وإعداد المزوّد.';

  @override
  String get settingsUsageEmptyTitle => 'لا بيانات استخدام بعد';

  @override
  String get settingsUsageEmptyDescription =>
      'لم يتم تسجيل أي استدعاء للنموذج على هذا الجهاز بعد.';

  @override
  String get settingsUsageEstimationHint => 'تقدير من سجل الجلسات المحلي';

  @override
  String get settingsUsageTotalTokens => 'استخدام الرموز';

  @override
  String get settingsUsageTokenUnit => 'رمز';

  @override
  String get settingsUsageSessions => 'الجلسات';

  @override
  String get settingsUsageMessages => 'الرسائل';

  @override
  String get settingsUsageActiveDays => 'أيام النشاط';

  @override
  String get settingsUsageFavoriteModel => 'النموذج المفضل';

  @override
  String settingsUsageFavoriteModelShare(String share) {
    return 'حصة ⁨$share⁩';
  }

  @override
  String get settingsUsageLongestSession => 'أطول جلسة';

  @override
  String get settingsUsageTotalUsageDuration => 'إجمالي مدة الاستخدام';

  @override
  String get settingsUsageActivityTitle => 'النشاط';

  @override
  String get settingsUsageLifetimeTotalTokens => 'إجمالي الرموز';

  @override
  String get settingsUsageLifetimePeakTokens => 'ذروة الرموز';

  @override
  String get settingsUsageCurrentStreak => 'السلسلة الحالية';

  @override
  String get settingsUsageLongestStreak => 'أطول سلسلة';

  @override
  String get settingsUsageCacheHitRate => 'معدل إصابة الذاكرة المؤقتة';

  @override
  String get settingsUsagePeakHour => 'ساعة الذروة';

  @override
  String settingsUsagePeakHourTokens(num tokens) {
    return '$tokens رمز';
  }

  @override
  String get settingsUsageUnknownModel => 'نموذج غير معروف';

  @override
  String get settingsUsageHeatmapTitle => 'نشاط الرموز';

  @override
  String settingsUsageHeatmapDescription(String day, num tokens) {
    return 'كان اليوم الأكثر نشاطًا ⁨$day⁩، بنحو $tokens رمز.';
  }

  @override
  String get settingsUsageHeatmapIntensity => 'أقصى كثافة';

  @override
  String get settingsUsageHeatmapLess => 'أقل';

  @override
  String get settingsUsageHeatmapMore => 'أكثر';

  @override
  String get settingsUsageHeatmapRangeDaily => 'يوميًا';

  @override
  String get settingsUsageHeatmapRangeWeekly => 'أسبوعيًا';

  @override
  String get settingsUsageHeatmapRangeCumulative => 'تراكمي';

  @override
  String get settingsUsageDailyChartTitle => 'مخطط اتجاه الرموز اليومي';

  @override
  String get settingsUsageDailyChartPeak => 'يوم الذروة';

  @override
  String get settingsUsageDailyChartMax => 'الأقصى';

  @override
  String get settingsUsageModelChartTitle => 'استخدام النماذج';

  @override
  String get settingsUsageModelUsageTitle => 'استخدام النماذج';

  @override
  String get settingsUsageTokenTotal => 'إجمالي استخدام الرموز';

  @override
  String get settingsUsageTimesUnit => ' مرات';

  @override
  String settingsUsageModelChartDescription(String model, String share) {
    return '⁨$model⁩ لديه حاليًا أعلى حصة بنحو ⁨$share⁩.';
  }

  @override
  String get settingsUsageModelChartOther => 'نماذج أخرى';

  @override
  String get settingsUsageModelChartInput => 'داخل';

  @override
  String get settingsUsageModelChartCachedInput => 'مخزَّن مؤقتًا';

  @override
  String get settingsUsageModelChartUncachedInput => 'غير مخزَّن';

  @override
  String get settingsUsageModelChartOutput => 'خارج';

  @override
  String get settingsUsageModelChartRemoteTokens => 'من واجهة استخدام النماذج';

  @override
  String get settingsUsageDurationDay => 'ي';

  @override
  String get settingsUsageDurationHour => 'س';

  @override
  String get settingsUsageDurationMinute => 'د';

  @override
  String get settingsUsageDurationSecond => 'ث';

  @override
  String get settingsUsageDayLabelMon => 'الاثنين';

  @override
  String get settingsUsageDayLabelWed => 'الأربعاء';

  @override
  String get settingsUsageDayLabelFri => 'الجمعة';

  @override
  String get settingsModelProviderPresetDescription =>
      'مزوّدو Z.ai وBigModel المدمجون مع إعداد مدعوم بـ OAuth.';

  @override
  String get settingsModelProviderPresetEmpty =>
      'لم تتم المزامنة بعد. أكمل تسجيل الدخول عبر OAuth أولًا.';

  @override
  String get settingsModelProviderCustomTitle => 'المزوّدون المخصصون';

  @override
  String get settingsModelProviderRefresh => 'تحديث';

  @override
  String get settingsModelProviderReorderProvider =>
      'اسحب لإعادة ترتيب المزوّد';

  @override
  String get settingsModelProviderReorderModel => 'اسحب لإعادة ترتيب النموذج';

  @override
  String get settingsModelProviderEmpty => 'لا مزوّدي نماذج مخصصين بعد';

  @override
  String settingsModelProviderDeleteConfirm(String name) {
    return 'حذف «⁨$name⁩»؟';
  }

  @override
  String settingsModelProviderDeleteConfirmTitle(String name) {
    return 'حذف المزوّد «⁨$name⁩»؟';
  }

  @override
  String get settingsModelProviderDeleteConfirmDescription =>
      'يزيل هذا إعداد المزوّد المخصص. لا تُستعاد تلقائيًا التعديلات ذات الصلة في صفحة الإعدادات الحالية.';

  @override
  String get settingsModelProviderDeleteConfirmAction => 'حذف المزوّد';

  @override
  String get settingsModelProviderRemoveKey => 'إزالة المفتاح';

  @override
  String get settingsModelProviderTestConnection => 'اختبار الاتصال';

  @override
  String get settingsModelProviderTestConnectionRunning =>
      'جارٍ اختبار الاتصال…';

  @override
  String settingsModelProviderTestConnectionSuccess(String provider) {
    return 'تم الاتصال بـ ⁨$provider⁩';
  }

  @override
  String settingsModelProviderTestConnectionFailed(
      String provider, String reason) {
    return 'فشل الاتصال بـ ⁨$provider: $reason⁩';
  }

  @override
  String get settingsModelProviderBaseUrlInvalid =>
      'أدخل رابطًا كاملًا، مثل https://api.example.com/v1';

  @override
  String get settingsModelProviderTestModel => 'اختبار النموذج';

  @override
  String get settingsModelProviderTestModelEnableProviderFirst =>
      'فعّل المزوّد أولًا';

  @override
  String get settingsModelProviderTestModelProviderUnavailable =>
      'هذا المزوّد غير متاح حاليًا لاختبار الاتصال.';

  @override
  String get settingsModelProviderTestModelModelUnavailable =>
      'هذا النموذج غير متاح حاليًا لاختبار الاتصال.';

  @override
  String settingsModelProviderTestModelConnectingWithIdentity(
      String model, String provider) {
    return 'جارٍ اختبار ⁨$provider / $model⁩';
  }

  @override
  String settingsModelProviderTestModelSuccessWithIdentity(
      String model, String provider) {
    return 'تم الاتصال بـ ⁨$provider / $model⁩';
  }

  @override
  String get settingsModelProviderTestModelFailed => 'فشل الاتصال';

  @override
  String settingsModelProviderTestModelFailedWithIdentity(
      String model, String provider, String reason) {
    return 'فشل الاتصال بـ ⁨$provider / $model: $reason⁩';
  }

  @override
  String get settingsModelProviderTestModelLocalWorkspaceUnavailable =>
      'لا تتوفر مساحة عمل محلية لاختبار الاتصال.';

  @override
  String get settingsModelProviderTestModelErrorAuth => 'فشلت المصادقة';

  @override
  String get settingsModelProviderTestModelErrorModelNotFound =>
      'لم يُعثر على النموذج';

  @override
  String get settingsModelProviderTestModelErrorRateLimit => 'تجاوز حد المعدل';

  @override
  String get settingsModelProviderTestModelErrorNetwork => 'خطأ في الشبكة';

  @override
  String get settingsModelProviderTestModelErrorServer => 'خطأ في الخادم';

  @override
  String get settingsModelProviderTestModelErrorUnknown => 'فشل الاختبار';

  @override
  String get settingsModelProviderTestModelErrorNoEndpoint =>
      'لم تُضبط نقطة نهاية';

  @override
  String get settingsSkillsTitle => 'المهارات';

  @override
  String get settingsSkillsDescription =>
      'أدر مهارات مساحة العمل والمستخدم. يمكن الإشارة إلى المهارات المفعّلة في المحادثة بـ \$skill-name.';

  @override
  String get settingsSkillsSearchPlaceholder => 'ابحث في المهارات...';

  @override
  String get settingsSkillsRefresh => 'تحديث';

  @override
  String get settingsSkillsRefreshing => 'جارٍ التحديث...';

  @override
  String settingsSkillsRemoteContext(String target) {
    return 'مساحة العمل البعيدة الحالية: ⁨$target⁩';
  }

  @override
  String get settingsSkillsEmpty => 'لم يُعثر على مهارات';

  @override
  String get settingsSkillsNoDescription => 'لا وصف';

  @override
  String get settingsSkillsGroupLocal => 'مهارات مساحة العمل والمهارات الشخصية';

  @override
  String get settingsSkillsGroupPlugin => 'مهارات الإضافات';

  @override
  String get settingsSkillsFilterLabel => 'مرشح المصدر';

  @override
  String get settingsSkillsFilterAll => 'الكل';

  @override
  String get settingsSkillsFilterEnabledLabel => 'مرشح الحالة';

  @override
  String get settingsResourceFilterLabel => 'مرشح الحالة';

  @override
  String get settingsResourceFilterAll => 'الكل';

  @override
  String get settingsResourceFilterEnabled => 'مفعّلة';

  @override
  String get settingsResourceFilterDisabled => 'معطّلة';

  @override
  String get settingsSkillsAgentCommon => 'مشتركة';

  @override
  String get settingsSkillsCopyToCommon => 'نسخ إلى المشتركة';

  @override
  String get settingsSkillsRemoveFromCommon => 'إزالة من المشتركة';

  @override
  String get settingsSkillsCopiedToCommon => 'نُسخت إلى المهارات المشتركة.';

  @override
  String get settingsSkillsRemovedFromCommon => 'أُزيلت من المهارات المشتركة.';

  @override
  String get settingsSkillsCopyFailed => 'فشل نسخ المهارة.';

  @override
  String get settingsSkillsRemoveFailed => 'فشلت إزالة المهارة.';

  @override
  String get settingsSkillsDeleteTitle => 'حذف المهارة';

  @override
  String settingsSkillsDeleteDescription(String name) {
    return 'حذف «⁨$name⁩»؟ يزيل هذا مجلد المهارة من القرص ولا يمكن التراجع عنه.';
  }

  @override
  String get settingsSkillsAgentGlm => 'وكيل Reev';

  @override
  String get settingsSkillsAgentUnknown => 'مصدر غير معروف';

  @override
  String get settingsSkillsCreateOpen => 'مهارة جديدة';

  @override
  String get settingsSkillsCreateTaskCreateFailed =>
      'تعذّر إنشاء مهمة جديدة للوكيل المحدد. تحقق من التوفر وحاول مرة أخرى.';

  @override
  String get settingsSkillsImportOpen => 'استيراد المهارات من وكلاء خارجيين';

  @override
  String get settingsSkillsImportAction => 'استيراد';

  @override
  String get settingsSkillsImportTitle => 'استيراد مهارات وكيل خارجي';

  @override
  String get settingsSkillsImportDescription =>
      'افحص المهارات القابلة لإعادة الاستخدام من Claude Code وCodex CLI وOpenCode. تُستورد المهارات الناقصة فقط.';

  @override
  String get settingsSkillsImportScanning =>
      'جارٍ فحص المهارات القابلة للاستيراد...';

  @override
  String get settingsSkillsImportEmpty =>
      'لم يُعثر على مهارات قابلة للاستيراد. تحقق من مجلدات مهارات الوكيل الخارجي وأعد الفحص.';

  @override
  String get settingsSkillsImportScopeLabel => 'النطاق';

  @override
  String get settingsSkillsImportScopeGlobal => 'عام';

  @override
  String get settingsSkillsImportScopeProject => 'المشروع';

  @override
  String get settingsSkillsImportScopeEmpty => 'لا مهارات في هذا النطاق.';

  @override
  String get settingsSkillsImportSelectAll => 'تحديد الكل';

  @override
  String get settingsSkillsImportClearAll => 'مسح الكل';

  @override
  String settingsSkillsImportSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsSkillsImportExpandSource => 'عرض المهارات';

  @override
  String get settingsSkillsImportCollapseSource => 'إخفاء المهارات';

  @override
  String get settingsSkillsImportSelectSource =>
      'تحديد كل المهارات من هذا المصدر';

  @override
  String get settingsSkillsImportDeselectSource =>
      'إلغاء تحديد كل المهارات من هذا المصدر';

  @override
  String get settingsSkillsImportSkillDetailsEmpty =>
      'لا تتوفر تفاصيل للمهارات. أعد الفحص بعد تحديث خدمات التطبيق.';

  @override
  String get settingsSkillsImportImportable => 'قابلة للاستيراد';

  @override
  String get settingsSkillsImportSkipReasonTargetExists => 'المجلد موجود';

  @override
  String get settingsSkillsImportSkipReasonSameNameExists => 'الاسم موجود';

  @override
  String get settingsSkillsImportStart => 'استيراد المهارات المحددة';

  @override
  String get settingsSkillsImportTargetLabel => 'وجهة الاستيراد';

  @override
  String get settingsSkillsImportTargetGlobal => 'الاستيراد إلى العام';

  @override
  String get settingsSkillsImportTargetProject => 'الاستيراد إلى المشروع';

  @override
  String get settingsSkillsImportModeLabel => 'وضع الاستيراد';

  @override
  String get settingsSkillsImportModeHelp => 'مساعدة وضع الاستيراد';

  @override
  String get settingsSkillsImportModeCopy => 'نسخ';

  @override
  String get settingsSkillsImportModeSymlink => 'رابط رمزي';

  @override
  String get settingsSkillsImportModeCopyDescription =>
      'انسخ مجلد المهارة كاملًا إلى Reev. لن تتزامن التغييرات اللاحقة في مجلد الوكيل الخارجي تلقائيًا.';

  @override
  String get settingsSkillsImportModeSymlinkDescription =>
      'أنشئ رابط مجلد إلى مهارة الوكيل الخارجي. يتابع Reev تغييرات المصدر لاحقًا، لكن تعتمد المهارة على بقاء مسار ذلك المصدر متاحًا.';

  @override
  String get settingsSkillsImportImporting => 'جارٍ استيراد المهارات إلى Reev';

  @override
  String get settingsSkillsImportImported => 'تم الاستيراد';

  @override
  String get settingsSkillsImportSkipped => 'تم التخطي';

  @override
  String get settingsSkillsImportFailed => 'فشل';

  @override
  String get settingsSkillsImportResultList => 'نتائج المهارات';

  @override
  String get settingsSkillsImportResultEmpty =>
      'لم تُعد العملية أي نتائج للمهارات.';

  @override
  String get settingsSkillsImportCompleteDescription =>
      'حُدّثت قائمة المهارات. أُبقيت المهارات الموجودة بالاسم نفسه.';

  @override
  String get settingsSkillsImportFinish => 'تم';

  @override
  String get settingsSkillsRemoteSyncOpen => 'مزامنة المهارات';

  @override
  String get settingsSkillsRemoteSyncTitle =>
      'مزامنة المهارات إلى الهدف البعيد';

  @override
  String get settingsSkillsRemoteSyncWarningTitle =>
      'توفر بيانات المهارة والبيئة';

  @override
  String get settingsSkillsRemoteSyncWarningDescription =>
      'تنقل المزامنة مهارات المستوى المستخدم المحلية إلى المضيف البعيد، لكن لا يمكن ضمان كل البيانات التابعة وإمكانات بيئة النظام. إذا لم تتوفر مهارة بسبب البيئة البعيدة أو الأذونات أو اعتماديات ناقصة، فثبّتها أو أضف الاعتماديات على الخادم البعيد.';

  @override
  String settingsSkillsRemoteSyncTarget(String target) {
    return 'الهدف: ⁨$target⁩';
  }

  @override
  String get settingsSkillsRemoteSyncLoading =>
      'جارٍ تحميل المهارات المحلية...';

  @override
  String get settingsSkillsRemoteSyncEmpty =>
      'لم يُعثر على مهارات محلية للمستخدم.';

  @override
  String get settingsSkillsRemoteSyncFilteredEmpty =>
      'المتاح هو المهارات الموجودة بالفعل على الجهاز البعيد فقط. فعّل «عرض المهارات البعيدة الموجودة» لعرضها.';

  @override
  String get settingsSkillsRemoteSyncShowExisting =>
      'عرض المهارات البعيدة الموجودة';

  @override
  String get settingsSkillsRemoteSyncSelectAll => 'تحديد الكل';

  @override
  String get settingsSkillsRemoteSyncClearAll => 'مسح الكل';

  @override
  String get settingsSkillsRemoteSyncStart => 'مزامنة المحدد';

  @override
  String get settingsSkillsRemoteSyncSyncing => 'جارٍ مزامنة المهارات...';

  @override
  String get settingsSkillsRemoteSyncExisting =>
      'موجودة بالفعل على الجهاز البعيد';

  @override
  String get settingsSkillsRemoteSyncExpandDescription => 'عرض المزيد';

  @override
  String get settingsSkillsRemoteSyncCollapseDescription => 'عرض أقل';

  @override
  String get settingsSkillsRemoteSyncSynced => 'تمت المزامنة';

  @override
  String get settingsSkillsRemoteSyncSkipped => 'تم التخطي';

  @override
  String get settingsSkillsRemoteSyncFailed => 'فشل';

  @override
  String get settingsSkillsRemoteSyncComplete => 'اكتملت مزامنة المهارات.';

  @override
  String settingsSkillsRemoteSyncSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsSkillsRemoteSyncNoSelection =>
      'اختر مهارة ناقصة واحدة على الأقل.';

  @override
  String settingsSkillsRemoteSyncSizeLimitSelectedContent(
      String actualSize, String maxSize) {
    return 'فشلت المزامنة: تحتوي المهارات المحددة على نحو ⁨$actualSize⁩ من المحتوى، متجاوزة حد ⁨$maxSize⁩ لكل مزامنة. ألغِ تحديد بعض المهارات وحاول مرة أخرى. لم يُكتب شيء على المضيف البعيد.';
  }

  @override
  String settingsSkillsRemoteSyncSizeLimitArchive(
      String actualSize, String maxSize) {
    return 'فشلت المزامنة: أرشيف المزامنة المُنشأ نحو ⁨$actualSize⁩، متجاوزًا حد ⁨$maxSize⁩ لكل مزامنة. ألغِ تحديد بعض المهارات وحاول مرة أخرى. لم يُكتب شيء على المضيف البعيد.';
  }

  @override
  String settingsSkillsRemoteSyncSizeLimitExtractedContent(
      String actualSize, String maxSize) {
    return 'فشلت المزامنة: محتوى المهارة المستخرج نحو ⁨$actualSize⁩، متجاوزًا الحد البعيد ⁨$maxSize⁩. ألغِ تحديد بعض المهارات وحاول مرة أخرى.';
  }

  @override
  String get settingsSkillsUserScopeDesktopOnly =>
      'مهارات المستوى المستخدم متاحة على سطح المكتب فقط في هذه المرحلة.';

  @override
  String get settingsSkillsDetailDescription => 'الوصف';

  @override
  String get settingsSkillsDetailPath => 'مسار الملف';

  @override
  String get settingsSkillsDetailOpenPath => 'فتح';

  @override
  String get settingsSkillsDetailScope => 'النطاق';

  @override
  String get settingsSkillsDetailStatus => 'الحالة';

  @override
  String get settingsSkillsDetailVersion => 'الإصدار';

  @override
  String get settingsSkillsDetailSlug => 'المعرّف المختصر';

  @override
  String get settingsSkillsDetailOwnerId => 'معرّف المالك';

  @override
  String get settingsSkillsDetailPublishedAt => 'تاريخ النشر';

  @override
  String get settingsSkillsDetailEnabled => 'مفعّلة';

  @override
  String get settingsSkillsDetailDisabled => 'معطّلة';

  @override
  String get settingsSkillsScopePersonal => 'شخصية';

  @override
  String get settingsSkillsScopePlugin => 'إضافة';

  @override
  String get settingsSkillsScopeWorkspaceFallback => 'المشروع';

  @override
  String settingsSkillsDiagnosticsSummary(
      String errorCount, String warningCount) {
    return 'تشخيصات المهارة: ⁨$errorCount⁩ أخطاء، ⁨$warningCount⁩ تحذيرات';
  }

  @override
  String get settingsSkillsDiagnosticsExpand => 'توسيع التشخيصات';

  @override
  String get settingsSkillsDiagnosticsCollapse => 'طي التشخيصات';

  @override
  String get settingsSkillsDiagnosticsCodeSkillRootNotFound =>
      'لم يُعثر على المجلد الجذر للمهارة';

  @override
  String get settingsSkillsDiagnosticsCodeSkillScanFailed =>
      'فشل فحص مجلد المهارة';

  @override
  String get settingsSkillsDiagnosticsCodeSkillReadFailed =>
      'فشلت قراءة SKILL.md';

  @override
  String get settingsSkillsDiagnosticsCodeSkillMissingFrontmatter =>
      'مقدمة YAML مفقودة';

  @override
  String get settingsSkillsDiagnosticsCodeSkillInvalidFrontmatter =>
      'صيغة المقدمة غير صالحة';

  @override
  String get settingsSkillsDiagnosticsCodeSkillMissingName =>
      'حقل `name` مفقود من المقدمة';

  @override
  String get settingsSkillsDiagnosticsCodeSkillInvalidName =>
      'يجب أن يتكون `name` من أحرف صغيرة وأرقام وشرطات';

  @override
  String get settingsSkillsDiagnosticsCodeSkillMissingDescription =>
      'حقل `description` مفقود من المقدمة';

  @override
  String get settingsSkillsDiagnosticsCodeSkillDescriptionTooLong =>
      'يتجاوز `description` 1024 حرفًا';

  @override
  String get settingsSkillsDiagnosticsCodeSkillUnknownFrontmatter =>
      'مفتاح مقدمة غير معروف';

  @override
  String get settingsSkillsDiagnosticsCodeSkillDuplicateName =>
      'تم تجاهل اسم مهارة مكرر';

  @override
  String get settingsSkillsDiagnosticsCodeSkillTooLarge =>
      'SKILL.md كبير جدًا؛ اقتُطع المحتوى';

  @override
  String get settingsSkillsDiagnosticsCodeSkillNotFound =>
      'لم يُعثر على المهارة';

  @override
  String get settingsSubagentsTitle => 'الوكلاء الفرعيون';

  @override
  String get settingsSubagentsDescription =>
      'أدر ملفات Markdown للوكلاء الفرعيين على مستوى المستخدم التي يستهلكها وكيل Reev.';

  @override
  String get settingsSubagentsWorkspaceScopeUnsupported =>
      'الإنشاء أو التعديل على مستوى مساحة العمل غير مدعوم';

  @override
  String get settingsSubagentsSearchPlaceholder =>
      'ابحث في الوكلاء الفرعيين...';

  @override
  String get settingsSubagentsEmpty => 'لم يُعثر على وكلاء فرعيين';

  @override
  String get settingsSubagentsAddNew => 'وكيل فرعي جديد';

  @override
  String get settingsSubagentsAddDescription =>
      'املأ اسم الوكيل الفرعي وأدواته وتعليمات النظام ثم احفظ للعودة إلى القائمة.';

  @override
  String get settingsSubagentsEdit => 'تعديل الوكيل الفرعي';

  @override
  String get settingsSubagentsEditDescription =>
      'عدّل إعدادات الوكيل الفرعي ثم احفظ للعودة إلى القائمة.';

  @override
  String get settingsSubagentsBackToList => 'رجوع';

  @override
  String get settingsSubagentsOpenUserAgentsFolder =>
      'فتح مجلد الوكلاء الفرعيين للمستخدم';

  @override
  String get settingsSubagentsNoDescription => 'لا وصف';

  @override
  String get settingsSubagentsUserScopeDesktopOnly =>
      'الوكلاء الفرعيون على مستوى المستخدم متاحون حاليًا على سطح المكتب فقط.';

  @override
  String get settingsSubagentsGroupUser => 'المثبّتة';

  @override
  String get settingsSubagentsGroupPlugin => 'وكلاء الإضافات الفرعيون';

  @override
  String get settingsSubagentsGroupPluginHint =>
      'تُحمَّل ملفات الإضافات من الإضافات المفعّلة؛ ولا يمكن هنا إلا تجاوز النموذج وجهد الاستدلال.';

  @override
  String get settingsSubagentsGroupBuiltIn => 'الوكلاء الفرعيون المدمجون';

  @override
  String get settingsSubagentsGroupBuiltInHint =>
      'الملفات المدمجة هي افتراضيات وقت التشغيل ولا يمكن تعديلها هنا.';

  @override
  String get settingsSubagentsScopeBuiltIn => 'مدمج';

  @override
  String get settingsSubagentsScopePlugin => 'إضافة';

  @override
  String get settingsSubagentsScopeWorkspace => 'مساحة العمل';

  @override
  String get settingsSubagentsScopeLabel => 'النطاق';

  @override
  String get settingsSubagentsFilterAll => 'الكل';

  @override
  String get settingsSubagentsFilterEnabled => 'مفعّلون';

  @override
  String get settingsSubagentsFilterDisabled => 'معطّلون';

  @override
  String get settingsSubagentsTableName => 'الاسم';

  @override
  String get settingsSubagentsTableScope => 'النطاق';

  @override
  String get settingsSubagentsTableModel => 'النموذج';

  @override
  String get settingsSubagentsTableTools => 'الأدوات';

  @override
  String get settingsSubagentsTableEnabled => 'مفعّل';

  @override
  String get settingsSubagentsToolsInherit => 'وراثة الأدوات';

  @override
  String get settingsSubagentsToolsAll => 'كل الأدوات';

  @override
  String settingsSubagentsToggleAria(String name) {
    return 'تبديل ⁨$name⁩';
  }

  @override
  String get settingsSubagentsDeleteTitle => 'حذف الوكيل الفرعي';

  @override
  String settingsSubagentsDeleteDescription(String name) {
    return 'هل تريد حذف الوكيل الفرعي «⁨$name⁩»؟ لا يمكن التراجع عن هذا الإجراء.';
  }

  @override
  String get settingsSubagentsFormDescription =>
      'يكتب الحفظ ملف Markdown على مستوى المستخدم في جذر التخزين نفسه الذي تستخدمه بيئة التشغيل.';

  @override
  String get settingsSubagentsFormNameLabel => 'الاسم';

  @override
  String get settingsSubagentsFormNamePlaceholder => 'code-reviewer';

  @override
  String get settingsSubagentsFormDescriptionLabel => 'الوصف';

  @override
  String get settingsSubagentsFormDescriptionPlaceholder =>
      'وصف قصير يُعرض للنموذج';

  @override
  String get settingsSubagentsFormModelLabel => 'النموذج';

  @override
  String get settingsSubagentsFormPermissionModeLabel => 'وضع الأذونات';

  @override
  String get settingsSubagentsFormMaxTurnsLabel => 'أقصى عدد للدورات';

  @override
  String get settingsSubagentsFormMaxTurnsPlaceholder => 'وراثة';

  @override
  String get settingsSubagentsFormColorLabel => 'اللون';

  @override
  String get settingsSubagentsFormToolsLabel => 'الأدوات المسموح بها';

  @override
  String get settingsSubagentsFormToolsInheritAll => 'وراثة الكل';

  @override
  String get settingsSubagentsFormToolsCardTitle =>
      'تحكّم في الأدوات التي يمكن لهذا الوكيل الفرعي استخدامها.';

  @override
  String get settingsSubagentsFormToolsModeAll => 'كل الأذونات افتراضيًا';

  @override
  String get settingsSubagentsFormToolsModeCustom => 'أدوات مسموح بها مخصصة';

  @override
  String get settingsSubagentsFormDisallowedToolsLabel =>
      'الأدوات غير المسموح بها';

  @override
  String get settingsSubagentsFormSkillsLabel => 'المهارات';

  @override
  String get settingsSubagentsFormBackgroundLabel => 'التشغيل في الخلفية';

  @override
  String get settingsSubagentsFormBackgroundDescription =>
      'السماح للوكيل الفرعي بالعمل كمهمة في الخلفية عندما يطلب النموذج ذلك.';

  @override
  String get settingsSubagentsFormInjectAgentsMdLabel => 'حقن AGENTS.md';

  @override
  String get settingsSubagentsFormSystemPromptLabel => 'تعليمات النظام';

  @override
  String get settingsSubagentsFormSystemPromptPlaceholder =>
      'صف دور هذا الوكيل الفرعي وقواعده...';

  @override
  String settingsSubagentsFormValidationNameLength(String max, String min) {
    return 'يجب أن يكون الطول بين ⁨$min⁩ و⁨$max⁩';
  }

  @override
  String get settingsSubagentsFormValidationNameCharacters =>
      'يسمح فقط بالأحرف والأرقام والشرطات';

  @override
  String get settingsSubagentsFormValidationDescriptionRequired =>
      'الوصف مطلوب';

  @override
  String get settingsSubagentsFormValidationPromptRequired =>
      'تعليمات النظام مطلوبة';

  @override
  String get settingsSubagentsFormValidationModelUnavailable =>
      'اختر نموذجًا متاحًا قبل الحفظ';

  @override
  String get settingsSubagentsFormValidationThoughtLevelUnavailable =>
      'اختر جهد استدلال يدعمه هذا النموذج';

  @override
  String get settingsSubagentsReasoningUnavailable => 'جهد الاستدلال غير متاح';

  @override
  String get settingsSubagentsModelInherit => 'وراثة';

  @override
  String get settingsSubagentsModelDefaultMain => 'وراثة الافتراضي';

  @override
  String get settingsSubagentsModelSelect => 'اختيار النموذج';

  @override
  String get settingsSubagentsModelMain => 'الرئيسي';

  @override
  String get settingsSubagentsModelLite => 'Lite';

  @override
  String get settingsSubagentsPermissionModeDefault => 'افتراضي';

  @override
  String get settingsSubagentsPermissionModeAcceptEdits => 'قبول التعديلات';

  @override
  String get settingsSubagentsPermissionModeAuto => 'تلقائي';

  @override
  String get settingsSubagentsPermissionModeBypassPermissions =>
      'تجاوز الأذونات';

  @override
  String get settingsSubagentsPermissionModeDontAsk => 'عدم السؤال';

  @override
  String get settingsSubagentsPermissionModePlan => 'خطة';

  @override
  String get settingsSubagentsColorBlue => 'أزرق';

  @override
  String get settingsSubagentsColorCyan => 'سماوي';

  @override
  String get settingsSubagentsColorGreen => 'أخضر';

  @override
  String get settingsSubagentsColorOrange => 'برتقالي';

  @override
  String get settingsSubagentsColorPink => 'وردي';

  @override
  String get settingsSubagentsColorPurple => 'بنفسجي';

  @override
  String get settingsSubagentsColorRed => 'أحمر';

  @override
  String get settingsSubagentsColorYellow => 'أصفر';

  @override
  String get settingsPluginManagedBadge => 'إضافة';

  @override
  String get settingsPluginManagedModifyInPlugin =>
      'سجّلته إضافة. عدّله في الإضافة.';

  @override
  String get settingsPluginsTitle => 'الإضافات';

  @override
  String get settingsPluginScopeUser => 'المستخدم';

  @override
  String get settingsPluginScopeWorkspaces => 'مساحات العمل';

  @override
  String get settingsPluginTabPlugins => 'الإضافات';

  @override
  String get settingsPluginTabMcps => 'MCP';

  @override
  String get settingsPluginTabSkills => 'المهارات';

  @override
  String get settingsPluginTabCommands => 'الأوامر';

  @override
  String get settingsSearchClear => 'مسح البحث';

  @override
  String get settingsPluginPluginsInstalled => 'المثبّتة';

  @override
  String get settingsPluginPluginsBuiltIn => 'المدمجة';

  @override
  String get settingsPluginMcpInstalled => 'المثبّتة';

  @override
  String get settingsPluginMcpPlugins => 'الإضافات';

  @override
  String get settingsPluginMcpPluginsDescription =>
      'خوادم MCP التي توفرها الإضافات المثبّتة';

  @override
  String get settingsPluginMcpNeedsAttention => 'تحتاج إلى انتباه';

  @override
  String get settingsPluginPluginsSearchPlaceholder => 'ابحث في الإضافات…';

  @override
  String get settingsPluginPluginsEmpty => 'لا إضافات مثبّتة في هذا النطاق.';

  @override
  String get settingsPluginPluginsEmptyInstalledTitle => 'لا إضافات مثبّتة';

  @override
  String get settingsPluginPluginsEmptyInstalledDescription =>
      'اكتشف الإضافات وثبّتها لإضافة خوادم MCP والمهارات وغيرها.';

  @override
  String get settingsPluginPluginsBrowse => 'تصفح الإضافات';

  @override
  String get settingsPluginMcpEmptyInstalledTitle => 'لا خوادم MCP مثبّتة';

  @override
  String get settingsPluginMcpEmptyInstalledDescription =>
      'أضف خادمًا يدويًا أو استورد إعدادًا موجودًا.';

  @override
  String get settingsPluginMcpNewServer => 'خادم MCP جديد';

  @override
  String get settingsPluginMcpSearchEmpty => 'لا خوادم MCP تطابق بحثك';

  @override
  String get settingsPluginSkillsEmptyInstalledTitle => 'لا مهارات مثبّتة';

  @override
  String get settingsPluginSkillsInstalled => 'المثبّتة';

  @override
  String get settingsPluginSkillsEmptyInstalledDescription =>
      'أنشئ مهارة أو استوردها من وكيل خارجي.';

  @override
  String get settingsPluginSkillsNewSkill => 'مهارة جديدة';

  @override
  String get settingsPluginSkillsSearchEmpty => 'لا مهارات تطابق بحثك';

  @override
  String get settingsPluginCommandsInstalled => 'المثبّتة';

  @override
  String get settingsPluginCommandsEmptyInstalledTitle => 'لا أوامر مثبّتة';

  @override
  String get settingsPluginCommandsEmptyInstalledDescription =>
      'أنشئ أمرًا أو استورده من وكيل خارجي.';

  @override
  String get settingsPluginCommandsSearchEmpty => 'لا أوامر تطابق بحثك';

  @override
  String get settingsPluginHooksEmptyInstalledTitle => 'لا خطافات مثبّتة';

  @override
  String get settingsPluginHooksEmptyInstalledDescription =>
      'أنشئ خطافًا لتشغيل أوامر أثناء أحداث دورة حياة المهمة.';

  @override
  String get settingsPluginNoWorkspace => 'افتح مساحة عمل لإدارة القدرات.';

  @override
  String get settingsPluginScopeUnavailableFallback =>
      'لم تعد مساحة العمل تلك متاحة. تُعرض إعدادات إضافات المستخدم بدلًا منها.';

  @override
  String get settingsPluginEdit => 'تعديل';

  @override
  String get settingsPluginDone => 'تم';

  @override
  String get settingsPluginAdd => 'إضافة';

  @override
  String get settingsPluginNew => 'جديد';

  @override
  String get settingsPluginSourcePlugin => 'إضافة';

  @override
  String get settingsPluginsDescription =>
      'فعّل الإضافات المثبّتة أو عطّلها. تجمع الإضافات المهارات والأوامر والخطافات وخوادم MCP.';

  @override
  String get settingsPluginsStoreSearchPlaceholder => 'ابحث في الإضافات';

  @override
  String settingsPluginsStoreSearchResults(num count) {
    return 'نتائج البحث ($count)';
  }

  @override
  String get settingsPluginsStoreSearchEmpty => 'لا إضافات تطابق بحثك';

  @override
  String get settingsPluginsStoreInstalledStrip => 'المثبّتة';

  @override
  String get settingsPluginsStoreManageInstalled => 'إدارة الإضافات';

  @override
  String get settingsPluginsStoreSegmentCommunity => 'المجتمع';

  @override
  String get settingsPluginsStoreCommunityEmpty => 'لا إضافات مجتمعية بعد';

  @override
  String get settingsPluginsStoreUiOpen => 'فتح';

  @override
  String get settingsPluginsStoreUiUnsupported =>
      'واجهة الإضافة متاحة في مشاريع سطح المكتب المحلية فقط.';

  @override
  String get settingsPluginsStoreUiNeedsSession =>
      'افتح هذه الإضافة في جلسة متاحة من المشروع الحالي.';

  @override
  String get settingsPluginsStoreUiUnavailable =>
      'لا تتوفر واجهة إضافة في هذا المشروع. تحقق من تفعيل الإضافة.';

  @override
  String get settingsPluginsStoreUiChooseSurface => 'اختر واجهة إضافة';

  @override
  String get settingsPluginsStoreUiPreview => 'تكبير المعاينة';

  @override
  String get settingsPluginsStoreUiCapability =>
      'توفر واجهات تفاعلية تُفتح في اللوحة الجانبية.';

  @override
  String get settingsPluginsStoreUiTitle => 'إضافات التطبيقات';

  @override
  String get settingsPluginsStoreBrowseAll => 'تصفح كل الإضافات';

  @override
  String get settingsPluginsStoreSegmentPublic => 'عامة';

  @override
  String get settingsPluginsStoreSegmentPersonal => 'شخصية';

  @override
  String get settingsPluginsStoreFeatured => 'مميزة';

  @override
  String get settingsPluginsStoreCategoryDeveloperTools => 'أدوات المطوّر';

  @override
  String get settingsPluginsStoreCategoryProductivity => 'الإنتاجية';

  @override
  String get settingsPluginsStoreCategoryUtilities => 'أدوات مساعدة';

  @override
  String get settingsPluginsStoreCategoryLegal => 'قانونية';

  @override
  String get settingsPluginsStoreCategoryFinance => 'مالية';

  @override
  String get settingsPluginsStoreCategoryTemplate => 'قوالب';

  @override
  String get settingsPluginsStoreCategoryOther => 'أخرى';

  @override
  String get settingsPluginsStoreShowLess => 'عرض أقل';

  @override
  String get settingsPluginsStoreInstall => 'تثبيت';

  @override
  String get settingsPluginsStorePaidPlanBadge => 'Coding Plan';

  @override
  String get settingsPluginsStoreRequiresPaidPlan =>
      'تعمل هذه الإضافة بشكل أفضل مع Coding Plan';

  @override
  String get settingsPluginsStoreTryNow => 'جرّبها الآن';

  @override
  String get settingsPluginsStoreSourceMissing =>
      'مصدر المتجر مفقود. تبقى هذه الإضافة قابلة للاستخدام، لكن التحديثات غير متاحة.';

  @override
  String get settingsPluginsStoreMenuLabel => 'المزيد من الإجراءات';

  @override
  String get settingsPluginsStoreMenuEnable => 'تفعيل';

  @override
  String get settingsPluginsStoreMenuDisable => 'تعطيل';

  @override
  String get settingsPluginsStoreMenuResetConfig => 'استعادة إعدادات المستخدم';

  @override
  String get settingsPluginsStoreBack => 'رجوع';

  @override
  String get settingsPluginsStoreCreate => 'إنشاء';

  @override
  String get settingsPluginsStoreSourcesTitle => 'مصادر المتجر';

  @override
  String get settingsPluginsStoreSourcesEmpty => 'لم تُسجَّل مصادر متجر بعد';

  @override
  String settingsPluginsStoreSourcesLastUpdated(String time) {
    return 'حُدّث ⁨$time⁩';
  }

  @override
  String settingsPluginsStoreSourcesRefreshFailed(String time) {
    return 'فشل التحديث في ⁨$time⁩';
  }

  @override
  String get settingsPluginsStoreSourcesUpdate => 'تحديث هذا المتجر';

  @override
  String get settingsPluginsStoreSourcesRemove => 'إزالة هذا المتجر';

  @override
  String get settingsPluginsStoreSectionMcp => 'خوادم MCP';

  @override
  String get settingsPluginsStoreSectionSkills => 'المهارات';

  @override
  String get settingsPluginsStoreSectionCommands => 'الأوامر';

  @override
  String get settingsPluginsStoreSectionAgents => 'الوكلاء الفرعيون';

  @override
  String get settingsPluginsStoreSectionHooks => 'الخطافات';

  @override
  String get settingsPluginsStoreInfoTitle => 'المعلومات';

  @override
  String get settingsPluginsStoreInfoDeveloper => 'المطوّر';

  @override
  String get settingsPluginsStoreInfoCategory => 'الفئة';

  @override
  String get settingsPluginsStoreInfoVersion => 'الإصدار';

  @override
  String get settingsPluginsStoreInfoWebsite => 'الموقع الإلكتروني';

  @override
  String get settingsPluginsStoreInfoPrivacyPolicy => 'سياسة الخصوصية';

  @override
  String get settingsPluginsStoreInfoTermsOfService => 'شروط الخدمة';

  @override
  String get settingsPluginsStorePersonalEmpty =>
      'لا إضافات من مصادر شخصية بعد. استخدم «إنشاء» لإضافة مصدر متجر.';

  @override
  String get settingsPluginsFilterLabel => 'مرشح الحالة';

  @override
  String get settingsPluginsSearchPlaceholder => 'ابحث في الإضافات...';

  @override
  String get settingsPluginsRefresh => 'تحديث';

  @override
  String get settingsPluginsRefreshing => 'جارٍ التحديث...';

  @override
  String get settingsPluginsEmpty => 'لم يُعثر على إضافات';

  @override
  String get settingsPluginsNoWorkspace => 'افتح مساحة عمل لإدارة الإضافات.';

  @override
  String get settingsPluginsSourceBuiltin => 'مدمجة';

  @override
  String settingsPluginsSourceFromMarketplace(String marketplace) {
    return 'من ⁨$marketplace⁩';
  }

  @override
  String settingsPluginsCapability(
      String commands, String hooks, String mcp, String skills) {
    return '⁨$skills⁩ مهارات · ⁨$commands⁩ أوامر · ⁨$hooks⁩ خطافات · ⁨$mcp⁩ MCP';
  }

  @override
  String get settingsPluginsTabInstalled => 'المثبّتة';

  @override
  String get settingsPluginsTabMarketplace => 'اكتشاف';

  @override
  String get settingsPluginsInstalledTitle => 'المثبّتة';

  @override
  String get settingsPluginsMarketplacesTitle => 'المتاجر';

  @override
  String get settingsPluginsMarketplacesSource =>
      'مستودع GitHub أو عنوان git أو ملف أو مجلد';

  @override
  String get settingsPluginsMarketplacesChooseDirectory => 'اختيار مجلد';

  @override
  String get settingsPluginsMarketplacesDropHint =>
      'اسحب ملفًا أو مجلدًا إلى هنا، أو اختر مجلدًا.';

  @override
  String get settingsPluginsMarketplacesValidate => 'التحقق من المتجر';

  @override
  String get settingsPluginsMarketplacesAdd => 'إضافة متجر';

  @override
  String get settingsPluginsMarketplacesUpdate => 'تحديث المتجر';

  @override
  String get settingsPluginsMarketplacesRemove => 'إزالة المتجر';

  @override
  String get settingsPluginsMarketplacesEmpty => 'لم تُضف متاجر';

  @override
  String get settingsPluginsMarketplacesOfficial => 'رسمي';

  @override
  String get settingsPluginsMarketplacesRefreshCatalogHint =>
      'حدّث لتحميل الفهرس الرسمي.';

  @override
  String get settingsPluginsMarketplacePluginsTitle => 'إضافات المتجر';

  @override
  String get settingsPluginsMarketplacePluginsEmpty =>
      'لم يُعثر على إضافات في المتجر';

  @override
  String get settingsPluginsMarketplacePluginsInstall => 'تثبيت';

  @override
  String get settingsPluginsMarketplacePluginsInstalled => 'مثبّتة';

  @override
  String get settingsPluginsMarketplaceSearchPlaceholder =>
      'ابحث في الإضافات والمهارات وخوادم MCP...';

  @override
  String get settingsPluginsMarketplaceRecommendTitle => 'موصى بها';

  @override
  String get settingsPluginsMarketplaceClaudeCodePlugins =>
      'إضافات Claude Code';

  @override
  String get settingsPluginsMarketplaceCatalogLoading => 'جارٍ تحميل الإضافات…';

  @override
  String get settingsPluginsMarketplaceSourceInfoLabel =>
      'معلومات مصدر الاكتشاف';

  @override
  String get settingsPluginsMarketplaceSourceInfoTitle =>
      'يستخدم الاكتشاف متاجر GitHub';

  @override
  String get settingsPluginsMarketplaceSourceInfoDescription =>
      'تأكد من قدرة مساحة العمل هذه على الوصول إلى GitHub. قد تفشل فهارس الإضافات وتفاصيلها وتثبيتها عند عدم توفر GitHub.';

  @override
  String settingsPluginsMarketplaceExpandGroup(num count) {
    return 'عرض $count أخرى';
  }

  @override
  String settingsPluginsMarketplaceShowMore(num count) {
    return 'عرض $count أخرى';
  }

  @override
  String settingsPluginsMarketplaceHiddenInstalledCount(num count) {
    return '+$count أخرى';
  }

  @override
  String get settingsPluginsInstalledMarketplaceTitle => 'المثبّتة من المتاجر';

  @override
  String get settingsPluginsInstalledMarketplaceUninstall =>
      'إلغاء تثبيت الإضافة';

  @override
  String get settingsPluginsDetailUninstall => 'إلغاء التثبيت';

  @override
  String get settingsPluginsDetailUpdate => 'تحديث';

  @override
  String settingsPluginsDetailUpdateAvailable(String version) {
    return 'تحديث متاح: v⁨$version⁩';
  }

  @override
  String get settingsPluginsDetailVersionChanged => 'يتوفر إصدار مختلف';

  @override
  String get settingsPluginsDetailUpdateNewSessionsNote =>
      'يسري في الجلسات الجديدة';

  @override
  String get settingsPluginsCheckForUpdates => 'التحقق من التحديثات';

  @override
  String settingsPluginsCheckForUpdatesFound(num count) {
    return 'عُثر على $count تحديثات إضافات متاحة';
  }

  @override
  String get settingsPluginsCheckForUpdatesNone =>
      'كل الإضافات المثبّتة محدّثة';

  @override
  String get settingsPluginsListUpdateAvailable => 'تحديث';

  @override
  String get settingsPluginsListVersionChanged => 'تغيّر';

  @override
  String get settingsPluginsRestore => 'استعادة';

  @override
  String get settingsPluginsRestorableBuiltinsTitle =>
      'استعادة الإضافات المدمجة';

  @override
  String settingsPluginsUninstallConfirmTitle(String name) {
    return 'إلغاء تثبيت ⁨$name⁩؟';
  }

  @override
  String get settingsPluginsUninstallConfirmDescription =>
      'يزيل هذا الملفات المخزنة مؤقتًا للإضافة ومجلد بياناتها وأي إعدادات محفوظة. لا يمكن التراجع عن ذلك.';

  @override
  String get settingsPluginsUninstallConfirm => 'إلغاء التثبيت';

  @override
  String get settingsPluginsDetailEmpty => 'اختر إضافة لعرض التفاصيل.';

  @override
  String get settingsPluginsDetailEnabled => 'مفعّلة';

  @override
  String get settingsPluginsDetailDisabled => 'معطّلة';

  @override
  String get settingsPluginsDetailNotInstalled => 'غير مثبّتة';

  @override
  String get settingsPluginsDetailComponents => 'المكوّنات';

  @override
  String get settingsPluginsDetailDescription => 'الوصف';

  @override
  String get settingsPluginsDetailSource => 'المصدر';

  @override
  String settingsPluginsDetailSourceFrom(String source) {
    return 'من ⁨$source⁩';
  }

  @override
  String get settingsPluginsDetailDetails => 'التفاصيل';

  @override
  String get settingsPluginsDetailWarnings => 'التحذيرات';

  @override
  String get settingsPluginsDetailInstallation => 'التثبيت';

  @override
  String get settingsPluginsDetailStatus => 'الحالة';

  @override
  String get settingsPluginsDetailMoreDetails => 'تفاصيل متقدمة';

  @override
  String get settingsPluginsDetailComponentsEmpty => 'لا مكوّنات';

  @override
  String get settingsPluginsDetailComponentsWhenEnabled =>
      'فعّل الإضافة لعرض مكوّناتها.';

  @override
  String get settingsPluginsDetailComponentAgent => 'الوكلاء';

  @override
  String get settingsPluginsDetailComponentCommand => 'الأوامر';

  @override
  String get settingsPluginsDetailComponentSkill => 'المهارات';

  @override
  String get settingsPluginsDetailComponentHook => 'الخطافات';

  @override
  String get settingsPluginsDetailComponentMcp => 'خوادم MCP';

  @override
  String get settingsPluginsDetailComponentLsp => 'خوادم LSP';

  @override
  String get settingsPluginsDetailComponentUnknown => 'المكوّنات غير متاحة';

  @override
  String get settingsPluginsDetailConfiguration => 'الإعدادات';

  @override
  String get settingsPluginsDetailHooks => 'الخطافات';

  @override
  String get settingsPluginsDetailHookAsync => 'غير متزامن';

  @override
  String get settingsPluginsDetailHookCommand => 'الأمر';

  @override
  String get settingsPluginsDetailHookDefaultMatcher => 'المطابِق الافتراضي';

  @override
  String get settingsPluginsDetailHookDiagnosticOnly => 'للتشخيص فقط';

  @override
  String get settingsPluginsDetailHookRunnable => 'قابل للتشغيل';

  @override
  String get settingsPluginsDetailHookShell => 'الصدفة';

  @override
  String get settingsPluginsDetailHookSourcePath => 'المصدر';

  @override
  String get settingsPluginsDetailHookStatusMessage => 'الحالة';

  @override
  String get settingsPluginsDetailHookTimeout => 'المهلة';

  @override
  String get settingsPluginsDetailHookTimeoutMs => 'المهلة';

  @override
  String get settingsPluginsDetailMcpServers => 'خوادم MCP';

  @override
  String get settingsPluginsDetailRootPath => 'المسار الجذر';

  @override
  String get settingsPluginsDetailInstallPath => 'مسار التثبيت';

  @override
  String get settingsPluginsDetailInstalledAt => 'تاريخ التثبيت';

  @override
  String get settingsPluginsDetailNone => 'لا شيء';

  @override
  String get settingsPluginsDetailHooksUnavailable =>
      'تفاصيل الخطافات غير مكشوفة في بروتوكول الإضافات الحالي.';

  @override
  String get settingsPluginsDetailInstallForFullDetails =>
      'ثبّت الإضافة لعرض قائمة المكوّنات الكاملة عندما تكشفها بيئة التشغيل.';

  @override
  String get settingsPluginsMarketplaceAllMarketplaces => 'كل المتاجر';

  @override
  String get settingsPluginsMarketplaceSectionTitle => 'تصفح الإضافات';

  @override
  String get settingsPluginsMarketplaceBack => 'رجوع';

  @override
  String get settingsPluginsMarketplaceGet => 'احصل عليها';

  @override
  String get settingsPluginsMarketplaceInstalling => 'جارٍ التثبيت…';

  @override
  String get settingsPluginsInstallProgressManifest => 'جارٍ جلب المتجر…';

  @override
  String get settingsPluginsInstallProgressDownload => 'جارٍ التنزيل…';

  @override
  String get settingsPluginsInstallProgressExtract => 'جارٍ الاستخراج…';

  @override
  String get settingsPluginsInstallProgressEnable => 'جارٍ تفعيل الإضافة…';

  @override
  String get settingsPluginsMarketplaceComponentsLoading =>
      'جارٍ تحميل المكوّنات…';

  @override
  String get settingsPluginsMarketplaceComponentsError =>
      'تعذّر تحميل قائمة المكوّنات. تُعرض المعلومات المتاحة فقط.';

  @override
  String get settingsPluginsMarketplaceComponentsRetry => 'إعادة المحاولة';

  @override
  String get settingsPluginsMarketplaceComponentsEmpty =>
      'هذه الإضافة لا تعلن عن مكوّنات، أو تعذّرت قراءتها.';

  @override
  String get settingsPluginsConfigTitle => 'الإعدادات';

  @override
  String get settingsPluginsConfigRequired => 'مطلوب';

  @override
  String get settingsPluginsConfigSave => 'حفظ الإعدادات';

  @override
  String get settingsPluginsConfigShowSecret => 'إظهار السر';

  @override
  String get settingsPluginsConfigHideSecret => 'إخفاء السر';

  @override
  String get settingsPluginsConfigClearSecret => 'مسح السر المحفوظ';

  @override
  String get settingsPluginsConfigUndoClearSecret => 'الإبقاء على السر المحفوظ';

  @override
  String get settingsPluginsConfigRestoreOption => 'استعادة القيمة الموروثة';

  @override
  String get settingsPluginsConfigUndoRestoreOption =>
      'الإبقاء على تجاوز مساحة العمل';

  @override
  String get settingsPluginsConfigSensitiveUnavailable =>
      'التخزين الآمن مطلوب قبل إمكانية ضبط هذه القيمة.';

  @override
  String get settingsPluginsImportOpen => 'استيراد الإضافات من وكلاء خارجيين';

  @override
  String get settingsPluginsImportTitle => 'استيراد إضافات وكيل خارجي';

  @override
  String get settingsPluginsImportScanning =>
      'جارٍ فحص الإضافات القابلة للاستيراد...';

  @override
  String get settingsPluginsImportEmpty =>
      'لم يُعثر على إضافات قابلة للاستيراد. تحقق من مجلدات إضافات الوكيل الخارجي وأعد الفحص.';

  @override
  String get settingsPluginsImportScopeLabel => 'النطاق';

  @override
  String get settingsPluginsImportScopeGlobal => 'عام';

  @override
  String get settingsPluginsImportScopeProject => 'المشروع';

  @override
  String get settingsPluginsImportScopeEmpty => 'لا إضافات في هذا النطاق.';

  @override
  String get settingsPluginsImportSelectAll => 'تحديد الكل';

  @override
  String get settingsPluginsImportClearAll => 'مسح الكل';

  @override
  String settingsPluginsImportSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsPluginsImportExpandSource => 'عرض الإضافات';

  @override
  String get settingsPluginsImportCollapseSource => 'إخفاء الإضافات';

  @override
  String get settingsPluginsImportSelectSource =>
      'تحديد كل الإضافات من هذا المصدر';

  @override
  String get settingsPluginsImportDeselectSource =>
      'إلغاء تحديد كل الإضافات من هذا المصدر';

  @override
  String get settingsPluginsImportSkipReasonTargetExists => 'المجلد موجود';

  @override
  String get settingsPluginsImportSkipReasonSameNameExists => 'الإضافة موجودة';

  @override
  String get settingsPluginsImportStart => 'استيراد الإضافات المحددة';

  @override
  String get settingsPluginsImportTargetLabel => 'وجهة الاستيراد';

  @override
  String get settingsPluginsImportTargetGlobal => 'الاستيراد إلى العام';

  @override
  String get settingsPluginsImportTargetProject => 'الاستيراد إلى المشروع';

  @override
  String get settingsPluginsImportModeLabel => 'وضع الاستيراد';

  @override
  String get settingsPluginsImportModeHelp => 'مساعدة وضع الاستيراد';

  @override
  String get settingsPluginsImportModeCopy => 'نسخ';

  @override
  String get settingsPluginsImportModeSymlink => 'رابط رمزي';

  @override
  String get settingsPluginsImportModeCopyDescription =>
      'انسخ مجلد الإضافة كاملًا إلى Reev وسجّله في plugins.dirs. لن تتزامن التغييرات اللاحقة في مجلد الوكيل الخارجي تلقائيًا.';

  @override
  String get settingsPluginsImportModeSymlinkDescription =>
      'أنشئ رابط مجلد إلى إضافة الوكيل الخارجي وسجّله في plugins.dirs. يتابع Reev تغييرات المصدر لاحقًا، لكن تعتمد الإضافة على بقاء مسار ذلك المصدر متاحًا.';

  @override
  String get settingsPluginsImportImporting => 'جارٍ استيراد الإضافات إلى Reev';

  @override
  String get settingsPluginsImportImported => 'تم الاستيراد';

  @override
  String get settingsPluginsImportSkipped => 'تم التخطي';

  @override
  String get settingsPluginsImportFailed => 'فشل';

  @override
  String get settingsPluginsImportResultList => 'نتائج الإضافات';

  @override
  String get settingsPluginsImportResultEmpty =>
      'لم تُعد العملية أي نتائج للإضافات.';

  @override
  String get settingsPluginsImportFinish => 'تم';

  @override
  String get settingsCommandsTitle => 'الأوامر';

  @override
  String get settingsCommandsDescription =>
      'أدر ملفات أوامر .md لوكيل Reev. يمكن استدعاء الأوامر بـ /command-name في المحادثة.';

  @override
  String get settingsCommandsSourceFilterLabel => 'مرشح المصدر';

  @override
  String get settingsCommandsSourceZcodeAgent => 'وكيل Reev';

  @override
  String get settingsCommandsAdd => 'جديد';

  @override
  String get settingsCommandsAddNew => 'أمر جديد';

  @override
  String get settingsCommandsAddDescription =>
      'املأ اسم الأمر والتعليمات ثم احفظ للعودة إلى القائمة.';

  @override
  String get settingsCommandsEdit => 'تعديل الأمر';

  @override
  String get settingsCommandsEditDescription =>
      'عدّل الأمر ثم احفظ للعودة إلى القائمة.';

  @override
  String get settingsCommandsBackToList => 'رجوع';

  @override
  String get settingsCommandsDeleteTitle => 'حذف الأمر';

  @override
  String settingsCommandsDeleteDescription(String name) {
    return 'هل تريد حذف الأمر «⁨$name⁩»؟ لا يمكن التراجع عن هذا الإجراء.';
  }

  @override
  String get settingsCommandsEmpty => 'لا أوامر للمستخدم';

  @override
  String get settingsCommandsSearchPlaceholder => 'ابحث في الأوامر...';

  @override
  String get settingsCommandsGroupLocal => 'أوامر المستخدم';

  @override
  String get settingsCommandsGroupPlugin => 'أوامر الإضافات';

  @override
  String get settingsCommandsOpenUserCommandsFolder =>
      'فتح مجلد أوامر المستخدم';

  @override
  String get settingsCommandsNoDescription => 'لا وصف';

  @override
  String get settingsCommandsFormNameLabel => 'الاسم';

  @override
  String get settingsCommandsFormNamePlaceholder => 'my-command';

  @override
  String get settingsCommandsFormDescriptionLabel => 'الوصف (اختياري)';

  @override
  String get settingsCommandsFormDescriptionPlaceholder =>
      'وصف قصير يظهر في منتقي الأوامر';

  @override
  String get settingsCommandsFormArgumentHintLabel =>
      'تلميح المعاملات (اختياري)';

  @override
  String get settingsCommandsFormArgumentHintPlaceholder => 'مثل <file-path>';

  @override
  String get settingsCommandsFormPromptLabel => 'التعليمات';

  @override
  String get settingsCommandsFormPromptPlaceholder =>
      'اكتب التعليمات التي ستُرسل عند استدعاء هذا الأمر...';

  @override
  String settingsCommandsFormValidationNameLength(String max, String min) {
    return 'يجب أن يكون الطول بين ⁨$min⁩ و⁨$max⁩';
  }

  @override
  String get settingsCommandsFormValidationNameCharacters =>
      'يسمح فقط بالأحرف والأرقام والشرطات والشرطات السفلية';

  @override
  String get settingsCommandsFormValidationPromptRequired => 'التعليمات مطلوبة';

  @override
  String get settingsCommandsImportOpen => 'استيراد الأوامر من وكلاء خارجيين';

  @override
  String get settingsCommandsImportAction => 'استيراد';

  @override
  String get settingsCommandsImportTitle => 'استيراد أوامر وكيل خارجي';

  @override
  String get settingsCommandsImportScanning =>
      'جارٍ فحص الأوامر القابلة للاستيراد...';

  @override
  String get settingsCommandsImportEmpty =>
      'لم يُعثر على أوامر قابلة للاستيراد. تحقق من مجلدات أوامر الوكيل الخارجي وأعد الفحص.';

  @override
  String get settingsCommandsImportScopeLabel => 'النطاق';

  @override
  String get settingsCommandsImportScopeGlobal => 'عام';

  @override
  String get settingsCommandsImportScopeProject => 'المشروع';

  @override
  String get settingsCommandsImportScopeEmpty => 'لا أوامر في هذا النطاق.';

  @override
  String get settingsCommandsImportSelectAll => 'تحديد الكل';

  @override
  String get settingsCommandsImportClearAll => 'مسح الكل';

  @override
  String settingsCommandsImportSelectionCount(String selected, num total) {
    return '⁨$selected⁩/$total محدد';
  }

  @override
  String get settingsCommandsImportExpandSource => 'عرض الأوامر';

  @override
  String get settingsCommandsImportCollapseSource => 'إخفاء الأوامر';

  @override
  String get settingsCommandsImportSelectSource =>
      'تحديد كل الأوامر من هذا المصدر';

  @override
  String get settingsCommandsImportDeselectSource =>
      'إلغاء تحديد كل الأوامر من هذا المصدر';

  @override
  String get settingsCommandsImportSkipReasonTargetExists => 'الملف موجود';

  @override
  String get settingsCommandsImportSkipReasonSameNameExists => 'الاسم موجود';

  @override
  String get settingsCommandsImportStart => 'استيراد الأوامر المحددة';

  @override
  String get settingsCommandsImportTargetLabel => 'وجهة الاستيراد';

  @override
  String get settingsCommandsImportTargetGlobal => 'الاستيراد إلى العام';

  @override
  String get settingsCommandsImportTargetProject => 'الاستيراد إلى المشروع';

  @override
  String get settingsCommandsImportModeLabel => 'وضع الاستيراد';

  @override
  String get settingsCommandsImportModeHelp => 'مساعدة وضع الاستيراد';

  @override
  String get settingsCommandsImportModeCopy => 'نسخ';

  @override
  String get settingsCommandsImportModeSymlink => 'رابط رمزي';

  @override
  String get settingsCommandsImportModeCopyDescription =>
      'انسخ ملف الأمر إلى Reev. لن تتزامن التغييرات اللاحقة في ملف الوكيل الخارجي تلقائيًا.';

  @override
  String get settingsCommandsImportModeSymlinkDescription =>
      'أنشئ رابط ملف إلى أمر الوكيل الخارجي. يتابع Reev تغييرات المصدر لاحقًا، لكن يعتمد الأمر على بقاء مسار ذلك المصدر متاحًا.';

  @override
  String get settingsCommandsImportImporting => 'جارٍ استيراد الأوامر إلى Reev';

  @override
  String get settingsCommandsImportImported => 'تم الاستيراد';

  @override
  String get settingsCommandsImportSkipped => 'تم التخطي';

  @override
  String get settingsCommandsImportFailed => 'فشل';

  @override
  String get settingsCommandsImportResultList => 'نتائج الأوامر';

  @override
  String get settingsCommandsImportResultEmpty =>
      'لم تُعد العملية أي نتائج للأوامر.';

  @override
  String get settingsCommandsImportFinish => 'تم';

  @override
  String get settingsHooksReviewTrust => 'موثوق';

  @override
  String get settingsHooksReviewNotice =>
      'يمكن للخطافات أن تعمل خارج صندوق الحماية، لذا نطلب منك مراجعة أي خطافات ثُبّتت أو عُدّلت مؤخرًا';

  @override
  String get settingsHooksReviewUnavailable =>
      'لا يستطيع هذا الاتصال الوثوق بهذا الخطاف.';

  @override
  String get settingsHooksReviewReasonReviewSuperseded =>
      'حُدّثت المراجعة، يرجى التأكيد مرة أخرى';

  @override
  String get settingsHooksReviewReasonSnapshotMismatch =>
      'تغيّر إعداد الخطاف، المراجعة مطلوبة';

  @override
  String get settingsHooksReviewReasonBundleChanged =>
      'تغيّر إعداد الخطاف، المراجعة مطلوبة';

  @override
  String get settingsHooksReviewReasonConfigUnreadable =>
      'تعذّرت قراءة إعداد الخطاف';

  @override
  String get settingsHooksReviewReasonConfigWriteFailed =>
      'فشلت كتابة إعداد الخطاف';

  @override
  String get settingsHooksReviewReasonConfigRebuildFailed =>
      'فشلت إعادة بناء إعداد الخطاف';

  @override
  String get settingsHooksReviewReasonTrustStoreCorrupt =>
      'مخزن الثقة تالف، المراجعة مطلوبة';

  @override
  String get settingsHooksReviewReasonBlockedByPolicy => 'محجوب بسبب السياسة';

  @override
  String get settingsHooksReviewReasonPolicyRequiresPretrust =>
      'تتطلب السياسة ثقة مسبقة';

  @override
  String get settingsHooksReviewReasonInteractionTimeout =>
      'انتهت مهلة المراجعة';

  @override
  String get settingsHooksReviewReasonHostUnavailable =>
      'لا يستطيع هذا الاتصال مراجعة هذا الخطاف';

  @override
  String get settingsHooksReviewReasonRejected => 'رُفض الطلب';

  @override
  String get settingsHooksTitle => 'الخطافات';

  @override
  String get settingsWorkspaceFileSearchTitle => 'نطاق البحث في مساحة العمل';

  @override
  String get settingsWorkspaceFileSearchDescription =>
      'عدّل قواعد .zcodeignore (بصيغة gitignore) التي تحدد نطاق البحث عن ملفات مساحة العمل. تسري عند البحث التالي بعد الحفظ.';

  @override
  String get settingsWorkspaceFileSearchTemplateHint =>
      '.zcodeignore غير موجود بعد: المحتوى أدناه معاينة أولية (نسخة من .gitignore مع استثناءات افتراضية)؛ ولا يُكتب في مساحة العمل إلا بعد الحفظ.';

  @override
  String get settingsWorkspaceFileSearchEditorLabel =>
      'محرر قواعد تجاهل البحث في مساحة العمل';

  @override
  String get settingsWorkspaceFileSearchSave => 'حفظ';

  @override
  String get settingsWorkspaceFileSearchSaved =>
      'تم الحفظ؛ يسري عند البحث التالي';

  @override
  String get settingsWorkspaceFileSearchSaveFailed => 'فشل الحفظ؛ راجع السجلات';

  @override
  String get settingsWorkspaceFileSearchLoadFailed =>
      'فشل تحميل قواعد التجاهل؛ راجع السجلات';

  @override
  String get settingsWorkspaceFileSearchResync => 'مزامنة من .gitignore';

  @override
  String get settingsWorkspaceFileSearchRestoreDefaults =>
      'استعادة القواعد الافتراضية';

  @override
  String get settingsWorkspaceFileSearchTransformFailed =>
      'فشل تطبيق عملية القسم؛ راجع السجلات';

  @override
  String get settingsWorkspaceFileSearchReveal => 'إظهار موقع الملف';

  @override
  String get settingsWorkspaceFileSearchRevealHint =>
      'احفظ أولًا؛ يوجد .zcodeignore في جذر مساحة العمل';

  @override
  String get settingsWorkspaceFileSearchUnsaved => 'تغييرات غير محفوظة';

  @override
  String get settingsWorkspaceFileSearchNoWorkspace =>
      'لا توجد مساحة عمل مفتوحة، لذا لا يمكن ضبط قواعد تجاهل البحث.';

  @override
  String get settingsHooksDescription =>
      'أدر خطافات دورة حياة المهمة لتنفيذ الأوامر تلقائيًا عند أحداث محددة.';

  @override
  String get settingsHooksEnabled => 'مفعّل';

  @override
  String get settingsHooksDisabled => 'معطّل';

  @override
  String get settingsHooksScopeUnknown => 'النطاق غير معروف';

  @override
  String get settingsHooksAdd => 'خطاف جديد';

  @override
  String get settingsHooksEdit => 'تعديل الخطاف';

  @override
  String get settingsHooksDelete => 'حذف الخطاف';

  @override
  String settingsHooksDeleteDescription(String event) {
    return 'حذف خطاف ⁨$event⁩؟';
  }

  @override
  String get settingsHooksEmpty => 'لا خطافات مُعدّة';

  @override
  String get settingsHooksMatchAll => 'مطابقة الكل';

  @override
  String get settingsHooksSessionSnapshot =>
      'تسري تغييرات الخطافات على الجلسات الجديدة.';

  @override
  String get settingsHooksGroupConfigured => 'الخطافات المُعدّة';

  @override
  String get settingsHooksGroupCompatibility => 'متاحة للاستيراد';

  @override
  String get settingsHooksGroupPlugins => 'خطافات الإضافات';

  @override
  String get settingsHooksGroupInstalled => 'المثبّتة';

  @override
  String get settingsHooksGroupLegacy => 'قديمة';

  @override
  String get settingsHooksImport => 'استيراد';

  @override
  String get settingsHooksImported => 'تم استيراد الخطاف';

  @override
  String get settingsHooksEvent => 'الحدث';

  @override
  String get settingsHooksType => 'مشغّل الخطاف';

  @override
  String get settingsHooksTypeProcess => 'عملية';

  @override
  String get settingsHooksTypeCommand => 'أمر صدفة';

  @override
  String get settingsHooksMatcher => 'المطابِق';

  @override
  String get settingsHooksCommand => 'الأمر';

  @override
  String get settingsHooksTimeout => 'المهلة (بالثواني)';

  @override
  String get settingsHooksSearchPlaceholder => 'ابحث في الخطافات...';

  @override
  String get settingsHooksSearchEmpty => 'لا خطافات تطابق بحثك.';

  @override
  String get settingsHooksBackToList => 'رجوع';

  @override
  String get settingsHooksMatcherPlaceholder => 'مثل ⁨Write⁩, ⁨Edit⁩, ⁨Bash⁩';

  @override
  String get settingsHooksMatcherHint =>
      'اتركه فارغًا لمطابقة كل مدخلات هذا الحدث.';

  @override
  String get settingsHooksCommandPlaceholder => 'مثل echo \"Hello from hook\"';

  @override
  String get settingsHooksArgs => 'المعاملات';

  @override
  String get settingsHooksArgsPlaceholder => 'معامل argv واحد في كل سطر';

  @override
  String get settingsHooksArgsHint => 'معامل argv واحد في كل سطر.';

  @override
  String get settingsHooksShell => 'الصدفة';

  @override
  String get settingsHooksShellPlaceholder => 'افتراضي النظام';

  @override
  String get settingsHooksAsync => 'التشغيل في الخلفية';

  @override
  String get settingsHooksStatusMessage => 'رسالة الحالة';

  @override
  String get settingsHooksStatusMessagePlaceholder =>
      'مثل جارٍ فحص مساحة العمل';

  @override
  String get settingsHooksTimeoutHint => 'المهلة بالثواني';

  @override
  String get settingsHooksCustomJson => 'JSON للحقول المخصصة';

  @override
  String get settingsHooksCustomJsonObjectError =>
      'يجب أن تكون الحقول المخصصة كائن JSON.';

  @override
  String get settingsHooksCustomJsonParseError =>
      'فشل تحليل JSON للحقول المخصصة.';

  @override
  String get settingsPluginsZcodeOnly => 'وكيل Reev فقط';

  @override
  String get settingsSyncDialogTitle => 'استيراد الإعدادات';

  @override
  String get settingsSyncDialogDescription =>
      'ستُستورد العناصر المفقودة فقط. ستُتخطى الإعدادات الموجودة تلقائيًا.';

  @override
  String get settingsSyncActionSkip => 'ليس الآن';

  @override
  String get settingsSyncActionRescan => 'فحص مرة أخرى';

  @override
  String get settingsSyncActionRescanning => 'جارٍ الفحص...';

  @override
  String get settingsSyncActionImportSelected => 'استيراد المحدد';

  @override
  String get settingsSyncActionImporting => 'جارٍ الاستيراد...';

  @override
  String get settingsSyncActionFinish => 'ابدأ استخدام Reev';

  @override
  String get settingsSyncAgentZcode => 'وكيل Reev';

  @override
  String get settingsSyncAgentClaudeCode => 'Claude Code';

  @override
  String get settingsSyncAgentCodexCli => 'Codex CLI';

  @override
  String get settingsSyncAgentOpenCode => 'OpenCode';

  @override
  String get settingsSyncAgentOpenClaw => 'OpenClaw';

  @override
  String get settingsSyncAgentAugment => 'Augment';

  @override
  String get settingsSyncAgentContinue => 'متابعة';

  @override
  String get settingsSyncAgentGoose => 'Goose';

  @override
  String get settingsSyncAgentQwenCode => 'Qwen Code';

  @override
  String get settingsSyncAgentQode => 'Qoder';

  @override
  String get settingsSyncAgentQodeCn => 'Qoder CN';

  @override
  String get settingsSyncAgentWindsurf => 'Windsurf';

  @override
  String get settingsSyncAgentTrae => 'Trae';

  @override
  String get settingsSyncAgentTraeCn => 'Trae CN';

  @override
  String get settingsSyncAgentKiroCli => 'Kiro CLI';

  @override
  String get settingsSyncAgentRoo => 'Roo Code';

  @override
  String get settingsSyncAgentCodeBuddy => 'CodeBuddy';

  @override
  String get settingsSyncAgentAgents => '‎.agents المشترك';

  @override
  String get settingsSyncCategoryProviders => 'المزوّدون';

  @override
  String get settingsSyncCategoryProvidersDescription =>
      'النماذج وبيانات الاعتماد';

  @override
  String get settingsSyncCategorySkills => 'المهارات';

  @override
  String get settingsSyncCategorySkillsDescription =>
      'انسخ مسارات SKILL.md المحلية من الوكلاء الخارجيين';

  @override
  String get settingsSyncCategoryDefaultDescription =>
      'إعدادات قابلة للاستيراد.';

  @override
  String settingsSyncSelectionSelectedCategoryCount(num count) {
    return 'المحدد $count';
  }

  @override
  String get settingsSyncSelectionReloading =>
      'جارٍ تحديث الإعدادات القابلة للاستيراد...';

  @override
  String get settingsSyncSelectionSelectAll => 'تحديد الكل';

  @override
  String get settingsSyncSelectionClearAll => 'مسح الكل';

  @override
  String get settingsSyncStatusPending => 'معلّق';

  @override
  String get settingsSyncStatusRunning => 'جارٍ الاستيراد';

  @override
  String get settingsSyncStatusSuccess => 'اكتمل';

  @override
  String get settingsSyncStatusSkipped => 'تم التخطي';

  @override
  String get settingsSyncStatusFailed => 'فشل';

  @override
  String get settingsSyncImportingTitle => 'جارٍ استيراد الإعدادات';

  @override
  String get settingsSyncImportingProgressLabel => 'التقدم الإجمالي';

  @override
  String settingsSyncImportingCurrentTask(String agent, String category) {
    return 'الحالي: ⁨$agent / $category⁩';
  }

  @override
  String get settingsSyncImportingFinalizing => 'جارٍ إنهاء نتائج الاستيراد...';

  @override
  String settingsSyncImportingSummarySuccess(num count) {
    return 'اكتمل $count';
  }

  @override
  String settingsSyncImportingSummarySkipped(num count) {
    return 'تم تخطي $count';
  }

  @override
  String settingsSyncImportingSummaryFailed(num count) {
    return 'فشل $count';
  }

  @override
  String get settingsSyncCompleteTitle => 'اكتمل استيراد الإعدادات';

  @override
  String settingsSyncCompleteSummary(
      String failedCount, String skippedCount, String successCount) {
    return 'تم استيراد ⁨$successCount⁩ عناصر، وتخطي ⁨$skippedCount⁩، وفشل ⁨$failedCount⁩.';
  }

  @override
  String get settingsSyncCompleteFinished => 'انتهت عملية الاستيراد.';

  @override
  String get settingsSyncDiscoveryTitle => 'عُثر على إعدادات قابلة للاستيراد';

  @override
  String get settingsSyncDiscoveryDescription =>
      'لم تعد إعدادات الوكلاء القابلة للاستيراد تُفحص تلقائيًا.';

  @override
  String get settingsSyncDiscoveryHelper =>
      'ستُستورد العناصر المفقودة فقط ولن تُستبدل إعدادات Reev الحالية.';

  @override
  String settingsSyncDiscoveryAgentCount(num count) {
    return 'الوكلاء المكتشفون: $count';
  }

  @override
  String settingsSyncDiscoveryCategoryCount(num count) {
    return 'الفئات المكتشفة: $count';
  }

  @override
  String settingsSyncDiscoveryError(String error) {
    return 'فشل الفحص: ⁨$error⁩';
  }

  @override
  String get settingsSyncDiscoveryContinue => 'متابعة';

  @override
  String get onboardingDialogTitle => 'مرحبًا بك في Reev';

  @override
  String get onboardingDialogDescription => 'اختر كيف تبدأ جلستك الأولى.';

  @override
  String get onboardingWizardLabel => 'دليل الترحيل';

  @override
  String get onboardingWelcomeEyebrow => 'إعداد التشغيل الأول';

  @override
  String get onboardingWelcomeTitle => 'مرحبًا بك في Reev';

  @override
  String get onboardingWelcomeStart => 'ابدأ Reev';

  @override
  String get onboardingWelcomeMigrate => 'دليل الترحيل';

  @override
  String get onboardingWelcomeHelper =>
      'استورد إعدادات الأدوات الحالية الآن، أو تخطَّ وتابع لاحقًا من الإعدادات.';

  @override
  String get onboardingStepSession => 'الجلسات';

  @override
  String get onboardingStepSkillsImport => 'المهارات';

  @override
  String get onboardingStepMcpImport => 'خوادم MCP';

  @override
  String get onboardingStepPluginsImport => 'الإضافات';

  @override
  String get onboardingStepCommandsImport => 'الأوامر';

  @override
  String get onboardingStepAgentsFile => 'AGENTS.md';

  @override
  String get onboardingStepAgentSettings => 'إعدادات الوكيل';

  @override
  String get onboardingStepMigration => 'الترحيل';

  @override
  String get onboardingStepDescriptionSession =>
      'راجع ما وجدناه واختر الجلسات ومساحات العمل المراد ترحيلها.';

  @override
  String get onboardingStepDescriptionSkillsImport =>
      'استورد المهارات المحددة من الوكلاء الخارجيين قبل الترحيل النهائي.';

  @override
  String get onboardingStepDescriptionMcpImport =>
      'استورد تعريفات خوادم MCP المحددة من إعدادات الوكلاء الخارجيين.';

  @override
  String get onboardingStepDescriptionPluginsImport =>
      'استورد الإضافات المحددة من الوكلاء الخارجيين قبل الترحيل النهائي.';

  @override
  String get onboardingStepDescriptionCommandsImport =>
      'استورد الأوامر المحددة من الوكلاء الخارجيين قبل الترحيل النهائي.';

  @override
  String get onboardingStepDescriptionAgentSettings =>
      'اختر مزوّدي أي وكلاء تريد جلبهم.';

  @override
  String get onboardingStepDescriptionMigration =>
      'ابدأ الترحيل وانتظر بينما يستورد Reev اختياراتك.';

  @override
  String get onboardingSessionsEmpty =>
      'لا توجد مساحات عمل بعد. افحص السجل المحلي، ثم اختر مساحات العمل المراد ترحيلها.';

  @override
  String get onboardingSessionsUnlimited => 'غير محدود';

  @override
  String get onboardingSessionsChooseWorkspace => 'اختر مساحة عمل';

  @override
  String get onboardingAgentSettingsEmpty =>
      'لا شيء للاستيراد الآن. افحص مرة أخرى أو تابع دون ترحيل.';

  @override
  String get onboardingAgentSettingsProvidersToggleAllAria =>
      'تحديد المزوّدين أو إلغاء تحديدهم لكل الوكلاء';

  @override
  String onboardingAgentSettingsCategoryToggleAllAria(String category) {
    return 'تحديد ⁨$category⁩ أو إلغاء تحديده لكل الوكلاء';
  }

  @override
  String get onboardingAgentsFileCopyTitle => 'نسخ CLAUDE.md إلى AGENTS.md';

  @override
  String get onboardingAgentsFileSourceLabel => 'المصدر';

  @override
  String get onboardingAgentsFileTargetLabel => 'الهدف';

  @override
  String get onboardingAgentsFileLoading => 'جارٍ الفحص...';

  @override
  String get onboardingAgentsFileMissingSource =>
      'تعذّر العثور على ~/.claude/CLAUDE.md، لذا لا يمكن ترحيل ذاكرة مستخدم Claude.';

  @override
  String onboardingAgentsFileError(String error) {
    return 'تعذّر فحص حالة ترحيل AGENTS.md: ⁨$error⁩';
  }

  @override
  String get onboardingAgentsFileConfirmTitle => 'استبدال AGENTS.md الافتراضي؟';

  @override
  String onboardingAgentsFileConfirmDescription(String source, String target) {
    return 'سيقوم Reev بنسخ ⁨$source⁩ إلى ⁨$target⁩.\nإذا كان ملف الهدف موجودًا بالفعل، فسيُستبدل إعداد AGENTS الافتراضي لـ Reev.';
  }

  @override
  String get onboardingAgentsFileConfirmAction => 'استبدال وترحيل';

  @override
  String get onboardingFinishSummaryLabelImported => 'تم الاستيراد';

  @override
  String get onboardingFinishSummaryLabelSkipped => 'تم التخطي';

  @override
  String get onboardingFinishSummaryLabelFailed => 'فشل';

  @override
  String get onboardingFooterHelper =>
      'يمكنك التخطي في أي وقت واستئناف الترحيل لاحقًا من الإعدادات.';

  @override
  String get onboardingActionContinue => 'متابعة';

  @override
  String get onboardingActionBeginMigration => 'بدء الترحيل';

  @override
  String onboardingMigrationProgress(String progress) {
    return 'جارٍ الترحيل... ⁨$progress%⁩';
  }

  @override
  String get onboardingMigrationReady => 'جارٍ تجهيز خطة الترحيل...';

  @override
  String get onboardingMigrationConfirmCloseTitle =>
      'الترحيل لا يزال قيد التشغيل';

  @override
  String get onboardingMigrationConfirmCloseDescription =>
      'ترحيل السجل لا يزال جاريًا. الإغلاق الآن سيقطع عملية الاستيراد الحالية. هل تريد الإغلاق على أي حال؟';

  @override
  String get onboardingMigrationConfirmCloseConfirm => 'إغلاق على أي حال';

  @override
  String get onboardingFinishDone => 'اكتمل الترحيل';

  @override
  String get onboardingFinishReady => 'راجع ما تم استيراده قبل المتابعة.';

  @override
  String onboardingFinishCurrentWorkspace(String workspace) {
    return 'جارٍ ترحيل الجلسات من ⁨$workspace⁩';
  }

  @override
  String get onboardingFinishCurrentAgentsFile => 'جارٍ ترحيل AGENTS.md';

  @override
  String get onboardingFinishCurrentSettings => 'جارٍ استيراد إعدادات الوكيل';

  @override
  String get onboardingFinishSummarySessions => 'ترحيل الجلسات';

  @override
  String onboardingFinishSummarySessionsDetail(
      String failed, String imported, String skipped) {
    return 'تم استيراد ⁨$imported⁩، وتخطي ⁨$skipped⁩، وفشل ⁨$failed⁩.';
  }

  @override
  String get onboardingFinishSummarySettings => 'استيراد الإعدادات';

  @override
  String get onboardingFinishSummaryAgentsFile => 'AGENTS.md';

  @override
  String onboardingFinishSummarySettingsDetail(
      String failed, String imported, String skipped) {
    return 'تم استيراد ⁨$imported⁩، وتخطي ⁨$skipped⁩، وفشل ⁨$failed⁩.';
  }

  @override
  String get chatEmptyTitle => 'ابدأ محادثة';

  @override
  String chatEmptyDescription(String workspace) {
    return 'ابدأ مهمة جديدة في ⁨$workspace⁩';
  }

  @override
  String get chatEmptyDescriptionBeforeWorkspace => 'ابدأ مهمة جديدة في';

  @override
  String get chatEmptyDescriptionAfterWorkspace => '';

  @override
  String get chatEmptyGreetingMorningEarly => 'صباح الخير، جاهز لك';

  @override
  String get chatEmptyGreetingMorning => 'صباح الخير، كيف أساعدك؟';

  @override
  String get chatEmptyGreetingNoon => 'استراحة الظهيرة؟';

  @override
  String get chatEmptyGreetingAfternoon => 'طاب يومك! اترك الباقي لي.';

  @override
  String get chatEmptyGreetingEvening => 'مساء الخير، عمل رائع اليوم';

  @override
  String get chatEmptyGreetingLateNight => 'الوقت متأخر، اعتنِ بنفسك.';

  @override
  String get chatDraftSuggestedPromptRecentCommits =>
      'مراجعة الإيداعات خلال آخر 7 أيام';

  @override
  String get chatDraftSuggestedPromptRecentCommitsPrompt =>
      'راجع إيداعات Git خلال آخر 7 أيام في مساحة العمل هذه، ولخّص التغييرات الرئيسية، وحدّد المخاطر المحتملة.';

  @override
  String get chatDraftSuggestedPromptCreatePdf => 'إنشاء ملف PDF';

  @override
  String get chatDraftSuggestedPromptCreatePdfPrompt =>
      'أنشئ مستند PDF استنادًا إلى محتويات مساحة العمل الحالية.';

  @override
  String get chatDraftSuggestedPromptPluginDocumentSkills => 'مهارات المستندات';

  @override
  String get chatDraftSuggestedPromptPluginGithub => 'Github';

  @override
  String chatDraftSuggestedPromptPluginUnavailable(String pluginLabel) {
    return 'إضافة ⁨$pluginLabel⁩ غير مفعّلة أو غير مثبّتة';
  }

  @override
  String get chatDraftSuggestedPromptPluginFlowInstalling =>
      'جارٍ تثبيت الإضافة…';

  @override
  String get chatDraftSuggestedPromptPluginFlowEnabling =>
      'جارٍ تفعيل الإضافة…';

  @override
  String get chatDraftSuggestedPromptPluginFlowChecking =>
      'جارٍ فحص حالة الإضافة…';

  @override
  String chatDraftSuggestedPromptPluginFlowInstallConfirmation(
      String pluginLabel) {
    return 'تثبيت إضافة ⁨$pluginLabel⁩';
  }

  @override
  String chatDraftSuggestedPromptPluginFlowEnableConfirmation(
      String pluginLabel) {
    return 'تفعيل إضافة ⁨$pluginLabel⁩';
  }

  @override
  String get chatDraftSuggestedPromptPluginFlowConfirm => 'تأكيد';

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallSucceeded =>
      'نجح التثبيت';

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallFailed =>
      'فشل تثبيت الإضافة';

  @override
  String chatDraftSuggestedPromptPluginFlowInstallFailureToast(
      String error, String pluginLabel) {
    return 'تعذّر تثبيت ⁨$pluginLabel: $error⁩';
  }

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallTimedOut =>
      'انتهت مهلة التثبيت';

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallReturnedEmpty =>
      'لم تُعَد أي إضافة مثبّتة';

  @override
  String get chatDraftSuggestedPromptPluginFlowEnableSucceeded =>
      'تم تفعيل الإضافة بنجاح';

  @override
  String get chatDraftSuggestedPromptPluginFlowEnableFailed =>
      'فشل تفعيل الإضافة';

  @override
  String get chatEmptyNewRemoteConnection => 'اتصال بعيد جديد…';

  @override
  String chatRemoteFolderRestored(String device, String project) {
    return 'تمت العودة إلى ⁨$device⁩ · ⁨$project⁩';
  }

  @override
  String get chatRemoteFolderConfirm => 'اختيار المجلد';

  @override
  String get chatRemoteFolderUnresolved =>
      'لا يوجد مشروع محدد لهذا المجلد. اختر مجلدًا آخر أو ألغِ.';

  @override
  String get chatEmptyCreateProjectOnDevice => 'إنشاء مشروع على هذا الجهاز';

  @override
  String get chatEmptyWorkspaceMenu => 'اختيار مساحة العمل';

  @override
  String get chatEmptySelectProject => 'اختيار مشروع';

  @override
  String get chatEmptyWorkOutsideProject => 'العمل خارج مشروع';

  @override
  String get chatEmptyDetachProject => 'إزالة المشروع المحدد حاليًا';

  @override
  String get chatEmptyWorkspaceSearchPlaceholder => 'ابحث عن مشاريع أو أجهزة';

  @override
  String get chatEmptyWorkspaceSearchEmpty => 'لا توجد مشاريع مطابقة';

  @override
  String get chatEmptyCliMenu => 'اختيار CLI';

  @override
  String get chatEmptyHome => 'الرئيسية';

  @override
  String get chatEmptyCreateWorkspaceTitle => 'إنشاء مساحة عمل';

  @override
  String get chatEmptyCreateWorkspacePlaceholder => 'اسم مساحة العمل';

  @override
  String chatEmptyCreateWorkspaceLocationHint(String path) {
    return 'الموقع: ⁨$path⁩';
  }

  @override
  String get chatEmptyCreateWorkspaceErrorRequired => 'اسم مساحة العمل مطلوب.';

  @override
  String get chatEmptyCreateWorkspaceErrorSeparator =>
      'لا يمكن أن يحتوي اسم مساحة العمل على / أو \\.';

  @override
  String get chatEmptyCreateWorkspaceErrorCreateFailed =>
      'تعذّر إنشاء مساحة العمل.';

  @override
  String get chatEmptyResultTitle => 'لا توجد مخرجات مرئية';

  @override
  String get chatEmptyResultDescription =>
      'انتهت هذه المهمة دون أي محتوى محادثة. ربما أُوقفت قبل أن ينتج النموذج ردًا.';

  @override
  String get chatPlaceholderNewTask =>
      'اسأل Reev أي شيء، @ لإضافة سياق، / للأوامر أو القدرات';

  @override
  String get chatPlaceholderNewTaskMobile =>
      'اسأل Reev أي شيء، @ لإضافة سياق، / للأوامر أو القدرات';

  @override
  String get chatPlaceholderFollowUpAsk => 'اطلب تعديلات إضافية';

  @override
  String get chatPlaceholderFollowUpQueue =>
      'واصل الكتابة لإضافة تعديلات إلى الطابور';

  @override
  String get chatPlaceholderLoading => 'جارٍ تهيئة المهمة...';

  @override
  String get chatAttachmentsDragHint => 'أفلِت لإضافة مرفقات';

  @override
  String get chatComposerWorkspaceFileDragHint =>
      'أفلِت لذكر هذا الملف أو المجلد';

  @override
  String get chatSend => 'إرسال';

  @override
  String get chatScrollToBottom => 'التمرير إلى الأسفل';

  @override
  String get chatMessageEdit => 'تعديل';

  @override
  String get chatMessageSentByScheduledTask => 'أرسلتها مهمة مجدولة';

  @override
  String get chatMessageRestore => 'استعادة';

  @override
  String get chatMessageCopy => 'نسخ';

  @override
  String get chatMessageCopyCopied => 'تم النسخ';

  @override
  String get chatMessageCopyRequiresFull => 'حمّل الرسالة كاملة قبل النسخ';

  @override
  String get chatMessageLike => 'إعجاب';

  @override
  String get chatMessageLiked => 'تم الإعجاب';

  @override
  String get chatMessageDislike => 'عدم إعجاب';

  @override
  String get chatMessageDisliked => 'تم عدم الإعجاب';

  @override
  String get chatMessageFork => 'تفريع';

  @override
  String get chatMessageReadAloud => 'قراءة بصوت عالٍ';

  @override
  String get chatMessageStopReading => 'إيقاف القراءة';

  @override
  String get chatMessageForking => 'جارٍ التفريع...';

  @override
  String get chatMessageForkUnavailable => 'التفريع بعد انتهاء المهمة';

  @override
  String get chatMessageForkUnsupported => 'الوكيل الحالي لا يدعم التفريع بعد';

  @override
  String chatMessageForkFailed(String error) {
    return 'تعذّر تفريع الجلسة: ⁨$error⁩';
  }

  @override
  String get chatMessageForkDerivedFrom => 'مفرّعة من محادثة';

  @override
  String get chatMessageForkDerivedFromMissing =>
      'مفرّعة من محادثة أقدم (فُقدت معلومات التتبع)';

  @override
  String get chatMessageForkParentMissing => 'المحادثة المصدر لم تعد موجودة';

  @override
  String get chatMessageForkNoCheckpoint => 'لم يُعثر على نقطة حفظ التفريع';

  @override
  String get chatMessageForkTargetMessageMissing =>
      'الرسالة المصدر لم تعد موجودة في المحادثة';

  @override
  String get chatHooksLabel => 'الخطافات';

  @override
  String get chatHooksSourceUser => 'المستخدم';

  @override
  String get chatHooksSourceProject => 'مساحة العمل';

  @override
  String get chatHooksSourcePlugin => 'إضافة';

  @override
  String get chatHooksStateRunning => 'قيد التشغيل';

  @override
  String get chatHooksStateCompleted => 'مكتمل';

  @override
  String get chatHooksStateBlocked => 'محظور';

  @override
  String get chatHooksStateFailed => 'فشل';

  @override
  String get chatHooksStateCancelled => 'ملغى';

  @override
  String get chatHooksStateTimedOut => 'انتهت المهلة';

  @override
  String chatMessageMailboxFrom(String sessionId) {
    return 'رسالة جديدة من ⁨$sessionId⁩';
  }

  @override
  String get chatMessageExpand => 'توسيع';

  @override
  String get chatMessageCollapse => 'طيّ';

  @override
  String get chatUserInputEpilogueLabel => 'تعليمات محرك مسار العمل';

  @override
  String chatMessageBodyPreviewNotice(String fullBytes, String previewBytes) {
    return 'هذا الرد كبير. يتم عرض معاينة فقط (⁨$previewBytes / $fullBytes⁩).';
  }

  @override
  String get chatMessageBodyPreviewLoadFull => 'عرض الرسالة كاملة';

  @override
  String get chatMessageBodyPreviewLoading => 'جارٍ التحميل...';

  @override
  String get chatMessageBodyPreviewRetry => 'فشل التحميل، أعد المحاولة';

  @override
  String get chatMessageToolSliceLoadMore =>
      'تحميل المزيد من استدعاءات الأدوات';

  @override
  String get chatMessageToolSliceLoading => 'جارٍ التحميل...';

  @override
  String get chatMessageToolSliceRetry => 'فشل التحميل، أعد المحاولة';

  @override
  String chatMessageToolSnapshotNotice(
      String fullBytes, String previewBytes, String toolCount) {
    return '⁨$toolCount⁩ استدعاء أداة (⁨$fullBytes⁩) في المجموع، المعروض معاينة ⁨$previewBytes⁩.';
  }

  @override
  String get chatMessageToolSnapshotLoadAll => 'تحميل كل بيانات الأدوات';

  @override
  String get chatMessageToolSnapshotLoading => 'جارٍ التحميل...';

  @override
  String get chatMessageToolSnapshotRetry => 'فشل التحميل، أعد المحاولة';

  @override
  String chatMessageTimeYesterday(String time) {
    return 'أمس ⁨$time⁩';
  }

  @override
  String get chatMessageRetry => 'إعادة المحاولة';

  @override
  String chatHistoryWorkingFor(num duration) {
    return 'يعمل منذ $duration';
  }

  @override
  String get chatWorkingIndicatorLabel => 'يعمل';

  @override
  String chatHistoryWorkedFor(num duration) {
    return 'عمل لمدة $duration';
  }

  @override
  String get chatHistoryWorked => 'عمل';

  @override
  String get chatTopicPreparationPreparing => 'جارٍ تجهيز المواد';

  @override
  String get chatTopicPreparationWaitingStop => 'بانتظار توقف التشغيل الحالي';

  @override
  String get chatTopicPreparationFailed => 'فشل تجهيز المواد';

  @override
  String get chatTopicPreparationRetry => 'إعادة المحاولة';

  @override
  String get chatHistoryTopicInterrupted => 'قوطع برسالة جديدة';

  @override
  String get chatHistoryStopped => 'تم الإيقاف';

  @override
  String get chatHistoryDurationDay => 'ي';

  @override
  String get chatHistoryDurationHour => 'س';

  @override
  String get chatHistoryDurationMinute => 'د';

  @override
  String get chatHistoryDurationSecond => 'ث';

  @override
  String get chatStop => 'إيقاف';

  @override
  String get chatStopShort => 'إيقاف';

  @override
  String get chatPromptEnhanceTitle => 'تحسين الطلب';

  @override
  String get chatPromptEnhanceDescription =>
      'حسّن المسودة الحالية باستخدام إعداد النموذج المحدد.';

  @override
  String get chatPromptEnhanceCancel => 'إلغاء التحسين';

  @override
  String get chatPromptEnhanceCancelDescription =>
      'انقر مرة أخرى لإلغاء تحسين الطلب الحالي.';

  @override
  String get chatPromptEnhanceCancelled => 'تم إلغاء تحسين الطلب';

  @override
  String get chatPromptEnhanceEmpty => 'اكتب طلبًا قبل تحسينه';

  @override
  String get chatPromptEnhanceUnsupported =>
      'النموذج المحدد لا يوفّر حاليًا إعدادًا مباشرًا للتحسين.';

  @override
  String get chatPromptEnhanceError => 'فشل تحسين الطلب. حاول مرة أخرى.';

  @override
  String chatPromptEnhanceErrorWithDetail(String error) {
    return 'فشل تحسين الطلب: ⁨$error⁩';
  }

  @override
  String get chatQueueEnqueue => 'إضافة الرسالة إلى الطابور';

  @override
  String chatQueueTitle(num count) {
    return 'الرسائل في الطابور ($count)';
  }

  @override
  String get chatQueueDrag => 'اسحب لإعادة الترتيب';

  @override
  String get chatQueueSendNow => 'توجيه';

  @override
  String get chatQueueRunNow => 'تشغيل الآن';

  @override
  String get chatQueueEdit => 'تعديل';

  @override
  String get chatQueueEditDraftConflict =>
      'أرسل المسودة الحالية أو امسحها قبل تعديل رسالة في الطابور.';

  @override
  String get chatQueueEditRestoreFailed =>
      'تعذّرت إعادة الرسالة إلى مربع الكتابة. حاول مرة أخرى.';

  @override
  String get chatQueueRemove => 'إزالة الرسالة من الطابور';

  @override
  String get chatQueueTurnSteerSteering => 'جارٍ توجيه المحادثة';

  @override
  String get chatQueuePausedStopped =>
      'تم إيقاف الطابور مؤقتًا لأنك أوقفت الرد الحالي';

  @override
  String get chatQueuePausedError => 'تم إيقاف الطابور مؤقتًا لأن الرد فشل';

  @override
  String get chatQueuePausedGeneric => 'الطابور متوقف مؤقتًا';

  @override
  String get chatQueueResume => 'متابعة';

  @override
  String get chatQueueResumeDescription =>
      'تابع إرسال العناصر في الطابور بالترتيب';

  @override
  String get chatQueueSendConfirmTitle => 'إرسال الرسالة؟';

  @override
  String get chatQueueSendConfirmClear => 'مسح الطابور';

  @override
  String get chatQueueSendConfirmKeep => 'إرسال الرسالة';

  @override
  String get chatMessageTurnSteerGuided => 'تم توجيه المحادثة';

  @override
  String get chatMessageTurnSteerPending => 'بانتظار توجيه التشغيل الحالي…';

  @override
  String get chatFollowupGuideCurrent => 'توجيه التشغيل الحالي';

  @override
  String get chatFollowupSendNow => 'إرسال الآن';

  @override
  String get chatFollowupAddToQueue => 'إضافة إلى الطابور';

  @override
  String chatModelChangeNoticeChanged(String fromModel, String toModel) {
    return 'تم التبديل من ⁨$fromModel⁩ إلى ⁨$toModel⁩';
  }

  @override
  String get chatPreparing => 'جارٍ التجهيز...';

  @override
  String get chatRemoteGenerating => 'جهاز آخر يرسل رسالة...';

  @override
  String get chatReasoningThinking => 'يفكّر';

  @override
  String get chatReasoningThought => 'فكّر';

  @override
  String get chatReasoningDurationFewSeconds => 'بضع ثوانٍ';

  @override
  String chatContextUsage(num total, String used) {
    return 'استخدام السياق ⁨$used⁩ من $total';
  }

  @override
  String get chatContextUsageTitle => 'نوافذ السياق';

  @override
  String get chatContextUsageDescription =>
      'يشترك نص الطلب واستدعاءات الأدوات والردود في نافذة السياق هذه.';

  @override
  String get chatContextUsageCacheHitRate => 'متوسط معدل إصابة الذاكرة المؤقتة';

  @override
  String get chatContextUsageBreakdown => 'مصادر السياق';

  @override
  String get chatContextUsageBreakdownMessages => 'الرسائل';

  @override
  String get chatContextUsageBreakdownSystemPrompt => 'تعليمات النظام';

  @override
  String get chatContextUsageBreakdownMetaUserContext => 'السياق الوصفي';

  @override
  String get chatContextUsageBreakdownSkills => 'المهارات';

  @override
  String get chatContextUsageBreakdownToolPrompt => 'طلب الأدوات';

  @override
  String get chatContextUsageBreakdownSystemTools => 'أدوات النظام';

  @override
  String get chatContextUsageBreakdownMcpTools => 'أدوات MCP';

  @override
  String get chatContextUsageBreakdownMemoryInstructions =>
      'الذاكرة والتعليمات';

  @override
  String get chatContextUsageBreakdownSummary => 'الملخص';

  @override
  String get chatContextUsageBreakdownUnavailable => 'غير محسوب';

  @override
  String get chatContextUsageBreakdownFailed => 'تعذّر تحميل التفصيل';

  @override
  String get chatContextUsageBreakdownEstimate =>
      'تقدير من الطلب المجمّع، وليس عدًّا من المزوّد';

  @override
  String get chatContextUsageProviderCaption =>
      'المستخدم في الطلب الأخير بحسب عدّ المزوّد (الإدخال وقراءة الذاكرة المؤقتة وكتابتها)';

  @override
  String get chatContextUsageEstimateCaption =>
      'مقدّر محليًا بعد الضغط، وليس عدًّا من المزوّد';

  @override
  String get chatContextUsageNoProviderCount =>
      'لا يوجد عدّ من المزوّد بعد. لم يُقس شيء في هذه الجلسة';

  @override
  String get chatContextUsageCompress => 'ضغط';

  @override
  String chatContextUsageCompressDescription(String command) {
    return 'أرسل ⁨$command⁩ لضغط السياق الحالي';
  }

  @override
  String get tokenDebugOpen => 'فتح تصحيح الرموز';

  @override
  String get tokenDebugColumnTps => 'TPS (رمز/ث)';

  @override
  String get tokenDebugTpsDescription =>
      'رموز المخرجات ÷ الثواني من أول رمز مخرجات حتى اكتمال الطلب';

  @override
  String get developerToolsLoadError =>
      'تعذّرت قراءة بيانات التصحيح. جارٍ إعادة المحاولة؛ وقد تكون السجلات السابقة قديمة.';

  @override
  String get tokenDebugTitle => 'تصحيح الرموز';

  @override
  String get tokenDebugSummaryRequests => 'الطلبات الرئيسية';

  @override
  String get tokenDebugSummaryAverage => 'متوسط الإصابة';

  @override
  String get tokenDebugSummaryInput => 'إجمالي المدخلات';

  @override
  String get tokenDebugSummaryCacheRead => 'إجمالي قراءة الذاكرة المؤقتة';

  @override
  String get tokenDebugColumnRound => 'الجولة';

  @override
  String get tokenDebugColumnInput => 'المدخلات';

  @override
  String get tokenDebugColumnOutput => 'المخرجات';

  @override
  String get tokenDebugColumnTotal => 'الإجمالي';

  @override
  String get tokenDebugColumnReasoning => 'الاستدلال';

  @override
  String get tokenDebugColumnCacheRead => 'قراءة الذاكرة المؤقتة';

  @override
  String get tokenDebugColumnCacheWrite => 'كتابة الذاكرة المؤقتة';

  @override
  String get tokenDebugColumnHitRate => 'معدل الإصابة';

  @override
  String get tokenDebugEmpty => 'لا توجد سجلات رموز للجلسة الرئيسية بعد';

  @override
  String get developerToolsTitle => 'أدوات المطوّر';

  @override
  String get developerToolsTokenSection => 'تصحيح الرموز';

  @override
  String get developerToolsNetworkSection => 'حالة الشبكة';

  @override
  String get developerToolsNetworkEmpty =>
      'لا توجد سجلات لحالة شبكة النماذج بعد';

  @override
  String get developerToolsNetworkModel => 'النموذج';

  @override
  String get developerToolsNetworkProvider => 'المزوّد';

  @override
  String get developerToolsNetworkAttempt => 'المحاولة';

  @override
  String get developerToolsNetworkHttp => 'HTTP';

  @override
  String get developerToolsNetworkDuration => 'المدة';

  @override
  String get developerToolsNetworkRetryDelay => 'تأخير إعادة المحاولة';

  @override
  String developerToolsNetworkRequestHeaders(num count) {
    return 'ترويسات الطلب ($count)';
  }

  @override
  String developerToolsNetworkResponseHeaders(num count) {
    return 'ترويسات الاستجابة ($count)';
  }

  @override
  String get developerToolsNetworkNoHeaders => 'لم تُسجَّل أي ترويسات';

  @override
  String get developerToolsNetworkStatusStarted => 'بدأ الطلب';

  @override
  String get developerToolsNetworkStatusCompleted => 'اكتمل الطلب';

  @override
  String get developerToolsNetworkStatusFailed => 'فشل الطلب';

  @override
  String get developerToolsNetworkStatusRetry => 'تمت جدولة إعادة المحاولة';

  @override
  String get developerToolsNetworkStatusStalled => 'توقف التدفق';

  @override
  String get chatContextCompactionStarted => 'جارٍ ضغط السياق';

  @override
  String chatContextCompactionRetrying(String attempt, String maxAttempts) {
    return 'إعادة محاولة ضغط السياق (⁨$attempt/$maxAttempts⁩)';
  }

  @override
  String get chatContextCompactionSkipped => 'السياق محدّث؛ لا حاجة إلى ضغط';

  @override
  String get chatContextCompactionCompleted => 'تم ضغط السياق';

  @override
  String chatModelChangeSwitched(String from, String to) {
    return 'تم تبديل النموذج ⁨$from⁩ إلى ⁨$to⁩';
  }

  @override
  String chatModelChangeUsing(String model) {
    return 'استخدام ⁨$model⁩';
  }

  @override
  String get chatContextCompactionCompletedAuto => 'تم ضغط السياق تلقائيًا';

  @override
  String get chatContextCompactionFailed => 'فشل ضغط السياق';

  @override
  String get chatContextCompactionInterrupted => 'توقف ضغط السياق';

  @override
  String get chatContextCompactionRetry => 'إعادة المحاولة';

  @override
  String get chatGoalVerificationChecking => 'جارٍ التحقق من الهدف';

  @override
  String get chatGoalVerificationIncomplete => 'الهدف غير مكتمل، سنواصل';

  @override
  String get chatGoalVerificationComplete => 'اكتمل الهدف، جارٍ إنهاء المهمة';

  @override
  String get chatGoalVerificationCancelled => 'توقف التحقق من الهدف';

  @override
  String get chatGoalVerificationOpenSummary => 'توسيع الملخص';

  @override
  String get chatGoalBannerLabel => 'الهدف';

  @override
  String chatApiRetryStatus(String attempt, String maxRetries) {
    return 'جارٍ إعادة الاتصال... ⁨$attempt/$maxRetries⁩';
  }

  @override
  String get chatTargetTitle => 'الهدف';

  @override
  String get chatTargetStatusActive => 'نشط';

  @override
  String get chatTargetStatusPaused => 'متوقف مؤقتًا';

  @override
  String get chatTargetStatusBudgetLimited => 'محدود بالميزانية';

  @override
  String get chatTargetStatusComplete => 'تم';

  @override
  String get chatTargetPause => 'إيقاف الهدف مؤقتًا';

  @override
  String get chatTargetResume => 'استئناف الهدف';

  @override
  String get chatTargetClear => 'مسح الهدف';

  @override
  String get chatSummaryPanelTitle => 'الحالة';

  @override
  String get chatSummaryPanelDurationHours => 'س';

  @override
  String get chatSummaryPanelDurationMinutes => 'د';

  @override
  String get chatSummaryPanelDurationSeconds => 'ث';

  @override
  String get chatSummaryPanelShowMini => 'الطيّ إلى كبسولة';

  @override
  String get chatSummaryPanelShowPanel => 'توسيع الحالة';

  @override
  String get chatSummaryPanelDisplayMode => 'وضع عرض لوحة الحالة';

  @override
  String get chatSummaryPanelDisplayModeAuto => 'توسيع تلقائي';

  @override
  String get chatSummaryPanelDisplayModeExpanded => 'موسّعة دائمًا';

  @override
  String get chatSummaryPanelDisplayModeCollapsed => 'مطوية دائمًا';

  @override
  String get chatSummaryPanelRunningBackgroundTasks =>
      'المهام قيد التشغيل في الخلفية';

  @override
  String get chatSummaryPanelStopRunningBackgroundTask =>
      'إيقاف المهمة قيد التشغيل في الخلفية';

  @override
  String get chatSummaryPanelOpenRunningSubagentSession =>
      'فتح جلسة الوكيل الفرعي';

  @override
  String get chatComposerBackgroundWorksTooltipTerminal =>
      'فتح الطرفيات قيد التشغيل';

  @override
  String get chatComposerBackgroundWorksTooltipAgent =>
      'فتح الوكلاء قيد التشغيل';

  @override
  String get chatComposerBackgroundWorksTooltipWorkflow =>
      'فتح مسارات العمل قيد التشغيل';

  @override
  String get chatComposerBackgroundWorksTooltipWorkflowDetails =>
      'فتح تفاصيل مسار العمل';

  @override
  String get chatComposerBackgroundWorksTooltipMixed =>
      'فتح الطرفيات والوكلاء قيد التشغيل';

  @override
  String chatComposerBackgroundWorksAriaLabel(
      String bashCount, num count, String subagentCount, String workflowCount) {
    return 'فتح المهام الخلفية قيد التشغيل: ⁨$bashCount⁩ ⁨Bash⁩، ⁨$workflowCount⁩ مسار عمل، ⁨$subagentCount⁩ وكيل فرعي، $count في المجموع';
  }

  @override
  String chatSummaryPanelGoalIterationValue(num count) {
    return 'التكرار $count';
  }

  @override
  String chatSummaryPanelTodoGoalIterationGroup(num count) {
    return 'التكرار $count';
  }

  @override
  String get chatSummaryPanelTodoSessionGroup => 'الجلسة';

  @override
  String get chatStatusPanelEnvironment => 'أدوات Git';

  @override
  String get chatStatusPanelChanges => 'التغييرات';

  @override
  String get chatStatusPanelBranch => 'الفرع';

  @override
  String get chatStatusPanelCommitPush => 'إيداع / دفع';

  @override
  String get chatStatusPanelClean => 'نظيف';

  @override
  String get chatStatusPanelGoal => 'الهدف';

  @override
  String get chatStatusPanelSessionPlans => 'الخطط';

  @override
  String get chatStatusPanelPlanFallback => 'خطة';

  @override
  String chatStatusPanelOpenPlan(String title) {
    return 'فتح الخطة: ⁨$title⁩';
  }

  @override
  String get chatStatusPanelTodo => 'التقدّم';

  @override
  String chatStatusPanelTodoCompletedExpanded(num count) {
    return 'إخفاء $count مكتملة';
  }

  @override
  String chatStatusPanelTodoCompletedFold(num count) {
    return '$count مكتملة';
  }

  @override
  String chatStatusPanelTodoEarlierFold(num count) {
    return '$count سابقة';
  }

  @override
  String chatStatusPanelTodoLaterFold(num count) {
    return '$count لاحقة';
  }

  @override
  String chatStatusPanelTodoWaitingExpanded(num count) {
    return 'إخفاء $count منتظرة';
  }

  @override
  String chatStatusPanelTodoWaitingFold(num count) {
    return '$count منتظرة';
  }

  @override
  String get chatStatusPanelTerminals => 'الطرفيات';

  @override
  String get chatStatusPanelAgents => 'الوكلاء';

  @override
  String get chatStatusPanelWorkflows => 'مسارات العمل';

  @override
  String get chatStatusPanelRunningStop => 'إيقاف';

  @override
  String get chatToolbarConnectionSwitchFailed =>
      'تعذّر تبديل الاتصال. اختر مرة أخرى لإعادة المحاولة.';

  @override
  String get chatToolbarCombinedProvider => 'المزوّد';

  @override
  String get chatToolbarCombinedModels => 'النماذج';

  @override
  String get chatToolbarCombinedEffort => 'الجهد';

  @override
  String get chatToolbarCombinedSelectModel => 'اختيار النموذج';

  @override
  String get chatToolbarModelLabel => 'اختيار النموذج';

  @override
  String get chatToolbarDraftConfigWriteFailed =>
      'فشل تحديث الإعداد. حاول مرة أخرى.';

  @override
  String get chatToolbarModelDescription =>
      'اختر النموذج الذي تستخدمه هذه المهمة. يفتح الاختصار قائمة النماذج.';

  @override
  String chatAgentSwitchSwitchTo(String provider) {
    return '⁨$provider⁩';
  }

  @override
  String chatAgentSwitchSuccess(String provider) {
    return 'تم التبديل إلى ⁨$provider⁩';
  }

  @override
  String get chatAgentSwitchFailed => 'تعذّر تبديل الوكيل';

  @override
  String get chatToolbarModelManageModels => 'إدارة النماذج';

  @override
  String get chatToolbarModelSearchPlaceholder => 'بحث في النماذج...';

  @override
  String get chatToolbarModelEmpty => 'لم يُعثر على نماذج';

  @override
  String get chatToolbarModelSwitchStageSettingModel => 'جارٍ تبديل النموذج...';

  @override
  String get chatToolbarModelSwitchStageFallbackConfigOption =>
      'الرجوع إلى واجهة خيارات الإعداد...';

  @override
  String get chatToolbarModelSwitchStageApplyingCustomProvider =>
      'جارٍ تطبيق مزوّد النموذج المخصص...';

  @override
  String get chatToolbarModelSwitchStageRestartingRuntime =>
      'جارٍ إعادة تشغيل بيئة تشغيل النموذج...';

  @override
  String get chatToolbarModelSwitchStageSyncingSession =>
      'جارٍ مزامنة نموذج الجلسة...';

  @override
  String get chatToolbarModelSwitchStagePersistingWorkspace =>
      'جارٍ حفظ النموذج الافتراضي لمساحة العمل...';

  @override
  String get chatToolbarModelSwitchLockedByRunningTask =>
      'توجد مهمة قيد التشغيل. أنهِها قبل تبديل مزوّدي النماذج.';

  @override
  String get chatToolbarModelSwitchLockedByRunningTaskShort => 'مشغول';

  @override
  String get chatGoalRunningBlocked => 'حدّد هدفًا بعد انتهاء المهمة الحالية.';

  @override
  String get chatGoalPlanModeBlocked =>
      'الهدف غير متاح في وضع التخطيط. بدّل الوضع للمتابعة.';

  @override
  String get chatSlashAppPlanLabel => 'وضع التخطيط';

  @override
  String get chatSlashAppPlanDescription => 'تفعيل وضع التخطيط';

  @override
  String get chatCompactRunningBlocked =>
      'اضغط السياق بعد انتهاء المهمة الحالية.';

  @override
  String get chatCompactQueued =>
      'تمت إضافة الضغط إلى الطابور وسيعمل بالترتيب.';

  @override
  String get chatCompactDuplicateBlocked =>
      'عملية ضغط قيد التشغيل أو في الطابور بالفعل.';

  @override
  String get chatModelSwitchContextWindowGuardTitle =>
      'اضغط السياق قبل تبديل النماذج';

  @override
  String chatModelSwitchContextWindowGuardDescription(
      String modelName, String target, String used) {
    return 'استخدمت هذه المحادثة ⁨$used⁩ رمزًا، وهو يتجاوز سياق ⁨$modelName⁩ المتاح البالغ ⁨$target⁩ رمزًا بعد حجز أقصى مخرجات.\nاضغط المحادثة الحالية بالنموذج الحالي أولًا. إذا اتسع السياق المضغوط، فسيواصل Reev تبديل النموذج.';
  }

  @override
  String get chatModelSwitchContextWindowGuardCompress => 'ضغط';

  @override
  String get chatModelSwitchContextWindowGuardRunningBlocked =>
      'استخدمت هذه المحادثة سياقًا أكبر من السياق المتاح للنموذج المستهدف بعد حجز أقصى مخرجات. يجب ضغط المحادثة قبل تبديل النموذج، لكن المهمة الحالية لا تزال قيد التشغيل وضغط السياق غير متاح.';

  @override
  String get chatModelSwitchContextWindowGuardStillTooLarge =>
      'بعد الضغط، لا يزال السياق المستخدم في هذه المحادثة أكبر من السياق المتاح للنموذج المستهدف بعد حجز أقصى مخرجات. تم إلغاء تبديل النموذج.';

  @override
  String get chatToolbarModeLabel => 'تبديل الوضع';

  @override
  String get chatToolbarComputerUseLabel => 'استخدام الحاسوب';

  @override
  String get chatToolbarComputerUseTooltipIdle =>
      'استخدام الحاسوب خامل، وسيبدأ تلقائيًا عند أول استخدام';

  @override
  String get chatToolbarComputerUseTooltipStarting =>
      'جارٍ تفعيل إضافة استخدام الحاسوب…';

  @override
  String get chatToolbarComputerUseTooltipReady =>
      'استخدام الحاسوب جاهز، صِف فقط ما تريد أن يفعله Reev';

  @override
  String get chatToolbarComputerUseTooltipPermissionRequired =>
      'أذونات macOS ناقصة، انقر للمنح';

  @override
  String get chatToolbarComputerUseTooltipError =>
      'فشل تفعيل استخدام الحاسوب. أعد تشغيل تطبيق Reev وحاول مرة أخرى، أو اطلب من Reev فحص السجلات';

  @override
  String get chatToolbarComputerUseTooltipSessionBusy =>
      'توجد محادثة قيد التشغيل. لا يمكن تبديل استخدام الحاسوب الآن، حاول مرة أخرى بعد انتهائها.';

  @override
  String get chatToolbarModeDescription =>
      'بدّل وضع الأذونات والتنفيذ للمهمة، مثل الافتراضي أو التخطيط أو قبول التعديلات.';

  @override
  String get chatToolbarThoughtLevelLabel => 'جهد الاستدلال';

  @override
  String get chatToolbarThoughtLevelTooltip => 'مستوى التفكير';

  @override
  String get chatToolbarThoughtLevelPlaceholder => 'اختر مستوى الاستدلال';

  @override
  String get chatToolbarThoughtLevelDescription =>
      'اضبط مقدار تفكير الوكيل قبل الإجابة. الجهد الأعلى أكثر ثباتًا عادةً لكنه أبطأ.';

  @override
  String get chatToolbarThoughtLevelValueOff => 'متوقف';

  @override
  String get chatToolbarThoughtLevelValueOn => 'مفعّل';

  @override
  String get chatToolbarThoughtLevelValueMinimal => 'أدنى';

  @override
  String get chatToolbarThoughtLevelValueLow => 'منخفض';

  @override
  String get chatToolbarThoughtLevelValueMedium => 'متوسط';

  @override
  String get chatToolbarThoughtLevelValueHigh => 'مرتفع';

  @override
  String get chatToolbarThoughtLevelValueXhigh => 'مرتفع جدًا';

  @override
  String get chatToolbarThoughtLevelValueMax => 'أقصى';

  @override
  String get chatToolbarThoughtLevelValueUltra => 'فائق';

  @override
  String get chatLongRunningExpand => 'توسيع لوحة التشغيل الطويل';

  @override
  String get chatLongRunningCollapse => 'طيّ لوحة التشغيل الطويل';

  @override
  String chatLongRunningElapsedSeconds(num seconds) {
    return 'قيد التشغيل منذ $seconds ث';
  }

  @override
  String chatLongRunningElapsedMinutesSeconds(num minutes, num seconds) {
    return 'قيد التشغيل منذ $minutes د $seconds ث';
  }

  @override
  String get chatToolCallStatusPending => 'معلّق';

  @override
  String get chatToolCallStatusRunning => 'قيد التشغيل';

  @override
  String get chatToolCallStatusCompleted => 'مكتمل';

  @override
  String get chatToolCallStatusFailed => 'فشل';

  @override
  String get chatToolCallStatusDenied => 'مرفوض';

  @override
  String get chatToolCallStatusStopped => 'متوقف';

  @override
  String get chatToolCallExpandDetails => 'توسيع تفاصيل الأداة';

  @override
  String get chatToolCallCollapseDetails => 'طيّ تفاصيل الأداة';

  @override
  String get chatToolCallPreviewFailed => 'تعذّر تحميل المعاينة';

  @override
  String get chatToolCallPreviewUnavailable => 'المعاينة غير متاحة';

  @override
  String get chatToolCallLoading => 'جارٍ التحميل...';

  @override
  String get chatToolCallPlanFile => 'ملف الخطة';

  @override
  String get chatToolCallResult => 'النتيجة';

  @override
  String get chatToolCallMcpCallDetails => 'عرض تفاصيل الاستدعاء';

  @override
  String get chatToolCallMcpResult => 'النتيجة';

  @override
  String get chatToolCallMcpCopyResult => 'نسخ النتيجة';

  @override
  String get chatToolCallMcpWrapLines => 'تبديل التفاف الأسطر';

  @override
  String get chatToolCallMcpDescription => 'الوصف';

  @override
  String get chatToolCallMcpParameters => 'المعاملات';

  @override
  String get chatToolCallToolCall => 'استدعاء أداة';

  @override
  String get chatToolCallKindRead => 'قراءة';

  @override
  String get chatToolCallKindWebFetch => 'جلب';

  @override
  String get chatToolCallWebFetchFetching => 'جارٍ الجلب';

  @override
  String get chatToolCallKindSearch => 'بحث';

  @override
  String get chatToolCallKindWrite => 'كتابة';

  @override
  String get chatToolCallKindEdit => 'تعديل';

  @override
  String get chatToolCallKindDelete => 'حذف';

  @override
  String get chatToolCallKindTerminal => 'الطرفية';

  @override
  String get chatToolCallKindSkill => 'مهارة';

  @override
  String get chatToolCallKindSessionContext => 'سياق الجلسة';

  @override
  String get chatToolCallKindNodeRepl => 'Node.js';

  @override
  String get chatToolCallKindMessage => 'رسالة';

  @override
  String get chatToolCallKindResponse => 'رد';

  @override
  String get chatToolCallKindTaskOutput => 'مخرجات المهمة';

  @override
  String get chatToolCallKindTaskStop => 'إيقاف المهمة';

  @override
  String get chatToolCallKindTodo => 'المهام المطلوبة';

  @override
  String get chatToolCallGoalLabel => 'الهدف';

  @override
  String get chatToolCallEditWriting => 'جارٍ الكتابة';

  @override
  String get chatToolCallEditWrote => 'تمت الكتابة';

  @override
  String get chatToolCallEditUpdating => 'جارٍ التحديث';

  @override
  String get chatToolCallEditUpdated => 'تم التحديث';

  @override
  String get chatToolCallEditDeleting => 'جارٍ الحذف';

  @override
  String get chatToolCallEditDeleted => 'تم الحذف';

  @override
  String get chatToolCallEditEditing => 'جارٍ التعديل';

  @override
  String get chatToolCallEditEdited => 'تم التعديل';

  @override
  String chatToolCallSnapshotNotice(
      String fields, String fullBytes, String previewBytes) {
    return 'تم اقتطاع ⁨$fields⁩ من حقول الأداة. يُعرض المعاينة ⁨$previewBytes / $fullBytes⁩.';
  }

  @override
  String get chatToolCallSnapshotLoadFull => 'تحميل بيانات الأداة كاملة';

  @override
  String get chatToolCallSnapshotLoading => 'جارٍ التحميل...';

  @override
  String get chatToolCallSnapshotRetry => 'فشل التحميل، أعد المحاولة';

  @override
  String get chatToolCallExecuteRunning => 'قيد التشغيل';

  @override
  String get chatToolCallExecuteRan => 'تم التشغيل';

  @override
  String get chatToolCallExecuteExecute => 'تنفيذ';

  @override
  String get chatToolCallExecuteGroupLabel => 'الطرفية';

  @override
  String get chatToolCallChangesGroupLabel => 'التغييرات';

  @override
  String get chatToolCallExecuteTerminal => 'الطرفية';

  @override
  String get chatToolCallExecuteExpandCommand => 'عرض الأمر كاملًا';

  @override
  String get chatToolCallExecuteCollapseCommand => 'طيّ';

  @override
  String get chatToolCallExecuteNoOutput => 'لا توجد مخرجات.';

  @override
  String chatToolCallExecuteGroupFailed(num count) {
    return 'فشل $count';
  }

  @override
  String chatToolCallExecuteGroupStopped(num count) {
    return 'توقف $count';
  }

  @override
  String get chatToolCallNodeReplProcessing => 'قيد العمل';

  @override
  String get chatToolCallNodeReplCompleted => 'مكتمل';

  @override
  String get chatToolCallNodeReplFinished => 'اكتملت العملية';

  @override
  String get chatToolCallNodeReplFailed => 'فشلت العملية';

  @override
  String get chatToolCallNodeReplDenied => 'لم تُنفَّذ العملية';

  @override
  String get chatToolCallNodeReplStopped => 'توقفت العملية';

  @override
  String get chatToolCallNodeReplResetting => 'جارٍ إعادة ضبط بيئة العملية';

  @override
  String get chatToolCallNodeReplReset => 'تمت إعادة ضبط بيئة العملية';

  @override
  String get chatToolCallNodeReplResetFailed => 'فشلت إعادة ضبط بيئة العملية';

  @override
  String get chatToolCallNodeReplConfiguring => 'جارٍ إعداد مجلد العمل';

  @override
  String get chatToolCallNodeReplConfigured => 'تم إعداد مجلد العمل';

  @override
  String get chatToolCallNodeReplConfigureFailed => 'فشل إعداد مجلد العمل';

  @override
  String get chatToolCallNodeReplResult => 'النتيجة';

  @override
  String get chatToolCallNodeReplNoResult => 'لا توجد نتيجة لعرضها.';

  @override
  String get chatToolCallNodeReplDetails => 'عرض تفاصيل التنفيذ';

  @override
  String get chatToolCallNodeReplDetailContent => 'تفاصيل التنفيذ';

  @override
  String get chatToolCallNodeReplTechnicalDetails => 'التفاصيل التقنية';

  @override
  String get chatToolCallNodeReplCopyResult => 'نسخ النتيجة';

  @override
  String get chatToolCallNodeReplCopyDetails => 'نسخ تفاصيل التنفيذ';

  @override
  String get chatToolCallNodeReplWrapLines => 'تبديل التفاف الأسطر';

  @override
  String get chatToolCallNodeReplResultImage => 'صورة النتيجة';

  @override
  String chatToolCallNodeReplFullResult(num size) {
    return 'تم حفظ النتيجة كاملة ($size)';
  }

  @override
  String get chatToolCallNodeReplOpenFullResult => 'عرض النتيجة كاملة';

  @override
  String get chatToolCallSendMessageSending => 'جارٍ الإرسال';

  @override
  String get chatToolCallSendMessageSent => 'تم الإرسال';

  @override
  String get chatToolCallSendMessageFailed => 'فشلت الرسالة';

  @override
  String get chatToolCallSendMessageDenied => 'رُفض الإرسال';

  @override
  String get chatToolCallSendMessageStopped => 'توقف الإرسال';

  @override
  String get chatToolCallSendMessageTarget => 'الوكيل الفرعي المستهدف';

  @override
  String get chatToolCallSendMessageSummary => 'الملخص';

  @override
  String get chatToolCallSendMessageMessage => 'الرسالة';

  @override
  String get chatToolCallSendMessageTo => 'إلى';

  @override
  String get chatToolCallRespondToCoordinatorReplying => 'جارٍ الرد';

  @override
  String get chatToolCallRespondToCoordinatorQueued => 'الرد في الطابور';

  @override
  String get chatToolCallRespondToCoordinatorCompleted => 'مكتمل';

  @override
  String get chatToolCallRespondToCoordinatorFailed => 'فشل الرد';

  @override
  String get chatToolCallRespondToCoordinatorDenied => 'رُفض الرد';

  @override
  String get chatToolCallRespondToCoordinatorStopped => 'توقف الرد';

  @override
  String get chatToolCallSubmitResultSubmitting => 'جارٍ تسليم النتيجة';

  @override
  String get chatToolCallSubmitResultSubmitted => 'تم تسليم النتيجة';

  @override
  String get chatToolCallSubmitResultRejected => 'رُفض التسليم';

  @override
  String get chatToolCallSubmitResultStopped => 'توقف التسليم';

  @override
  String get chatToolCallSubmitResultResultHeading => 'النتيجة المسلَّمة';

  @override
  String get chatToolCallTaskOutputFetching => 'جارٍ جلب المخرجات';

  @override
  String get chatToolCallTaskOutputCompleted => 'مكتمل';

  @override
  String get chatToolCallTaskOutputRetrieved => 'تم جلب المخرجات';

  @override
  String get chatToolCallTaskOutputRunning => 'المهمة قيد التشغيل';

  @override
  String get chatToolCallTaskOutputTimeout => 'انتهت مهلة الانتظار';

  @override
  String get chatToolCallTaskOutputFailed => 'فشل جلب المخرجات';

  @override
  String get chatToolCallTaskOutputTaskFailed => 'فشلت المهمة';

  @override
  String get chatToolCallTaskOutputDenied => 'رُفض الجلب';

  @override
  String get chatToolCallTaskOutputStopped => 'توقف الجلب';

  @override
  String get chatToolCallTaskOutputTaskStopped => 'توقفت المهمة';

  @override
  String get chatToolCallTaskOutputTruncated => 'تم حذف بقية المخرجات.';

  @override
  String get chatToolCallTaskStopStopping => 'جارٍ الإيقاف';

  @override
  String get chatToolCallTaskStopStopped => 'تم الإيقاف';

  @override
  String get chatToolCallTaskStopFailed => 'فشل إيقاف المهمة';

  @override
  String get chatToolCallTaskStopDenied => 'رُفض الإيقاف';

  @override
  String get chatToolCallTaskStopCancelled => 'أُلغي الإيقاف';

  @override
  String get chatToolCallTaskStopTaskType => 'نوع المهمة';

  @override
  String get chatToolCallTaskStopCommand => 'الأمر';

  @override
  String get chatToolCallTaskStopDescription => 'وصف المهمة';

  @override
  String get chatToolCallTaskStopResult => 'النتيجة';

  @override
  String get chatToolCallTaskStopTruncated => 'تم اقتطاع بعض تفاصيل المهمة.';

  @override
  String get chatToolCallSkillRunning => 'جارٍ تشغيل المهارة';

  @override
  String get chatToolCallSkillRan => 'تم تشغيل المهارة';

  @override
  String get chatToolCallSkillLabel => 'مهارة';

  @override
  String get chatToolCallSkillArgs => 'المعاملات';

  @override
  String get chatToolCallSkillUnknown => 'مهارة غير معروفة';

  @override
  String get chatToolCallSkillNoOutput => 'لا توجد مخرجات.';

  @override
  String get chatToolCallWorkflowWriting => 'جارٍ كتابة مسار العمل';

  @override
  String get chatToolCallWorkflowRevising => 'جارٍ تنقيح مسار العمل';

  @override
  String get chatToolCallWorkflowDraft => 'مسودة مسار العمل';

  @override
  String chatToolCallWorkflowDraftOrdinal(String ordinal) {
    return 'المسودة ⁨$ordinal⁩';
  }

  @override
  String get chatToolCallWorkflowAwaitingConfirmation =>
      'بانتظار تأكيد مسار العمل';

  @override
  String get chatToolCallWorkflowAmendWriting => 'جارٍ تعديل مسار العمل';

  @override
  String get chatToolCallWorkflowAmendRevising => 'جارٍ تنقيح التعديل';

  @override
  String get chatToolCallWorkflowAmendDraft => 'مسودة التعديل';

  @override
  String get chatToolCallWorkflowAmendAwaitingConfirmation =>
      'بانتظار تأكيد التعديل';

  @override
  String get chatToolCallWorkflowAmendRan => 'تعديل مسار العمل';

  @override
  String get chatToolCallWorkflowAmendAmended => 'تم تعديل مسار العمل';

  @override
  String get chatToolCallWorkflowAmendAmends => 'يعدّل التشغيل';

  @override
  String get chatToolCallWorkflowAmendScriptUnchanged => 'السكربت دون تغيير';

  @override
  String get chatToolCallWorkflowRunning => 'جارٍ التحقق من مسار العمل';

  @override
  String get chatToolCallWorkflowRan => 'مسار العمل';

  @override
  String get chatToolCallWorkflowFallbackName => 'سكربت مسار العمل';

  @override
  String get chatToolCallWorkflowFeedback => 'ملاحظات المترجم';

  @override
  String get chatToolCallWorkflowFeedbackLede =>
      'لم يجتز فحص الأنواع، لذا لم يُشغَّل شيء. أُعيدت الملاحظات إلى النموذج لينقّح ويعيد التسليم.';

  @override
  String get chatToolCallWorkflowFeedbackLedeSaved =>
      'لم يجتز ملف مسار العمل المحفوظ فحص الأنواع، لذا لم يُشغَّل شيء. أُعيدت الملاحظات إلى النموذج ليصلح الملف أو يحفظ نسخة مصححة.';

  @override
  String chatToolCallWorkflowFeedbackRule(String code) {
    return 'القاعدة ⁨$code⁩';
  }

  @override
  String get chatToolCallWorkflowCompiled => 'تمت الترجمة';

  @override
  String chatToolCallWorkflowToFix(num count) {
    return '$count للإصلاح';
  }

  @override
  String get chatToolCallWorkflowNotRun => 'لم يُشغَّل';

  @override
  String get chatToolCallWorkflowTruncated => 'تم حذف بعض التشخيصات.';

  @override
  String get chatToolCallWorkflowNoScript => 'لم يُقدَّم سكربت مسار عمل.';

  @override
  String get chatToolCallWorkflowGraphTruncated =>
      'الرسم البياني كبير جدًا، وتم حذف بعض المشاركين.';

  @override
  String get chatToolCallWorkflowGraphLaneScript => 'السكربت';

  @override
  String get chatToolCallWorkflowGraphLaneUnresolved => 'غير محسوم';

  @override
  String get chatToolCallWorkflowGraphLaneAnonymous => 'وكيل فرعي مجهول';

  @override
  String chatToolCallWorkflowGraphLaneAnonymousIndexed(String index) {
    return 'وكيل فرعي مجهول ⁨$index⁩';
  }

  @override
  String get chatToolCallWorkflowGraphStatusRunning => 'قيد التشغيل';

  @override
  String get chatToolCallWorkflowGraphStatusDone => 'تم';

  @override
  String get chatToolCallWorkflowGraphStatusFailed => 'فشل';

  @override
  String get chatToolCallWorkflowGraphStatusPending => 'معلّق';

  @override
  String get chatToolCallWorkflowGraphPhaseUnphased => 'غير مجمّع';

  @override
  String get chatToolCallWorkflowGraphPhaseWorkflow => 'مسار العمل';

  @override
  String chatToolCallWorkflowTimelineOpenAgent(String name) {
    return 'فتح نص محادثة ⁨$name⁩';
  }

  @override
  String chatToolCallWorkflowTimelineOpenScript(String phase) {
    return 'فتح خطوات السكربت عند ⁨$phase⁩';
  }

  @override
  String chatToolCallWorkflowTimelineRosterDone(num count) {
    return '$count منتهية';
  }

  @override
  String chatToolCallWorkflowTimelineRosterRunning(num count) {
    return '$count قيد التشغيل';
  }

  @override
  String chatToolCallWorkflowTimelineRosterFailed(num count) {
    return '$count فاشلة';
  }

  @override
  String chatToolCallWorkflowTimelineRosterPending(num count) {
    return '$count معلّقة';
  }

  @override
  String chatToolCallWorkflowTimelineRosterMore(num count) {
    return '$count أخرى';
  }

  @override
  String chatToolCallWorkflowTimelineLedgeEarlier(num count) {
    return '$count مرحلة سابقة، خارج نطاق الرؤية';
  }

  @override
  String chatToolCallWorkflowTimelineLedgeLater(num count) {
    return '$count مرحلة لاحقة، خارج نطاق الرؤية';
  }

  @override
  String get chatToolCallWorkflowTimelineScrollbar => 'موضع تمرير الخط الزمني';

  @override
  String get chatToolCallWorkflowCardStarted => 'بدأ مسار العمل';

  @override
  String get chatToolCallWorkflowCardRunning => 'مسار العمل قيد التشغيل';

  @override
  String get chatToolCallWorkflowCardCompleted => 'اكتمل مسار العمل';

  @override
  String get chatToolCallWorkflowCardErrored => 'حدث خطأ في مسار العمل';

  @override
  String get chatToolCallWorkflowCardStopped => 'توقف مسار العمل';

  @override
  String get chatToolCallWorkflowCardSuperseded => 'حلّ محله مسار عمل آخر';

  @override
  String get chatToolCallWorkflowCardEnded => 'انتهى مسار العمل';

  @override
  String chatToolCallWorkflowCardPhase(num count) {
    return '$count مرحلة';
  }

  @override
  String chatToolCallWorkflowCardAgent(num count) {
    return '$count وكيل';
  }

  @override
  String chatToolCallWorkflowCardAgentWorking(num count) {
    return '$count وكيل يعمل';
  }

  @override
  String chatToolCallWorkflowCardTokens(num count) {
    return '$count رمز';
  }

  @override
  String chatToolCallWorkflowCardRound(num count) {
    return 'الجولة $count';
  }

  @override
  String chatToolCallWorkflowCardArtifact(num count) {
    return '$count ناتج';
  }

  @override
  String chatToolCallWorkflowDigestQuestion(num count) {
    return '$count سؤال';
  }

  @override
  String chatToolCallWorkflowDigestHole(num count) {
    return '$count فجوة للملء';
  }

  @override
  String chatToolCallWorkflowCardHole(num count) {
    return '$count فجوة';
  }

  @override
  String get chatToolCallWorkflowHoleWaiting => 'بانتظار';

  @override
  String chatToolCallWorkflowHoleHeadTitle(String name, String time) {
    return 'الفجوة «⁨$name⁩» · يملؤها الوكيل · ⁨$time⁩';
  }

  @override
  String chatToolCallWorkflowHoleHeadTitleUntimed(String name) {
    return 'الفجوة «⁨$name⁩» · يملؤها الوكيل';
  }

  @override
  String chatToolCallWorkflowHoleOpen(String name) {
    return 'فتح ملء «⁨$name⁩»';
  }

  @override
  String get chatToolCallWorkflowHoleWriting => 'جارٍ ملء الفجوة';

  @override
  String get chatToolCallWorkflowHoleRevising => 'جارٍ تنقيح ملء الفجوة';

  @override
  String get chatToolCallWorkflowHoleDraft => 'مسودة الفجوة';

  @override
  String get chatToolCallWorkflowHoleAwaitingConfirmation =>
      'ملء الفجوة بانتظار التأكيد';

  @override
  String get chatToolCallWorkflowHoleRan => 'ملء الفجوة';

  @override
  String get chatToolCallWorkflowHoleFilled => 'تم ملء الفجوة';

  @override
  String chatToolCallWorkflowHoleStandsBetween(String after, String before) {
    return 'تقع الفجوة بعد «⁨$before⁩» وقبل «⁨$after⁩»؛';
  }

  @override
  String chatToolCallWorkflowHoleStandsAfter(String before) {
    return 'تقع الفجوة بعد «⁨$before⁩»؛';
  }

  @override
  String chatToolCallWorkflowHoleStandsBefore(String after) {
    return 'تقع الفجوة قبل «⁨$after⁩»؛';
  }

  @override
  String get chatToolCallWorkflowHoleDraftPath => 'مسودة';

  @override
  String chatToolCallWorkflowHoleWaited(String time) {
    return 'انتظار · ⁨$time⁩';
  }

  @override
  String get chatBackgroundResultWorkflowHoleWaiting =>
      'مسار العمل ينتظر شيفرة';

  @override
  String get chatBackgroundResultWorkflowHoleFilled => 'تم ملء الفجوة';

  @override
  String get chatBackgroundResultWorkflowHoleLeft => 'ترك مسار العمل فجوة';

  @override
  String get chatToolCallWorkflowRunHoleWaitingFor =>
      'بانتظار أن يملأها الوكيل';

  @override
  String chatToolCallWorkflowRunHoleFilledAt(String time) {
    return 'تم الملء · ⁨$time⁩';
  }

  @override
  String get chatPermissionWorkflowHoleTitle => 'ملء هذه الفجوة؟';

  @override
  String get chatPermissionWorkflowHolesLabel => 'الفجوات';

  @override
  String get chatPermissionWorkflowHolesNote =>
      'يتوقف التشغيل عند الفجوة حتى يملأها الوكيل.';

  @override
  String taskListWorkflowRunHoleWaiting(String name) {
    return '⁨$name⁩ · في الانتظار';
  }

  @override
  String get chatToolCallWorkflowDigestShowAgents => 'عرض الوكلاء الفرعيين';

  @override
  String get chatToolCallWorkflowDigestHideAgents => 'إخفاء الوكلاء الفرعيين';

  @override
  String get chatToolCallWorkflowCompletionTime => 'الوقت';

  @override
  String get chatToolCallWorkflowCompletionTokens => 'الرموز';

  @override
  String get chatToolCallWorkflowCompletionSubagents => 'الوكلاء الفرعيون';

  @override
  String get chatToolCallWorkflowCompletionPhases => 'المراحل';

  @override
  String get chatToolCallWorkflowCompletionUnavailable => 'غير متاح';

  @override
  String chatToolCallWorkflowCompletionMoreArtifacts(num count) {
    return '$count أخرى';
  }

  @override
  String chatToolCallWorkflowRunPhaseExpand(String name) {
    return 'عرض المرحلة ⁨$name⁩';
  }

  @override
  String chatToolCallWorkflowRunPhaseCollapse(String name) {
    return 'إخفاء المرحلة ⁨$name⁩';
  }

  @override
  String get chatWorkflowLaunchScopeProject => 'المشروع';

  @override
  String get chatWorkflowLaunchScopeGlobal => 'عام';

  @override
  String get chatWorkflowLaunchStartedByYou =>
      'بدأتَه أنت من مركز مسارات العمل';

  @override
  String get chatWorkflowLaunchSettingsChangedByYou => 'غيّرتَ الإعدادات أنت';

  @override
  String get chatWorkflowLaunchSettingsModel => 'نموذج الوكيل الفرعي';

  @override
  String get chatWorkflowLaunchSettingsLimit => 'أقصى تزامن';

  @override
  String get chatWorkflowLaunchSettingsSessionModel => 'نموذج الجلسة';

  @override
  String get chatWorkflowLaunchSettingsDefaultLimit => 'افتراضي';

  @override
  String chatWorkflowLaunchSettingsDefaultLimitValue(String n) {
    return 'الافتراضي ⁨$n⁩';
  }

  @override
  String get chatToolCallWorkflowSaveSaving => 'جارٍ حفظ مسار العمل';

  @override
  String get chatToolCallWorkflowSaveSaved => 'تم حفظ مسار العمل';

  @override
  String get chatToolCallWorkflowSaveOverwrite => 'استبدال';

  @override
  String get chatToolCallWorkflowSaveScopeLabel => 'النطاق';

  @override
  String get chatToolCallWorkflowSaveScopeProject => 'المشروع';

  @override
  String get chatToolCallWorkflowSaveScopeGlobal => 'عام · مرئي من كل مشروع';

  @override
  String get chatToolCallWorkflowSaveScopeHidesGlobal =>
      'سيُخفي هذا المسار مسار عمل عامًا يحمل الاسم نفسه';

  @override
  String get chatToolCallWorkflowSaveScopeHiddenByProject =>
      'لدى هذا المشروع مسار عمل بالاسم نفسه، وسيُخفي هذا هنا';

  @override
  String get chatToolCallWorkflowScopeGlobal => 'عام';

  @override
  String get chatToolCallWorkflowListListing =>
      'جارٍ سرد مسارات العمل المحفوظة';

  @override
  String get chatToolCallWorkflowListListed => 'مسارات العمل المحفوظة';

  @override
  String get chatToolCallWorkflowListEmpty =>
      'لا توجد مسارات عمل محفوظة في هذا المشروع';

  @override
  String get chatToolCallWorkflowModelsListing => 'جارٍ سرد النماذج';

  @override
  String get chatToolCallWorkflowModelsListed => 'النماذج المتاحة';

  @override
  String get chatToolCallWorkflowModelsEmpty =>
      'لم تُعدّ أي نماذج على هذا المضيف';

  @override
  String get chatToolCallWorkflowModelsProvider => 'المزوّد';

  @override
  String get chatToolCallWorkflowModelsCurrent => 'الحالي';

  @override
  String chatToolCallWorkflowModelsLevels(String defaultValue, String levels) {
    return 'مستويات التفكير: ⁨$levels⁩ (الافتراضي ⁨$defaultValue⁩)';
  }

  @override
  String chatToolCallWorkflowModelsLevelsNoDefault(String levels) {
    return 'مستويات التفكير: ⁨$levels⁩';
  }

  @override
  String get chatToolCallWorkflowModelsNoLevels => 'لا توجد مستويات تفكير';

  @override
  String get chatToolCallWorkflowModelsTruncated => 'لم تُعرض كل النماذج';

  @override
  String get automationsPageTabAriaLabel => 'صفحة الأتمتة';

  @override
  String get automationsPageTabAutomation => 'الأتمتة';

  @override
  String get automationsPageTabWorkflow => 'مسارات العمل';

  @override
  String get workflowsHubDescription =>
      'مسارات العمل المحفوظة في مشاريعك المفتوحة. املأ المعاملات وشغّلها مرة أخرى.';

  @override
  String get workflowsHubSectionTitle => 'مسارات العمل المحفوظة';

  @override
  String get workflowsHubRefresh => 'تحديث';

  @override
  String get workflowsHubOpenSettings => 'إعدادات مسارات العمل';

  @override
  String get workflowsHubCreateViaChat => 'إنشاء في المحادثة';

  @override
  String get workflowsHubGroupCurrent => 'الحالي';

  @override
  String get workflowsHubGlobalTitle => 'عام';

  @override
  String get workflowsHubGlobalHint => 'ظاهر من كل مشروع';

  @override
  String get workflowsHubGlobalEmpty =>
      'لا مسارات عمل عامة بعد. مناسبة للمسارات التي لا تعتمد على مشروع بعينه، مثل البحث المعمّق.';

  @override
  String get workflowsHubGlobalUnsupported =>
      'الوكيل الحالي لا يدعم مسارات العمل العامة.';

  @override
  String get workflowsHubGlobalNoLocalRuntime =>
      'تعذّر الوصول إلى الوكيل المحلي؛ مسارات العمل العامة غير متاحة.';

  @override
  String get workflowsHubEmptyTitle =>
      'لا مسارات عمل محفوظة في مشاريعك المفتوحة بعد';

  @override
  String get workflowsHubEmptyHint =>
      'صمّم مسار عمل مع Reev في المحادثة، ثم اطلب منه حفظه في مشروع بعد أن يعمل. المشاريع غير المفتوحة لا تظهر هنا.';

  @override
  String get workflowsHubNoWorkspace => 'افتح مساحة عمل لعرض مسارات عملها.';

  @override
  String workflowsHubLoadError(String error) {
    return 'تعذّرت قراءة مسارات العمل: ⁨$error⁩';
  }

  @override
  String get workflowsHubCardRun => 'تشغيل';

  @override
  String get workflowsHubCardMenu => 'المزيد من الإجراءات';

  @override
  String get workflowsHubCardOpen => 'عرض التفاصيل';

  @override
  String get workflowsHubCardRevise => 'مراجعة في المحادثة';

  @override
  String get workflowsHubCardCopyPath => 'نسخ المسار';

  @override
  String get workflowsHubCardPromoteToGlobal => 'ترقية إلى عام';

  @override
  String get workflowsHubCardMoveToProject => 'نقل إلى مشروع…';

  @override
  String get workflowsHubCardDelete => 'حذف مسار العمل';

  @override
  String workflowsHubCardArgsMore(num count) {
    return '+$count';
  }

  @override
  String get workflowsHubLastRunNever => 'لم يُشغَّل بعد';

  @override
  String get workflowsHubLastRunCompleted => 'اكتمل';

  @override
  String get workflowsHubLastRunErrored => 'حدث خطأ';

  @override
  String get workflowsHubLastRunRunning => 'قيد التشغيل';

  @override
  String get workflowsHubLastRunStopped => 'متوقف';

  @override
  String get workflowsHubCopied => 'تم نسخ المسار';

  @override
  String workflowsHubDeleteTitle(String name) {
    return 'حذف مسار العمل «⁨$name⁩»؟';
  }

  @override
  String workflowsHubDeleteDescription(String path) {
    return 'سيُزال ⁨$path⁩ من المشروع. تبقى سجلات التشغيل الموجودة.';
  }

  @override
  String get workflowsHubDeleteConfirm => 'حذف';

  @override
  String workflowsHubDeleted(String name) {
    return 'تم حذف مسار العمل «⁨$name⁩»';
  }

  @override
  String workflowsHubDeleteFailed(String reason) {
    return 'فشل الحذف: ⁨$reason⁩';
  }

  @override
  String workflowsHubPromoteFailed(String reason) {
    return 'فشلت الترقية: ⁨$reason⁩';
  }

  @override
  String workflowsHubMoveToastProject(String project) {
    return 'تم النقل إلى ⁨$project⁩';
  }

  @override
  String get workflowsHubMoveTargetExists =>
      'يوجد مسار عمل بهذا الاسم هناك بالفعل';

  @override
  String workflowsHubMoveFailed(String reason) {
    return 'فشل النقل: ⁨$reason⁩';
  }

  @override
  String get workflowsHubMoveDialogTitle => 'النقل إلى مشروع';

  @override
  String get workflowsHubMoveDialogNoLocalProject =>
      'افتح مشروعًا محليًا لنقل مسار العمل هذا';

  @override
  String get workflowsHubMoveDialogSubmit => 'نقل';

  @override
  String workflowsHubLaunchTitle(String name) {
    return 'تشغيل ⁨$name⁩';
  }

  @override
  String get workflowsHubLaunchTarget => 'التشغيل في';

  @override
  String get workflowsHubLaunchNoLocalProject =>
      'افتح مشروعًا محليًا لتشغيل مسار العمل هذا';

  @override
  String get workflowsHubLaunchRequired => 'مطلوب';

  @override
  String get workflowsHubLaunchScopeProject => 'المشروع';

  @override
  String get workflowsHubLaunchScopeGlobal => 'عام';

  @override
  String workflowsHubLaunchNote(String project) {
    return 'يبدأ فورًا في جلسة جديدة في ⁨$project⁩';
  }

  @override
  String get workflowsHubLaunchCancel => 'إلغاء';

  @override
  String get workflowsHubLaunchSubmit => 'تشغيل';

  @override
  String get workflowsHubLaunchErrorRequired => 'مطلوب';

  @override
  String get workflowsHubLaunchErrorInvalidNumber => 'يجب أن يكون رقمًا';

  @override
  String get workflowsHubLaunchErrorInvalidJson => 'JSON غير صالح';

  @override
  String get workflowsHubLaunchErrorInvalidName => 'اسم مسار العمل غير صالح';

  @override
  String get workflowsHubLaunchErrorNotFound =>
      'تعذّر العثور على مسار العمل هذا';

  @override
  String get workflowsHubLaunchErrorInvalidArgs => 'بعض المعاملات غير صالحة';

  @override
  String get workflowsHubLaunchErrorCompileFailed =>
      'تعذّر ترجمة سكربت مسار العمل';

  @override
  String get workflowsHubLaunchErrorSessionBusy =>
      'الجلسة مشغولة؛ حاول مرة أخرى';

  @override
  String get workflowsHubLaunchErrorStartFailed => 'تعذّر بدء مسار العمل';

  @override
  String get workflowsHubLaunchErrorUnsupported =>
      'الوكيل الحالي لا يدعم تشغيل مسارات العمل مباشرة';

  @override
  String get workflowsHubLaunchErrorGeneric => 'تعذّر بدء مسار العمل';

  @override
  String get workflowsHubDetailTabDefinition => 'التعريف';

  @override
  String get workflowsHubDetailTabHistory => 'سجل التشغيل';

  @override
  String get workflowsHubDetailProjectColumn => 'المشروع';

  @override
  String get workflowsHubDetailCopyPath => 'نسخ المسار';

  @override
  String get workflowsHubDetailRun => 'تشغيل';

  @override
  String get workflowsHubDetailBasics => 'الأساسيات';

  @override
  String get workflowsHubDetailDescription => 'الوصف';

  @override
  String get workflowsHubDetailWhenToUse => 'متى يُستخدم';

  @override
  String get workflowsHubDetailWhenToUseHelp =>
      'تلميح توجيه لـ Reev: متى يكون مسار العمل هذا هو الاختيار المناسب.';

  @override
  String get workflowsHubDetailArgs => 'المعاملات';

  @override
  String get workflowsHubDetailArgsName => 'الاسم';

  @override
  String get workflowsHubDetailArgsType => 'النوع';

  @override
  String get workflowsHubDetailArgsRequired => 'مطلوب';

  @override
  String get workflowsHubDetailArgsDefault => 'الافتراضي';

  @override
  String get workflowsHubDetailArgsDescription => 'الوصف';

  @override
  String get workflowsHubDetailArgsAdd => 'إضافة معامل';

  @override
  String get workflowsHubDetailArgsRemove => 'إزالة المعامل';

  @override
  String get workflowsHubDetailArgsErrorEmptyName => 'المعامل يحتاج إلى اسم';

  @override
  String get workflowsHubDetailArgsErrorDuplicateName => 'اسم معامل مكرر';

  @override
  String get workflowsHubDetailArgsErrorInvalidDefault =>
      'القيمة الافتراضية لا تطابق النوع';

  @override
  String get workflowsHubDetailMetaNote =>
      'تتغير البيانات الوصفية أعلى الملف فقط؛ ويبقى متن السكربت كما هو.';

  @override
  String get workflowsHubDetailMetaDiscard => 'تجاهل التغييرات';

  @override
  String get workflowsHubDetailMetaSave => 'حفظ البيانات الوصفية';

  @override
  String get workflowsHubDetailMetaSaved => 'تم حفظ البيانات الوصفية';

  @override
  String workflowsHubDetailMetaSaveFailed(String reason) {
    return 'فشل الحفظ: ⁨$reason⁩';
  }

  @override
  String get workflowsHubDetailMetaDescriptionRequired => 'الوصف مطلوب';

  @override
  String get workflowsHubDetailScript => 'السكربت';

  @override
  String get workflowsHubDetailScriptNote =>
      'السكربت للقراءة فقط. لتغييره، راجعه مع Reev في المحادثة واحفظ إصدارًا جديدًا.';

  @override
  String get workflowsHubDetailScriptCopy => 'نسخ السكربت';

  @override
  String workflowsHubDetailLoadError(String reason) {
    return 'تعذّرت قراءة مسار العمل هذا: ⁨$reason⁩';
  }

  @override
  String get workflowsHubDetailNotFound => 'مسار العمل هذا لم يعد في المشروع.';

  @override
  String get workflowsHubHistoryEmpty => 'لا تشغيلات بعد.';

  @override
  String get workflowsHubHistoryOpen => 'فتح التشغيل';

  @override
  String get workflowsHubHistoryNote =>
      'تأتي سجلات التشغيل من سجل مسارات العمل لهذا المشروع وتبقى بعد إعادة التشغيل. يعيدك «فتح التشغيل» إلى المحادثة التي بدأته ويفتح تفاصيل التشغيل.';

  @override
  String workflowsHubHistoryTokens(num tokens) {
    return '$tokens رمز';
  }

  @override
  String get workflowsHubArtifactsLatest => 'أحدث النواتج';

  @override
  String get workflowsHubReasonInvalidName => 'اسم غير صالح';

  @override
  String get workflowsHubReasonNotFound => 'الملف غير موجود';

  @override
  String get workflowsHubReasonParseError =>
      'تعذّر تحليل البيانات الوصفية أعلى الملف';

  @override
  String get workflowsHubReasonReadError => 'تعذّرت قراءة الملف';

  @override
  String workflowsHubTimeDurationSeconds(num seconds) {
    return '$seconds ث';
  }

  @override
  String workflowsHubTimeDurationMinutes(num minutes, num seconds) {
    return '$minutes د $seconds ث';
  }

  @override
  String get chatToolCallWorkflowGetRunFetching => 'جارٍ فحص حالة مسار العمل';

  @override
  String get chatToolCallWorkflowGetRunFetched => 'حالة مسار العمل';

  @override
  String chatToolCallWorkflowGetRunNodesLine(
      String done, String failed, String observed, String running) {
    return '⁨$observed⁩ عقد · ⁨$done⁩ منتهية · ⁨$running⁩ قيد التشغيل · ⁨$failed⁩ فاشلة';
  }

  @override
  String get chatToolCallWorkflowGetRunSectionActors => 'الوكلاء الفرعيون';

  @override
  String get chatToolCallWorkflowGetRunSectionLogTail => 'السجلات';

  @override
  String get chatToolCallWorkflowGetRunSectionResult => 'النتيجة';

  @override
  String get chatToolCallWorkflowGetRunSectionError => 'الخطأ';

  @override
  String get chatToolCallWorkflowGetRunLogEmpty => 'لا توجد سجلات بعد';

  @override
  String get chatToolCallWorkflowGetRunInterruptedHint =>
      'لا تستطيع هذه الجلسة تأكيد أن هذا التشغيل لا يزال حيًا: ربما قوطع.';

  @override
  String chatToolCallWorkflowGetRunAge(String age) {
    return 'منذ ⁨$age⁩';
  }

  @override
  String get chatToolCallWorkflowGetRunTruncated =>
      'تُركت بعض الصفوف خارج هذه البطاقة.';

  @override
  String get chatToolCallWorkflowGetRunQuestionsUnknown =>
      'لا تستطيع هذه الجلسة رؤية الأسئلة المعلقة لهذا التشغيل. استئناف التشغيل يعيد طرح ما لا يزال الوكيل الفرعي بحاجة إليه.';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateDone => 'منتهية';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateCurrent => 'حالية';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateAhead => 'قادمة';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateUnfinished => 'غير منتهية';

  @override
  String chatToolCallWorkflowGetRunPhaseSettled(num count) {
    return '$count مستقرة';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseRunning(num count) {
    return '$count قيد التشغيل';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseUnfinished(num count) {
    return '$count غير منتهية';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseSoFar(num duration) {
    return '$duration حتى الآن';
  }

  @override
  String get chatToolCallWorkflowGetRunSubagentStateIdle => 'خامل';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateExecuting => 'ينفّذ';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateWaiting => 'ينتظر';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateParked => 'معلّق';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateDone => 'منتهٍ';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateFailed => 'فشل';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateUnfinished => 'غير منتهٍ';

  @override
  String chatToolCallWorkflowGetRunSubagentPhase(String name) {
    return 'المرحلة ⁨$name⁩';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentParkedOn(String qid) {
    return 'عند السؤال ⁨$qid⁩';
  }

  @override
  String get chatToolCallWorkflowGetRunSubagentWaitingSlot => 'بانتظار موضع';

  @override
  String get chatToolCallWorkflowGetRunSubagentWaitingBackoff =>
      'في فترة تراجع';

  @override
  String chatToolCallWorkflowGetRunSubagentWaitedFor(String age) {
    return 'منذ ⁨$age⁩';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentRetryIn(num duration) {
    return 'إعادة المحاولة خلال $duration';
  }

  @override
  String get chatToolCallWorkflowGetRunSubagentInFlightAtStop =>
      'كان قيد التنفيذ عند الإيقاف';

  @override
  String chatToolCallWorkflowGetRunSubagentOnStep(String age) {
    return '⁨$age⁩ في هذه الخطوة';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentTurn(num count) {
    return 'الدورة $count';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentLastTool(String name) {
    return 'الأخيرة ⁨$name⁩';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentStepsFailed(num count) {
    return 'فشل $count';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentTask(String task) {
    return 'المهمة: ⁨$task⁩';
  }

  @override
  String chatToolCallWorkflowGetRunHealthLastProgress(String age) {
    return 'آخر تقدّم منذ ⁨$age⁩';
  }

  @override
  String chatToolCallWorkflowGetRunHealthConcurrency(
      String cap, String effective) {
    return 'التزامن ⁨$effective/$cap⁩';
  }

  @override
  String chatToolCallWorkflowGetRunHealthConcurrencySince(String age) {
    return 'منذ ⁨$age⁩';
  }

  @override
  String chatToolCallWorkflowGetRunHealthStalled(String age) {
    return 'متعثر منذ ⁨$age⁩';
  }

  @override
  String get chatToolCallWorkflowGetRunHealthStalledNoClock => 'متعثر';

  @override
  String get chatToolCallWorkflowGetRunHealthNotStalled => 'غير متعثر';

  @override
  String get chatToolCallWorkflowResumeRunResuming =>
      'جارٍ استئناف تشغيل مسار العمل';

  @override
  String get chatToolCallWorkflowResumeRunLabel =>
      'تم استئناف تشغيل مسار العمل';

  @override
  String get chatToolCallWorkflowResumeRunInBackground => 'يعمل في الخلفية';

  @override
  String get chatToolCallWorkflowResumeRunHint =>
      'يستمر التشغيل بمعرّف التشغيل نفسه: تُعاد الخطوات المنتهية من السجل، وتُرسل غير المنتهية من جديد. سيصل إشعار اكتمال مع المخرجات النهائية.';

  @override
  String get chatToolCallWorkflowListRunsListing =>
      'جارٍ سرد عمليات تشغيل مسارات العمل';

  @override
  String get chatToolCallWorkflowListRunsListed => 'تشغيلات مسار العمل';

  @override
  String get chatToolCallWorkflowListRunsEmpty =>
      'لا توجد عمليات تشغيل لمسارات العمل بعد';

  @override
  String get chatToolCallWorkflowListRunsTruncated =>
      'تُعرض أحدث عمليات التشغيل فقط';

  @override
  String get chatToolCallWorkflowListRunsOwnSession => 'هذه الجلسة';

  @override
  String get chatToolCallWorkflowListRunsInterrupted => 'ربما قوطع';

  @override
  String get chatToolCallWorkflowSnippetValidating =>
      'جارٍ تشغيل مقتطف مسار العمل';

  @override
  String get chatToolCallWorkflowSnippetRan => 'مقتطف مسار العمل';

  @override
  String get chatToolCallWorkflowSnippetPassed => 'نجح';

  @override
  String get chatToolCallWorkflowSnippetSectionCode => 'الشيفرة';

  @override
  String get chatToolCallWorkflowSnippetSectionLogs => 'السجلات';

  @override
  String get chatToolCallWorkflowSnippetSectionResponse => 'القيمة المعادة';

  @override
  String get chatToolCallWorkflowSnippetLogsEmpty => 'لا توجد سجلات';

  @override
  String get chatBackgroundResultWorkflowCompleted => 'اكتمل مسار العمل';

  @override
  String get chatBackgroundResultWorkflowErrored => 'حدث خطأ في مسار العمل';

  @override
  String get chatBackgroundResultWorkflowStopped => 'توقف مسار العمل';

  @override
  String get chatBackgroundResultWorkflowStall => 'مسار العمل ينتظر النموذج';

  @override
  String chatBackgroundResultWorkflowStallBody(num minutes) {
    return 'لم ينجح أي طلب نموذج في هذا التشغيل منذ $minutes د. لا يزال يعمل ويعيد المحاولة مع تراجع؛ أوقفه من بطاقة التشغيل إذا لم تعد بحاجة إليه.';
  }

  @override
  String get chatBackgroundResultWorkflowStallReason => 'سبب إعادة المحاولة';

  @override
  String get chatBackgroundResultWorkflowStallCap => 'أقصى تزامن';

  @override
  String get chatBackgroundResultWorkflowBlocked => 'مسار العمل ينتظر الوكيل';

  @override
  String chatBackgroundResultWorkflowBlockedOpenFor(num minutes) {
    return 'مفتوح منذ $minutes د';
  }

  @override
  String get chatBackgroundResultWorkflowWaiting => 'الوكيل الفرعي ينتظر إجابة';

  @override
  String get chatBackgroundResultWorkflowAnswered =>
      'تمت الإجابة عن سؤال الوكيل الفرعي';

  @override
  String get chatBackgroundResultWorkflowAsked => 'طرح الوكيل الفرعي سؤالًا';

  @override
  String chatBackgroundResultWorkflowArtifactsMore(num count) {
    return '+$count';
  }

  @override
  String get chatToolCallWorkflowEscalateAsking => 'جارٍ سؤال الوكيل الرئيسي';

  @override
  String get chatToolCallWorkflowEscalateAsked => 'تم سؤال الوكيل الرئيسي';

  @override
  String get chatToolCallWorkflowEscalateQuestion => 'السؤال';

  @override
  String get chatToolCallWorkflowEscalateContext => 'السياق';

  @override
  String get chatToolCallWorkflowEscalateAnswer => 'الإجابة';

  @override
  String get chatToolCallWorkflowEscalateFallbackName => 'سؤال';

  @override
  String get chatToolCallWorkflowResolveQuestionAnswering =>
      'جارٍ الإجابة عن السؤال';

  @override
  String get chatToolCallWorkflowResolveQuestionAnswered =>
      'تمت الإجابة عن السؤال';

  @override
  String get chatToolCallWorkflowResolveQuestionQuestionId => 'معرّف السؤال';

  @override
  String get chatToolCallWorkflowResolveQuestionAnswer => 'الإجابة';

  @override
  String get chatToolCallWorkflowResolveQuestionOutcome => 'النتيجة';

  @override
  String get chatToolCallWorkflowResolveQuestionFallbackName => 'إجابة';

  @override
  String get chatToolCallWorkflowOpenRunDetails => 'فتح تفاصيل التشغيل';

  @override
  String get chatToolCallWorkflowRunStatusPending => 'معلّق';

  @override
  String get chatToolCallWorkflowRunStatusRunning => 'قيد التشغيل';

  @override
  String get chatToolCallWorkflowRunStatusCompleted => 'مكتمل';

  @override
  String get chatToolCallWorkflowRunStatusErrored => 'خطأ';

  @override
  String get chatToolCallWorkflowRunStatusStopped => 'متوقف';

  @override
  String get chatToolCallWorkflowRunStopReasonUser => 'بواسطتك';

  @override
  String get chatToolCallWorkflowRunStopReasonModel => 'بواسطة الوكيل';

  @override
  String get chatToolCallWorkflowRunStopReasonProvider => 'خطأ في النموذج';

  @override
  String get chatToolCallWorkflowRunStopReasonInterrupted => 'انتهت العملية';

  @override
  String get chatToolCallWorkflowRunStopReasonSuperseded =>
      'حلّ محله تشغيل آخر';

  @override
  String get chatToolCallWorkflowRunResumable => 'قابل للاستئناف';

  @override
  String get chatToolCallWorkflowRunAmends => 'يعدّل التشغيل';

  @override
  String get chatToolCallWorkflowRunSupersededBy => 'حلّ محله التشغيل';

  @override
  String get chatToolCallWorkflowRunOutcomeOk => 'نجح';

  @override
  String get chatToolCallWorkflowRunOutcomeFailed => 'فشل';

  @override
  String get chatToolCallWorkflowRunOutcomeCancelled => 'أُلغي';

  @override
  String get chatToolCallWorkflowRunUsageLabel => 'الاستخدام';

  @override
  String chatToolCallWorkflowRunUsageTokens(num tokens) {
    return '$tokens رمز';
  }

  @override
  String get chatToolCallWorkflowRunCancel => 'إيقاف التشغيل';

  @override
  String get chatToolCallWorkflowRunCancelling => 'جارٍ الإيقاف…';

  @override
  String get chatToolCallWorkflowRunCancelDisabled =>
      'لا يمكن إيقاف إلا مسار عمل قيد التشغيل.';

  @override
  String get chatToolCallWorkflowRunStopHint =>
      'يمكنك الاستئناف لاحقًا؛ تُحفظ الخطوات المنتهية.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelNotFound =>
      'هذا التشغيل لا يعمل في هذا الوكيل، لذا لم يُوقَف شيء.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelNotRunning =>
      'انتهى هذا التشغيل بالفعل، لذا لم يُوقَف شيء.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelCancelNotSupported =>
      'لا يمكن إيقاف هذا التشغيل من هنا.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelUnsupported =>
      'لا يستطيع هذا الوكيل إيقاف عمليات تشغيل مسارات العمل.';

  @override
  String chatToolCallWorkflowRunRejectionCancelGeneric(String code) {
    return 'تعذّر إيقاف التشغيل (⁨$code⁩).';
  }

  @override
  String get chatToolCallWorkflowRunRejectionResumeCompileFailed =>
      'لم يعد السكربت المخزَّن يُترجَم مع هذا الإصدار من واجهة مسار العمل. اطلب من الوكيل تعديل مسار العمل بدلًا من استئنافه.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeNotFound =>
      'هذا التشغيل غير موجود في سجل هذه الجلسة.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeNotResumable =>
      'لا يمكن استئناف إلا تشغيل متوقف.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeSuperseded =>
      'حلّ تشغيل معدَّل محل هذا؛ افتح الخلف بدلًا منه.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeAlreadyRunning =>
      'هذا التشغيل قيد التنفيذ بالفعل.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeScriptMissing =>
      'ليس لهذا التشغيل سكربت مخزَّن لإعادة تشغيله.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeScriptMismatch =>
      'لم يعد السكربت المخزَّن يطابق البصمة المسجلة.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeUnsupported =>
      'لا يستطيع هذا الوكيل استئناف عمليات تشغيل مسارات العمل.';

  @override
  String chatToolCallWorkflowRunRejectionResumeGeneric(String code) {
    return 'تعذّر استئناف التشغيل (⁨$code⁩).';
  }

  @override
  String get chatToolCallWorkflowRunResume => 'استئناف التشغيل';

  @override
  String get chatToolCallWorkflowRunResumeHint =>
      'تابع من حيث توقف: تُعاد الخطوات المنتهية، وتُشغَّل الخطوات المقاطعة من جديد.';

  @override
  String get chatToolCallWorkflowSaveRunAction => 'حفظ';

  @override
  String get chatToolCallWorkflowSaveRunRunAgain => 'تشغيل مرة أخرى';

  @override
  String get chatToolCallWorkflowSaveRunStarting => 'جارٍ البدء…';

  @override
  String get chatToolCallWorkflowSaveRunChip => 'تم الحفظ';

  @override
  String get chatToolCallWorkflowSaveRunChipHint =>
      'العرض في مركز مسارات العمل';

  @override
  String get chatToolCallWorkflowSaveRunAnnounceProject =>
      'تم الحفظ في المشروع';

  @override
  String get chatToolCallWorkflowSaveRunAnnounceGlobal =>
      'تم الحفظ كمسار عمل عام';

  @override
  String get chatToolCallWorkflowSaveRunTitle => 'حفظ مسار العمل';

  @override
  String get chatToolCallWorkflowSaveRunLead => 'دع Reev ينقّحه ويحفظه';

  @override
  String get chatToolCallWorkflowSaveRunLeadHint =>
      'يستخلص Reev مسار عمل قابلًا لإعادة الاستخدام، ثم يطلب منك التأكيد.';

  @override
  String get chatToolCallWorkflowSaveRunLeadSending => 'تم التسليم إلى Reev…';

  @override
  String get chatToolCallWorkflowSaveRunLeadUnsupported =>
      'لا يستطيع هذا الوكيل الحفظ مباشرة.';

  @override
  String get chatToolCallWorkflowSaveRunOr => 'أو احفظه كما هو';

  @override
  String get chatToolCallWorkflowSaveRunName => 'الاسم';

  @override
  String get chatToolCallWorkflowSaveRunNamePlaceholder => 'pr-layered-review';

  @override
  String get chatToolCallWorkflowSaveRunNameHelper =>
      'أحرف وأرقام و - _ . ؛ 64 حرفًا كحد أقصى';

  @override
  String get chatToolCallWorkflowSaveRunNameInvalid =>
      'أحرف وأرقام و - _ . فقط';

  @override
  String get chatToolCallWorkflowSaveRunScopeRemoteOnly =>
      'لا يمكن لمشروع بعيد الحفظ إلا داخل المشروع.';

  @override
  String get chatToolCallWorkflowSaveRunDescription => 'الوصف';

  @override
  String get chatToolCallWorkflowSaveRunDescriptionHelper =>
      'يمكن إضافة وقت الاستخدام والمعاملات لاحقًا في مركز مسارات العمل.';

  @override
  String chatToolCallWorkflowSaveRunConsequence(String path) {
    return 'يكتب ⁨$path⁩؛ وبعد ذلك يعمل مرة أخرى بالاسم من الأتمتة ثم مسارات العمل.';
  }

  @override
  String get chatToolCallWorkflowSaveRunOverwrite =>
      'لدى هذا المشروع مسار عمل بهذا الاسم؛ الحفظ يستبدله. تبقى سجلات تشغيله.';

  @override
  String chatToolCallWorkflowSaveRunShadowing(String text) {
    return '⁨$text⁩.';
  }

  @override
  String get chatToolCallWorkflowSaveRunSubmit => 'حفظ كما هو';

  @override
  String get chatToolCallWorkflowSaveRunSubmitOverwrite =>
      'استبدال وحفظ كما هو';

  @override
  String get chatToolCallWorkflowSaveRunSubmitSaving => 'جارٍ الحفظ…';

  @override
  String get chatToolCallWorkflowSaveRunErrorInvalidName =>
      'أحرف وأرقام و - _ . فقط';

  @override
  String get chatToolCallWorkflowSaveRunErrorRunNotFound =>
      'ليس لهذا التشغيل سجل هنا، لذا لا يمكن حفظه مباشرة.';

  @override
  String get chatToolCallWorkflowSaveRunErrorScriptMissing =>
      'لم يحتفظ هذا التشغيل بسكربته، لذا استخدم المسار أعلاه.';

  @override
  String get chatToolCallWorkflowSaveRunErrorTargetExists =>
      'يوجد مسار عمل بهذا الاسم؛ أكّد الاستبدال واحفظ مرة أخرى.';

  @override
  String get chatToolCallWorkflowSaveRunErrorCompileFailed =>
      'لم يجتز السكربت فحص الأنواع؛ لم يُكتب شيء.';

  @override
  String get chatToolCallWorkflowSaveRunErrorWriteError =>
      'فشلت الكتابة؛ لم يُحفظ شيء.';

  @override
  String get chatToolCallWorkflowSaveRunErrorGeneric => 'فشل الحفظ.';

  @override
  String get chatToolCallWorkflowRunConfigure => 'إعداد';

  @override
  String get chatToolCallWorkflowRunSettingsTitle => 'إعداد مسار العمل';

  @override
  String get chatToolCallWorkflowRunSettingsModel => 'نموذج الوكيل الفرعي';

  @override
  String get chatToolCallWorkflowRunSettingsModelSession => 'نموذج الجلسة';

  @override
  String get chatToolCallWorkflowRunSettingsModelSessionFallback =>
      'نموذج الجلسة';

  @override
  String get chatToolCallWorkflowRunSettingsModelUnavailable => 'غير متاح';

  @override
  String get chatToolCallWorkflowRunSettingsModelNoCatalog =>
      'ليس لهذا الوكيل فهرس نماذج؛ يبقى الوكلاء الفرعيون على نموذج الجلسة.';

  @override
  String get chatToolCallWorkflowRunSettingsLimit => 'أقصى تزامن';

  @override
  String chatToolCallWorkflowRunSettingsLimitDefault(String n) {
    return 'الافتراضي ⁨$n⁩';
  }

  @override
  String get chatToolCallWorkflowRunSettingsLimitAtDefault => '= الافتراضي';

  @override
  String get chatToolCallWorkflowRunSettingsLimitDecrease => 'خفض أقصى تزامن';

  @override
  String get chatToolCallWorkflowRunSettingsLimitIncrease => 'رفع أقصى تزامن';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceRunning =>
      'يوقف هذا التشغيل ويبدأ تشغيلًا جديدًا بهذه الإعدادات؛ تُحفظ الخطوات المنتهية.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequencePending =>
      'يبدأ تشغيلًا جديدًا بهذه الإعدادات؛ لم يبدأ هذا أي خطوة بعد.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceStopped =>
      'يتابع كتشغيل جديد بهذه الإعدادات؛ تُحفظ الخطوات المنتهية.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceErrored =>
      'يعيد المحاولة كتشغيل جديد بهذه الإعدادات؛ تُحفظ الخطوات المنتهية.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceConcurrencyLive =>
      'يُطبَّق على هذا التشغيل فورًا؛ لا يبدأ تشغيل جديد.';

  @override
  String get chatToolCallWorkflowRunSettingsApply => 'تطبيق';

  @override
  String get chatToolCallWorkflowRunSettingsApplying => 'جارٍ التطبيق…';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionNotFound =>
      'هذا التشغيل غير موجود في سجلات هذه المحادثة.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionNotConfigurable =>
      'لم يعد بالإمكان إعداد هذا التشغيل.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionUnchanged =>
      'هذه هي الإعدادات الحالية للتشغيل.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionScriptMissing =>
      'ليس لهذا التشغيل سكربت مخزَّن، لذا لا يمكن تغيير إعداداته هنا.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionModelUnavailable =>
      'ذلك النموذج غير متاح على هذا الوكيل الآن.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionCompileFailed =>
      'لم يعد السكربت المخزَّن يُترجَم مع هذا الإصدار من واجهة مسار العمل. اطلب من الوكيل تعديل مسار العمل.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionMissingBoundaries =>
      'سجلات هذا التشغيل قديمة جدًا بحيث لا تنقل عمله المنتهي.';

  @override
  String chatToolCallWorkflowRunSettingsRejectionStartFailed(String message) {
    return 'تعذّر بدء التشغيل الجديد (⁨$message⁩).';
  }

  @override
  String get chatToolCallWorkflowRunSettingsRejectionUnsupported =>
      'لا يستطيع هذا الوكيل تغيير إعدادات مسار العمل من هنا.';

  @override
  String chatToolCallWorkflowRunSettingsRejectionGeneric(String code) {
    return 'تعذّر تغيير الإعدادات (⁨$code⁩).';
  }

  @override
  String get chatToolCallWorkflowSettingsChangeKind => 'تغيّرت الإعدادات';

  @override
  String chatToolCallWorkflowSettingsChangeModel(String model) {
    return 'الوكلاء الفرعيون على ⁨$model⁩';
  }

  @override
  String get chatToolCallWorkflowSettingsChangeModelSession =>
      'عاد الوكلاء الفرعيون إلى نموذج الجلسة';

  @override
  String chatToolCallWorkflowSettingsChangeLimit(String n) {
    return '⁨$n⁩ كحد أقصى في الوقت نفسه';
  }

  @override
  String get chatToolCallWorkflowSettingsChangeLimitDefault =>
      'عاد الحد إلى الافتراضي';

  @override
  String get chatToolCallWorkflowRunResultTitle => 'النتيجة';

  @override
  String get chatToolCallWorkflowRunResultCompletedHint =>
      'انتهى هذا التشغيل. سُلّمت نتيجته إلى المحادثة كرسالة نتيجة في الخلفية.';

  @override
  String get chatToolCallWorkflowRunResultErroredTitle => 'حدث خطأ في التشغيل';

  @override
  String get chatToolCallWorkflowRunResultStoppedTitle => 'توقف التشغيل';

  @override
  String get chatToolCallWorkflowRunResultNoError => 'لم تُسجَّل تفاصيل خطأ.';

  @override
  String get chatToolCallWorkflowRunArtifactsTitle => 'النواتج';

  @override
  String get chatToolCallWorkflowRunArtifactsExpand => 'عرض النواتج';

  @override
  String get chatToolCallWorkflowRunArtifactsCollapse => 'إخفاء النواتج';

  @override
  String get chatToolCallWorkflowRunArtifactsKindFile => 'ملف';

  @override
  String get chatToolCallWorkflowRunArtifactsKindMarkdown => 'مستند';

  @override
  String get chatToolCallWorkflowRunArtifactsKindChart => 'مخطط';

  @override
  String get chatToolCallWorkflowRunArtifactsKindTable => 'جدول';

  @override
  String get chatToolCallWorkflowRunArtifactsKindMetrics => 'مقاييس';

  @override
  String get chatToolCallWorkflowRunArtifactsKindBoard => 'لوحة';

  @override
  String chatToolCallWorkflowRunArtifactsVersion(String version) {
    return 'v⁨$version⁩';
  }

  @override
  String chatToolCallWorkflowRunArtifactsVersionTail(String version) {
    return 'v⁨$version⁩';
  }

  @override
  String chatToolCallWorkflowRunArtifactsVersionOf(num total, String version) {
    return 'v⁨$version⁩ من $total';
  }

  @override
  String get chatToolCallWorkflowRunArtifactsPreviousVersion =>
      'الإصدار السابق';

  @override
  String get chatToolCallWorkflowRunArtifactsNextVersion => 'الإصدار التالي';

  @override
  String get chatToolCallWorkflowRunArtifactsOpen => 'فتح الناتج';

  @override
  String get chatToolCallWorkflowRunArtifactsReveal => 'إظهار في مساحة العمل';

  @override
  String get chatToolCallWorkflowRunArtifactsCopy => 'نسخ';

  @override
  String get chatToolCallWorkflowRunArtifactsCopied => 'تم النسخ';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenAsFile => 'فتح كملف';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenAsFileFailed =>
      'تعذّر فتح هذا الناتج كملف';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenInBrowser => 'فتح في المتصفح';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenInBrowserNote =>
      'يفتح النسخة الموجودة في مساحة عملك، لا البايتات المثبّتة لهذا الإصدار.';

  @override
  String get chatToolCallWorkflowRunArtifactsLocalOnly =>
      'المعاينة متاحة في مساحة عمل محلية فقط.';

  @override
  String get chatToolCallWorkflowRunArtifactsLoading => 'جارٍ تحميل الناتج…';

  @override
  String get chatToolCallWorkflowRunArtifactsMissing =>
      'هذا الناتج لم يعد متاحًا.';

  @override
  String get chatToolCallWorkflowRunArtifactsLoadError =>
      'فشل تحميل هذا الناتج.';

  @override
  String get chatToolCallWorkflowRunArtifactsUnsupported =>
      'لا توجد معاينة لهذا النوع من الملفات. يبقى متاحًا في مساحة العمل.';

  @override
  String get chatToolCallWorkflowRunArtifactsPresetInvalid =>
      'لا يمكن عرض تعريف لوحة المعلومات هذا.';

  @override
  String get chatToolCallWorkflowRunArtifactsUnavailable =>
      'تفاصيل الناتج غير متاحة لهذه المحادثة.';

  @override
  String get chatToolCallWorkflowRunArtifactsPresetOtherColumn => 'أخرى';

  @override
  String get chatToolCallWorkflowRunArtifactsPresetEmpty =>
      'لا توجد بيانات بعد';

  @override
  String get chatToolCallWorkflowRunQuestionsTitle => 'بانتظار إجابة';

  @override
  String get chatToolCallWorkflowRunGraphUnavailable =>
      'رسم مسار العمل البياني ليس في السجل المرئي لهذه المحادثة.';

  @override
  String get chatToolCallWorkflowRunUntrackedTitle => 'لم يعد يُتتبَّع مباشرةً';

  @override
  String get chatToolCallWorkflowRunUntrackedBody =>
      'هذا التشغيل خارج أحدث عمليات التشغيل المحفوظة للحالة المباشرة. سجله لا يزال كاملًا.';

  @override
  String get chatToolCallWorkflowScriptTitle => 'السكربت';

  @override
  String get chatToolCallWorkflowScriptNotStartedTitle =>
      'لم ينفّذ السكربت شيئًا بعد';

  @override
  String get chatToolCallWorkflowScriptNotStartedBody =>
      'تظهر القراءات وعمليات البحث والأوامر هنا لحظة ملامسة السكربت للمشروع.';

  @override
  String get chatToolCallWorkflowScriptVerbRead => 'قراءة';

  @override
  String get chatToolCallWorkflowScriptVerbSearched => 'بحث';

  @override
  String get chatToolCallWorkflowScriptSearchIn => 'في';

  @override
  String chatToolCallWorkflowScriptStartedAgo(String ago) {
    return 'بدأ منذ ⁨$ago⁩';
  }

  @override
  String get chatToolCallWorkflowScriptNow => 'الآن';

  @override
  String chatToolCallWorkflowScriptResultMore(num count) {
    return '… $count أخرى';
  }

  @override
  String get chatToolCallWorkflowScriptUnavailable =>
      'لا تستطيع هذه الجلسة عرض خطوات السكربت. حدّث CLI لقراءتها.';

  @override
  String chatToolCallWorkflowScriptLoadFailed(String error) {
    return 'تعذّر تحميل خطوات السكربت: ⁨$error⁩';
  }

  @override
  String get chatToolCallWorkflowScriptKindStep => 'خطوة';

  @override
  String chatToolCallWorkflowScriptStatusExit(String code) {
    return 'الخروج ⁨$code⁩';
  }

  @override
  String get chatToolCallWorkflowScriptStatusTimedOut => 'انتهت المهلة';

  @override
  String get chatToolCallWorkflowScriptStatusReplayed => 'أُعيد من السجل';

  @override
  String get chatToolCallWorkflowScriptStatusReplayedHint =>
      'أُعيد من سجل تشغيل سابق؛ لم يُشغَّل الأمر مرة أخرى.';

  @override
  String get chatToolCallWorkflowScriptResultEmpty => 'لا شيء مطابق.';

  @override
  String get chatToolCallWorkflowScriptResultLoading => 'جارٍ التحميل…';

  @override
  String chatToolCallWorkflowScriptResultLoadFailed(String error) {
    return 'تعذّر تحميل النتيجة: ⁨$error⁩';
  }

  @override
  String chatToolCallWorkflowScriptResultTruncated(String shown, num total) {
    return 'تُعرض أول ⁨$shown⁩ من $total؛ تبقى النتيجة الكاملة في السجل.';
  }

  @override
  String get chatToolCallWorkflowScriptResultStderr => 'stderr';

  @override
  String get chatToolCallWorkflowScriptArgsTruncated =>
      'تم تقصير المعاملات قبل تسجيلها.';

  @override
  String get chatToolCallWorkflowRunActorNotStartedTitle => 'لم يبدأ بعد';

  @override
  String get chatToolCallWorkflowRunActorNotStartedBody =>
      'لم يُطلب من هذا الوكيل الفرعي شيء بعد. يظهر النص هنا فور إرسال خطوته الأولى.';

  @override
  String get chatToolCallWorkflowRunEventRunStarted => 'بدأ التشغيل';

  @override
  String get chatToolCallWorkflowRunEventActorCreated => 'أُنشئ الوكيل الفرعي';

  @override
  String get chatToolCallWorkflowRunEventNodeQueued => 'في الطابور';

  @override
  String get chatToolCallWorkflowRunEventNodeDispatched => 'أُرسل';

  @override
  String chatToolCallWorkflowRunEventNodeRepairing(String attempt) {
    return 'قيد الإصلاح (المحاولة ⁨$attempt⁩)';
  }

  @override
  String get chatToolCallWorkflowRunEventNodeNudged => 'تم التنبيه';

  @override
  String chatToolCallWorkflowRunEventNodeSettled(String outcome) {
    return 'استقر · ⁨$outcome⁩';
  }

  @override
  String chatToolCallWorkflowRunEventNodeSettledCached(String outcome) {
    return 'استقر · ⁨$outcome⁩ (من الذاكرة المؤقتة)';
  }

  @override
  String get chatToolCallWorkflowRunEventUsageUpdated => 'تم تحديث الاستخدام';

  @override
  String get chatToolCallWorkflowRunEventLog => 'سجل';

  @override
  String get chatToolCallWorkflowRunEventImportCacheClosed =>
      'أُغلقت الذاكرة المؤقتة بسبب كتابة في مساحة العمل';

  @override
  String get chatToolCallWorkflowRunEventReport => 'تم الإبلاغ';

  @override
  String get chatToolCallWorkflowRunEventPhaseEntered => 'دخل المرحلة';

  @override
  String get chatToolCallWorkflowRunEventEscalationRaised =>
      'سأل الوكيل الرئيسي';

  @override
  String get chatToolCallWorkflowRunEventEscalationResolved => 'تمت الإجابة';

  @override
  String chatToolCallWorkflowRunEventRunSettled(String status) {
    return 'استقر التشغيل · ⁨$status⁩';
  }

  @override
  String chatToolCallWorkflowRunEventUnknown(String type) {
    return '⁨$type⁩';
  }

  @override
  String get chatToolCallWorkflowRunEventNodeWaitingSlot => 'بانتظار موضع';

  @override
  String chatToolCallWorkflowRunEventNodeWaitingBackoff(
      String reason, num seconds) {
    return 'بانتظار المزوّد (⁨$reason⁩) · إعادة المحاولة خلال $seconds ث';
  }

  @override
  String get chatToolCallWorkflowRunEventNodeExecuting => 'أُرسل الطلب';

  @override
  String chatToolCallWorkflowRunEventConcurrencyChanged(
      String next, String previous) {
    return 'التزامن ⁨$previous⁩ إلى ⁨$next⁩';
  }

  @override
  String chatToolCallWorkflowRunEventRunCapsChanged(
      String next, String previous) {
    return 'حد التزامن ⁨$previous⁩ إلى ⁨$next⁩';
  }

  @override
  String get chatToolCallWorkflowRunThrottleReasonRateLimited =>
      'تجاوز حد المعدل';

  @override
  String get chatToolCallWorkflowRunThrottleReasonOverloaded => 'حمل زائد';

  @override
  String get chatToolCallWorkflowRunThrottleReasonOffpeak =>
      'طابور خارج أوقات الذروة';

  @override
  String get chatToolCallWorkflowRunThrottleReasonTransient => 'خطأ عابر';

  @override
  String chatToolCallWorkflowRunConcurrencyLabel(String cap) {
    return 'أقصى تزامن ⁨$cap⁩';
  }

  @override
  String chatToolCallWorkflowRunConcurrencyCooldown(String time) {
    return 'تبريد حتى ⁨$time⁩';
  }

  @override
  String chatToolCallWorkflowRunSubagentModelLabel(String model) {
    return 'الوكلاء الفرعيون ⁨$model⁩';
  }

  @override
  String chatToolCallWorkflowSubagentModelWithLevel(
      String level, String model) {
    return '⁨$model⁩ · التفكير ⁨$level⁩';
  }

  @override
  String chatToolCallWorkflowSubagentModelTooltip(String model) {
    return 'يعمل الوكلاء الفرعيون على ⁨$model⁩. يبقى الوكيل الرئيسي على نموذج الجلسة.';
  }

  @override
  String get chatToolCallTodoUpdating => 'جارٍ تحديث المهام المطلوبة';

  @override
  String get chatToolCallTodoUpdated => 'تم تحديث المهام المطلوبة';

  @override
  String get chatToolCallSearchFind => 'بحث';

  @override
  String chatToolCallSearchFindWithQuery(String query) {
    return 'بحث عن ⁨$query⁩';
  }

  @override
  String get chatToolCallSearchTools => 'البحث في الأدوات';

  @override
  String chatToolCallSearchToolsWithQuery(String query) {
    return 'البحث في الأدوات: ⁨$query⁩';
  }

  @override
  String get chatToolCallSearchList => 'سرد';

  @override
  String chatToolCallSearchListIn(String cwd) {
    return 'سرد في ⁨$cwd⁩';
  }

  @override
  String get chatToolCallSearchSearching => 'جارٍ البحث';

  @override
  String get chatToolCallSearchSearched => 'تم البحث';

  @override
  String get chatToolCallReadReading => 'جارٍ القراءة';

  @override
  String get chatToolCallReadRead => 'تمت القراءة';

  @override
  String get chatToolCallSessionContextReading => 'جارٍ قراءة السياق';

  @override
  String get chatToolCallSessionContextRead => 'تمت قراءة السياق';

  @override
  String get chatToolCallSessionContextTitle => 'قراءة سياق الجلسة';

  @override
  String get chatToolCallSessionContextQuery => 'الاستعلام';

  @override
  String get chatToolCallSessionContextResult => 'النتيجة';

  @override
  String get chatToolCallSessionContextNoResult => 'لم يُعد أي سياق.';

  @override
  String get chatToolCallExploreLabel => 'استكشاف';

  @override
  String get chatToolCallExploreBucketItems => 'عناصر';

  @override
  String get chatToolCallExploreEmptySummary => '0 ملفات';

  @override
  String get chatToolCallSourceSubAgent => 'وكيل فرعي';

  @override
  String get chatToolCallAgentLabel => 'وكيل فرعي';

  @override
  String get chatToolCallAgentPrompt => 'التعليمات';

  @override
  String get chatToolCallAgentFallback => 'وكيل فرعي';

  @override
  String get chatToolCallAgentBackgroundProcess => 'عملية وكيل في الخلفية';

  @override
  String get chatToolCallAgentBackgroundLaunch => 'تشغيل';

  @override
  String get chatToolCallAgentBackgroundLaunchFailed => 'فشل التشغيل';

  @override
  String get chatToolCallAgentBackgroundLaunching => 'جارٍ التشغيل';

  @override
  String get chatToolCallAgentBackgroundLaunched => 'تم التشغيل';

  @override
  String get chatToolCallAgentBackgroundActivity => 'النشاط';

  @override
  String get chatToolCallAgentBackgroundActivityStreaming =>
      'يعمل في الخلفية، جارٍ مزامنة المخرجات';

  @override
  String get chatToolCallAgentBackgroundActivityRunningWaiting =>
      'يعمل في الخلفية، بانتظار المخرجات';

  @override
  String get chatToolCallAgentBackgroundActivityReceived =>
      'وصلت مخرجات الوكيل الفرعي';

  @override
  String get chatToolCallAgentBackgroundActivityWaiting =>
      'بانتظار مخرجات الوكيل الفرعي';

  @override
  String get chatToolCallAgentOutputFile => 'ملف المخرجات';

  @override
  String get chatToolCallAgentThought => 'تفكير الوكيل الفرعي';

  @override
  String get chatToolCallAgentOutput => 'مخرجات الوكيل الفرعي';

  @override
  String get chatToolCallAgentOutputSyncing => 'جارٍ المزامنة';

  @override
  String chatToolCallAgentOutputError(String error) {
    return 'فشلت المزامنة: ⁨$error⁩';
  }

  @override
  String chatToolCallAgentOutputRecentRows(num total, String visible) {
    return 'آخر ⁨$visible⁩ صفوف من $total';
  }

  @override
  String get chatToolCallAgentOutputEmpty => 'لا توجد مخرجات بعد';

  @override
  String get chatToolCallCopyError => 'نسخ';

  @override
  String get chatToolCallCopyErrorCopied => 'تم النسخ';

  @override
  String get chatAttachmentsAdd => 'إضافة مرفق';

  @override
  String get chatAttachmentsAddDescription =>
      'أضف ملفات مرفقة إلى الرسالة الحالية. يمكنك أيضًا لصق الصور مباشرة.';

  @override
  String get chatAttachmentsRemove => 'إزالة المرفق';

  @override
  String chatAttachmentsMaxFileSize(String sizeMb) {
    return 'يجب ألا يزيد حجم المرفق على ⁨$sizeMb⁩ ميغابايت';
  }

  @override
  String chatAttachmentsReadFailed(String message) {
    return 'فشلت قراءة المرفق: ⁨$message⁩';
  }

  @override
  String chatAttachmentsMissingInlineImageContent(String filename) {
    return 'محتوى الصورة المرفقة ⁨$filename⁩ مفقود. أضفها مرة أخرى.';
  }

  @override
  String chatAttachmentsMissingInlinePdfContent(String filename) {
    return 'محتوى ملف PDF المرفق ⁨$filename⁩ مفقود. أضفه مرة أخرى.';
  }

  @override
  String chatAttachmentsOversizedInlineImage(
      String filename, String maxSize, num size) {
    return 'الصورة المرفقة ⁨$filename⁩ كبيرة جدًا ($size). اضغطها إلى ⁨$maxSize⁩ أو أقل وحاول مرة أخرى.';
  }

  @override
  String chatAttachmentsOversizedInlineVideo(
      String filename, String maxSize, num size) {
    return 'الفيديو المرفق ⁨$filename⁩ كبير جدًا ($size). اضغطه إلى ⁨$maxSize⁩ أو أقل وحاول مرة أخرى.';
  }

  @override
  String chatAttachmentsOversizedInlinePdf(
      String filename, String maxSize, num size) {
    return 'ملف PDF المرفق ⁨$filename⁩ كبير جدًا ($size). اضغطه إلى ⁨$maxSize⁩ أو أقل وحاول مرة أخرى.';
  }

  @override
  String chatAttachmentsRestoreDropped(String filenames) {
    return 'تعذّرت استعادة بعض مرفقات المسودة بعد إعادة التشغيل. أضفها مرة أخرى: ⁨$filenames⁩';
  }

  @override
  String get chatAttachmentsClipboardText => 'نص ملصوق';

  @override
  String chatAttachmentsClipboardTextDescription(String lineCount) {
    return '⁨$lineCount⁩ أسطر';
  }

  @override
  String get chatAttachmentsPreviewOpen => 'فتح معاينة الصورة';

  @override
  String get chatAttachmentsPreviewOpenVideo => 'فتح معاينة الفيديو';

  @override
  String get chatAttachmentsPreviewOpenText => 'فتح المرفق النصي';

  @override
  String get chatAttachmentsPreviewOpenPdf => 'فتح معاينة PDF';

  @override
  String get chatAttachmentsPreviewTitle => 'معاينة الصورة';

  @override
  String get chatAttachmentsPreviewPdfLoading => 'جارٍ تحميل معاينة PDF…';

  @override
  String get chatAttachmentsPreviewPdfUnavailable =>
      'لم يعد ملف PDF هذا متاحًا للمعاينة.';

  @override
  String get markdownImagePrevious => 'الصورة السابقة';

  @override
  String get markdownImageNext => 'الصورة التالية';

  @override
  String get markdownImageZoomIn => 'تكبير';

  @override
  String get markdownImageZoomOut => 'تصغير';

  @override
  String get markdownImageDownload => 'تنزيل الصورة';

  @override
  String get markdownImageDownloadFailed => 'فشل تنزيل الصورة';

  @override
  String get markdownImageDownloadStarted => 'بدأ تنزيل الصورة';

  @override
  String get markdownImageDownloadSucceeded => 'اكتمل التنزيل';

  @override
  String get chatAttachmentsPreviewLoading => 'جارٍ تحميل معاينة الصورة…';

  @override
  String get chatAttachmentsPreviewVideoLoading => 'جارٍ تحميل معاينة الفيديو…';

  @override
  String get chatAttachmentsPreviewUnavailable =>
      'لم تعد هذه الصورة متاحة للمعاينة.';

  @override
  String get chatAttachmentsPreviewVideoUnavailable =>
      'لم يعد هذا الفيديو متاحًا للمعاينة.';

  @override
  String get chatAttachmentsPreviewVideoUnsupported =>
      'لا يزال بالإمكان إرسال هذا الفيديو، لكن هذا الجهاز لا يستطيع معاينة صيغته أو ترميزه.';

  @override
  String get chatAttachmentsUploadWaitingSession => 'بانتظار الجلسة';

  @override
  String get chatAttachmentsUploadQueued => 'بانتظار الرفع';

  @override
  String chatAttachmentsUploadUploading(String progress) {
    return 'جارٍ الرفع ⁨$progress%⁩';
  }

  @override
  String get chatAttachmentsUploadCommitting => 'جارٍ إنهاء الرفع';

  @override
  String get chatAttachmentsUploadReady => 'اكتمل الرفع';

  @override
  String chatAttachmentsUploadFailed(String message) {
    return 'فشل الرفع: ⁨$message⁩';
  }

  @override
  String chatAttachmentsOversizedInlineFile(
      String filename, String maxSize, num size) {
    return '«⁨$filename⁩» حجمه $size، أكبر من حد الرفع المضمّن ⁨$maxSize⁩. اطلب من الوكيل تحميله من مجلده.';
  }

  @override
  String get chatAttachmentsUploadRuntimeRestarted =>
      'أُعيد تشغيل بيئة التشغيل وأُبطل هذا المرفق';

  @override
  String get chatComposerDraftRuntimeRebuilding =>
      'جارٍ إعادة بناء الجلسة، يرجى الانتظار';

  @override
  String get chatAttachmentsUploadRemoteMaterializationRequired =>
      'تعذّر تجهيز هذا المرفق البعيد، لذا لم يُرسل مساره المحلي.';

  @override
  String get chatAttachmentsUploadRetry => 'إعادة محاولة الرفع';

  @override
  String get chatComposerActionMenu => 'إضافة سياق';

  @override
  String get chatComposerInsertMentionShortcut => 'استخدم @ لإضافة سياق';

  @override
  String get chatComposerInsertSessionShortcut => 'إدراج جلسة بـ #';

  @override
  String get chatComposerInsertSlashShortcut => 'استخدم / للإمكانات';

  @override
  String get chatComposerInsertSkillShortcut => 'استخدم \$ للمهارات';

  @override
  String get chatSendDescription => 'إرسال النص والمرفقات الحالية.';

  @override
  String get chatQueueEnqueueDescription =>
      'وضع المسودة الحالية في الطابور وإرسالها تلقائيًا بعد انتهاء الرد الحالي.';

  @override
  String get chatStopDescription =>
      'إيقاف الرد الحالي فقط. تبقى الرسائل في الطابور محتجزة حتى تتابعها.';

  @override
  String get chatMentionTitle => 'إشارة';

  @override
  String get chatMentionBack => 'العودة إلى الفئات';

  @override
  String get chatMentionSelectItem => 'اختر عنصرًا لإدراجه في المحرر';

  @override
  String get chatMentionSearchHint =>
      'اكتب للبحث عن الإضافات أو الملفات أو المحادثات';

  @override
  String chatMentionSearching(String query) {
    return 'تصفية: ⁨$query⁩';
  }

  @override
  String get chatMentionEmptyResults => 'لا نتائج إشارة مطابقة';

  @override
  String get chatMentionCategoryEmpty => 'لا توجد فئات إشارة متاحة';

  @override
  String get chatMentionCategoryFiles => 'الملفات';

  @override
  String get chatMentionCategoryFilesDescription =>
      'البحث في ملفات مساحة العمل وإدراج مرجع';

  @override
  String chatMentionCategoryFilesSearching(String query) {
    return 'البحث في ملفات مساحة العمل عن «⁨$query⁩»';
  }

  @override
  String get chatMentionCategoryLoading => 'جارٍ البحث...';

  @override
  String get chatMentionFilesTitle => 'الملفات';

  @override
  String get chatMentionFilesEmpty => 'لا ملفات مطابقة';

  @override
  String get chatMentionSkillsTitle => 'المهارات';

  @override
  String get chatMentionSkillsEmpty => 'لا مهارات مطابقة';

  @override
  String get chatMentionSkillsSearchHint => 'اكتب للبحث عن المهارات';

  @override
  String get chatMentionSubagentsTitle => 'الوكلاء';

  @override
  String get chatMentionSubagentsEmpty => 'لا وكلاء مطابقون';

  @override
  String get chatMentionWhiteboardsTitle => 'السبورات';

  @override
  String get chatMentionWhiteboardsEmpty => 'لا سبورات مطابقة';

  @override
  String get chatMentionPluginsTitle => 'الإضافات';

  @override
  String get chatMentionPluginsEmpty => 'لا توجد إضافات متاحة للإشارة إليها';

  @override
  String get chatMentionPluginsConflict => 'الاسم يتعارض مع إضافة مفعّلة أخرى';

  @override
  String get chatMentionSessionsTitle => 'الجلسات';

  @override
  String get chatMentionSessionsEmpty => 'لا جلسات حديثة مطابقة';

  @override
  String get chatMentionSessionsSearchHint => 'اكتب للبحث في الجلسات الحديثة';

  @override
  String get chatSlashTitle => 'الأوامر والقدرات';

  @override
  String get chatSlashSearchHint =>
      'اكتب للبحث عن الأوامر أو المهارات أو الوكلاء';

  @override
  String get chatSlashAppSideDescription => 'فتح محادثة جانبية جديدة';

  @override
  String get chatSlashCommandsTitle => 'الأوامر';

  @override
  String get chatSlashSkillsTitle => 'المهارات';

  @override
  String get chatSlashSkillsEmpty => 'لا مهارات مطابقة';

  @override
  String get chatSlashSubagentsTitle => 'الوكلاء';

  @override
  String get chatSlashSubagentsEmpty => 'لا وكلاء مطابقون';

  @override
  String get chatSlashEmptyUnavailable =>
      'لم تُبثّ أي أوامر شرطة مائلة لجلسة وكيل Reev الحالية';

  @override
  String get chatSlashEmptyResults => 'لا أوامر شرطة مائلة مطابقة';

  @override
  String get chatErrorConnectionLost => 'فُقد الاتصال بالوكيل';

  @override
  String get chatErrorProcessExited => 'انتهت عملية الوكيل بشكل غير متوقع';

  @override
  String get chatErrorDismiss => 'إغلاق الخطأ';

  @override
  String get chatErrorRetry => 'إعادة المحاولة';

  @override
  String chatErrorReloginProvider(String provider) {
    return 'تسجيل الدخول إلى ⁨$provider⁩';
  }

  @override
  String get chatErrorActionRelogin => 'تسجيل الدخول مرة أخرى';

  @override
  String get chatErrorActionRefreshQuota => 'تحديث الحصة';

  @override
  String get chatErrorActionSwitchModel => 'تبديل النموذج';

  @override
  String get chatErrorActionRetryLater => 'حاول لاحقًا';

  @override
  String get chatErrorCopyTraceId => 'نسخ TraceID';

  @override
  String get chatErrorCopyFull => 'نسخ';

  @override
  String get chatErrorCopyFullCopied => 'تم نسخ تفاصيل الخطأ كاملة';

  @override
  String chatErrorCopyFailed(String error) {
    return 'فشل نسخ تفاصيل الخطأ: ⁨$error⁩';
  }

  @override
  String get chatErrorExpandDetails => 'عرض التفاصيل';

  @override
  String get chatErrorCollapseDetails => 'إخفاء التفاصيل';

  @override
  String get chatErrorFeedback => 'الإبلاغ عن مشكلة';

  @override
  String get chatErrorFeedbackOpened => 'فُتحت الملاحظات مع إرفاق سياق الخطأ';

  @override
  String get chatErrorNoAvailableModel =>
      'لا يوجد نموذج متاح. رقِّ خطتك أو اضبط نموذجًا مخصصًا.';

  @override
  String get chatErrorRemoteNoAvailableModel =>
      'لا يوجد نموذج متاح على هذا الجهاز البعيد بعد. اضبط النماذج على هذا الحاسوب أولًا؛ ستُزامَن مع الجهاز البعيد تلقائيًا بعد الحفظ.';

  @override
  String get chatErrorSendFailed => 'فشل الإرسال. حاول لاحقًا.';

  @override
  String get chatErrorModelSettings => 'إعدادات النموذج';

  @override
  String get chatErrorSetModels => 'ضبط';

  @override
  String chatQuotaStartPlanBucketDailyLow(
      String model, num percent, String remaining) {
    return 'بقي لدى ⁨$model⁩ $percent من حصته اليومية (⁨$remaining⁩ رمز).';
  }

  @override
  String chatQuotaStartPlanBucketActivityLow(
      String model, num percent, String remaining) {
    return 'بقي لدى ⁨$model⁩ $percent من حصته الترويجية (⁨$remaining⁩ رمز).';
  }

  @override
  String chatQuotaStartPlanModelVeryLow(
      String model, num percent, String remaining) {
    return 'بقي لدى ⁨$model⁩ $percent من حصة الخطة (⁨$remaining⁩ رمز).';
  }

  @override
  String chatQuotaStartPlanModelExhausted(String model) {
    return 'استُنفدت كل الحصة المتاحة لـ ⁨$model⁩. بدّل النموذج أو رقِّ خطتك.';
  }

  @override
  String get chatQuotaStartPlanDailyExhausted =>
      'استُنفدت حصة Start Plan. رقِّ خطتك أو انتظر إعادة ضبط الحصة.';

  @override
  String get chatQuotaStartPlanConcurrentLimit =>
      'النظام مشغول. بدّل النموذج أو رقِّ حسابك أو حاول لاحقًا.';

  @override
  String get chatQuotaStartPlanConcurrentLimitRetryExhausted =>
      'النظام مشغول، وبلغت إعادة المحاولة التلقائية حدها الأقصى. حاول لاحقًا أو رقِّ حسابك.';

  @override
  String get chatQuotaStartPlanConcurrentLimitSwitchModel =>
      'بلغ طلب النموذج الحالي حد التزامن. بدّل النموذج لمتابعة مهمتك الحالية.';

  @override
  String chatQuotaMcpQuotaExhausted(String server) {
    return 'استنفد Reev MCP «⁨$server⁩» حصة اليوم. تُعاد ضبطها غدًا.';
  }

  @override
  String chatQuotaMcpCodingPlanRequired(String server) {
    return 'لا توجد حصة لـ Reev MCP «⁨$server⁩». سجّل الدخول أو احصل على Coding Plan لاستخدامه.';
  }

  @override
  String get chatQuotaProviderLimited =>
      'بلغت حصة الحساب أو حد الخطة الحالي. رقِّ الخطة أو عدّلها للمتابعة.';

  @override
  String get chatQuotaActionUpgrade => 'ترقية';

  @override
  String get chatQuotaActionRenew => 'تجديد';

  @override
  String get chatQuotaActionSwitchModel => 'تبديل النموذج';

  @override
  String get chatQuotaActionSwitchProvider => 'تبديل المزوّد';

  @override
  String get chatQuotaActionRefresh => 'تحديث الحصة';

  @override
  String get chatPermissionTitle => 'مطلوب إذن';

  @override
  String get chatPermissionAwaitingApproval => 'بانتظار الموافقة';

  @override
  String get chatPermissionApprove => 'سماح';

  @override
  String get chatPermissionApproveAlways => 'سماح دائمًا';

  @override
  String get chatPermissionAllowForSession => 'سماح لهذه الجلسة';

  @override
  String get chatPermissionResponseFailed => 'لم تكتمل الموافقة. أعد المحاولة.';

  @override
  String get chatPermissionTimeoutNoAnswer =>
      'انتهت مهلة طلب الإذن دون رد، لذلك لم يُنفَّذ هذا الإجراء.';

  @override
  String get chatPermissionFullAccess => 'وصول كامل';

  @override
  String get chatPermissionFullAccessDescription =>
      'منح الوكيل وصولًا كاملًا دون تأكيد إضافي.';

  @override
  String get chatPermissionAllowCommandDescription =>
      'عدم السؤال مجددًا عن الأوامر المطابقة في هذا المشروع';

  @override
  String get chatPermissionAllowCommand => 'السماح دائمًا بهذا الأمر';

  @override
  String get chatPermissionAllowForProject => 'السماح دائمًا في هذا المشروع';

  @override
  String get chatPermissionCuaAllowForProject =>
      'السماح دائمًا باستخدام الحاسوب في هذا المشروع';

  @override
  String get chatPermissionCuaAllowForProjectDescription =>
      'عدم السؤال مجددًا عن إجراءات استخدام الحاسوب الرسمية في هذا المشروع';

  @override
  String get chatPermissionDeny => 'رفض';

  @override
  String get chatPermissionDenyAlways => 'رفض دائمًا';

  @override
  String get chatPermissionFiles => 'الملفات';

  @override
  String get chatPermissionKeyboardHint =>
      'استخدم Tab أو مفاتيح الأسهم للاختيار، ثم اضغط Enter للتأكيد';

  @override
  String get chatPermissionScopeCommandPrefix => 'بادئة الأمر';

  @override
  String get chatPermissionScopeExactCommand => 'هذا الأمر بالضبط فقط';

  @override
  String get chatPermissionWorkflowTitle => 'تشغيل مسار العمل هذا؟';

  @override
  String get chatPermissionWorkflowShowScript => 'عرض السكربت كاملًا';

  @override
  String get chatPermissionWorkflowHideScript => 'إخفاء السكربت الكامل';

  @override
  String get chatPermissionWorkflowRefine => 'تنقيح';

  @override
  String get chatPermissionWorkflowRefinePlaceholder =>
      'صف كيف ينبغي أن يتغير مسار العمل…';

  @override
  String get chatPermissionWorkflowAllowForSession =>
      'السماح دائمًا في هذه الجلسة';

  @override
  String get chatPermissionWorkflowAllowForSessionDescription =>
      'عدم السؤال مجددًا عن مسارات العمل في هذه الجلسة';

  @override
  String get chatPermissionWorkflowAmendTitle => 'تعديل مسار العمل هذا؟';

  @override
  String get chatPermissionWorkflowAmends => 'يعدّل التشغيل';

  @override
  String get chatPermissionWorkflowAmendsRunning =>
      'لا يزال قيد التشغيل وسيُوقَف';

  @override
  String get chatPermissionWorkflowAmendsScriptUnchanged => 'السكربت دون تغيير';

  @override
  String chatPermissionWorkflowSubagentModel(String model) {
    return 'يعمل الوكلاء الفرعيون على ⁨$model⁩';
  }

  @override
  String chatPermissionWorkflowSubagentModelDefault(String model) {
    return 'افتراضيًا يعمل الوكلاء الفرعيون على ⁨$model⁩';
  }

  @override
  String get chatPermissionWorkflowSettingsModelLead =>
      'يعمل الوكلاء الفرعيون على';

  @override
  String get chatPermissionWorkflowSettingsModelNoCatalog =>
      'يبقى الوكلاء الفرعيون على نموذج الجلسة';

  @override
  String get chatPermissionWorkflowSettingsModelNoCatalogReason =>
      'ليس لهذا الوكيل فهرس نماذج';

  @override
  String get chatPermissionWorkflowSettingsModelLeadDefault =>
      'افتراضيًا يعمل الوكلاء الفرعيون على';

  @override
  String get chatPermissionWorkflowSettingsModelNoCatalogDefault =>
      'افتراضيًا يبقى الوكلاء الفرعيون على نموذج الجلسة';

  @override
  String get chatPermissionWorkflowSettingsLimitLead => 'بحد أقصى';

  @override
  String get chatPermissionWorkflowSettingsLimitTrail =>
      'وكلاء فرعيين في الوقت نفسه';

  @override
  String get chatPermissionWorkflowSettingsLimitNone => 'لا حد خاصًا به';

  @override
  String chatPermissionWorkflowSettingsWas(String value) {
    return 'كان ⁨$value⁩';
  }

  @override
  String get chatPermissionWorkflowSettingsReset =>
      'العودة إلى القيمة المقترحة';

  @override
  String get chatPermissionWorkflowAllowOnceAdjusted =>
      'التشغيل مرة واحدة بالإعدادات المعدّلة';

  @override
  String get chatPermissionWorkflowAllowForSessionAdjusted =>
      'هذا التشغيل بالإعدادات المعدّلة؛ لا تُطرح أسئلة في التشغيلات اللاحقة وتحمل إعداداتها الخاصة';

  @override
  String get chatPermissionWorkflowSavedBadge => 'مسار عمل محفوظ';

  @override
  String get chatPermissionWorkflowSavedScopeProject => 'المشروع';

  @override
  String get chatPermissionWorkflowSavedArgs => 'المعاملات';

  @override
  String get chatPermissionWorkflowSaveTitle =>
      'حفظ مسار العمل هذا في المشروع؟';

  @override
  String get chatPermissionWorkflowSaveOverwriteTitle =>
      'استبدال مسار العمل المحفوظ الحالي؟';

  @override
  String get chatPermissionWorkflowSaveOverwriteHint =>
      'يوجد مسار عمل بهذا الاسم في هذا المسار. الحفظ يستبدل الملف كله.';

  @override
  String get chatPermissionWorkflowSavePath => 'المسار';

  @override
  String get chatPermissionWorkflowSaveDescription => 'الوصف';

  @override
  String get chatPermissionWorkflowSaveWhenToUse => 'متى يُستخدم';

  @override
  String get chatPermissionWorkflowSaveArgs => 'المعاملات';

  @override
  String get chatPermissionWorkflowSaveArgsName => 'الاسم';

  @override
  String get chatPermissionWorkflowSaveArgsType => 'النوع';

  @override
  String get chatPermissionWorkflowSaveArgsRequired => 'مطلوب';

  @override
  String get chatPermissionWorkflowSaveArgsRequiredYes => 'مطلوب';

  @override
  String get chatPermissionWorkflowSaveArgsRequiredNo => 'اختياري';

  @override
  String get chatPermissionWorkflowSaveArgsDefault => 'الافتراضي';

  @override
  String get chatPermissionWorkflowSaveArgsShowFewer => 'عرض معاملات أقل';

  @override
  String get chatPermissionWorkflowSaveShowMore => 'عرض المزيد';

  @override
  String get chatPermissionWorkflowSaveShowLess => 'عرض أقل';

  @override
  String get chatInteractionOriginSubagent => 'وكيل فرعي';

  @override
  String chatInteractionOriginSubagentTitle(String agentType) {
    return 'طلب من وكيل فرعي: ⁨$agentType⁩';
  }

  @override
  String chatInteractionOriginSubagentNamed(String description) {
    return 'وكيل فرعي · ⁨$description⁩';
  }

  @override
  String chatInteractionOriginSubagentTitleNamed(
      String agentType, String description) {
    return 'طلب من وكيل فرعي: ⁨$agentType⁩ · ⁨$description⁩';
  }

  @override
  String get chatCuaPermissionOpenAccessibility => 'فتح إعدادات إمكانية الوصول';

  @override
  String get chatCuaPermissionOpenScreenRecording => 'فتح تسجيل الشاشة';

  @override
  String get chatCuaPermissionOpening => 'جارٍ الفتح...';

  @override
  String chatCuaPermissionOpenFailed(String error) {
    return 'تعذّر فتح أذونات CUA: ⁨$error⁩';
  }

  @override
  String get chatElicitationTitle => 'مطلوب إدخال';

  @override
  String get chatElicitationKeyboardHint =>
      'استخدم Tab أو مفاتيح الأسهم للاختيار، ثم Enter أو Space للتحديد';

  @override
  String get chatElicitationCustomAnswer => 'إجابة مخصصة';

  @override
  String get chatElicitationCustomAnswerPlaceholder => 'أدخل إجابتك...';

  @override
  String get chatElicitationNoAnswerProvided => 'لم تُقدَّم إجابة';

  @override
  String get chatElicitationNoQuestions => 'لا توجد أسئلة.';

  @override
  String get chatElicitationDismiss => 'إغلاق';

  @override
  String get chatElicitationContinue => 'متابعة';

  @override
  String get chatElicitationReview => 'مراجعة';

  @override
  String get chatElicitationSubmit => 'إرسال';

  @override
  String get chatElicitationPreviousQuestion => 'السؤال السابق';

  @override
  String get chatElicitationNextQuestion => 'السؤال التالي';

  @override
  String chatElicitationCountdownSeconds(num seconds) {
    return '$seconds ث';
  }

  @override
  String get chatElicitationExpandQuestion => 'توسيع السؤال';

  @override
  String get chatElicitationCollapseQuestion => 'طي السؤال';

  @override
  String get chatElicitationExpandDialog => 'توسيع نافذة السؤال';

  @override
  String get chatElicitationCollapseDialog => 'طي نافذة السؤال';

  @override
  String get chatElicitationPlanApprovalApprove => 'موافقة';

  @override
  String get chatElicitationPlanApprovalApproveDescription =>
      'الخروج من وضع الخطة وبدء التنفيذ.';

  @override
  String get chatAskQuestionAsking => 'جارٍ طرح الأسئلة';

  @override
  String get chatAskQuestionAsked => 'تم الطرح';

  @override
  String get chatAskQuestionNoAnswerProvided => 'لم تُقدَّم إجابة';

  @override
  String get chatAskQuestionAutoContinued => 'لا إجابة؛ تابع تلقائيًا';

  @override
  String get chatPermissionAllowOnceDescription => 'السماح هذه المرة فقط';

  @override
  String get chatPermissionAllowAlwaysDescriptionCommand =>
      'عدم السؤال مجددًا عن الأمر نفسه';

  @override
  String get chatPermissionAllowAlwaysDescriptionFile =>
      'عدم السؤال مجددًا عن عملية الملف نفسها';

  @override
  String get chatPermissionAllowAlwaysDescriptionGeneric =>
      'عدم السؤال مجددًا عن طلب الإذن نفسه';

  @override
  String get chatPermissionDenyOnceDescription => 'رفضه الآن';

  @override
  String get chatPermissionDenyAlwaysDescriptionCommand =>
      'رفض الأمر نفسه دائمًا مستقبلًا';

  @override
  String get chatPermissionDenyAlwaysDescriptionFile =>
      'رفض عملية الملف نفسها دائمًا مستقبلًا';

  @override
  String get chatPermissionDenyAlwaysDescriptionGeneric =>
      'رفض طلب الإذن نفسه دائمًا مستقبلًا';

  @override
  String get chatPermissionFileChangeAdd => 'إنشاء';

  @override
  String get chatPermissionFileChangeUpdate => 'تعديل';

  @override
  String chatPermissionFileChangeAddMany(num count) {
    return 'ينشئ $count ملفات';
  }

  @override
  String chatPermissionFileChangeUpdateMany(num count) {
    return 'يحدّث $count ملفات';
  }

  @override
  String chatPermissionFileChangeMixedMany(num count) {
    return 'تحديث $count ملفات';
  }

  @override
  String get modeDefault => 'افتراضي';

  @override
  String get modePlan => 'الخطة';

  @override
  String get modeAcceptEdits => 'قبول التعديلات';

  @override
  String get modeLabelGlmDefault => 'افتراضي';

  @override
  String get modeLabelGlmBuild => 'اسأل قبل التغييرات';

  @override
  String get modeLabelGlmEdit => 'عدّل تلقائيًا';

  @override
  String get modeLabelGlmPlan => 'وضع التخطيط';

  @override
  String get modeLabelGlmGuarded => 'الوضع المستقل';

  @override
  String get modeDescriptionGlmGuarded => 'اسأل عند وجود مخاطرة';

  @override
  String get modeLabelGlmTwop => 'وضع 2P';

  @override
  String get modeDescriptionGlmTwop =>
      'حلّل قاعدة بيانات بعيدة (للقراءة فقط) باستخدام أدوات SQL.';

  @override
  String get modeLabelGlmYolo => 'وصول كامل';

  @override
  String get modeDescriptionGlmDefault => 'استخدم رسائل التأكيد الافتراضية.';

  @override
  String get modeDescriptionGlmBuild => 'اسأل قبل تغيير الملفات.';

  @override
  String get modeDescriptionGlmEdit => 'عدّل الملفات تلقائيًا.';

  @override
  String get modeDescriptionGlmPlan => 'خطّط قبل التعديل.';

  @override
  String get modeDescriptionGlmYolo => 'شغّل مع تأكيدات أقل.';

  @override
  String get todoPanelTitle => 'المهام المطلوبة';

  @override
  String get todoPanelCurrentTask => 'المهمة الحالية';

  @override
  String get todoPanelCompleted => 'اكتملت المهام المطلوبة';

  @override
  String get todoPanelToggle => 'تبديل لوحة المهام المطلوبة';

  @override
  String get planToolPanelBadge => 'لوحة الخطة';

  @override
  String get planToolPanelPlanTab => 'الخطة';

  @override
  String get planToolPanelRawTab => 'الخام';

  @override
  String planToolPanelCurrentMode(String mode) {
    return 'الوضع ⁨$mode⁩';
  }

  @override
  String get planToolPanelModeActions => 'تبديل الوضع';

  @override
  String planToolPanelModeSwitchFailed(String message) {
    return 'فشل تبديل الوضع: ⁨$message⁩';
  }

  @override
  String get planToolPanelEmpty => 'لا خطوات منظمة بعد.';

  @override
  String get planToolPanelExpand => 'توسيع الخطة';

  @override
  String get planToolPanelCollapse => 'طي الخطة';

  @override
  String get planToolPanelCopy => 'نسخ الخطة';

  @override
  String get planToolPanelCopied => 'تم نسخ الخطة';

  @override
  String get planToolPanelOpen => 'فتح الخطة في اللوحة الجانبية';

  @override
  String get planToolPanelViewFull => 'عرض الخطة كاملة';

  @override
  String get planToolPanelSyncing => 'جارٍ مزامنة الخطة…';

  @override
  String get planToolGuidanceEnterMode => 'تم دخول وضع الخطة';

  @override
  String get chatPermissionSwitchModePlaceholder => 'خطة التنفيذ';

  @override
  String get zcodeUnavailable => 'وكيل الذكاء الاصطناعي غير متاح';

  @override
  String get zcodeInitFailed => 'تعذّر تشغيل وكيل الذكاء الاصطناعي';

  @override
  String get zcodeErrorTASKOWNEDBYOTHERHOST =>
      'هذه المهمة قيد التشغيل بالفعل في عرض متصل آخر.';

  @override
  String get zcodeErrorSTALETASKOWNERCOMMAND =>
      'ينتمي هذا الإجراء إلى تشغيل أقدم وتم تجاهله.';

  @override
  String get zcodeErrorNOACTIVETASKOWNER =>
      'لا يتوفر مالك نشط للمهمة لهذا الإجراء.';

  @override
  String get zcodeErrorOWNERCOMMANDFAILED =>
      'تعذّر على مالك المهمة إكمال هذا الإجراء.';

  @override
  String get zcodeErrorMEDIABUDGETCURRENTATTACHMENTTOOLARGE =>
      'المرفقات الحالية كبيرة جدًا لطلب واحد. أزل المرفقات أو اضغطها وحاول مرة أخرى.';

  @override
  String get zcodeErrorMEDIABUDGETCURRENTIMAGETOOLARGE =>
      'مرفقات الصور الحالية كبيرة جدًا. أزل الصور أو اضغطها وحاول مرة أخرى.';

  @override
  String get zcodeErrorMEDIABUDGETCURRENTVIDEOTOOLARGE =>
      'مرفقات الفيديو الحالية كبيرة جدًا. أزل الفيديوهات أو اضغطها وحاول مرة أخرى.';

  @override
  String get zcodeErrorZCODERUNTIMEMODELUNAVAILABLE =>
      'النموذج الحالي لم يعد متاحًا. اختر نموذجًا متاحًا من قائمة النماذج الحالية للمتابعة.';

  @override
  String get zcodeErrorZCODEBIGMODELTEAMPLANMEMBERREQUIRED =>
      'النموذج الحالي غير متاح. تحقق مما إذا كان الحساب الحالي قد أُضيف إلى قائمة أعضاء المشروع.';

  @override
  String zcodeErrorCLAUDEUNKNOWNCOMMAND(String command) {
    return 'لا يتعرف Claude Code على ⁨$command⁩. تحقق من اسم الأمر، أو بدّل إلى وكيل أو مهارة تدعمه وحاول مرة أخرى.';
  }

  @override
  String zcodeErrorCLAUDEUNKNOWNCOMMANDWITHARGS(String args, String command) {
    return 'لا يتعرف Claude Code على ⁨$command⁩ (المعاملات: ⁨$args⁩). تحقق من اسم الأمر، أو بدّل إلى وكيل أو مهارة تدعمه وحاول مرة أخرى.';
  }

  @override
  String get zcodeErrorProviderBusiness1006 =>
      'انتهت جلسة تسجيل الدخول. سجّل الدخول مرة أخرى.';

  @override
  String get zcodeErrorProviderBusiness1005 =>
      'استُنفدت حصة الخطة المجانية لهذا اليوم. رقِّ خطتك للمتابعة الآن، أو انتظر إعادة ضبط الحصة.';

  @override
  String get zcodeErrorProviderBusiness3006 =>
      'النموذج الحالي غير مشمول في هذه الخطة. بدّل إلى نموذج مسموح وحاول مرة أخرى.';

  @override
  String get zcodeErrorProviderBusiness3002 =>
      'ترسل الطلبات بسرعة كبيرة. حاول لاحقًا.';

  @override
  String get zcodeErrorProviderBusiness3001 =>
      'معاملات الطلب غير صالحة. تحقق من المدخلات وحاول مرة أخرى.';

  @override
  String get zcodeErrorProviderBusiness3008 =>
      'النظام مشغول. بدّل النموذج أو رقِّ حسابك أو حاول لاحقًا.';

  @override
  String get zcodeErrorProviderBusiness3009 =>
      'النظام مشغول. بدّل النموذج أو رقِّ حسابك أو حاول لاحقًا.';

  @override
  String get zcodeErrorProviderBusiness3010 =>
      'النظام مشغول. بدّل النموذج أو رقِّ حسابك أو حاول لاحقًا.';

  @override
  String get zcodeErrorProviderBusiness3102 =>
      'تجاوز هذا التشغيل أقصى مدة للتشغيل الواحد. أنشئ مهمة جديدة في غير أوقات الذروة للمتابعة.';

  @override
  String get zcodeErrorProviderBusiness2007 =>
      'الخدمة الأساسية غير متاحة مؤقتًا. حاول لاحقًا.';

  @override
  String get zcodeErrorProviderBusiness429 =>
      'ترسل الطلبات بسرعة كبيرة. حاول لاحقًا.';

  @override
  String get debugInfoTaskId => 'معرّف المهمة';

  @override
  String get debugInfoTraceId => 'معرّف التتبع';

  @override
  String get debugInfoSessionId => 'معرّف الجلسة';

  @override
  String get debugInfoProvider => 'المزوّد';

  @override
  String get debugInfoCopied => 'تم النسخ';

  @override
  String get resourceManagerTitle => 'مدير الموارد';

  @override
  String get resourceManagerLoading => 'جارٍ قراءة استخدام الموارد...';

  @override
  String get resourceManagerUnavailable => 'جسر مدير الموارد غير متاح';

  @override
  String get resourceManagerCpu => 'المعالج';

  @override
  String get resourceManagerMemory => 'الذاكرة';

  @override
  String get resourceManagerNetwork => 'الشبكة';

  @override
  String get resourceManagerNetworkDescription =>
      'يسجّل طلبات التطبيق المحلية أثناء فتح هذه النافذة. يحتفظ بآخر 1000.';

  @override
  String get resourceManagerNetworkFilter =>
      'تصفية حسب URL أو العملية أو PID أو الطريقة';

  @override
  String get resourceManagerNetworkClear => 'مسح';

  @override
  String get resourceManagerNetworkUnavailable => 'طلبات الشبكة غير متاحة';

  @override
  String get resourceManagerNetworkPrevious => 'السابق';

  @override
  String get resourceManagerNetworkNext => 'التالي';

  @override
  String get resourceManagerNetworkTime => 'الوقت';

  @override
  String get resourceManagerNetworkProcess => 'العملية / PID';

  @override
  String get resourceManagerNetworkMethod => 'الطريقة';

  @override
  String get resourceManagerNetworkEmpty => 'بانتظار طلبات شبكة جديدة…';

  @override
  String get resourceManagerNetworkNoMatches => 'لا طلبات مطابقة';

  @override
  String get resourceManagerStorage => 'التخزين';

  @override
  String get resourceManagerAppUsage => 'Reev';

  @override
  String get resourceManagerSystemUsage => 'النظام';

  @override
  String get resourceManagerCategoryBase => 'الخدمات الأساسية';

  @override
  String get resourceManagerCategoryBuiltinPlugin => 'الإضافات المدمجة';

  @override
  String get resourceManagerCategoryCommunityPlugin => 'إضافات المجتمع';

  @override
  String get resourceManagerEmpty => 'لا عمليات';

  @override
  String get resourceManagerSampling => 'جارٍ أخذ عينات المقاييس';

  @override
  String get resourceManagerColumnProcess => 'العملية';

  @override
  String get resourceManagerColumnPid => 'PID';

  @override
  String get feedbackCenterTitle => 'ملاحظات';

  @override
  String get feedbackCenterDescription =>
      'صف المشكلة وتابع تقدمها بعد الإرسال.';

  @override
  String get feedbackCenterSubmitTitle => 'إرسال ملاحظات';

  @override
  String get feedbackCenterTicketsTitle => 'ملاحظاتي';

  @override
  String get feedbackCenterBackToSubmit => 'العودة إلى إرسال الملاحظات';

  @override
  String get feedbackCenterSubmitTab => 'إرسال';

  @override
  String get feedbackCenterTicketsTab => 'ملاحظاتي';

  @override
  String get feedbackBackgroundTitle => 'جارٍ إرسال الملاحظات';

  @override
  String get feedbackBackgroundOpen => 'فتح تفاصيل إرسال الملاحظات';

  @override
  String get feedbackBackgroundOpenDetail => 'فتح التفاصيل';

  @override
  String get feedbackBackgroundDefaultDetail =>
      'يستمر إرسال الملاحظات ويتوقف إذا أغلقت التطبيق';

  @override
  String get feedbackBackgroundExpand => 'توسيع حالة إرسال الملاحظات';

  @override
  String get feedbackBackgroundCollapse => 'طي حالة إرسال الملاحظات';

  @override
  String get feedbackBackgroundDismiss => 'إخفاء حالة إرسال الملاحظات';

  @override
  String get feedbackBackgroundPauseLogs => 'إيقاف السجلات مؤقتًا';

  @override
  String get feedbackModulePluginMcp => 'الإضافات / MCP';

  @override
  String get feedbackModuleAgentTaskFailed => 'فشل مهمة الوكيل';

  @override
  String get feedbackModuleModelConfigApiKey => 'إعداد النموذج / مفتاح API';

  @override
  String get feedbackModuleModelCallError => 'خطأ في استدعاء النموذج';

  @override
  String get feedbackModulePermissionConfigSave => 'حفظ الأذونات / الإعدادات';

  @override
  String get feedbackModuleSshConnectionFailed => 'فشل اتصال SSH';

  @override
  String get feedbackModuleWslConnectionFailed => 'فشل اتصال WSL';

  @override
  String get feedbackModuleUiLayoutInteraction => 'تخطيط الواجهة / التفاعل';

  @override
  String get feedbackModuleModelSlowQuota => 'بطء استجابة النموذج / الحصة';

  @override
  String get feedbackModuleCrashInternalError => 'تعطل / خطأ داخلي';

  @override
  String get feedbackModuleDocsUsage => 'الوثائق / سؤال عن الاستخدام';

  @override
  String get feedbackModuleOther => 'أخرى';

  @override
  String get feedbackStatusPendingReview => 'تم الإرسال';

  @override
  String get feedbackStatusNeedInfo => 'نحتاج مزيدًا من المعلومات';

  @override
  String get feedbackStatusAccepted => 'مقبول';

  @override
  String get feedbackStatusClosedByReply => 'أُغلق بعد الرد';

  @override
  String get feedbackStatusCompleted => 'مكتمل';

  @override
  String get feedbackStatusRejected => 'مرفوض';

  @override
  String get feedbackStatusInDevelopment => 'قيد التطوير';

  @override
  String get feedbackStatusResolved => 'تم الحل';

  @override
  String get feedbackStatusReleased => 'تم الإصدار';

  @override
  String get feedbackStatusHintPendingReview =>
      'استلمناها وسنتعامل معها قريبًا.';

  @override
  String get feedbackStatusHintNeedInfo =>
      'نحتاج إلى مزيد من المعلومات. راجع رد الفريق أدناه.';

  @override
  String get feedbackStatusHintAccepted =>
      'قُبلت ملاحظتك. سنجدول إصلاحًا أو تحسينًا.';

  @override
  String get feedbackStatusHintClosedByReply =>
      'ردّ فريق المنتج وأغلق هذه الملاحظة. أرسل ملاحظة جديدة إذا استمرت المشكلة.';

  @override
  String get feedbackStatusHintArchived =>
      'ردّ فريق المنتج وأغلق هذه الملاحظة. أرسل ملاحظة جديدة إذا استمرت المشكلة.';

  @override
  String get feedbackStatusHintRejected =>
      'هذه الملاحظة غير مخطط لها حاليًا. يمكنك الاطلاع على التوضيح أدناه.';

  @override
  String get feedbackStatusHintInDevelopment =>
      'نعمل عليها. ستظهر التحديثات أدناه.';

  @override
  String get feedbackStatusHintResolved =>
      'تم إصلاح المشكلة وهي بانتظار الإصدار.';

  @override
  String get feedbackStatusHintReleased =>
      'الإصلاح أو التحسين المتعلق بها متاح الآن. شكرًا على ملاحظتك.';

  @override
  String get feedbackTimeJustNow => 'الآن';

  @override
  String feedbackTimeMinutesAgo(num count) {
    return 'منذ $count د';
  }

  @override
  String feedbackTimeHoursAgo(num count) {
    return 'منذ $count س';
  }

  @override
  String feedbackTimeDaysAgo(num count) {
    return 'منذ $count يوم';
  }

  @override
  String feedbackTimeSubmittedAt(String time) {
    return 'أُرسلت ⁨$time⁩';
  }

  @override
  String get feedbackTitleFallback => 'ملاحظات المستخدم';

  @override
  String get feedbackSubmitNotReported => 'غير مُبلَّغ';

  @override
  String get feedbackTicketsNewFeedback => 'ملاحظة جديدة';

  @override
  String get feedbackTicketsBackToList => 'العودة إلى القائمة';

  @override
  String get feedbackTicketsEmptyTitle => 'لا ملاحظات بعد';

  @override
  String get feedbackTicketsEmptyDescription =>
      'أرسل ملاحظة كلما واجهت مشكلة. سنزامن التقدم هنا.';

  @override
  String get feedbackTicketsEmptyAction => 'إرسال ملاحظات';

  @override
  String get feedbackTicketsPlaceholderTitle => 'اختر ملاحظة لعرض التفاصيل';

  @override
  String get feedbackTicketsPlaceholderDescription =>
      'ستظهر هنا ردود فريقنا. يمكنك أيضًا إضافة خطوات إعادة الإنتاج ولقطات الشاشة أو السجلات في التفاصيل.';

  @override
  String get feedbackTicketsGroupLast24h => 'آخر 24 ساعة';

  @override
  String get feedbackTicketsGroupLast7d => 'آخر 7 أيام';

  @override
  String get feedbackTicketsGroupEarlier => 'أقدم';

  @override
  String get feedbackTicketsColumnStatus => 'الحالة';

  @override
  String get feedbackTicketsColumnDescription => 'وصف المشكلة';

  @override
  String get feedbackTicketsColumnId => 'المعرّف';

  @override
  String get feedbackTicketsIssuePrefix => 'المشكلة #';

  @override
  String get feedbackDetailNoActivity => 'لا نشاط بعد';

  @override
  String get feedbackDetailIssueCopy => 'نسخ معرّف المشكلة';

  @override
  String get feedbackDetailIssueCopied => 'تم نسخ معرّف المشكلة';

  @override
  String get feedbackDetailIssueCopyFailed => 'تعذّر نسخ معرّف المشكلة';

  @override
  String get feedbackDetailViewFullProcess => 'عرض العملية كاملة';

  @override
  String get feedbackDetailYourDescription => 'وصفك';

  @override
  String get feedbackProcessBackToDetail => 'العودة إلى التفاصيل';

  @override
  String get feedbackProcessTitle => 'العملية';

  @override
  String get feedbackProcessCurrentLatest => 'الأحدث:';

  @override
  String get feedbackProgressTitle => 'التقدّم';

  @override
  String get feedbackProgressCurrentHandler => 'المسؤول الحالي:';

  @override
  String get feedbackProgressAssigneeDev => 'المطوّر';

  @override
  String get feedbackProgressAssigneeUnassigned => 'غير مُسنَد';

  @override
  String get feedbackProgressStageSubmitted => 'تم الإرسال';

  @override
  String get feedbackProgressStageReviewing => 'قيد المراجعة';

  @override
  String get feedbackProgressStageInProgress => 'قيد التنفيذ';

  @override
  String get feedbackProgressStageDone => 'تم';

  @override
  String get feedbackProgressStageClosed => 'مغلقة';

  @override
  String feedbackTimelineStepCount(num count) {
    return '$count خطوات';
  }

  @override
  String feedbackTimelineLatestUpdate(String time) {
    return 'حُدّثت ⁨$time⁩';
  }

  @override
  String get feedbackTimelineSyncWhenUpdated => 'ستُزامن التحديثات هنا';

  @override
  String get feedbackTimelineOfficialReply => 'رد الفريق';

  @override
  String get feedbackTimelineYourSupplement => 'أضفت معلومات';

  @override
  String get feedbackTimelineEmpty => 'لا نشاط بعد. سنُعلمك هنا عند حدوث تقدم.';

  @override
  String feedbackTimelineDuration(String time) {
    return 'استغرقت ⁨$time⁩';
  }

  @override
  String get feedbackTimelineAssignedToDev => 'أُسندت إلى التطوير';

  @override
  String get feedbackTimelineEventSubmitted => 'أُرسلت الملاحظة';

  @override
  String get feedbackTimelineEventProgressUpdated => 'حُدّث التقدم';

  @override
  String get feedbackTimelineEventConclusion => 'أُضيفت الخلاصة';

  @override
  String get feedbackTimelineEventFullLogUploaded =>
      'رُفعت السجلات الكاملة؛ وأُرسلت الملاحظة';

  @override
  String feedbackTimelineEventStatusChanged(String status) {
    return 'تغيّرت الحالة إلى ⁨$status⁩';
  }

  @override
  String feedbackTimelineEventAgentSubmitted(String name) {
    return 'أرسل ⁨$name⁩ ملاحظة عبر الوكيل';
  }

  @override
  String feedbackTimelineEventProgressUpdatedWithStatus(
      String message, String status) {
    return 'حُدّث التقدم (الحالة إلى ⁨$status⁩): ⁨$message⁩';
  }

  @override
  String feedbackTimelineEventProgressUpdatedWithMessage(String message) {
    return 'حُدّث التقدم: ⁨$message⁩';
  }

  @override
  String feedbackTimelineEventMarkedStatus(String message, String status) {
    return 'وُسمت بـ ⁨$status: $message⁩';
  }

  @override
  String get feedbackActorUser => 'المستخدم';

  @override
  String get feedbackActorProductManager => 'مدير المنتج';

  @override
  String get feedbackActorDev => 'المطوّر';

  @override
  String get feedbackDurationInstant => 'فوري';

  @override
  String get feedbackDurationLessThanMinute => 'أقل من دقيقة';

  @override
  String feedbackDurationMinutes(num count) {
    return '$count د';
  }

  @override
  String feedbackDurationHours(num count) {
    return '$count س';
  }

  @override
  String feedbackDurationDays(num count) {
    return '$count يوم';
  }

  @override
  String get feedbackSupplementTitle => 'معلومات إضافية';

  @override
  String get feedbackSupplementDescription =>
      'أضف هنا خطوات إعادة الإنتاج أو ملاحظات لقطات الشاشة أو مقتطفات السجلات أو مزيدًا من القرائن.';

  @override
  String get feedbackSupplementContinueTitle => 'إضافة مزيد من المعلومات';

  @override
  String get feedbackSupplementContinueDescription =>
      'يمكنك إضافة خطوات إعادة الإنتاج أو ملاحظات لقطات الشاشة أو مقتطفات السجلات أو قرائن جديدة أثناء عرض العملية.';

  @override
  String feedbackSupplementAttachmentTooLarge(String name) {
    return '⁨$name⁩ يتجاوز 100 ميجابايت ولا يمكن رفعه بعد.';
  }

  @override
  String get feedbackSupplementAttachment => 'مرفق';

  @override
  String feedbackSupplementUploadedAttachments(String names) {
    return 'المرفقات: ⁨$names⁩';
  }

  @override
  String get feedbackSupplementAddAttachment => 'إضافة مرفق';

  @override
  String get feedbackSupplementPlaceholder =>
      'أضف مزيدًا من التفاصيل أو الصق لقطة شاشة أو أضف ملفًا محليًا...';

  @override
  String feedbackSupplementRemoveAttachment(String name) {
    return 'إزالة ⁨$name⁩';
  }

  @override
  String get feedbackSupplementAttachmentHint =>
      'يدعم لقطات الشاشة الملصوقة أو الملفات المحلية. يجب أن يقل كل مرفق عن 100 ميجابايت.';

  @override
  String get feedbackSupplementSending => 'جارٍ الإرسال';

  @override
  String get feedbackSupplementSend => 'إرسال التحديث';

  @override
  String get feedbackTypeBugLabel => 'خطأ برمجي';

  @override
  String get feedbackTypeBugDescription => 'أخطاء أو تعطل أو سلوك غير متوقع';

  @override
  String get feedbackTypeUsageLabel => 'مساعدة في الاستخدام';

  @override
  String get feedbackTypeUsageDescription => 'خطوات أو إعدادات غير واضحة';

  @override
  String get feedbackTypeFeatureLabel => 'اقتراح';

  @override
  String get feedbackTypeFeatureDescription =>
      'إمكانات جديدة أو تحسينات في تجربة الاستخدام';

  @override
  String get feedbackTypePerformanceLabel => 'بطء الأداء';

  @override
  String get feedbackTypePerformanceDescription =>
      'تأخر أو بطء استجابة أو مشكلات موارد';

  @override
  String get feedbackSeverityP1HighLabel => 'لا أستطيع الاستخدام';

  @override
  String get feedbackSeverityP2MediumLabel => 'يؤثر على الاستخدام';

  @override
  String get feedbackSeverityP3LowLabel => 'مشكلة بسيطة / اقتراح';

  @override
  String get feedbackSubmitBugSectionTitle => 'ماذا حدث؟';

  @override
  String get feedbackSubmitBugTitleLabel => 'العنوان';

  @override
  String get feedbackSubmitBugTitlePlaceholder => 'مثال: فشل اتصال SSH';

  @override
  String get feedbackSubmitBugDescriptionLabel => 'التفاصيل';

  @override
  String get feedbackSubmitBugDescriptionPlaceholder =>
      'صف ما واجهته: أين نقرت وماذا حدث وماذا كنت تتوقع وهل ظهر خطأ. نحتفظ بوصفك الأصلي ونحلله بعد الإرسال.';

  @override
  String get feedbackSubmitBugHelper1 => 'الموقع';

  @override
  String get feedbackSubmitBugHelper2 => 'خطوات إعادة الإنتاج';

  @override
  String get feedbackSubmitBugHelper3 => 'النتيجة المتوقعة';

  @override
  String get feedbackSubmitBugHelper4 => 'النتيجة الفعلية / الخطأ';

  @override
  String get feedbackSubmitBugSupplementalDescription => '';

  @override
  String get feedbackSubmitBugScreenshotHint =>
      'الصق لقطة شاشة، أو أضف لقطة شاشة محلية كمرفق.';

  @override
  String get feedbackSubmitBugMissingTitle => 'يرجى إدخال عنوان';

  @override
  String get feedbackSubmitBugMissingDescription => 'يرجى وصف المشكلة';

  @override
  String get feedbackSubmitUsageSectionTitle => 'أين تعلق؟';

  @override
  String get feedbackSubmitUsageTitleLabel => 'عنوان السؤال';

  @override
  String get feedbackSubmitUsageTitlePlaceholder =>
      'مثال: لست متأكدًا كيف أُعدّ اتصالًا بعيدًا';

  @override
  String get feedbackSubmitUsageDescriptionLabel => 'الخطوة المتعثرة';

  @override
  String get feedbackSubmitUsageDescriptionPlaceholder =>
      'صف ما تحاول فعله، وأين تعثرت، وما الرسالة التي ظهرت لك، وكيف تريد أن نشرح لك أو نرشدك.';

  @override
  String get feedbackSubmitUsageHelper1 => 'المهمة الحالية';

  @override
  String get feedbackSubmitUsageHelper2 => 'الخطوة المتعثرة';

  @override
  String get feedbackSubmitUsageHelper3 => 'ما جرّبته';

  @override
  String get feedbackSubmitUsageHelper4 => 'المساعدة المطلوبة';

  @override
  String get feedbackSubmitUsageSupplementalDescription =>
      'تساعدنا الوحدة والنموذج في تحديد مشكلات الوثائق أو الإرشاد أو الإعدادات الافتراضية.';

  @override
  String get feedbackSubmitUsageScreenshotHint =>
      'يمكنك لصق لقطة شاشة للشاشة المتعثرة.';

  @override
  String get feedbackSubmitUsageMissingTitle => 'يرجى إدخال عنوان السؤال';

  @override
  String get feedbackSubmitUsageMissingDescription => 'يرجى وصف أين تعثرت';

  @override
  String get feedbackSubmitFeatureSectionTitle => 'ماذا تقترح؟';

  @override
  String get feedbackSubmitFeatureTitleLabel => 'عنوان الاقتراح';

  @override
  String get feedbackSubmitFeatureTitlePlaceholder =>
      'مثال: دعم تصدير تقرير المهمة بنقرة واحدة';

  @override
  String get feedbackSubmitFeatureDescriptionLabel => 'الاقتراح';

  @override
  String get feedbackSubmitFeatureDescriptionPlaceholder =>
      'صف ما تريد إضافته أو تحسينه: السيناريو، وما المزعج حاليًا، والسلوك المثالي، وما الذي سيوفره عليك.';

  @override
  String get feedbackSubmitFeatureHelper1 => 'السيناريو';

  @override
  String get feedbackSubmitFeatureHelper2 => 'الصعوبة الحالية';

  @override
  String get feedbackSubmitFeatureHelper3 => 'القدرة / التفاعل المتوقع';

  @override
  String get feedbackSubmitFeatureHelper4 => 'القيمة';

  @override
  String get feedbackSubmitFeatureSupplementalDescription =>
      'اختر وحدة لنقدّر الأولوية والأثر.';

  @override
  String get feedbackSubmitFeatureScreenshotHint =>
      'يمكنك إرفاق لقطة شاشة مرجعية أو رسم تخطيطي أو الشاشة المزعجة حاليًا.';

  @override
  String get feedbackSubmitFeatureMissingTitle => 'يرجى إدخال عنوان الاقتراح';

  @override
  String get feedbackSubmitFeatureMissingDescription => 'يرجى وصف الاقتراح';

  @override
  String get feedbackSubmitPerformanceSectionTitle => 'ما الذي يبدو بطيئًا؟';

  @override
  String get feedbackSubmitPerformanceTitleLabel => 'عنوان مشكلة الأداء';

  @override
  String get feedbackSubmitPerformanceTitlePlaceholder =>
      'مثال: قائمة المهام تفتح ببطء';

  @override
  String get feedbackSubmitPerformanceDescriptionLabel => 'أين البطء';

  @override
  String get feedbackSubmitPerformanceDescriptionPlaceholder =>
      'صف العملية البطيئة ومقدار البطء وهل يحدث في كل مرة وحجم البيانات أو المهمة التقريبي.';

  @override
  String get feedbackSubmitPerformanceHelper1 => 'العملية';

  @override
  String get feedbackSubmitPerformanceHelper2 => 'التأخير المحسوس';

  @override
  String get feedbackSubmitPerformanceHelper3 => 'ثبات إعادة الإنتاج';

  @override
  String get feedbackSubmitPerformanceHelper4 => 'حجم المهمة / البيانات';

  @override
  String get feedbackSubmitPerformanceSupplementalDescription =>
      'تُرفق تقارير الأداء السجلات افتراضيًا. تساعد الوحدة والنموذج في تحديد المسار البطيء.';

  @override
  String get feedbackSubmitPerformanceScreenshotHint =>
      'يمكنك إرفاق لقطات شاشة للتحميل أو التعليق أو استهلاك الموارد.';

  @override
  String get feedbackSubmitPerformanceMissingTitle =>
      'يرجى إدخال عنوان مشكلة الأداء';

  @override
  String get feedbackSubmitPerformanceMissingDescription =>
      'يرجى وصف ما هو بطيء';

  @override
  String get feedbackSubmitTemplateBugProblem => 'المشكلة:';

  @override
  String get feedbackSubmitTemplateBugSteps => 'الخطوات:';

  @override
  String get feedbackSubmitTemplateBugExpected => 'النتيجة المتوقعة:';

  @override
  String get feedbackSubmitTemplateBugActual => 'النتيجة الفعلية / الخطأ:';

  @override
  String get feedbackSubmitTemplateUsageTask => 'المهمة الحالية:';

  @override
  String get feedbackSubmitTemplateUsageBlockedStep => 'الخطوة المتعثرة:';

  @override
  String get feedbackSubmitTemplateUsageTried => 'ما جرّبته:';

  @override
  String get feedbackSubmitTemplateUsageHelp => 'المساعدة المطلوبة:';

  @override
  String get feedbackSubmitTemplateFeatureScenario => 'السيناريو:';

  @override
  String get feedbackSubmitTemplateFeatureCurrentPain => 'الصعوبة الحالية:';

  @override
  String get feedbackSubmitTemplateFeatureExpected =>
      'القدرة / التفاعل المتوقع:';

  @override
  String get feedbackSubmitTemplatePerformanceAction => 'العملية:';

  @override
  String get feedbackSubmitTemplatePerformanceDelay => 'التأخير المحسوس:';

  @override
  String get feedbackSubmitTemplatePerformanceReproducible =>
      'ثبات إعادة الإنتاج:';

  @override
  String feedbackSubmitTemplateOccurredAt(String timestamp) {
    return 'الوقت: ⁨$timestamp⁩';
  }

  @override
  String get feedbackSubmitTemplateOccurredAtPrefix => 'الوقت:';

  @override
  String feedbackSubmitTemplateProposedAt(String timestamp) {
    return 'وقت الاقتراح: ⁨$timestamp⁩';
  }

  @override
  String get feedbackSubmitTemplateProposedAtPrefix => 'وقت الاقتراح:';

  @override
  String get feedbackSubmitTemplateSectionErrorHeading =>
      'واجهت خطأ أثناء الاستخدام. يرجى المساعدة في التحقيق.';

  @override
  String get feedbackSubmitTemplateSectionErrorSummary => 'ملخص الخطأ';

  @override
  String feedbackSubmitTemplateSectionErrorSummaryLine(String message) {
    return 'ملخص الخطأ: ⁨$message⁩';
  }

  @override
  String get feedbackSubmitTemplateSectionErrorDetail => 'تفاصيل الخطأ';

  @override
  String feedbackSubmitTemplateSectionErrorTraceId(String traceId) {
    return 'TraceID: ⁨$traceId⁩';
  }

  @override
  String get feedbackSubmitTemplateSectionCopyErrorHeading =>
      'معلومات خطأ Reev';

  @override
  String get feedbackSubmitTemplateSectionNotProvided => 'غير متوفر';

  @override
  String get feedbackSubmitTemplateSectionRemoteLogEmpty =>
      'لم تُلتقط سجلات اتصال';

  @override
  String feedbackSubmitTemplateSectionTaskFeedbackTitle(String title) {
    return 'ملاحظات حول المهمة: ⁨$title⁩';
  }

  @override
  String get feedbackSubmitTemplateSectionRemoteConnectFailed =>
      'فشل الاتصال البعيد';

  @override
  String get feedbackSubmitTemplateSectionTaskHeading =>
      'واجهت مشكلة في هذه المهمة. يرجى المساعدة في التحقيق.';

  @override
  String get feedbackSubmitTemplateSectionTaskInfo => 'معلومات المهمة';

  @override
  String feedbackSubmitTemplateSectionTaskTitle(String title) {
    return 'عنوان المهمة: ⁨$title⁩';
  }

  @override
  String feedbackSubmitTemplateSectionTaskId(String id) {
    return 'معرّف المهمة: ⁨$id⁩';
  }

  @override
  String feedbackSubmitTemplateSectionTaskWorkspace(String path) {
    return 'مساحة العمل: ⁨$path⁩';
  }

  @override
  String feedbackSubmitTemplateSectionTaskSessionPath(String path) {
    return 'جلسة المهمة: ⁨$path⁩';
  }

  @override
  String feedbackSubmitTemplateSectionTaskLogPath(String path) {
    return 'سجل المهمة: ⁨$path⁩';
  }

  @override
  String get feedbackSubmitTemplateSectionProblem => 'المشكلة';

  @override
  String get feedbackSubmitTemplateSectionWhatDoing => 'ما كنت أفعله';

  @override
  String get feedbackSubmitTemplateSectionExpectedResult => 'النتيجة المتوقعة';

  @override
  String get feedbackSubmitTemplateSectionSupplement => 'يرجى الوصف:';

  @override
  String get feedbackSubmitTemplateSectionRemoteHeading =>
      'حدث خطأ أثناء الاتصال البعيد. يرجى المساعدة في التحقيق.';

  @override
  String get feedbackSubmitTemplateSectionRemoteLog => 'سجلات الاتصال (آخر 30)';

  @override
  String get feedbackSubmitTemplateSectionRemoteEnvironment =>
      'البيئة التي كنت أتصل بها';

  @override
  String get feedbackSubmitTemplateSectionFeatureSource => 'المصدر';

  @override
  String get feedbackSubmitTypeLabel => 'نوع الملاحظة';

  @override
  String get feedbackSubmitTypeHint => 'تغييره يحدّث دليل الوصف أدناه';

  @override
  String get feedbackSubmitSimpleDescriptionTitle => 'وصف المشكلة';

  @override
  String get feedbackSubmitSimpleDescriptionLabel => 'الوصف';

  @override
  String get feedbackSubmitSimpleDescriptionPlaceholder =>
      'صف المشكلة وأين حدثت وما كنت تتوقعه أو ما تريد تحسينه.';

  @override
  String get feedbackSubmitSimpleScreenshotTitle => 'لقطات الشاشة';

  @override
  String get feedbackSubmitSimpleScreenshotHint =>
      'الصق الصور أو اسحبها إلى هنا أو اختر ملفات.';

  @override
  String get feedbackSubmitSimpleScreenshotPrivacyHint =>
      'يرجى التحقق من خلو الصور من معلومات خاصة قبل الرفع.';

  @override
  String get feedbackSubmitSimpleContactTitle => 'التواصل';

  @override
  String get feedbackSubmitSimpleLogsTitle => 'السجلات';

  @override
  String get feedbackSubmitSimpleLogsLabel => 'رفع سجلات التشخيص';

  @override
  String get feedbackSubmitSimpleLogsHint =>
      'مفعّل افتراضيًا ويمكنك إيقافه. يرفع سجلات تشخيص اليوم وإسقاطًا آمنًا لإعدادات CLI وآثار استدعاءات النموذج لليوم؛ وتُستثنى قواعد البيانات. قد لا يزيل الحجب التلقائي كل معلومات العمل. يرجى الاختيار بعناية.';

  @override
  String get feedbackSubmitSimpleFooterHint =>
      'تابع التقدم لاحقًا في ملاحظاتي.';

  @override
  String get feedbackSubmitMissingDescription => 'يرجى وصف المشكلة أولًا';

  @override
  String get feedbackSubmitAddScreenshot => 'إضافة لقطة شاشة';

  @override
  String get feedbackSubmitRemoveScreenshot => 'إزالة';

  @override
  String get feedbackSubmitContactLabel => 'التواصل';

  @override
  String get feedbackSubmitContactHint =>
      'اختياري، للمتابعة. يمكنك أيضًا إدخال حساب اجتماعي آخر.';

  @override
  String get feedbackSubmitContactPlaceholder =>
      'example@domain.com / حساب اجتماعي';

  @override
  String get feedbackSubmitSupplementalTitle => 'معلومات إضافية';

  @override
  String get feedbackSubmitModuleLabel => 'الوحدة';

  @override
  String get feedbackSubmitSeverityLabel => 'الأثر';

  @override
  String get feedbackSubmitModelLabel => 'النموذج الحالي';

  @override
  String get feedbackSubmitModelUnavailable => 'لم يُكتشف نموذج';

  @override
  String get feedbackSubmitContinueUpload => 'متابعة الرفع';

  @override
  String get feedbackSubmitProcessing => 'جارٍ المعالجة';

  @override
  String get feedbackSubmitSubmitting => 'جارٍ الإرسال';

  @override
  String get feedbackSubmitSubmit => 'إرسال ملاحظات';

  @override
  String get feedbackFeatureRequestTitle => 'طلب ميزة';

  @override
  String get feedbackFeatureRequestDescriptionLabel => 'وصف الطلب';

  @override
  String get feedbackFeatureRequestDescriptionPlaceholder =>
      'مثال: أريد حفظ التعليمات الشائعة أثناء تشغيل مهمة، ثم إدراجها لاحقًا بنقرة واحدة.';

  @override
  String get feedbackFeatureRequestSolutionLabel => 'الحل المتوقع';

  @override
  String get feedbackFeatureRequestSolutionPlaceholder =>
      'مثال: إضافة قائمة تعليمات سريعة بجوار منطقة الكتابة مع إجراءات الإنشاء والتعديل والإدراج.';

  @override
  String get feedbackFeatureRequestContactLabel => 'التواصل';

  @override
  String get feedbackFeatureRequestReset => 'إعادة ضبط';

  @override
  String get feedbackFeatureRequestSubmit => 'إرسال الطلب';

  @override
  String get feedbackFeatureRequestMissingRequired =>
      'يرجى ملء وصف الطلب والحل المتوقع';

  @override
  String get feedbackFeatureRequestSource =>
      'قائمة المساعدة في رأس مساحة العمل / طلب ميزة';

  @override
  String get feedbackFeatureRequestSubmittedToast =>
      'تم إرسال الطلب. سنراجعه بعناية.';

  @override
  String get feedbackSubmissionConnectingLabel =>
      'جارٍ الاتصال بخدمة الملاحظات';

  @override
  String get feedbackSubmissionConnectingDetail =>
      'ستستمر لقطات الشاشة والسجلات في الرفع بعد إنشاء التذكرة';

  @override
  String get feedbackSubmissionCancelingCreateLabel => 'جارٍ إلغاء الإرسال';

  @override
  String get feedbackSubmissionCancelingCreateDetail =>
      'استُلم طلب الإلغاء. جارٍ إيقاف إنشاء التذكرة.';

  @override
  String get feedbackSubmissionCanceledLabel => 'أُلغي إرسال الملاحظات';

  @override
  String get feedbackSubmissionCanceledDetail => 'أُلغي إرسال الملاحظات';

  @override
  String get feedbackSubmissionUploadingScreenshotLabel =>
      'جارٍ رفع لقطة الشاشة';

  @override
  String get feedbackSubmissionSubmittedLabel => 'تم إرسال الملاحظات';

  @override
  String get feedbackSubmissionSubmittedDetail => 'سنراجعها قريبًا.';

  @override
  String get feedbackSubmissionSubmittedToast =>
      'تم إرسال الملاحظات. سنراجعها قريبًا.';

  @override
  String get feedbackSubmissionFailedLabel => 'فشل إرسال الملاحظات';

  @override
  String get feedbackSubmissionNetworkErrorDetail =>
      'تعذّر الاتصال بخدمة الملاحظات. تحقق من الشبكة أو VPN أو إعدادات الوكيل ثم حاول مرة أخرى.';

  @override
  String get feedbackSubmissionPostCreateNetworkErrorDetail =>
      'أُنشئت الملاحظة، لكن فشل رفع المواد الإضافية. افتح الملاحظة الموجودة لإضافة الملفات الناقصة؛ ولا تُرسلها مرة أخرى.';

  @override
  String get feedbackSubmissionPausingLogLabel =>
      'جارٍ إيقاف رفع السجلات مؤقتًا';

  @override
  String get feedbackSubmissionPausingLogDetail =>
      'استُلم طلب الإلغاء. يرجى الانتظار.';

  @override
  String get feedbackSubmissionExportingLogLabel =>
      'جارٍ تصدير السجلات الكاملة';

  @override
  String get feedbackSubmissionExportingLogDetail =>
      'قد يستغرق هذا بضع ثوانٍ بحسب حجم السجل المحلي';

  @override
  String get feedbackSubmissionUploadingLogLabel => 'جارٍ رفع السجلات الكاملة';

  @override
  String get feedbackSubmissionLogUploadSuccessLabel => 'اكتمل رفع السجلات';

  @override
  String get feedbackSubmissionLogUploadPausedLabel =>
      'توقف رفع السجلات مؤقتًا';

  @override
  String get feedbackSubmissionLogUploadPausedDetail =>
      'السجلات مطلوبة للتحقيق. يرجى متابعة الرفع.';

  @override
  String get feedbackSubmissionPreparingUploadDetail => 'جارٍ تجهيز الرفع';

  @override
  String get formsLabelsName => 'الاسم';

  @override
  String get formsLabelsDescription => 'الوصف';

  @override
  String get formsLabelsColor => 'اللون';

  @override
  String get formsLabelsSystemPrompt => 'تعليمات النظام';

  @override
  String get formsPlaceholdersAgentName => 'أدخل اسم الوكيل الفرعي';

  @override
  String get formsPlaceholdersAgentDescription => 'أدخل وصف الوكيل الفرعي';

  @override
  String get formsPlaceholdersAgentSystemPrompt => 'أدخل تعليمات النظام';

  @override
  String get formsValidationNameRequired => 'الاسم مطلوب';

  @override
  String formsValidationNameMinLength(String min) {
    return 'يجب ألا يقل الاسم عن ⁨$min⁩ أحرف';
  }

  @override
  String formsValidationNameMaxLength(String max) {
    return 'يجب ألا يتجاوز الاسم ⁨$max⁩ حرفًا';
  }

  @override
  String get formsValidationNamePattern =>
      'يمكن أن يحتوي الاسم على أحرف وأرقام وشرطات فقط';

  @override
  String get formsValidationDescriptionRequired => 'الوصف مطلوب';

  @override
  String get formsValidationSystemPromptRequired => 'تعليمات النظام مطلوبة';

  @override
  String get formsValidationAgentNameHint =>
      'أحرف وأرقام وشرطات فقط، من 3 إلى 50 حرفًا';

  @override
  String get formsValidationAgentDescriptionHint =>
      'صف باختصار غرض الوكيل الفرعي';

  @override
  String get formsValidationAgentSystemPromptHint =>
      'حدّد سلوك الوكيل الفرعي وقدراته';

  @override
  String formsValidationFileExists(String fileName) {
    return 'الملف ⁨$fileName⁩ موجود بالفعل';
  }

  @override
  String get taskListCronTaskLabel => 'مهمة مجدولة';

  @override
  String get taskListOffPeakTaskLabel => 'مهمة وقت الخمول';

  @override
  String taskListWorkflowRunAriaLabel(String name, String status) {
    return 'تشغيل مسار العمل ⁨$name: $status⁩';
  }

  @override
  String taskListWorkflowRunMoreRuns(num count) {
    return '+$count أخرى';
  }

  @override
  String taskListWorkflowRunMoreStations(num count) {
    return '+$count';
  }

  @override
  String get taskGroupCronGroupName => 'المهام المجدولة';

  @override
  String get workspaceOpenScheduledSettings => 'الأتمتة';

  @override
  String get settingsAutomationsTitle => 'الأتمتة';

  @override
  String get automationsBreadcrumbLabel => 'مسار الأتمتة';

  @override
  String get settingsAutomationsBetaBadge => 'تجريبي';

  @override
  String get automationsNoWorkspace => 'افتح مساحة عمل لإدارة مهامها المجدولة.';

  @override
  String get automationsWorkspaceLabel => 'المشروع';

  @override
  String get automationsDescription =>
      'جدول مهام متكررة أو أضف أعمالًا في الخلفية إلى الطابور لتعمل في وقت الخمول.';

  @override
  String get automationsDescriptionPopulated =>
      'شغّل المهام وفق جدول أو متى احتجت إليها.';

  @override
  String get automationsRefresh => 'تحديث';

  @override
  String get automationsRefreshing => 'جارٍ التحديث…';

  @override
  String get automationsCreate => 'إنشاء';

  @override
  String get automationsCreateViaChat => 'إنشاء في المحادثة';

  @override
  String get automationsCreateViaChatPrompt =>
      'كل يوم عمل في الساعة 9 صباحًا، لخّص تغييرات الشيفرة والمتابعات لهذا المشروع.';

  @override
  String get automationsCreateManually => 'إنشاء مهمة مجدولة';

  @override
  String get automationsListTitle => 'المهام المجدولة';

  @override
  String get automationsCreatedLabel => 'تم إنشاء المهمة';

  @override
  String get offPeakNotifyCompletedTitle => 'انتهت مهمة وقت الخمول';

  @override
  String offPeakNotifyCompletedBody(String title) {
    return 'اكتملت «⁨$title⁩» بنجاح.';
  }

  @override
  String get offPeakNotifyFailedTitle => 'فشلت مهمة وقت الخمول';

  @override
  String offPeakNotifyFailedBody(String title) {
    return 'توقفت «⁨$title⁩» بخطأ.';
  }

  @override
  String get offPeakSidebarGroupTitle => 'مهام وقت الخمول';

  @override
  String get offPeakNewTaskBannerText =>
      'ميزة جديدة للمشتركين: أنشئ «مهمة وقت الخمول» وسننجز مهمتك مجانًا في فترات فائض الحوسبة.';

  @override
  String get offPeakNewTaskBannerTipText =>
      'لا تستهلك هذه الميزة حصة خطة اشتراكك وهي متاحة للمشتركين حصريًا.';

  @override
  String offPeakNewTaskCarouselGoToSlide(String index) {
    return 'الانتقال إلى قالب مهمة وقت الخمول ⁨$index⁩';
  }

  @override
  String get offPeakNewTaskTemplateCustomizeTitle => 'تخصيص';

  @override
  String get offPeakNewTaskTemplateCustomizeDescription =>
      'تجاوز القالب وأخبره مباشرة بما تريد فعله.';

  @override
  String get offPeakTabsScheduled => 'المهام المجدولة';

  @override
  String get offPeakTabsIdle => 'مهمة وقت الخمول';

  @override
  String get automationsStatusFilterAll => 'الكل';

  @override
  String get automationsStatusFilterInProgress => 'قيد التنفيذ';

  @override
  String get automationsStatusFilterCompleted => 'مكتملة';

  @override
  String get automationsStatusFilterFailed => 'فاشلة';

  @override
  String get automationsStatusFilterEmpty => 'لا مهام تطابق هذه التصفية';

  @override
  String get offPeakKeepAwakeBanner =>
      'أبقِ حاسوبك مستيقظًا أثناء تشغيل Reev لمحادثة.';

  @override
  String get offPeakKeepAwakeBannerPhone =>
      'أبقِ هاتفك مستيقظًا أثناء تشغيل Reev لمحادثة.';

  @override
  String get offPeakSectionTitle => 'مهام وقت الخمول';

  @override
  String get offPeakCreateButton => 'إنشاء مهمة وقت الخمول';

  @override
  String get offPeakTemplatesSectionTitle => 'قالب مهمة وقت الخمول';

  @override
  String get offPeakListEmpty =>
      'لا مهام وقت الخمول بعد. أنشئ واحدة لتعمل في ساعات غير الذروة دون تكلفة إضافية.';

  @override
  String offPeakBadgePausedPosition(String position) {
    return 'رقم ⁨$position⁩ متوقفة مؤقتًا';
  }

  @override
  String get offPeakActionPauseHint =>
      'المهام المتوقفة مؤقتًا بعد تجاوز مدة انتظار الطابور تُعاد إلى الطابور';

  @override
  String get offPeakActionContinueHint =>
      'إذا انتهت صلاحية تذكرة الطابور، يعيد «استئناف» المهمة إلى آخر الطابور.';

  @override
  String offPeakBadgeQueuePosition(String position) {
    return 'رقم ⁨$position⁩ في الطابور';
  }

  @override
  String get offPeakStatusQueued => 'بانتظار حوسبة الخمول';

  @override
  String get offPeakStatusPaused => 'متوقفة مؤقتًا';

  @override
  String get offPeakStatusRunning => 'قيد التشغيل';

  @override
  String get offPeakStatusCompleted => 'نجحت';

  @override
  String get offPeakStatusFailed => 'فشلت';

  @override
  String get offPeakStatusCancelled => 'أُلغيت';

  @override
  String get offPeakGoToSession => 'الانتقال إلى الجلسة';

  @override
  String offPeakBoundSessionLabel(String title) {
    return 'تعمل في: ⁨$title⁩';
  }

  @override
  String get offPeakNavListUnavailable =>
      'فشل تحميل قائمة مهام وقت الخمول. حدّث وحاول مرة أخرى.';

  @override
  String get offPeakBoundSessionHint =>
      'تعمل في تلك الجلسة؛ وإيقاف الجلسة أثناء تشغيل المهمة يلغيها.';

  @override
  String get offPeakChatCreatedBoundHint => 'تعمل في هذه الجلسة';

  @override
  String get offPeakActionPause => 'إيقاف مؤقت';

  @override
  String get offPeakActionContinue => 'استئناف';

  @override
  String get offPeakActionCancel => 'إلغاء المهمة';

  @override
  String get offPeakCancelTitle => 'إلغاء مهمة وقت الخمول؟';

  @override
  String offPeakCancelDescription(String title) {
    return 'ستتوقف «⁨$title⁩» عن العمل. تبقى الملفات التي غيّرتها بالفعل.';
  }

  @override
  String get offPeakDeleteTitle => 'حذف مهمة وقت الخمول هذه؟';

  @override
  String get offPeakDeleteDescription =>
      'لا يمكن التراجع عن هذا الإجراء. إذا كانت المهمة في الطابور أو قيد التشغيل فستتوقف فورًا.';

  @override
  String get offPeakDeleteConfirm => 'حذف مهمة وقت الخمول';

  @override
  String get offPeakErrorQuota => 'بُلغ حد الطبقة المجانية. حاول لاحقًا.';

  @override
  String get offPeakErrorUnavailable =>
      'خدمة مهام وقت الخمول غير متاحة مؤقتًا. حاول لاحقًا.';

  @override
  String get offPeakErrorGeneric => 'فشلت عملية مهمة وقت الخمول.';

  @override
  String get offPeakCreateTitle => 'مهمة وقت خمول جديدة';

  @override
  String get offPeakCreateSubtitle =>
      'اضبط التعليمات وكيفية تشغيل هذه المهمة وقت الخمول.';

  @override
  String get offPeakCreateDefaultTitle => 'بلا عنوان';

  @override
  String get offPeakEditTitle => 'تعديل مهمة وقت الخمول';

  @override
  String get offPeakEditSubtitle =>
      'حدّث التعليمات وكيفية تشغيل هذه المهمة وقت الخمول.';

  @override
  String get offPeakModelSelectionRepairRequired =>
      'إعداد النموذج يحتاج إلى تحديث. اختر نموذجًا مرة أخرى واحفظ.';

  @override
  String get modelSelectionInvalidatedFallback =>
      'اختيار النموذج السابق لم يعد متاحًا. تم التبديل إلى الافتراضي الحالي؛ راجعه قبل المتابعة.';

  @override
  String get modelSelectionInvalidatedReselect =>
      'اختيار النموذج السابق لم يعد متاحًا. اختر نموذجًا مرة أخرى.';

  @override
  String get offPeakCreateSubmit => 'إنشاء مهمة وقت الخمول';

  @override
  String get offPeakEditSave => 'حفظ';

  @override
  String get offPeakEditPeakHoursWarning =>
      'تعمل هذه المهمة في ساعات الذروة، مما قد يسبب أخطاء.';

  @override
  String get offPeakFormSoonestAvailable => 'أقرب وقت متاح';

  @override
  String get offPeakFormTitleLabel => 'عنوان المهمة';

  @override
  String get offPeakFormTitlePlaceholder => 'مثل: إعادة هيكلة ليلية';

  @override
  String get offPeakFormInstructionsLabel => 'التعليمات';

  @override
  String get offPeakFormInstructionsPlaceholder =>
      'صف مهمة يمكن لـ Reev العمل عليها في الخلفية، مع النتيجة المتوقعة وأي قيود…';

  @override
  String get offPeakFormPermissionWarning =>
      'تشغيلات وقت الخمول بلا إشراف. الإجراءات التي تحتاج إلى تأكيد ستوقف المهمة مؤقتًا حتى ترد.';

  @override
  String get offPeakFormModelLabel => 'النموذج';

  @override
  String get offPeakThoughtMax => 'الأقصى';

  @override
  String get offPeakThoughtHigh => 'مرتفع';

  @override
  String get offPeakThoughtLow => 'منخفض';

  @override
  String get offPeakThoughtEnabled => 'مفعّل';

  @override
  String get offPeakThoughtOff => 'متوقف';

  @override
  String get offPeakThoughtNothink => 'بلا تفكير';

  @override
  String get offPeakFormKeepAwakeLabel => 'إبقاء حاسوبك قيد التشغيل';

  @override
  String get offPeakFormKeepAwakeHint =>
      'منع السكون عند الخمول (مفتاح على مستوى سطح المكتب؛ ومتاح أيضًا ضمن الإعدادات ثم عام).';

  @override
  String get offPeakTabSettings => 'الإعدادات';

  @override
  String get offPeakTabHistory => 'السجل';

  @override
  String get offPeakHistoryEmpty => 'لا سجل بعد.';

  @override
  String get offPeakHistoryColInstructions => 'التعليمات';

  @override
  String get offPeakHistoryDelete => 'حذف السجل';

  @override
  String offPeakHistoryDurationMinutes(num count) {
    return '$count د';
  }

  @override
  String get offPeakFormFullAccessHint =>
      'بدّل الأذونات إلى الوصول الكامل لتقليل إخفاقات المهام';

  @override
  String get offPeakDiscardTitle => 'تجاهل مسودة مهمة وقت الخمول؟';

  @override
  String get offPeakDiscardDescription =>
      'ستفقد تغييراتك على مهمة وقت الخمول الحالية.';

  @override
  String get offPeakDiscardConfirm => 'تجاهل';

  @override
  String get offPeakCreateCodingPlanOnly => 'لمستخدمي Coding Plan فقط';

  @override
  String get offPeakCreateAvailabilityUnavailable =>
      'تعذّر التحقق من التوفر. حدّث وحاول مرة أخرى.';

  @override
  String offPeakCreateLimitReachedAt(String time) {
    return 'بُلغ حد الطبقة المجانية. يمكنك إنشاء مهمة أخرى بعد ⁨$time⁩.';
  }

  @override
  String offPeakCreateRemainingHoursMinutes(String hours, num minutes) {
    return '⁨$hours⁩ س $minutes د';
  }

  @override
  String offPeakCreateRemainingHours(String hours) {
    return '⁨$hours⁩ س';
  }

  @override
  String offPeakCreateRemainingMinutes(num minutes) {
    return '$minutes د';
  }

  @override
  String get offPeakCreateRemainingLessThanMinute => 'أقل من دقيقة';

  @override
  String get offPeakCreateCodingPlanToast =>
      'مهام وقت الخمول متاحة لمشتركي Coding Plan فقط.';

  @override
  String get automationsMoreIdeas => 'قالب مهمة مجدولة';

  @override
  String get automationsTemplatesUnavailable => 'لا قوالب متاحة';

  @override
  String get automationsRunNow => 'تشغيل الآن';

  @override
  String get automationsRunNowQueued => 'تم التشغيل، سيبدأ قريبًا';

  @override
  String get automationsRunNowAlreadyRunning => 'يوجد تشغيل جارٍ بالفعل';

  @override
  String get automationsRunNowFailed => 'تعذّر تشغيل المهمة';

  @override
  String get automationsErrorCreate => 'تعذّر إنشاء المهمة. حاول مرة أخرى.';

  @override
  String get automationsErrorUpdate => 'تعذّر حفظ التغييرات. حاول مرة أخرى.';

  @override
  String get automationsErrorToggle =>
      'تعذّر تحديث حالة المهمة. حاول مرة أخرى.';

  @override
  String get automationsErrorRestart =>
      'تعذّرت إعادة تشغيل المهمة. حاول مرة أخرى.';

  @override
  String get automationsErrorDelete => 'تعذّر حذف المهمة. حاول مرة أخرى.';

  @override
  String get automationsErrorTargetNotFound =>
      'لم يُعثر على هذه المهمة المجدولة. ربما حُذفت.';

  @override
  String get automationsEditNewTask => 'مهمة جديدة';

  @override
  String get automationsEditCreateSubtitle =>
      'اضبط متى تعمل هذه المهمة وماذا تفعل وكيف تعمل.';

  @override
  String get automationsEditEditSubtitle =>
      'عدّل متى تعمل هذه المهمة وماذا تفعل وكيف تعمل.';

  @override
  String get automationsEditTabSettings => 'الإعدادات';

  @override
  String get automationsEditTabHistory => 'السجل';

  @override
  String get automationsEditCreateButton => 'إنشاء مهمة مجدولة';

  @override
  String get automationsEditTitlePlaceholder => 'أتمتة بلا عنوان';

  @override
  String get automationsEditPromptPlaceholder =>
      'مثل: راجع الإيداعات خلال آخر 24 ساعة ولخّص الأخطاء المحتملة وإصلاحاتها';

  @override
  String get automationsEmptyTitle => 'لا توجد أتمتة بعد';

  @override
  String get automationsEmptyDescription =>
      'أنشئ مهمة لتشغيل تعليمات وفق جدول متكرر.';

  @override
  String get automationsEmptyCreateManually => 'إنشاء يدويًا';

  @override
  String get automationsLifecycleActive => 'نشطة';

  @override
  String get automationsLifecyclePaused => 'متوقفة مؤقتًا';

  @override
  String get automationsLifecycleCompleted => 'مكتملة';

  @override
  String get automationsLifecycleFailed => 'فاشلة';

  @override
  String automationsRetryQueued(String attempt) {
    return 'المحاولة #⁨$attempt⁩ في الطابور';
  }

  @override
  String automationsNextRun(String whenValue) {
    return 'التشغيل التالي ⁨$whenValue⁩';
  }

  @override
  String automationsRunCountLimited(num count, String max) {
    return 'شُغّلت $count/⁨$max⁩ مرات';
  }

  @override
  String get automationsPause => 'إيقاف مؤقت';

  @override
  String get automationsResume => 'استئناف';

  @override
  String get automationsRestart => 'إعادة التشغيل';

  @override
  String get automationsMoreActions => 'المزيد من الإجراءات';

  @override
  String get automationsEdit => 'تعديل';

  @override
  String get automationsViewHistory => 'عرض السجل';

  @override
  String get automationsDelete => 'حذف';

  @override
  String get automationsDeleteTitle => 'حذف المهمة المجدولة';

  @override
  String automationsDeleteDescription(String title) {
    return 'حذف «⁨$title⁩»؟ لا يمكن التراجع عن هذا.';
  }

  @override
  String get automationsFrequencyHourly => 'كل ساعة';

  @override
  String get automationsFrequencyDaily => 'كل يوم';

  @override
  String get automationsFrequencyWeekdays => 'كل يوم عمل';

  @override
  String get automationsFrequencyWeekly => 'كل أسبوع';

  @override
  String get automationsFrequencyMonthly => 'كل شهر';

  @override
  String get automationsFrequencyCustom => 'مخصص';

  @override
  String get automationsWeekday0 => 'الأحد';

  @override
  String get automationsWeekday1 => 'الاثنين';

  @override
  String get automationsWeekday2 => 'الثلاثاء';

  @override
  String get automationsWeekday3 => 'الأربعاء';

  @override
  String get automationsWeekday4 => 'الخميس';

  @override
  String get automationsWeekday5 => 'الجمعة';

  @override
  String get automationsWeekday6 => 'السبت';

  @override
  String get automationsWeekdaySeparator => '، ';

  @override
  String automationsScheduleHourly(String minute) {
    return 'كل ساعة عند الدقيقة :⁨$minute⁩';
  }

  @override
  String automationsScheduleDaily(String time) {
    return 'يوميًا في ⁨$time⁩';
  }

  @override
  String automationsScheduleWeekdays(String time) {
    return 'كل يوم عمل في ⁨$time⁩';
  }

  @override
  String automationsScheduleWeekly(num days, String time) {
    return 'أسبوعيًا أيام $days في ⁨$time⁩';
  }

  @override
  String automationsScheduleMonthly(String day, String time) {
    return 'شهريًا في اليوم ⁨$day⁩ في ⁨$time⁩';
  }

  @override
  String automationsScheduleCustomMinutes(String interval) {
    return 'كل ⁨$interval⁩ دقيقة';
  }

  @override
  String automationsScheduleCustomHourly(String interval, String time) {
    return 'كل ⁨$interval⁩ ساعة عند الدقيقة :⁨$time⁩';
  }

  @override
  String automationsScheduleCustomDaily(String interval, String time) {
    return 'كل ⁨$interval⁩ يوم في ⁨$time⁩';
  }

  @override
  String automationsScheduleCustom(String interval, String time, String unit) {
    return 'كل ⁨$interval⁩ ⁨$unit⁩ في ⁨$time⁩';
  }

  @override
  String automationsScheduleCustomWeekly(
      num days, String interval, String time) {
    return 'كل ⁨$interval⁩ أسبوع أيام $days في ⁨$time⁩';
  }

  @override
  String automationsScheduleCustomMonthlyDates(
      num days, String interval, String time) {
    return 'كل ⁨$interval⁩ شهر في اليوم $days في ⁨$time⁩';
  }

  @override
  String automationsScheduleCustomMonthlyWeekday(
      String day, String interval, String time) {
    return 'كل ⁨$interval⁩ شهر في أول ⁨$day⁩ في ⁨$time⁩';
  }

  @override
  String automationsScheduleCustomYearly(
      String day, String interval, String month, String time) {
    return 'كل ⁨$interval⁩ سنة في ⁨$day/$month⁩ في ⁨$time⁩';
  }

  @override
  String get automationsScheduleOnce => 'مرة واحدة';

  @override
  String get automationsTimeSoon => 'قريبًا';

  @override
  String get automationsTimeJustNow => 'الآن';

  @override
  String automationsTimeMinutes(String value) {
    return '⁨$value⁩ د';
  }

  @override
  String automationsTimeHours(String value) {
    return '⁨$value⁩ س';
  }

  @override
  String automationsTimeDays(String value) {
    return '⁨$value⁩ يوم';
  }

  @override
  String automationsTimeIn(num amount) {
    return 'خلال $amount';
  }

  @override
  String automationsTimeAgo(num amount) {
    return 'منذ $amount';
  }

  @override
  String get automationsTriggerSchedule => 'مجدول';

  @override
  String get automationsTriggerManual => 'يدوي';

  @override
  String get automationsChatCreatedDefaultTitle => 'مهمة مجدولة';

  @override
  String get automationsChatCreatedScheduleFallback => 'تم الإنشاء';

  @override
  String get automationsChatCreatedOpen => 'الانتقال إلى المهام المجدولة';

  @override
  String get automationsFormCreateTitle => 'مهمة مجدولة جديدة';

  @override
  String get automationsFormEditTitle => 'تعديل المهمة المجدولة';

  @override
  String get automationsFormStatusLabel => 'الحالة';

  @override
  String get automationsFormTitleLabel => 'عنوان المهمة';

  @override
  String get automationsFormTitlePlaceholder => 'مثل: ملخص الاجتماع اليومي';

  @override
  String get automationsFormProjectLocalRequired => 'افتح مشروعًا محليًا أولًا';

  @override
  String get automationsFormScheduleLabel => 'الجدول';

  @override
  String automationsFormSchedulePreview(String summary) {
    return 'تعمل ⁨$summary⁩';
  }

  @override
  String get automationsFormScheduleAt => 'في';

  @override
  String automationsFormScheduleMonthDayValue(String day, String month) {
    return '⁨$day/$month⁩';
  }

  @override
  String get automationsFormScheduleYearDateLabel => 'اختر الشهر واليوم';

  @override
  String get automationsFormScheduleMinutePrefix => 'عند الدقيقة ';

  @override
  String get automationsFormScheduleMinuteSuffix => '';

  @override
  String get automationsFormScheduleWeekdaysLabel => 'اختر أيام الأسبوع';

  @override
  String get automationsCustomRepeatTitle => 'تكرار مخصص';

  @override
  String get automationsCustomRepeatFrequency => 'وتيرة التكرار';

  @override
  String get automationsCustomRepeatEnds => 'ينتهي';

  @override
  String get automationsCustomRepeatNeverEnds => 'لا ينتهي أبدًا';

  @override
  String get automationsCustomRepeatEndsOption => 'ينتهي';

  @override
  String get automationsCustomRepeatHours => 'ساعات';

  @override
  String get automationsCustomRepeatDays => 'أيام';

  @override
  String get automationsCustomRepeatMinutes => 'دقائق';

  @override
  String automationsCustomRepeatEvery(String interval) {
    return 'كل ⁨$interval⁩';
  }

  @override
  String automationsCustomRepeatCompactFrequency(String interval, String unit) {
    return 'كل ⁨$interval⁩ ⁨$unit⁩';
  }

  @override
  String get automationsCustomRepeatUnitMinute => 'دقائق';

  @override
  String get automationsCustomRepeatUnitHour => 'ساعات';

  @override
  String get automationsCustomRepeatUnitDay => 'أيام';

  @override
  String get automationsCustomRepeatUnitWeek => 'أسابيع';

  @override
  String get automationsCustomRepeatUnitMonth => 'أشهر';

  @override
  String get automationsCustomRepeatUnitYear => 'سنوات';

  @override
  String get automationsCustomRepeatRule => 'قاعدة التكرار';

  @override
  String get automationsCustomRepeatByDate => 'بالتاريخ';

  @override
  String get automationsCustomRepeatByWeekday => 'بيوم الأسبوع';

  @override
  String get automationsCustomRepeatPreviousMonth => 'الشهر السابق';

  @override
  String get automationsCustomRepeatNextMonth => 'الشهر التالي';

  @override
  String automationsCustomRepeatMonthLabel(String month, String year) {
    return '⁨$month/$year⁩';
  }

  @override
  String automationsFormDayOfMonth(String day) {
    return 'اليوم ⁨$day⁩';
  }

  @override
  String get automationsFormPromptLabel => 'التعليمات';

  @override
  String get automationsFormPromptPlaceholder =>
      'ماذا يجب أن تفعل هذه المهمة في كل مرة تعمل فيها؟';

  @override
  String get automationsFormModelLabel => 'النموذج';

  @override
  String get automationsFormModelPreviewRetry =>
      'فشل تحميل معلومات النموذج. أعد المحاولة';

  @override
  String get automationsFormWorkspaceUnavailableLabel => 'لا مشروع متاح';

  @override
  String get automationsFormWorkspaceUnavailable =>
      'افتح مشروعًا متاحًا قبل إنشاء مهمة مجدولة.';

  @override
  String get automationsFormRecurringLabel => 'التكرار إلى أجل غير مسمى';

  @override
  String get automationsFormRecurringHint =>
      'أوقفه للتوقف بعد عدد محدد من التشغيلات.';

  @override
  String get automationsFormMaxRunsLabel => 'الحد الأقصى للتشغيلات';

  @override
  String get automationsFormMaxRunsPlaceholder => 'مثل 5';

  @override
  String get automationsFormCancel => 'إلغاء';

  @override
  String get automationsFormSave => 'حفظ';

  @override
  String get automationsFormSaving => 'جارٍ الحفظ…';

  @override
  String get automationsUnsavedTitle => 'تجاهل مسودة المهمة المجدولة؟';

  @override
  String get automationsUnsavedDescription =>
      'ستفقد تغييراتك على هذه المهمة المجدولة';

  @override
  String get automationsUnsavedDiscard => 'تجاهل';

  @override
  String get automationsUnsavedSave => 'حفظ';

  @override
  String get automationsRunsTitle => 'سجل التشغيل';

  @override
  String get automationsRunsAwakeHint =>
      'لا تعمل المهام المجدولة إلا أثناء استيقاظ حاسوبك.';

  @override
  String get automationsRunsEmpty => 'لا تشغيلات بعد.';

  @override
  String get automationsRunsColTriggered => 'وقت التشغيل';

  @override
  String get automationsRunsColTrigger => 'المصدر';

  @override
  String get automationsRunsColStatus => 'الحالة';

  @override
  String get automationsRunsColDuration => 'المدة';

  @override
  String get automationsRunsStatusRunning => 'قيد التنفيذ';

  @override
  String get automationsRunsStatusSucceeded => 'نجح';

  @override
  String get automationsRunsStatusFailed => 'فشل';

  @override
  String get automationsRunsErrorUnavailable => 'لا تتوفر تفاصيل الخطأ';

  @override
  String get automationsRunsStatusStopped => 'متوقف';

  @override
  String get automationsRunsStatusSkipped => 'تم التخطي';

  @override
  String get automationsRunsOpenSession => 'الانتقال إلى الجلسة';

  @override
  String get automationsRunsOpenSessionFailed =>
      'المشروع الهدف غير متصل، لذا لا يمكن فتح هذه الجلسة.';

  @override
  String get automationsRunsDelete => 'حذف التشغيل';

  @override
  String get automationsRunsPrevPage => 'السابق';

  @override
  String get automationsRunsNextPage => 'التالي';

  @override
  String chatCuaReadinessToolsNotLoaded(num count) {
    return 'استخدام الحاسوب في Reev لا يزال قيد التحضير: لم تُحمَّل أدواته بعد (تم تحميل $count). امنح الأذونات أدناه؛ تظهر الأدوات عندما تصبح الأداة المساعدة جاهزة.';
  }

  @override
  String get chatCuaReadinessToolsPreparing =>
      'استخدام الحاسوب في Reev لا يزال قيد التحضير: لم تُحمَّل أدواته بعد. امنح الأذونات أدناه؛ تظهر الأدوات عندما تصبح الأداة المساعدة جاهزة.';

  @override
  String get chatToolCallCuaRequestAccess => 'فحص صلاحية استخدام الحاسوب';

  @override
  String get chatToolCallCuaAppName => 'استخدام الحاسوب';

  @override
  String get chatToolCallCuaGroupCompletedLabel => 'استخدام الحاسوب';

  @override
  String get chatToolCallCuaListApps => 'سرد التطبيقات العاملة';

  @override
  String get chatToolCallCuaGetAppState => 'قراءة واجهة التطبيق';

  @override
  String get chatToolCallCuaListWindows => 'سرد نوافذ التطبيق';

  @override
  String get chatToolCallCuaScreenshot => 'التقاط الشاشة كاملة';

  @override
  String get chatToolCallCuaZoom => 'تكبير منطقة من الشاشة';

  @override
  String get chatToolCallCuaOpenApplication => 'فتح تطبيق';

  @override
  String chatToolCallCuaOpenNamedApplication(String app) {
    return 'فتح ⁨$app⁩';
  }

  @override
  String chatToolCallCuaReadNamedApp(String app) {
    return 'قراءة واجهة ⁨$app⁩';
  }

  @override
  String chatToolCallCuaListNamedWindows(String app) {
    return 'سرد نوافذ ⁨$app⁩';
  }

  @override
  String chatToolCallCuaOpenTarget(String target) {
    return 'فتح مجلد «⁨$target⁩»';
  }

  @override
  String get chatToolCallCuaLeftClick => 'نقر';

  @override
  String chatToolCallCuaElementTarget(String index) {
    return 'العنصر #⁨$index⁩';
  }

  @override
  String chatToolCallCuaClickElement(String index) {
    return 'النقر على العنصر #⁨$index⁩';
  }

  @override
  String chatToolCallCuaClickElementFailed(String index) {
    return 'فشل النقر على العنصر #⁨$index⁩';
  }

  @override
  String chatToolCallCuaClickTarget(String target) {
    return 'النقر على ⁨$target⁩';
  }

  @override
  String chatToolCallCuaClickTargetFailed(String target) {
    return 'فشل النقر على ⁨$target⁩';
  }

  @override
  String get chatToolCallCuaDoubleClick => 'نقر مزدوج';

  @override
  String get chatToolCallCuaTripleClick => 'نقر ثلاثي';

  @override
  String get chatToolCallCuaRightClick => 'نقر بالزر الأيمن';

  @override
  String get chatToolCallCuaMiddleClick => 'نقر بالزر الأوسط';

  @override
  String get chatToolCallCuaScroll => 'تمرير';

  @override
  String get chatToolCallCuaDrag => 'سحب';

  @override
  String get chatToolCallCuaMouseMove => 'تحريك المؤشر';

  @override
  String get chatToolCallCuaType => 'كتابة نص';

  @override
  String chatToolCallCuaTypeText(String text) {
    return 'كتابة «⁨$text⁩»';
  }

  @override
  String get chatToolCallCuaDetailsAction => 'الإجراء';

  @override
  String get chatToolCallCuaDetailsResult => 'النتيجة';

  @override
  String get chatToolCallCuaDetailsState => 'حالة الواجهة المعادة';

  @override
  String get chatToolCallCuaDetailsRaw => 'عرض البيانات الخام';

  @override
  String get chatToolCallCuaDetailsRawInput => 'المدخلات الخام';

  @override
  String get chatToolCallCuaDetailsRawOutput => 'المخرجات الخام';

  @override
  String get chatToolCallCuaDetailsApp => 'التطبيق';

  @override
  String get chatToolCallCuaDetailsOperation => 'العملية';

  @override
  String get chatToolCallCuaDetailsValue => 'القيمة';

  @override
  String get chatToolCallCuaDetailsTarget => 'الهدف';

  @override
  String get chatToolCallCuaDetailsWindow => 'النافذة';

  @override
  String get chatToolCallCuaDetailsFocus => 'التركيز';

  @override
  String get chatToolCallCuaDetailsStateId => 'معرّف الحالة';

  @override
  String get chatToolCallCuaDetailsChanges => 'تغييرات الواجهة';

  @override
  String chatToolCallCuaDetailsElementTarget(String index) {
    return 'عنصر الواجهة #⁨$index⁩';
  }

  @override
  String chatToolCallCuaDetailsCoordinateTarget(String x, String y) {
    return 'الإحداثيات ⁨$x⁩، ⁨$y⁩';
  }

  @override
  String chatToolCallCuaDetailsChangeCounts(String added, String removed) {
    return '⁨$added⁩ مضاف، ⁨$removed⁩ محذوف';
  }

  @override
  String get chatToolCallCuaDetailsCompleted => 'اكتمل الإجراء';

  @override
  String get chatToolCallCuaDetailsFailed => 'فشل الإجراء';

  @override
  String get chatToolCallCuaDetailsKeyPressed => 'أُرسل الاختصار';

  @override
  String get chatToolCallCuaDetailsOpened => 'فُتح الهدف';

  @override
  String get chatToolCallCuaDetailsObserved => 'قُرئت واجهة التطبيق';

  @override
  String get chatToolCallCuaDetailsNoApps => 'لم يُعثر على تطبيقات عاملة';

  @override
  String get chatToolCallCuaDetailsNoWindows => 'لم يُعثر على نوافذ';

  @override
  String get chatToolCallCuaDetailsAppList => 'قائمة التطبيقات';

  @override
  String get chatToolCallCuaDetailsWindowList => 'قائمة النوافذ';

  @override
  String get chatToolCallCuaDetailsActive => 'نشط';

  @override
  String get chatToolCallCuaDetailsMainWindow => 'النافذة الرئيسية';

  @override
  String get chatToolCallCuaDetailsFocused => 'عليه التركيز';

  @override
  String get chatToolCallCuaDetailsUntitledWindow => 'نافذة بلا عنوان';

  @override
  String get chatToolCallCuaDetailsAccessReady => 'استخدام الحاسوب جاهز';

  @override
  String get chatToolCallCuaDetailsAccessIncomplete =>
      'أذونات استخدام الحاسوب غير مكتملة';

  @override
  String get chatToolCallCuaDetailsPermissions => 'حالة الأذونات';

  @override
  String get chatToolCallCuaDetailsEnvironment => 'البيئة';

  @override
  String get chatToolCallCuaDetailsAccessibility => 'إمكانية الوصول';

  @override
  String get chatToolCallCuaDetailsScreenRecording => 'تسجيل الشاشة';

  @override
  String get chatToolCallCuaDetailsAutomation => 'الأتمتة';

  @override
  String get chatToolCallCuaDetailsInputPermission => 'التحكم في الإدخال';

  @override
  String get chatToolCallCuaDetailsGranted => 'ممنوح';

  @override
  String get chatToolCallCuaDetailsDenied => 'غير ممنوح';

  @override
  String get chatToolCallCuaDetailsUnknown => 'غير معروف';

  @override
  String get chatToolCallCuaDetailsPlatform => 'المنصة';

  @override
  String get chatToolCallCuaDetailsBackend => 'الاتصال';

  @override
  String get chatToolCallCuaDetailsPermissionOwner => 'مالك الإذن';

  @override
  String get chatToolCallCuaDetailsElementStale => 'العنصر قديم';

  @override
  String get chatToolCallCuaDetailsFailureReason => 'سبب الفشل';

  @override
  String get chatToolCallCuaDetailsElementStaleReason =>
      'تغيّرت الواجهة ولم يعد العنصر الأصلي متاحًا.';

  @override
  String get chatToolCallCuaDetailsSuggestedAction => 'الإجراء المقترح';

  @override
  String get chatToolCallCuaDetailsElementStaleAction =>
      'اقرأ واجهة التطبيق مرة أخرى، ثم اختر الهدف من الحالة الجديدة.';

  @override
  String get chatToolCallCuaDetailsDuration => 'مدة الانتظار';

  @override
  String chatToolCallCuaDetailsWaited(num duration) {
    return 'انتظر $duration ثوانٍ';
  }

  @override
  String get chatToolCallCuaDetailsScreenshotCaptured => 'تم التقاط الشاشة';

  @override
  String get chatToolCallCuaDetailsScreenshot => 'لقطة شاشة';

  @override
  String get chatToolCallCuaDetailsScreenshotUnavailable =>
      'بيانات لقطة الشاشة غير متاحة';

  @override
  String get chatToolCallCuaDetailsOpenScreenshot => 'فتح معاينة لقطة الشاشة';

  @override
  String get chatToolCallCuaDetailsScope => 'النطاق';

  @override
  String get chatToolCallCuaDetailsFullScreen => 'الشاشة كاملة';

  @override
  String get chatToolCallCuaDetailsDimensions => 'الأبعاد';

  @override
  String get chatToolCallCuaDetailsFormat => 'الصيغة';

  @override
  String get chatToolCallCuaDetailsZoomed => 'تم تكبير منطقة من الشاشة';

  @override
  String get chatToolCallCuaDetailsZoomPreview => 'معاينة التكبير';

  @override
  String get chatToolCallCuaDetailsZoomUnavailable =>
      'بيانات صورة التكبير غير متاحة';

  @override
  String get chatToolCallCuaDetailsRegion => 'المنطقة المصدر';

  @override
  String get chatToolCallCuaDetailsBounds => 'معالجة الحدود';

  @override
  String get chatToolCallCuaDetailsClamped => 'قُيّدت بحدود الشاشة';

  @override
  String get chatToolCallCuaSetValue => 'ملء قيمة';

  @override
  String get chatToolCallCuaSelectText => 'تحديد نص';

  @override
  String get chatToolCallCuaKey => 'ضغط مفتاح';

  @override
  String get chatToolCallCuaHoldKey => 'إبقاء مفتاح مضغوطًا';

  @override
  String chatToolCallCuaPressKey(String key) {
    return 'ضغط ⁨$key⁩';
  }

  @override
  String get chatToolCallCuaPressKeyAction => 'ضغط';

  @override
  String get chatToolCallCuaPerformAction => 'تنفيذ إجراء في الواجهة';

  @override
  String get chatToolCallCuaWait => 'انتظار الواجهة';

  @override
  String chatToolCallCuaWaitDuration(num duration) {
    return 'انتظار $duration ثوانٍ';
  }

  @override
  String chatToolCallCuaSeconds(num duration) {
    return '$duration ثوانٍ';
  }

  @override
  String get chatToolCallCuaReadClipboard => 'قراءة الحافظة';

  @override
  String get chatToolCallCuaWriteClipboard => 'الكتابة في الحافظة';

  @override
  String get chatToolCallCuaStop => 'إيقاف التحكم بالحاسوب';

  @override
  String get chatToolCallCuaDefault => 'استخدام الحاسوب';

  @override
  String get cuaPermissionModalUnavailable =>
      'تعذّر التحقق من حالة إذن Helper بعد (قد لا يزال قيد البدء). تحقق مرة أخرى قبل فتح إعدادات النظام.';

  @override
  String get cuaPermissionLiveTitle => 'يحتاج استخدام الحاسوب إلى أذونات macOS';

  @override
  String get cuaPermissionLiveDescription =>
      'تحتاج مهمة استخدام حاسوب قيد التشغيل إلى أذونات macOS. هل تريد فتح دليل التفويض؟';

  @override
  String get cuaPermissionLiveConfirm => 'تفويض';

  @override
  String get cuaPermissionLiveCancel => 'ليس الآن';

  @override
  String get cuaPermissionModalRestartButton => 'إعادة تشغيل Helper';

  @override
  String get cuaPermissionModalRestarting => 'جارٍ إعادة تشغيل Helper…';

  @override
  String cuaPermissionModalRestartFailed(String error) {
    return 'تعذّرت إعادة تشغيل Helper: ⁨$error⁩';
  }

  @override
  String get cuaPermissionModalRelaunchAppButton => 'إعادة تشغيل Reev';

  @override
  String get cuaPermissionModalRelaunchAppHint =>
      'لا يزال لا يعمل بعد إعادة تشغيل Helper؟ أعد تشغيل Reev لإعادة تحميل عملية Helper بالكامل.';

  @override
  String get cuaPermissionStatusGranted => 'ممنوح';

  @override
  String get cuaPermissionStatusMissing => 'مفقود';

  @override
  String get cuaPermissionStatusUnknown => 'غير معروف';

  @override
  String get cuaPermissionStatusStale => 'التفويض يحتاج إلى تحقق';

  @override
  String get cuaPermissionStatusVerifying => 'ممنوح، جارٍ التحقق';

  @override
  String get cuaPermissionProbeVerifyingHint =>
      'إذن النظام موجود. جارٍ التحقق من التحكم الفعلي والتقاط الشاشة.';

  @override
  String get cuaPermissionToolsPreparing =>
      'أذونات النظام والتحكم المحلي جاهزة. بانتظار أن تحمّل هذه الجلسة أدوات استخدام الحاسوب.';

  @override
  String get cuaPermissionGrantAlreadySatisfied => 'هذا الإذن ممنوح بالفعل.';

  @override
  String get cuaPermissionToolsAgentUpdateRequired =>
      'الوكيل المتصل قديم جدًا لإجراء فحص جاهزية آمن. حدّثه أو أعد تشغيله ثم تحقق مرة أخرى.';

  @override
  String get cuaPermissionToolsUntrustedRuntime =>
      'عُثر على أدوات استخدام الحاسوب، لكنها لم تأتِ من إضافة Reev الموثقة. راجع تثبيت الإضافة ثم تحقق مرة أخرى.';

  @override
  String get cuaPermissionPermAccessibility => 'إمكانية الوصول';

  @override
  String get cuaPermissionPermAccessibilityPurpose =>
      'قراءة عناصر الواجهة والتحكم بها وتوليد المدخلات';

  @override
  String get cuaPermissionPermScreenRecording => 'تسجيل الشاشة';

  @override
  String get cuaPermissionPermScreenRecordingPurpose => 'التقاط الشاشة';

  @override
  String cuaPermissionOsFloorTitle(String current, String minimum) {
    return 'يتطلب استخدام الحاسوب macOS ⁨$minimum⁩ أو أحدث (الحالي نحو macOS ⁨$current⁩)';
  }

  @override
  String get cuaPermissionOsFloorDescription =>
      'يرجى ترقية macOS قبل استخدامه. لا يمكن إكمال إعداد الأذونات على الإصدارات الأقدم.';

  @override
  String get cuaPermissionReady => 'الأذونات جاهزة';

  @override
  String get cuaPermissionReadySessionValidationHint =>
      'سيتحقق Reev من أدوات استخدام الحاسوب على الجلسة نفسها عند بدء أول جلسة لك.';

  @override
  String get settingsComputerUseTitle => 'استخدام الحاسوب';

  @override
  String get settingsComputerUseToggleLabel => 'تفعيل استخدام الحاسوب';

  @override
  String get settingsComputerUseToggleDescription =>
      'تفعيل هذا يشغّل استخدام الحاسوب: خادم MCP الخاص به ومهاراته.';

  @override
  String get settingsComputerUseComposerEntryLabel =>
      'إظهار زر استخدام الحاسوب في منطقة الكتابة';

  @override
  String get settingsComputerUseComposerEntryDescription =>
      'عند الإيقاف يُخفى زر منطقة الكتابة.';

  @override
  String get settingsComputerUseComposerEntryRequiresEnabled =>
      'فعّل استخدام الحاسوب أولًا لإظهار هذا الزر في منطقة الكتابة.';

  @override
  String settingsComputerUseComposerEntrySaveFailed(String error) {
    return 'فشل الحفظ: ⁨$error⁩';
  }

  @override
  String get settingsComputerUsePluginDisabledHint =>
      'إضافة استخدام الحاسوب غير مفعّلة. فعّلها من الإضافات لاستخدام الحاسوب.';

  @override
  String get settingsComputerUseUnsupportedTitle =>
      'استخدام الحاسوب غير متاح هنا';

  @override
  String get settingsComputerUseUnsupportedRemoteDescription =>
      'استخدام الحاسوب غير مدعوم بعد في SSH أو WSL أو Docker أو البيئات البعيدة الأخرى. انتقل إلى مساحة عمل محلية على macOS أو Windows.';

  @override
  String get settingsComputerUseUnsupportedLinuxDescription =>
      'استخدام الحاسوب غير مدعوم بعد على أسطح مكتب Linux. انتقل إلى مساحة عمل محلية على macOS أو Windows.';

  @override
  String get settingsComputerUseUnsupportedBadge => 'غير متاح هنا';

  @override
  String get settingsComputerUseUnsupportedGroup => 'إمكانات مدمجة غير متاحة';

  @override
  String get scheduledPreviewKeepAwakeEnabled => 'إبقاء الجهاز مستيقظًا مفعّل';

  @override
  String get scheduledPreviewKeepAwakeDisabled => 'إبقاء الجهاز مستيقظًا معطّل';

  @override
  String scheduledPreviewToastRunning(String title) {
    return 'جارٍ تشغيل «⁨$title⁩»…';
  }

  @override
  String get scheduledPreviewToastView => 'عرض';

  @override
  String get scheduledPreviewAddSchedule => 'إضافة جدول';

  @override
  String get chatHighspeedLabel => 'Highspeed';

  @override
  String chatHighspeedExpiresAt(String time) {
    return 'تنتهي بطاقة Highspeed في ⁨$time⁩';
  }

  @override
  String chatHighspeedOriginalModel(String model) {
    return 'النموذج الأصلي: ⁨$model⁩';
  }

  @override
  String chatHighspeedRemainingTime(String time) {
    return 'الوقت المتبقي: ⁨$time⁩';
  }

  @override
  String get chatHighspeedGeneratedBy => 'أُنشئ بواسطة Highspeed';

  @override
  String get chatHighspeedShareAction => 'مشاركة';

  @override
  String get chatHighspeedViewAction => 'عرض';

  @override
  String get chatHighspeedShare => 'مشاركة هذا التشغيل المسرَّع';

  @override
  String get chatHighspeedShareFailed => 'تعذّرت المشاركة. حاول لاحقًا.';

  @override
  String chatHighspeedSavedDuration(num duration) {
    return 'تم توفير نحو $duration';
  }

  @override
  String get chatHighspeedStatusTag => 'Highspeed';

  @override
  String get chatHighspeedCardExpiredFallback =>
      'انتهت صلاحية بطاقة Highspeed. ستتابع بقية هذه الدورة بالنموذج الأصلي.';

  @override
  String get chatHighspeedRequestFailedFallback =>
      'Highspeed غير متاح مؤقتًا. ستتابع بقية هذه الدورة بالنموذج الأصلي.';

  @override
  String get globalNoticeHighspeedTitle => 'اكتمل تشغيل Highspeed';

  @override
  String globalNoticeHighspeedSummary(num duration, num tokens) {
    return '$tokens رمز مخرجات · $duration ث';
  }

  @override
  String get globalNoticeHighspeedTagline => 'شارك لحظة Highspeed';

  @override
  String get globalNoticeHighspeedSidebarTagline => 'شارك تسريعك';

  @override
  String get globalNoticeHighspeedShare => 'مشاركة';

  @override
  String get globalNoticeHighspeedView => 'عرض';

  @override
  String get globalNoticeHighspeedImageCopied => 'تم نسخ إحصاءات التسريع';

  @override
  String get globalNoticeHighspeedImageCopyFailed =>
      'تعذّر نسخ الصورة. حاول مرة أخرى.';

  @override
  String get globalNoticeHighspeedTextCopied => 'تم نسخ نص المشاركة';

  @override
  String get globalNoticeHighspeedTextCopyFailed =>
      'تعذّر نسخ نص المشاركة. حاول مرة أخرى.';

  @override
  String get globalNoticeHighspeedCopyImage => 'نسخ الصورة';

  @override
  String get globalNoticeHighspeedBadge => 'مزايا حصرية لـ Reev وCoding Plan';

  @override
  String get globalNoticeHighspeedStandardTaskSpeed => 'سرعة التوليد القياسية';

  @override
  String get globalNoticeHighspeedRelativeTaskDuration => 'زمن التوليد النسبي';

  @override
  String globalNoticeHighspeedSpeedSummary(num duration) {
    return 'HighSpeed · $duration';
  }

  @override
  String globalNoticeHighspeedLessWaiting(num percent) {
    return 'انتظار أقل بنسبة ⁨$percent%⁩';
  }

  @override
  String globalNoticeHighspeedCopySummary(num duration) {
    return 'استخدمت بطاقة Reev Highspeed ووفّرت $duration ث. جرّبها. نزّل Reev https://zcode.z.ai';
  }

  @override
  String globalNoticeHighspeedImageSummary(num duration, num tokens) {
    return '$tokens رمز · وُفّر $duration ث';
  }

  @override
  String get globalNoticeHighspeedClose => 'إغلاق بطاقة مشاركة Highspeed';

  @override
  String get zcodeErrorProviderBusiness3007 =>
      'رفضت بوابة الأمان الطلب. حاول لاحقًا أو تواصل مع الدعم.';

  @override
  String get zcodeErrorModelSuspiciousEmpty =>
      'لم يُرجع النموذج أي محتوى (غالبًا بسبب انتهاء صلاحية الرمز أو مشكلة في الخطة). أرسل مرة أخرى.';

  @override
  String get chatQuotaClose => 'إغلاق';

  @override
  String get chatRowTurn => 'دور';

  @override
  String get chatRowGuided => 'موجَّه';

  @override
  String get chatRowEpilogueShow => 'عرض التفاصيل';

  @override
  String get chatRowEpilogueHide => 'إخفاء التفاصيل';

  @override
  String get chatRowOriginBackgroundResult => 'نتيجة في الخلفية';

  @override
  String get chatRowOriginGoalContinuation => 'متابعة الهدف';

  @override
  String get chatRowOriginMailbox => 'رسالة من جلسة أخرى';

  @override
  String get chatRowOriginSynthetic => 'النظام';

  @override
  String get chatRowOriginWorkflowLaunch => 'مسار العمل';

  @override
  String get chatRowStateInterrupted => 'متوقف';

  @override
  String get chatRowStateFailed => 'فشل';

  @override
  String get chatRowToolStatusInputStreaming => 'قيد التجهيز';

  @override
  String get chatRowToolStatusPendingApproval => 'بانتظار الموافقة';

  @override
  String get chatRowToolStatusRunning => 'قيد التشغيل';

  @override
  String get chatRowToolStatusSuccess => 'تم';

  @override
  String get chatRowToolStatusError => 'خطأ';

  @override
  String get chatRowToolStatusCancelled => 'أُلغي';

  @override
  String get chatRowSubagentRunning => 'قيد التشغيل';

  @override
  String get chatRowSubagentSuccess => 'تم';

  @override
  String get chatRowSubagentFailed => 'فشل';

  @override
  String get chatRowSubagentCancelled => 'أُلغي';

  @override
  String chatRowBytes(num count) {
    return '$count بايت';
  }

  @override
  String get chatRowPendingTitle => 'بانتظار إجابتك';

  @override
  String get chatRowStatusRunning => 'يعمل';

  @override
  String get chatRowStatusIdle => 'خامل';

  @override
  String get explorerWorkspaceTitle => 'مساحة العمل';

  @override
  String get explorerBackToTasks => 'العودة إلى المهام';

  @override
  String get explorerRefresh => 'تحديث شجرة الملفات';

  @override
  String get explorerEmpty => 'هذا المجلد فارغ.';

  @override
  String get explorerNoResults => 'لا توجد ملفات مطابقة.';

  @override
  String get explorerSearchLabel => 'البحث في الملفات';

  @override
  String get explorerSearchPlaceholder => 'ابحث في الملفات...';

  @override
  String get explorerClearSearch => 'مسح البحث';

  @override
  String get explorerShowChangedFiles => 'عرض الملفات المتغيرة فقط';

  @override
  String get explorerShowAllFiles => 'عرض كل الملفات';

  @override
  String get explorerReadFailed => 'تعذّرت قراءة المجلد';

  @override
  String get explorerOpenWith => 'فتح باستخدام';

  @override
  String get explorerOpenInBrowser => 'فتح في المتصفح المدمج';

  @override
  String get explorerAddToChat => 'إضافة إلى المحادثة';

  @override
  String get explorerOpen => 'فتح';

  @override
  String get explorerReveal => 'فتح في مدير الملفات';

  @override
  String get explorerCopyAbsolutePath => 'نسخ المسار الكامل';

  @override
  String get explorerCopyRelativePath => 'نسخ المسار النسبي';

  @override
  String get explorerCopyPath => 'نسخ المسار';

  @override
  String get explorerMore => 'المزيد';

  @override
  String get explorerLoading => 'جارٍ التحميل...';

  @override
  String get explorerGitIgnored => 'متجاهَل';

  @override
  String get explorerGitModified => 'معدَّل';

  @override
  String get explorerGitAdded => 'مضاف';

  @override
  String get explorerGitDeleted => 'محذوف';

  @override
  String get explorerGitRenamed => 'أُعيدت تسميته';

  @override
  String get explorerGitUntracked => 'غير متتبَّع';

  @override
  String get explorerFileManagerTitle => 'الملفات';

  @override
  String get explorerShowNavigation => 'إظهار التنقل بين الملفات';

  @override
  String get explorerHideNavigation => 'إخفاء التنقل بين الملفات';

  @override
  String get explorerFileManagerEmpty => 'اختر ملفًا من قائمة التنقل';

  @override
  String get explorerResizeNavigation => 'تغيير حجم قائمة الملفات';

  @override
  String get explorerDirTitle => 'اختيار مجلد';

  @override
  String get explorerDirPathPlaceholder => 'أدخل المسار';

  @override
  String get explorerDirGo => 'انتقال';

  @override
  String get explorerDirShowHidden => 'إظهار المجلدات المخفية';

  @override
  String get explorerDirHideHidden => 'إخفاء المجلدات المخفية';

  @override
  String get explorerDirNoSubdirs => 'لا توجد مجلدات فرعية';

  @override
  String get explorerDirSelect => 'فتح مساحة العمل هنا';

  @override
  String get explorerDirOpening => 'جارٍ الفتح…';

  @override
  String get explorerCancel => 'إلغاء';

  @override
  String get explorerTabClose => 'إغلاق التبويب';

  @override
  String get explorerTabCloseOthers => 'إغلاق التبويبات الأخرى';

  @override
  String get explorerTabCloseAll => 'إغلاق كل التبويبات';

  @override
  String get explorerTabMoveLeft => 'تحريك لليسار';

  @override
  String get explorerTabMoveRight => 'تحريك لليمين';

  @override
  String get explorerTabAdd => 'إضافة تبويب';

  @override
  String get explorerTabOverview => 'البحث في التبويبات';

  @override
  String get explorerTabSearch => 'ابحث في التبويبات...';

  @override
  String get explorerTabsOpen => 'التبويبات المفتوحة';

  @override
  String get explorerTabsRecentlyClosed => 'التبويبات المغلقة مؤخرًا';

  @override
  String get explorerTabNew => 'تبويب جديد';

  @override
  String get explorerTabReview => 'مراجعة';

  @override
  String get explorerTabCodeViewer => 'عارض الشيفرة';

  @override
  String get explorerTabDiff => 'الفروقات';

  @override
  String get explorerViewerClose => 'إغلاق عارض الشيفرة';

  @override
  String get explorerViewerLoading => 'جارٍ تحميل الملف...';

  @override
  String get explorerViewerMissing =>
      'الملف غير موجود، أو لا يمكن لهذه البيئة الوصول إلى هذا المسار.';

  @override
  String get explorerViewerBinary =>
      'يبدو أن هذا الملف بيانات ثنائية ولا يمكن عرضه كشيفرة بعد.';

  @override
  String get explorerViewerImageUnavailable =>
      'معاينة الصورة غير متاحة حاليًا.';

  @override
  String get explorerViewerEdit => 'تعديل الملف';

  @override
  String get explorerViewerOpenExternal => 'فتح في تطبيق آخر';

  @override
  String get explorerViewerOpenExternalFailed =>
      'لم يتم العثور على تطبيق لفتح هذا الملف.';

  @override
  String get purchaseDialogTitle => 'ترقية الخطة';

  @override
  String get purchaseLoadErrorGoToWebsite =>
      'تعذّر تحميل صفحة الشراء داخل التطبيق. تابع على الموقع لإتمام عملية الشراء.';

  @override
  String get purchaseOpenWebsite => 'فتح الموقع';

  @override
  String composerRemove(String name) {
    return 'إزالة ⁨$name⁩';
  }

  @override
  String composerAttachmentFailed(String name) {
    return '⁨$name⁩، فشل';
  }

  @override
  String get composerAttach => 'إرفاق';

  @override
  String get composerAttachmentTooLarge =>
      'الملف كبير جدًا. الحد الأقصى 20 ميجابايت.';

  @override
  String get composerModel => 'النموذج';

  @override
  String get composerSendFailed => 'تعذّر الإرسال. تمت استعادة نصك.';

  @override
  String get composerBlocked => 'غير مسموح حاليًا.';

  @override
  String get composerChooseThought => 'اختر مستوى التفكير';

  @override
  String get composerChooseLevel => 'اختر المستوى';

  @override
  String get composerConnectionLost => 'انقطع الاتصال. جارٍ إعادة الاتصال…';

  @override
  String get runtimeHubStoppedBody =>
      'الخدمة متوقفة، فلن يعمل أي شيء حتى تشغّلها.';

  @override
  String get runtimeHubStoppedStart => 'تشغيل';

  @override
  String get composerNoWorkspace => 'لم يتم اختيار مجلد لهذه المحادثة.';

  @override
  String get runtimeStartFailed => 'تعذّر تشغيل المحرك المحلي.';

  @override
  String get runtimeStartFailedTimedOut =>
      'لم يستجب المحرك المحلي في الوقت المتوقع.';

  @override
  String get runtimeStartFailedReported =>
      'أبلغ المحرك المحلي عن خطأ أثناء التشغيل.';

  @override
  String get runtimeStartFailedPlatform => 'رفض أندرويد تشغيل المحرك المحلي.';

  @override
  String get runtimeStartFailedNoPlugin =>
      'هذه النسخة لا تحتوي على محرك محلي لتشغيله.';

  @override
  String get runtimeStartFailedUnknown => 'حدث ما منع تشغيل المحرك المحلي.';

  @override
  String get runtimeErrorDetails => 'التفاصيل';

  @override
  String get runtimeResetLabel => 'إعادة ضبط المحرك المحلي';

  @override
  String get runtimeResetConfirmTitle => 'إعادة ضبط المحرك المحلي؟';

  @override
  String get runtimeResetConfirmBody =>
      'سيؤدي هذا إلى مسح حالة المحرك المحلي والذاكرة المؤقتة على هذا الهاتف ليبدأ من جديد. تبقى محادثاتك وملفاتك وإعداداتك وحسابات الدخول كما هي. لحذف كل شيء، استخدم «مسح البيانات» من إعدادات أندرويد.';

  @override
  String get runtimeResetConfirmAction => 'إعادة الضبط وإعادة التشغيل';

  @override
  String get runtimeResetFailed => 'تعذّرت إعادة ضبط البيانات المحلية.';

  @override
  String get gitChangeContextOpenFile => 'فتح الملف';

  @override
  String chatRowTasksChip(String done, num total) {
    return 'المهام ⁨$done⁩/$total';
  }

  @override
  String chatRowWorkedForTools(num seconds, String tools) {
    return 'عمل لمدة $seconds ث · ⁨$tools⁩';
  }

  @override
  String botsBoundGroupsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count موضوع',
      many: '$count موضوع',
      few: '$count مواضيع',
      two: 'موضوعان',
      one: 'موضوع واحد',
      zero: '$count موضوع',
    );
    return '$_temp0';
  }

  @override
  String settingsResourceGroupItem(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصر',
      many: '$count عنصرًا',
      few: '$count عناصر',
      two: 'عنصران',
      one: 'عنصر واحد',
      zero: '$count عنصر',
    );
    return '$_temp0';
  }

  @override
  String chatCodeComments(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count تعليق',
      many: '$count تعليق',
      few: '$count تعليقات',
      two: 'تعليقان',
      one: 'تعليق واحد',
      zero: '$count تعليق',
    );
    return '$_temp0';
  }

  @override
  String chatWebElements(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصر ويب',
      many: '$count عنصر ويب',
      few: '$count عناصر ويب',
      two: 'عنصرا ويب',
      one: 'عنصر ويب واحد',
      zero: '$count عنصر ويب',
    );
    return '$_temp0';
  }

  @override
  String chatPptxElements(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصر شريحة',
      many: '$count عنصر شريحة',
      few: '$count عناصر شرائح',
      two: 'عنصرا شريحة',
      one: 'عنصر شريحة واحد',
      zero: '$count عنصر شريحة',
    );
    return '$_temp0';
  }

  @override
  String chatChangeSummaryFilesChanged(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تغيّر $count ملف',
      many: 'تغيّر $count ملفًا',
      few: 'تغيّرت $count ملفات',
      two: 'تغيّر ملفان',
      one: 'تغيّر ملف واحد',
      zero: 'لم يتغير أي ملف',
    );
    return '$_temp0';
  }

  @override
  String settingsMemoryViewerItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصر',
      many: '$count عنصرًا',
      few: '$count عناصر',
      two: 'عنصران',
      one: 'عنصر واحد',
      zero: '$count عنصر',
    );
    return '$_temp0';
  }

  @override
  String settingsMemoryViewerMemoryCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ذاكرة',
      many: '$count ذاكرة',
      few: '$count ذكريات',
      two: 'ذاكرتان',
      one: 'ذاكرة واحدة',
      zero: '$count ذاكرة',
    );
    return '$_temp0';
  }

  @override
  String chatSummaryPanelRunningBackgroundTasksMiniValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count في الخلفية',
      many: '$count في الخلفية',
      few: '$count في الخلفية',
      two: 'اثنان في الخلفية',
      one: 'واحد في الخلفية',
      zero: 'لا شيء في الخلفية',
    );
    return '$_temp0';
  }

  @override
  String chatStatusPanelRunningStatusValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count في الخلفية',
      many: '$count في الخلفية',
      few: '$count في الخلفية',
      two: 'اثنان في الخلفية',
      one: 'واحد في الخلفية',
      zero: 'لا شيء في الخلفية',
    );
    return '$_temp0';
  }

  @override
  String chatStatusPanelRunningAgentsValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count قيد التشغيل',
      many: '$count قيد التشغيل',
      few: '$count قيد التشغيل',
      two: 'اثنان قيد التشغيل',
      one: 'واحد قيد التشغيل',
      zero: 'لا شيء قيد التشغيل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketFetch(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عملية جلب',
      many: '$count عملية جلب',
      few: '$count عمليات جلب',
      two: 'عمليتا جلب',
      one: 'عملية جلب واحدة',
      zero: 'لا عمليات جلب',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallChangesGroupFile(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملف',
      many: '$count ملف',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: '$count ملف',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallChangesGroupTool(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أداة',
      many: '$count أداةً',
      few: '$count أدوات',
      two: 'أداتان',
      one: 'أداة واحدة',
      zero: '$count أداة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExecuteGroupCommand(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أمر',
      many: '$count أمر',
      few: '$count أوامر',
      two: 'أمران',
      one: 'أمر واحد',
      zero: '$count أمر',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowFeedbackCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملاحظة',
      many: '$count ملاحظة',
      few: '$count ملاحظات',
      two: 'ملاحظتان',
      one: 'ملاحظة واحدة',
      zero: 'لا ملاحظات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterUnlisted(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيل آخر غير مدرج',
      many: '$count وكيلًا آخر غير مدرج',
      few: '$count وكلاء آخرين غير مدرجين',
      two: 'وكيلان آخران غير مدرجين',
      one: 'وكيل واحد آخر غير مدرج',
      zero: 'لا وكلاء آخرون غير مدرجين',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowListCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مسار عمل',
      many: '$count مسار عمل',
      few: '$count مسارات عمل',
      two: 'مساران للعمل',
      one: 'مسار عمل واحد',
      zero: '$count مسار عمل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowListInvalid(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تعذّرت قراءة $count ملف',
      many: 'تعذّرت قراءة $count ملفًا',
      few: 'تعذّرت قراءة $count ملفات',
      two: 'تعذّرت قراءة ملفين',
      one: 'تعذّرت قراءة ملف واحد',
      zero: 'لا ملفات تعذّرت قراءتها',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowModelsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count نموذج',
      many: '$count نموذج',
      few: '$count نماذج',
      two: 'نموذجان',
      one: 'نموذج واحد',
      zero: '$count نموذج',
    );
    return '$_temp0';
  }

  @override
  String workflowsHubInvalid(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تعذّرت قراءة $count ملف',
      many: 'تعذّرت قراءة $count ملفًا',
      few: 'تعذّرت قراءة $count ملفات',
      two: 'تعذّرت قراءة ملفين',
      one: 'تعذّرت قراءة ملف واحد',
      zero: 'لا ملفات تعذّرت قراءتها',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseRounds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count جولة',
      many: '$count جولة',
      few: '$count جولات',
      two: 'جولتان',
      one: 'جولة واحدة',
      zero: '$count جولة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentToolCalls(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count استدعاء أداة',
      many: '$count استدعاء أداة',
      few: '$count استدعاءات أدوات',
      two: 'استدعاءان لأداة',
      one: 'استدعاء أداة واحد',
      zero: '$count استدعاء أداة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentSteps(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count خطوة',
      many: '$count خطوة',
      few: '$count خطوات',
      two: 'خطوتان',
      one: 'خطوة واحدة',
      zero: '$count خطوة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunHealthFailures(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إخفاق متتالٍ',
      many: '$count إخفاق متتالٍ',
      few: '$count إخفاقات متتالية',
      two: 'إخفاقان متتاليان',
      one: 'إخفاق متتالٍ واحد',
      zero: '$count إخفاق متتالٍ',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunHealthCachedSteps(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count خطوة مخزّنة مؤقتًا',
      many: '$count خطوة مخزّنة مؤقتًا',
      few: '$count خطوات مخزّنة مؤقتًا',
      two: 'خطوتان مخزّنتان مؤقتًا',
      one: 'خطوة مخزّنة مؤقتًا واحدة',
      zero: '$count خطوة مخزّنة مؤقتًا',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunHealthLeftover(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'الخطوات الـ$count أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.',
      many:
          'الخطوات الـ$count أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.',
      few:
          'الخطوات الـ$count أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.',
      two:
          'الخطوتان أدناه المعلَّمتان بأنهما قيد التشغيل بقايا من العملية التي انتهت، وليستا عملًا نشطًا.',
      one:
          'الخطوة أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.',
      zero: 'لا خطوات متبقية معلَّمة بأنها قيد التشغيل.',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowListRunsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count تشغيل',
      many: '$count تشغيل',
      few: '$count عمليات تشغيل',
      two: 'تشغيلان',
      one: 'تشغيل واحد',
      zero: '$count تشغيل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptSummaryPhases(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مرحلة',
      many: '$count مرحلة',
      few: '$count مراحل',
      two: 'مرحلتان',
      one: 'مرحلة واحدة',
      zero: 'لا مراحل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptSummarySteps(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count خطوة',
      many: '$count خطوة',
      few: '$count خطوات',
      two: 'خطوتان',
      one: 'خطوة واحدة',
      zero: 'لا خطوات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketSearch(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عملية بحث',
      many: '$count عملية بحث',
      few: '$count عمليات بحث',
      two: 'عمليتا بحث',
      one: 'عملية بحث واحدة',
      zero: 'لا عمليات بحث',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketList(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count قائمة',
      many: '$count قائمة',
      few: '$count قوائم',
      two: 'قائمتان',
      one: 'قائمة واحدة',
      zero: 'لا قوائم',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketFile(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملف',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaGroupEvent(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count حدث',
      many: '$count حدث',
      few: '$count أحداث',
      two: 'حدثان',
      one: 'حدث واحد',
      zero: '$count حدث',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaGroupMessage(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count رسالة',
      many: '$count رسالة',
      few: '$count رسائل',
      two: 'رسالتان',
      one: 'رسالة واحدة',
      zero: '$count رسالة',
    );
    return '$_temp0';
  }

  @override
  String chatRowStatusFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملف',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String gitPluralFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملف',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String gitPluralMoreFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: ' و$count ملف آخر',
      many: ' و$count ملفًا آخر',
      few: ' و$count ملفات أخرى',
      two: ' وملفان آخران',
      one: ' وملف آخر',
      zero: ' و$count ملف آخر',
    );
    return '$_temp0';
  }

  @override
  String gitPluralOmittedLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تم حذف $count سطرًا من العرض',
      many: 'تم حذف $count سطرًا من العرض',
      few: 'تم حذف $count أسطر من العرض',
      two: 'تم حذف سطرين من العرض',
      one: 'تم حذف سطر واحد من العرض',
      zero: 'تم حذف $count سطرًا من العرض',
    );
    return '$_temp0';
  }

  @override
  String gitPluralUnmodifiedLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count سطرًا دون تعديل',
      many: '$count سطرًا دون تعديل',
      few: '$count أسطر دون تعديل',
      two: 'سطران دون تعديل',
      one: 'سطر واحد دون تعديل',
      zero: '$count سطرًا دون تعديل',
    );
    return '$_temp0';
  }

  @override
  String gitGraphSubtitleCommits(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إيداعًا',
      many: '$count إيداعًا',
      few: '$count إيداعات',
      two: 'إيداعان',
      one: 'إيداع واحد',
      zero: '$count إيداعًا',
    );
    return '$_temp0';
  }

  @override
  String gitGraphSubtitleLatestCommits(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'أحدث $count إيداعًا',
      many: 'أحدث $count إيداعًا',
      few: 'أحدث $count إيداعات',
      two: 'أحدث إيداعين',
      one: 'أحدث إيداع',
      zero: 'أحدث $count إيداعًا',
    );
    return '$_temp0';
  }

  @override
  String gitGraphSubtitleLanes(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مسارًا',
      many: '$count مسارًا',
      few: '$count مسارات',
      two: 'مساران',
      one: 'مسار واحد',
      zero: '$count مسارًا',
    );
    return '$_temp0';
  }

  @override
  String chatRowToolCount(int count) {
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
  String settingsMcpStatusToolCount(int count) {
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
  String settingsSubagentsToolsCount(int count) {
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
  String chatToolCallChildCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أداة فرعية',
      many: '$count أداة فرعية',
      few: '$count أدوات فرعية',
      two: 'أداتان فرعيتان',
      one: 'أداة فرعية واحدة',
      zero: 'لا أدوات فرعية',
    );
    return '$_temp0';
  }

  @override
  String onboardingSessionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count جلسة',
      many: '$count جلسة',
      few: '$count جلسات',
      two: 'جلستان',
      one: 'جلسة واحدة',
      zero: 'لا جلسات',
    );
    return '$_temp0';
  }

  @override
  String onboardingFooterWorkspaceSelection(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مساحة عمل محددة',
      many: '$count مساحة عمل محددة',
      few: '$count مساحات عمل محددة',
      two: 'مساحتا عمل محددتان',
      one: 'مساحة عمل واحدة محددة',
      zero: 'لم تُختر مساحات عمل',
    );
    return '$_temp0';
  }

  @override
  String archivesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count جلسة',
      many: '$count جلسة',
      few: '$count جلسات',
      two: 'جلستان',
      one: 'جلسة واحدة',
      zero: 'لا جلسات',
    );
    return '$_temp0';
  }

  @override
  String archivesDeleteTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'حذف $count جلسة مؤرشفة؟',
      many: 'حذف $count جلسة مؤرشفة؟',
      few: 'حذف $count جلسات مؤرشفة؟',
      two: 'حذف جلستين مؤرشفتين؟',
      one: 'حذف جلسة مؤرشفة واحدة؟',
      zero: 'حذف $count جلسة مؤرشفة؟',
    );
    return '$_temp0';
  }

  @override
  String chatSelectionsMixedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count تحديدًا',
      many: '$count تحديدًا',
      few: '$count تحديدات',
      two: 'تحديدان',
      one: 'تحديد واحد',
      zero: 'لا تحديدات',
    );
    return '$_temp0';
  }

  @override
  String botsTopicCoverage(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تمت أرشفة $count رسالة نقاش؛ النطاق المقروء فقط مغطّى.',
      many: 'تمت أرشفة $count رسالة نقاش؛ النطاق المقروء فقط مغطّى.',
      few: 'تمت أرشفة $count رسائل نقاش؛ النطاق المقروء فقط مغطّى.',
      two: 'تمت أرشفة رسالتي نقاش؛ النطاق المقروء فقط مغطّى.',
      one: 'تمت أرشفة رسالة نقاش واحدة؛ النطاق المقروء فقط مغطّى.',
      zero: 'تمت أرشفة $count رسالة نقاش؛ النطاق المقروء فقط مغطّى.',
    );
    return '$_temp0';
  }

  @override
  String botsTopicGap(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تمت أرشفة $count رسالة نقاش؛ بعض السجل غير مغطّى.',
      many: 'تمت أرشفة $count رسالة نقاش؛ بعض السجل غير مغطّى.',
      few: 'تمت أرشفة $count رسائل نقاش؛ بعض السجل غير مغطّى.',
      two: 'تمت أرشفة رسالتي نقاش؛ بعض السجل غير مغطّى.',
      one: 'تمت أرشفة رسالة نقاش واحدة؛ بعض السجل غير مغطّى.',
      zero: 'تمت أرشفة $count رسالة نقاش؛ بعض السجل غير مغطّى.',
    );
    return '$_temp0';
  }

  @override
  String conversationShareRangeExceeded(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count صفًا فوق الحد',
      many: '$count صفًا فوق الحد',
      few: '$count صفوف فوق الحد',
      two: 'صفان فوق الحد',
      one: 'صف واحد فوق الحد',
      zero: 'لا صفوف فوق الحد',
    );
    return '$_temp0';
  }

  @override
  String taskListArchivedTaskCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مهمة مؤرشفة',
      many: '$count مهمة مؤرشفة',
      few: '$count مهام مؤرشفة',
      two: 'مهمتان مؤرشفتان',
      one: 'مهمة مؤرشفة واحدة',
      zero: 'لا مهام مؤرشفة',
    );
    return '$_temp0';
  }

  @override
  String taskListDeleteAllArchivedTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'حذف $count مهمة مؤرشفة؟',
      many: 'حذف $count مهمة مؤرشفة؟',
      few: 'حذف $count مهام مؤرشفة؟',
      two: 'حذف مهمتين مؤرشفتين؟',
      one: 'حذف مهمة مؤرشفة واحدة؟',
      zero: 'حذف $count مهمة مؤرشفة؟',
    );
    return '$_temp0';
  }

  @override
  String botsAllowedWorkspacesSelectedDescription(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'يمكن لهذا البوت استخدام $count مشروعًا محددًا.',
      many: 'يمكن لهذا البوت استخدام $count مشروعًا محددًا.',
      few: 'يمكن لهذا البوت استخدام $count مشاريع محددة.',
      two: 'يمكن لهذا البوت استخدام مشروعين محددين.',
      one: 'يمكن لهذا البوت استخدام مشروع واحد محدد.',
      zero: 'يمكن لهذا البوت استخدام $count مشروعًا محددًا.',
    );
    return '$_temp0';
  }

  @override
  String botsUserCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مستخدمًا',
      many: '$count مستخدمًا',
      few: '$count مستخدمين',
      two: 'مستخدمان',
      one: 'مستخدم واحد',
      zero: 'لا مستخدمين',
    );
    return '$_temp0';
  }

  @override
  String workflowDirectoryTruncated(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عرض أحدث $count تشغيلًا فقط',
      many: 'عرض أحدث $count تشغيلًا فقط',
      few: 'عرض أحدث $count تشغيلات فقط',
      two: 'عرض أحدث تشغيلين فقط',
      one: 'عرض أحدث تشغيل فقط',
      zero: 'عرض أحدث $count تشغيلًا فقط',
    );
    return '$_temp0';
  }

  @override
  String chatSelectionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count تحديدًا من المحادثة',
      many: '$count تحديدًا من المحادثة',
      few: '$count تحديدات من المحادثة',
      two: 'تحديدان من المحادثة',
      one: 'تحديد واحد من المحادثة',
      zero: 'لا تحديدات من المحادثة',
    );
    return '$_temp0';
  }

  @override
  String modelTrajectorySummaryCalls(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count استدعاءً',
      many: '$count استدعاءً',
      few: '$count استدعاءات',
      two: 'استدعاءان',
      one: 'استدعاء واحد',
      zero: 'لا استدعاءات',
    );
    return '$_temp0';
  }

  @override
  String treemappingDetailDirectoryFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملفًا',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String gitActionMenuCommitDialogChangesValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملفًا',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String gitBranchSwitcherCommitDialogChangesValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملفًا',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String gitBranchSwitcherCurrentDirty(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تغييرات غير مودعة: $count ملفًا',
      many: 'تغييرات غير مودعة: $count ملفًا',
      few: 'تغييرات غير مودعة: $count ملفات',
      two: 'تغييرات غير مودعة: ملفان',
      one: 'تغييرات غير مودعة: ملف واحد',
      zero: 'تغييرات غير مودعة: $count ملفًا',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageFilesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملفًا',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallEditMultipleFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملفًا',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptResultFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملفًا',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String gitBranchSwitcherErrorMoreFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: ' و$count ملفًا آخر',
      many: ' و$count ملفًا آخر',
      few: ' و$count ملفات أخرى',
      two: ' وملفان آخران',
      one: ' وملف آخر',
      zero: ' و$count ملفًا آخر',
    );
    return '$_temp0';
  }

  @override
  String diffPreviewTruncatedLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'اقتُطعت معاينة الفروقات: حُذف $count سطرًا للحفاظ على سلاسة الواجهة.',
      many:
          'اقتُطعت معاينة الفروقات: حُذف $count سطرًا للحفاظ على سلاسة الواجهة.',
      few:
          'اقتُطعت معاينة الفروقات: حُذف $count أسطر للحفاظ على سلاسة الواجهة.',
      two: 'اقتُطعت معاينة الفروقات: حُذف سطران للحفاظ على سلاسة الواجهة.',
      one: 'اقتُطعت معاينة الفروقات: حُذف سطر واحد للحفاظ على سلاسة الواجهة.',
      zero:
          'اقتُطعت معاينة الفروقات: حُذف $count سطرًا للحفاظ على سلاسة الواجهة.',
    );
    return '$_temp0';
  }

  @override
  String gitGraphMetricMerges(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عملية دمج',
      many: '$count عملية دمج',
      few: '$count عمليات دمج',
      two: 'عمليتا دمج',
      one: 'عملية دمج واحدة',
      zero: 'لا عمليات دمج',
    );
    return '$_temp0';
  }

  @override
  String gitGraphMetricRefs(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مرجعًا',
      many: '$count مرجعًا',
      few: '$count مراجع',
      two: 'مرجعان',
      one: 'مرجع واحد',
      zero: 'لا مراجع',
    );
    return '$_temp0';
  }

  @override
  String chatCodeCommentCardsExpandAll(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عرض $count تعليقًا',
      many: 'عرض $count تعليقًا',
      few: 'عرض $count تعليقات',
      two: 'عرض تعليقين',
      one: 'عرض تعليق واحد',
      zero: 'عرض $count تعليقًا',
    );
    return '$_temp0';
  }

  @override
  String taskSearchExpandMoreSnippets(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عرض $count مقتطفًا آخر',
      many: 'عرض $count مقتطفًا آخر',
      few: 'عرض $count مقتطفات أخرى',
      two: 'عرض مقتطفين آخرين',
      one: 'عرض مقتطف آخر',
      zero: 'عرض $count مقتطفًا آخر',
    );
    return '$_temp0';
  }

  @override
  String taskTimelineDaysAgo(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'منذ $count يومًا',
      many: 'منذ $count يومًا',
      few: 'منذ $count أيام',
      two: 'منذ يومين',
      one: 'منذ يوم واحد',
      zero: 'منذ $count يومًا',
    );
    return '$_temp0';
  }

  @override
  String settingsMigrationCandidatesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مرشحة',
      many: '$count مرشحة',
      few: '$count مرشحات',
      two: 'مرشحتان',
      one: 'مرشحة واحدة',
      zero: 'لا مرشحات',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageLegendMore(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count فئة أخرى',
      many: '$count فئة أخرى',
      few: '$count فئات أخرى',
      two: 'فئتان أخريان',
      one: 'فئة أخرى واحدة',
      zero: '$count فئة أخرى',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageErrors(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تعذّرت قراءة $count مجلدًا؛ وقد تكون الإجماليات أقل من الفعلي.',
      many: 'تعذّرت قراءة $count مجلدًا؛ وقد تكون الإجماليات أقل من الفعلي.',
      few: 'تعذّرت قراءة $count مجلدات؛ وقد تكون الإجماليات أقل من الفعلي.',
      two: 'تعذّرت قراءة مجلدين؛ وقد تكون الإجماليات أقل من الفعلي.',
      one: 'تعذّرت قراءة مجلد واحد؛ وقد تكون الإجماليات أقل من الفعلي.',
      zero: 'تعذّرت قراءة $count مجلدًا؛ وقد تكون الإجماليات أقل من الفعلي.',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageMoreEntries(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصرًا آخر',
      many: '$count عنصرًا آخر',
      few: '$count عناصر أخرى',
      two: 'عنصران آخران',
      one: 'عنصر واحد آخر',
      zero: '$count عنصرًا آخر',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageCleanPartial(int count, num size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تم تحرير $size؛ وتعذّر حذف $count عنصرًا',
      many: 'تم تحرير $size؛ وتعذّر حذف $count عنصرًا',
      few: 'تم تحرير $size؛ وتعذّر حذف $count عناصر',
      two: 'تم تحرير $size؛ وتعذّر حذف عنصرين',
      one: 'تم تحرير $size؛ وتعذّر حذف عنصر واحد',
      zero: 'تم تحرير $size؛ وتعذّر حذف $count عنصرًا',
    );
    return '$_temp0';
  }

  @override
  String settingsMcpServersImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُثر على $count خادم MCP قابلًا للاستيراد',
      many: 'عُثر على $count خادم MCP قابلًا للاستيراد',
      few: 'عُثر على $count خوادم MCP قابلة للاستيراد',
      two: 'عُثر على خادمي MCP قابلين للاستيراد',
      one: 'عُثر على خادم MCP واحد قابل للاستيراد',
      zero: 'عُثر على $count خادم MCP قابلًا للاستيراد',
    );
    return '$_temp0';
  }

  @override
  String settingsMcpServersImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count خادم MCP',
      many: '$count خادم MCP',
      few: '$count خوادم MCP',
      two: 'خادما MCP',
      one: 'خادم MCP واحد',
      zero: 'لا خوادم MCP',
    );
    return '$_temp0';
  }

  @override
  String settingsModelProviderCodingPlanEnterpriseSeatCountValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مقعدًا',
      many: '$count مقعدًا',
      few: '$count مقاعد',
      two: 'مقعدان',
      one: 'مقعد واحد',
      zero: 'لا مقاعد',
    );
    return '$_temp0';
  }

  @override
  String settingsModelProviderModelsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count نموذجًا',
      many: '$count نموذجًا',
      few: '$count نماذج',
      two: 'نموذجان',
      one: 'نموذج واحد',
      zero: 'لا نماذج',
    );
    return '$_temp0';
  }

  @override
  String codingPlanQuotaResetOpenDialog(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'احصل على $count إعادة ضبط للحصة',
      many: 'احصل على $count إعادة ضبط للحصة',
      few: 'احصل على $count إعادات ضبط للحصة',
      two: 'احصل على إعادتي ضبط للحصة',
      one: 'احصل على إعادة ضبط واحدة للحصة',
      zero: 'احصل على $count إعادة ضبط للحصة',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُثر على $count مهارة قابلة للاستيراد',
      many: 'عُثر على $count مهارة قابلة للاستيراد',
      few: 'عُثر على $count مهارات قابلة للاستيراد',
      two: 'عُثر على مهارتين قابلتين للاستيراد',
      one: 'عُثر على مهارة واحدة قابلة للاستيراد',
      zero: 'عُثر على $count مهارة قابلة للاستيراد',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsImportSkillCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مهارة',
      many: '$count مهارة',
      few: '$count مهارات',
      two: 'مهارتان',
      one: 'مهارة واحدة',
      zero: 'لا مهارات',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مهارة',
      many: '$count مهارة',
      few: '$count مهارات',
      two: 'مهارتان',
      one: 'مهارة واحدة',
      zero: 'لا مهارات',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsStoreSourcesPluginCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إضافة',
      many: '$count إضافة',
      few: '$count إضافات',
      two: 'إضافتان',
      one: 'إضافة واحدة',
      zero: 'لا إضافات',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplacesPlugins(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إضافة',
      many: '$count إضافة',
      few: '$count إضافات',
      two: 'إضافتان',
      one: 'إضافة واحدة',
      zero: 'لا إضافات',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplaceGroupCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إضافة',
      many: '$count إضافة',
      few: '$count إضافات',
      two: 'إضافتان',
      one: 'إضافة واحدة',
      zero: 'لا إضافات',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إضافة',
      many: '$count إضافة',
      few: '$count إضافات',
      two: 'إضافتان',
      one: 'إضافة واحدة',
      zero: 'لا إضافات',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplacesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count متجرًا',
      many: '$count متجرًا',
      few: '$count متاجر',
      two: 'متجران',
      one: 'متجر واحد',
      zero: 'لا متاجر',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplaceSearchResults(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إضافة مطابقة',
      many: '$count إضافة مطابقة',
      few: '$count إضافات مطابقة',
      two: 'إضافتان مطابقتان',
      one: 'إضافة مطابقة واحدة',
      zero: 'لا إضافات مطابقة',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsDetailItems(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصرًا',
      many: '$count عنصرًا',
      few: '$count عناصر',
      two: 'عنصران',
      one: 'عنصر واحد',
      zero: 'لا عناصر',
    );
    return '$_temp0';
  }

  @override
  String settingsSyncUnitItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصرًا',
      many: '$count عنصرًا',
      few: '$count عناصر',
      two: 'عنصران',
      one: 'عنصر واحد',
      zero: 'لا عناصر',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowRunArtifactsPresetItems(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عنصرًا',
      many: '$count عنصرًا',
      few: '$count عناصر',
      two: 'عنصران',
      one: 'عنصر واحد',
      zero: 'لا عناصر',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُثر على $count إضافة قابلة للاستيراد',
      many: 'عُثر على $count إضافة قابلة للاستيراد',
      few: 'عُثر على $count إضافات قابلة للاستيراد',
      two: 'عُثر على إضافتين قابلتين للاستيراد',
      one: 'عُثر على إضافة واحدة قابلة للاستيراد',
      zero: 'عُثر على $count إضافة قابلة للاستيراد',
    );
    return '$_temp0';
  }

  @override
  String settingsCommandsImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُثر على $count أمرًا قابلًا للاستيراد',
      many: 'عُثر على $count أمرًا قابلًا للاستيراد',
      few: 'عُثر على $count أوامر قابلة للاستيراد',
      two: 'عُثر على أمرين قابلين للاستيراد',
      one: 'عُثر على أمر واحد قابل للاستيراد',
      zero: 'عُثر على $count أمرًا قابلًا للاستيراد',
    );
    return '$_temp0';
  }

  @override
  String settingsCommandsImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أمرًا',
      many: '$count أمرًا',
      few: '$count أوامر',
      two: 'أمران',
      one: 'أمر واحد',
      zero: 'لا أوامر',
    );
    return '$_temp0';
  }

  @override
  String settingsSyncUnitCategoryCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count فئة',
      many: '$count فئة',
      few: '$count فئات',
      two: 'فئتان',
      one: 'فئة واحدة',
      zero: 'لا فئات',
    );
    return '$_temp0';
  }

  @override
  String onboardingFooterSelection(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تم تحديد $count عنصرًا',
      many: 'تم تحديد $count عنصرًا',
      few: 'تم تحديد $count عناصر',
      two: 'تم تحديد عنصرين',
      one: 'تم تحديد عنصر واحد',
      zero: 'تم تحديد $count عنصرًا',
    );
    return '$_temp0';
  }

  @override
  String chatQueueSendConfirmDescription(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'أنت على وشك إرسال رسالة. هل تريد مسح $count رسالة موجودة في الطابور سابقًا؟',
      many:
          'أنت على وشك إرسال رسالة. هل تريد مسح $count رسالة موجودة في الطابور سابقًا؟',
      few:
          'أنت على وشك إرسال رسالة. هل تريد مسح $count رسائل موجودة في الطابور سابقًا؟',
      two:
          'أنت على وشك إرسال رسالة. هل تريد مسح الرسالتين الموجودتين في الطابور سابقًا؟',
      one:
          'أنت على وشك إرسال رسالة. هل تريد مسح الرسالة الموجودة في الطابور سابقًا؟',
      zero:
          'أنت على وشك إرسال رسالة. هل تريد مسح $count رسالة موجودة في الطابور سابقًا؟',
    );
    return '$_temp0';
  }

  @override
  String chatReasoningDurationSeconds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ثانية',
      many: '$count ثانية',
      few: '$count ثوانٍ',
      two: 'ثانيتان',
      one: 'ثانية واحدة',
      zero: 'لا ثوانٍ',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGraphCardTasks(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مهمة',
      many: '$count مهمة',
      few: '$count مهام',
      two: 'مهمتان',
      one: 'مهمة واحدة',
      zero: 'لا مهام',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGraphCardReads(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count قراءة',
      many: '$count قراءة',
      few: '$count قراءات',
      two: 'قراءتان',
      one: 'قراءة واحدة',
      zero: 'لا قراءات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRounds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تمت زيارته $count مرة',
      many: 'تمت زيارته $count مرة',
      few: 'تمت زيارته $count مرات',
      two: 'تمت زيارته مرتين',
      one: 'تمت زيارته مرة واحدة',
      zero: 'تمت زيارته $count مرة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterMoreTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا فرعيًا آخر · اعرض الجميع في لوحة التشغيل',
      many: '$count وكيلًا فرعيًا آخر · اعرض الجميع في لوحة التشغيل',
      few: '$count وكلاء فرعيين آخرين · اعرض الجميع في لوحة التشغيل',
      two: 'وكيلان فرعيان آخران · اعرض الجميع في لوحة التشغيل',
      one: 'وكيل فرعي آخر · اعرض الجميع في لوحة التشغيل',
      zero: '$count وكيلًا فرعيًا آخر · اعرض الجميع في لوحة التشغيل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterDoorList(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا فرعيًا آخر · اعرضهم هنا',
      many: '$count وكيلًا فرعيًا آخر · اعرضهم هنا',
      few: '$count وكلاء فرعيين آخرين · اعرضهم هنا',
      two: 'وكيلان فرعيان آخران · اعرضهم هنا',
      one: 'وكيل فرعي آخر · اعرضهم هنا',
      zero: '$count وكيلًا فرعيًا آخر · اعرضهم هنا',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterDoorFold(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا فرعيًا آخر · طيّ',
      many: '$count وكيلًا فرعيًا آخر · طيّ',
      few: '$count وكلاء فرعيين آخرين · طيّ',
      two: 'وكيلان فرعيان آخران · طيّ',
      one: 'وكيل فرعي آخر · طيّ',
      zero: '$count وكيلًا فرعيًا آخر · طيّ',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardPhases(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مرحلة',
      many: '$count مرحلة',
      few: '$count مراحل',
      two: 'مرحلتان',
      one: 'مرحلة واحدة',
      zero: 'لا مراحل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowHolePhasesAdded(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مرحلة',
      many: '$count مرحلة',
      few: '$count مراحل',
      two: 'مرحلتان',
      one: 'مرحلة واحدة',
      zero: 'لا مراحل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardAgents(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا',
      many: '$count وكيلًا',
      few: '$count وكلاء',
      two: 'وكيلان',
      one: 'وكيل واحد',
      zero: 'لا وكلاء',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardAgentsWorking(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا يعمل',
      many: '$count وكيلًا يعمل',
      few: '$count وكلاء يعملون',
      two: 'وكيلان يعملان',
      one: 'وكيل واحد يعمل',
      zero: '$count وكيلًا يعمل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardRounds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count جولة',
      many: '$count جولة',
      few: '$count جولات',
      two: 'جولتان',
      one: 'جولة واحدة',
      zero: 'لا جولات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardArtifacts(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ناتجًا',
      many: '$count ناتجًا',
      few: '$count نواتج',
      two: 'ناتجان',
      one: 'ناتج واحد',
      zero: 'لا نواتج',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowDigestQuestions(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count سؤالًا',
      many: '$count سؤالًا',
      few: '$count أسئلة',
      two: 'سؤالان',
      one: 'سؤال واحد',
      zero: 'لا أسئلة',
    );
    return '$_temp0';
  }

  @override
  String chatAskQuestionQuestionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count سؤالًا',
      many: '$count سؤالًا',
      few: '$count أسئلة',
      two: 'سؤالان',
      one: 'سؤال واحد',
      zero: 'لا أسئلة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowDigestHoles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count فجوة للملء',
      many: '$count فجوة للملء',
      few: '$count فجوات للملء',
      two: 'فجوتان للملء',
      one: 'فجوة واحدة للملء',
      zero: 'لا فجوات للملء',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardHoles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count فجوة',
      many: '$count فجوة',
      few: '$count فجوات',
      two: 'فجوتان',
      one: 'فجوة واحدة',
      zero: 'لا فجوات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunRunningNodes(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عقدة قيد التشغيل',
      many: '$count عقدة قيد التشغيل',
      few: '$count عقد قيد التشغيل',
      two: 'عقدتان قيد التشغيل',
      one: 'عقدة واحدة قيد التشغيل',
      zero: 'لا عقد قيد التشغيل',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptListTruncated(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تُعرض أول $count خطوة فقط.',
      many: 'تُعرض أول $count خطوة فقط.',
      few: 'تُعرض أول $count خطوات فقط.',
      two: 'تُعرض أول خطوتين فقط.',
      one: 'تُعرض أول خطوة فقط.',
      zero: 'تُعرض أول $count خطوة فقط.',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptResultMatches(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count تطابقًا',
      many: '$count تطابقًا',
      few: '$count تطابقات',
      two: 'تطابقان',
      one: 'تطابق واحد',
      zero: 'لا تطابقات',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptResultLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count سطرًا',
      many: '$count سطرًا',
      few: '$count أسطر',
      two: 'سطران',
      one: 'سطر واحد',
      zero: 'لا أسطر',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallAgentOutputHiddenRows(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'حُذف $count صفًا سابقًا؛ افتح العرض المقسّم للمخرجات الكاملة',
      many: 'حُذف $count صفًا سابقًا؛ افتح العرض المقسّم للمخرجات الكاملة',
      few: 'حُذف $count صفوف سابقة؛ افتح العرض المقسّم للمخرجات الكاملة',
      two: 'حُذف صفان سابقان؛ افتح العرض المقسّم للمخرجات الكاملة',
      one: 'حُذف صف سابق واحد؛ افتح العرض المقسّم للمخرجات الكاملة',
      zero: 'حُذف $count صفًا سابقًا؛ افتح العرض المقسّم للمخرجات الكاملة',
    );
    return '$_temp0';
  }

  @override
  String chatAttachmentsMaxFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'يمكنك إرفاق $count مرفقًا كحد أقصى',
      many: 'يمكنك إرفاق $count مرفقًا كحد أقصى',
      few: 'يمكنك إرفاق $count مرفقات كحد أقصى',
      two: 'يمكنك إرفاق مرفقين كحد أقصى',
      one: 'يمكنك إرفاق مرفق واحد كحد أقصى',
      zero: 'يمكنك إرفاق $count مرفقًا كحد أقصى',
    );
    return '$_temp0';
  }

  @override
  String feedbackSupplementAttachmentLimit(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'يمكنك إضافة حتى $count مرفقًا',
      many: 'يمكنك إضافة حتى $count مرفقًا',
      few: 'يمكنك إضافة حتى $count مرفقات',
      two: 'يمكنك إضافة حتى مرفقين',
      one: 'يمكنك إضافة حتى مرفق واحد',
      zero: 'يمكنك إضافة حتى $count مرفقًا',
    );
    return '$_temp0';
  }

  @override
  String feedbackSubmitScreenshotLimit(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'يمكنك إضافة حتى $count لقطة شاشة',
      many: 'يمكنك إضافة حتى $count لقطة شاشة',
      few: 'يمكنك إضافة حتى $count لقطات شاشة',
      two: 'يمكنك إضافة حتى لقطتي شاشة',
      one: 'يمكنك إضافة حتى لقطة شاشة واحدة',
      zero: 'يمكنك إضافة حتى $count لقطة شاشة',
    );
    return '$_temp0';
  }

  @override
  String chatAttachmentsTopicHistory(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'سجل الموضوع · $count رسالة',
      many: 'سجل الموضوع · $count رسالة',
      few: 'سجل الموضوع · $count رسائل',
      two: 'سجل الموضوع · رسالتان',
      one: 'سجل الموضوع · رسالة واحدة',
      zero: 'سجل الموضوع · $count رسالة',
    );
    return '$_temp0';
  }

  @override
  String chatMentionCategoryResults(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count نتيجة مطابقة',
      many: '$count نتيجة مطابقة',
      few: '$count نتائج مطابقة',
      two: 'نتيجتان مطابقتان',
      one: 'نتيجة مطابقة واحدة',
      zero: 'لا نتائج مطابقة',
    );
    return '$_temp0';
  }

  @override
  String chatMentionWhiteboardsStrokeCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ضربة',
      many: '$count ضربة',
      few: '$count ضربات',
      two: 'ضربتان',
      one: 'ضربة واحدة',
      zero: 'لا ضربات',
    );
    return '$_temp0';
  }

  @override
  String chatPermissionWorkflowMaxConcurrency(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا فرعيًا كحد أقصى في الوقت نفسه',
      many: '$count وكيلًا فرعيًا كحد أقصى في الوقت نفسه',
      few: '$count وكلاء فرعيين كحد أقصى في الوقت نفسه',
      two: 'وكيلين فرعيين كحد أقصى في الوقت نفسه',
      one: 'وكيل فرعي واحد كحد أقصى في الوقت نفسه',
      zero: '$count وكيلًا فرعيًا كحد أقصى في الوقت نفسه',
    );
    return '$_temp0';
  }

  @override
  String chatPermissionWorkflowSaveArgsShowAll(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عرض كل المعاملات ($count)',
      many: 'عرض كل المعاملات ($count)',
      few: 'عرض كل المعاملات ($count)',
      two: 'عرض المعاملين',
      one: 'عرض المعامل الواحد',
      zero: 'عرض كل المعاملات ($count)',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerProcessCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count عملية',
      many: '$count عملية',
      few: '$count عمليات',
      two: 'عمليتان',
      one: 'عملية واحدة',
      zero: 'لا عمليات',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerNetworkCount(int count, String dropped) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count طلبًا · ⁨$dropped⁩ أُخرجت أو أُسقطت',
      many: '$count طلبًا · ⁨$dropped⁩ أُخرجت أو أُسقطت',
      few: '$count طلبات · ⁨$dropped⁩ أُخرجت أو أُسقطت',
      two: 'طلبان · ⁨$dropped⁩ أُخرجت أو أُسقطت',
      one: 'طلب واحد · ⁨$dropped⁩ أُخرجت أو أُسقطت',
      zero: '$count طلبًا · ⁨$dropped⁩ أُخرجت أو أُسقطت',
    );
    return '$_temp0';
  }

  @override
  String taskListWorkflowRunLiveCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مسار عمل قيد التشغيل',
      many: '$count مسار عمل قيد التشغيل',
      few: '$count مسارات عمل قيد التشغيل',
      two: 'مساران للعمل قيد التشغيل',
      one: 'مسار عمل واحد قيد التشغيل',
      zero: '$count مسار عمل قيد التشغيل',
    );
    return '$_temp0';
  }

  @override
  String automationsErrorCreateLimit(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'يمكنك الاحتفاظ بما يصل إلى $count مهمة مجدولة، بما فيها المهام المتوقفة مؤقتًا والمكتملة والفاشلة. احذف إحداها قبل إنشاء أخرى.',
      many:
          'يمكنك الاحتفاظ بما يصل إلى $count مهمة مجدولة، بما فيها المهام المتوقفة مؤقتًا والمكتملة والفاشلة. احذف إحداها قبل إنشاء أخرى.',
      few:
          'يمكنك الاحتفاظ بما يصل إلى $count مهام مجدولة، بما فيها المهام المتوقفة مؤقتًا والمكتملة والفاشلة. احذف إحداها قبل إنشاء أخرى.',
      two:
          'يمكنك الاحتفاظ بما يصل إلى مهمتين مجدولتين، بما فيها المهام المتوقفة مؤقتًا والمكتملة والفاشلة. احذف إحداها قبل إنشاء أخرى.',
      one:
          'يمكنك الاحتفاظ بما يصل إلى مهمة مجدولة واحدة، بما فيها المهام المتوقفة مؤقتًا والمكتملة والفاشلة. احذف إحداها قبل إنشاء أخرى.',
      zero:
          'يمكنك الاحتفاظ بما يصل إلى $count مهمة مجدولة، بما فيها المهام المتوقفة مؤقتًا والمكتملة والفاشلة. احذف إحداها قبل إنشاء أخرى.',
    );
    return '$_temp0';
  }

  @override
  String automationsRunCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'شُغّلت $count مرة',
      many: 'شُغّلت $count مرة',
      few: 'شُغّلت $count مرات',
      two: 'شُغّلت مرتين',
      one: 'شُغّلت مرة واحدة',
      zero: 'شُغّلت $count مرة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaListWindowsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count نافذة',
      many: '$count نافذة',
      few: '$count نوافذ',
      two: 'نافذتان',
      one: 'نافذة واحدة',
      zero: 'لا نوافذ',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaDetailsWindowsFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُثر على $count نافذة',
      many: 'عُثر على $count نافذة',
      few: 'عُثر على $count نوافذ',
      two: 'عُثر على نافذتين',
      one: 'عُثر على نافذة واحدة',
      zero: 'عُثر على $count نافذة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaDetailsTyped(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'كُتب $count حرفًا',
      many: 'كُتب $count حرفًا',
      few: 'كُتب $count أحرف',
      two: 'كُتب حرفان',
      one: 'كُتب حرف واحد',
      zero: 'كُتب $count حرفًا',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaDetailsAppsFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُثر على $count تطبيقًا عاملًا',
      many: 'عُثر على $count تطبيقًا عاملًا',
      few: 'عُثر على $count تطبيقات عاملة',
      two: 'عُثر على تطبيقين عاملين',
      one: 'عُثر على تطبيق عامل واحد',
      zero: 'عُثر على $count تطبيقًا عاملًا',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageDailyChartDescription(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'اتجاه استخدام الرموز يوميًا على مدى $count يومًا.',
      many: 'اتجاه استخدام الرموز يوميًا على مدى $count يومًا.',
      few: 'اتجاه استخدام الرموز يوميًا على مدى $count أيام.',
      two: 'اتجاه استخدام الرموز يوميًا على مدى يومين.',
      one: 'اتجاه استخدام الرموز يوميًا على مدى يوم واحد.',
      zero: 'اتجاه استخدام الرموز يوميًا على مدى $count يومًا.',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapCell(int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '⁨$date⁩\n$tokens رمز · $count رسالة',
      many: '⁨$date⁩\n$tokens رمز · $count رسالة',
      few: '⁨$date⁩\n$tokens رمز · $count رسائل',
      two: '⁨$date⁩\n$tokens رمز · رسالتان',
      one: '⁨$date⁩\n$tokens رمز · رسالة واحدة',
      zero: '⁨$date⁩\n$tokens رمز · $count رسالة',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapWeeklyCell(int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'أسبوع ⁨$date⁩\n$tokens رمز · $count رسالة',
      many: 'أسبوع ⁨$date⁩\n$tokens رمز · $count رسالة',
      few: 'أسبوع ⁨$date⁩\n$tokens رمز · $count رسائل',
      two: 'أسبوع ⁨$date⁩\n$tokens رمز · رسالتان',
      one: 'أسبوع ⁨$date⁩\n$tokens رمز · رسالة واحدة',
      zero: 'أسبوع ⁨$date⁩\n$tokens رمز · $count رسالة',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapCumulativeCell(
      int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count رسالة',
      many: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count رسالة',
      few: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count رسائل',
      two: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · رسالتان',
      one: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · رسالة واحدة',
      zero: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count رسالة',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapToolCell(int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '⁨$date⁩\n$tokens رمز · $count أداة',
      many: '⁨$date⁩\n$tokens رمز · $count أداة',
      few: '⁨$date⁩\n$tokens رمز · $count أدوات',
      two: '⁨$date⁩\n$tokens رمز · أداتان',
      one: '⁨$date⁩\n$tokens رمز · أداة واحدة',
      zero: '⁨$date⁩\n$tokens رمز · $count أداة',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapWeeklyToolCell(
      int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'أسبوع ⁨$date⁩\n$tokens رمز · $count أداة',
      many: 'أسبوع ⁨$date⁩\n$tokens رمز · $count أداة',
      few: 'أسبوع ⁨$date⁩\n$tokens رمز · $count أدوات',
      two: 'أسبوع ⁨$date⁩\n$tokens رمز · أداتان',
      one: 'أسبوع ⁨$date⁩\n$tokens رمز · أداة واحدة',
      zero: 'أسبوع ⁨$date⁩\n$tokens رمز · $count أداة',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapCumulativeToolCell(
      int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count أداة',
      many: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count أداة',
      few: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count أدوات',
      two: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · أداتان',
      one: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · أداة واحدة',
      zero: 'تراكمي حتى أسبوع ⁨$date⁩\n$tokens رمز · $count أداة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowRunUsageValue(int count, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$tokens رمز · $count خطوة',
      many: '$tokens رمز · $count خطوة',
      few: '$tokens رمز · $count خطوات',
      two: '$tokens رمز · خطوتان',
      one: '$tokens رمز · خطوة واحدة',
      zero: '$tokens رمز · $count خطوة',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsFooterSummary(int count, String enabled) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مهارة · ⁨$enabled⁩ مفعّلة',
      many: '$count مهارة · ⁨$enabled⁩ مفعّلة',
      few: '$count مهارات · ⁨$enabled⁩ مفعّلة',
      two: 'مهارتان · ⁨$enabled⁩ مفعّلة',
      one: 'مهارة واحدة · ⁨$enabled⁩ مفعّلة',
      zero: '$count مهارة · ⁨$enabled⁩ مفعّلة',
    );
    return '$_temp0';
  }

  @override
  String get settingsSubagentsSaveConflict =>
      'يوجد وكيل فرعي بهذا الاسم بالفعل.';

  @override
  String get settingsSubagentsSaveFailed =>
      'تعذّر حفظ الوكيل الفرعي. حاول مرة أخرى.';

  @override
  String settingsSubagentsFooterSummary(int count, String enabled) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count وكيلًا فرعيًا · ⁨$enabled⁩ مفعّلين',
      many: '$count وكيلًا فرعيًا · ⁨$enabled⁩ مفعّلين',
      few: '$count وكلاء فرعيين · ⁨$enabled⁩ مفعّلين',
      two: 'وكيلان فرعيان · ⁨$enabled⁩ مفعّلين',
      one: 'وكيل فرعي واحد · ⁨$enabled⁩ مفعّلين',
      zero: '$count وكيلًا فرعيًا · ⁨$enabled⁩ مفعّلين',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsFooterSummary(int count, String enabled) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count إضافة · ⁨$enabled⁩ مفعّلة',
      many: '$count إضافة · ⁨$enabled⁩ مفعّلة',
      few: '$count إضافات · ⁨$enabled⁩ مفعّلة',
      two: 'إضافتان · ⁨$enabled⁩ مفعّلة',
      one: 'إضافة واحدة · ⁨$enabled⁩ مفعّلة',
      zero: '$count إضافة · ⁨$enabled⁩ مفعّلة',
    );
    return '$_temp0';
  }

  @override
  String quickPickFindResults(int count, String current) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '⁨$current⁩ / $count نتيجة',
      many: '⁨$current⁩ / $count نتيجة',
      few: '⁨$current⁩ / $count نتائج',
      two: '⁨$current⁩ / $count نتيجة',
      one: '⁨$current⁩ / $count نتيجة',
      zero: '⁨$current⁩ / $count نتيجة',
    );
    return '$_temp0';
  }

  @override
  String chatMessageToolSliceNotice(int count, String shown) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عرض ⁨$shown⁩ / $count من استدعاءات الأدوات.',
      many: 'عرض ⁨$shown⁩ / $count من استدعاءات الأدوات.',
      few: 'عرض ⁨$shown⁩ / $count من استدعاءات الأدوات.',
      two: 'عرض ⁨$shown⁩ / $count من استدعاءات الأدوات.',
      one: 'عرض ⁨$shown⁩ / $count من استدعاء أداة.',
      zero: 'عرض ⁨$shown⁩ / $count من استدعاءات الأدوات.',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardSteps(int count, String done) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '⁨$done⁩/$count خطوة',
      many: '⁨$done⁩/$count خطوة',
      few: '⁨$done⁩/$count خطوات',
      two: '⁨$done⁩/$count خطوتين',
      one: '⁨$done⁩/$count خطوة',
      zero: '⁨$done⁩/$count خطوة',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowRunTruncated(int count, String shown) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تُعرض التفاصيل لـ ⁨$shown⁩ من $count خطوة',
      many: 'تُعرض التفاصيل لـ ⁨$shown⁩ من $count خطوة',
      few: 'تُعرض التفاصيل لـ ⁨$shown⁩ من $count خطوات',
      two: 'تُعرض التفاصيل لـ ⁨$shown⁩ من $count خطوتين',
      one: 'تُعرض التفاصيل لـ ⁨$shown⁩ من $count خطوة',
      zero: 'تُعرض التفاصيل لـ ⁨$shown⁩ من $count خطوة',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsStoreViewMore(int count, String names) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عرض ⁨$names⁩، و$count إضافة أخرى',
      many: 'عرض ⁨$names⁩، و$count إضافة أخرى',
      few: 'عرض ⁨$names⁩، و$count إضافات أخرى',
      two: 'عرض ⁨$names⁩، وإضافتين أخريين',
      one: 'عرض ⁨$names⁩، وإضافة أخرى',
      zero: 'عرض ⁨$names⁩',
    );
    return '$_temp0';
  }

  @override
  String get cmdNotSupportedYet =>
      'هذا الخادم لا يدعم هذا الأمر بعد. حدّث الخادم أو حاول لاحقًا.';

  @override
  String get sidebarProjects => 'المشاريع';

  @override
  String get sidebarChats => 'محادثات بدون مشروع';

  @override
  String get taskListDeleteFailed => 'تعذّر حذف المهمة';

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
  String get signInErrorNetwork => 'خطأ في الشبكة أثناء تسجيل الدخول';

  @override
  String get signInErrorDenied => 'تم رفض تسجيل الدخول';

  @override
  String get signInErrorExpired => 'انتهت مهلة تسجيل الدخول، حاول مجددًا';

  @override
  String get signInErrorInvalidState =>
      'عدم تطابق جلسة تسجيل الدخول، حاول مجددًا';

  @override
  String get signInErrorNotEntitled => 'هذا الحساب لا يملك خطة مؤهلة';

  @override
  String get signInErrorListenerUnavailable =>
      'تعذّر تشغيل مستقبل تسجيل الدخول المحلي';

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
  String get mediaPreviewPlay => 'تشغيل';

  @override
  String get mediaPreviewPause => 'إيقاف مؤقت';

  @override
  String get mediaPreviewSeek => 'موضع التشغيل';

  @override
  String get subagentsPageMaxConcurrentTitle =>
      'أقصى عدد للوكلاء الفرعيين المتزامنين';

  @override
  String get subagentsPageMaxConcurrentHint =>
      'عدد الوكلاء الفرعيين الذين يمكن أن يعملوا في الوقت نفسه.';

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
  String reviewCiStatus(String status) {
    return 'حالة CI: ⁨$status⁩';
  }

  @override
  String get reviewSecretsScanFailed => 'فشل فحص الأسرار؛ الكوميت معطّل';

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
  String get reviewBashChangesNotRewindable =>
      'Files changed by a command cannot be previewed or rewound on this device. Files changed with the editor still can.';

  @override
  String get reviewGitUnavailable =>
      'Git غير متاح على هذا الجهاز. تظل مراجعة الملفات متاحة، لكن عمليات Git معطلة.';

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
  String get filesAccessTitle => 'الوصول الكامل للملفات';

  @override
  String get filesAccessDescription =>
      'يسمح لـ Reev بقراءة وتعديل الملفات في المجلدات التي تختارها على الجهاز.';

  @override
  String get filesAccessGrant => 'منح الصلاحية';

  @override
  String get filesAccessGranted => 'تم منح الصلاحية';

  @override
  String get filesAccessPromptTitle => 'تسمح بالوصول لملفاتك؟';

  @override
  String get filesAccessPromptBody =>
      'يحتاج Reev إلى صلاحية الملفات ليعمل على المجلدات التي تختارها. يمكنك تغييرها من الإعدادات في أي وقت.';

  @override
  String get modelRemovedPickAnother => 'تم حذف هذا النموذج. اختر نموذجًا آخر.';

  @override
  String get filesNewFile => 'ملف جديد';

  @override
  String get homeSuggestionWeeklySummaryLabel => 'ملخص الأسبوع';

  @override
  String get homeSuggestionWeeklySummaryPrompt =>
      'لخّص تغييرات هذا الأسبوع والأعمال المنجزة والمخاطر والخطوات التالية.';

  @override
  String get homeSuggestionErrorFixLabel => 'إصلاح الأخطاء';

  @override
  String get homeSuggestionErrorFixPrompt =>
      'ابحث عن الأخطاء المُبلغ عنها وحدّد أسبابها الجذرية وطبّق إصلاحات مركّزة.';

  @override
  String get homeSuggestionPptLabel => 'إنشاء PPT';

  @override
  String get homeSuggestionPptPrompt =>
      'أنشئ عرض PowerPoint نظيفًا من الموضوع والنقاط الرئيسية المطلوبة.';

  @override
  String get homeSuggestionIdleTaskLabel => 'مهمة وقت الخمول';

  @override
  String settingsMcpPinsPendingTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count أداة بانتظار الموافقة',
      many: '$count أداة بانتظار الموافقة',
      few: '$count أدوات بانتظار الموافقة',
      two: 'أداتان بانتظار الموافقة',
      one: 'أداة واحدة بانتظار الموافقة',
      zero: 'لا أدوات بانتظار الموافقة',
    );
    return '$_temp0';
  }

  @override
  String get settingsMcpPinsPendingDescription =>
      'خادم MCP متصل يعرض أدوات لم توافق عليها بعد. لن يعمل أي منها قبل الموافقة.';

  @override
  String get settingsMcpPinsStatusNew => 'جديدة';

  @override
  String get settingsMcpPinsStatusChanged => 'تغيّرت';

  @override
  String get settingsMcpPinsApprove => 'موافقة';

  @override
  String get settingsMcpPinsDismiss => 'إخفاء';

  @override
  String get settingsDbStatusReady => 'وضع 2P جاهز';

  @override
  String get settingsDbStatusUnavailable => 'وضع 2P غير متاح';

  @override
  String get settingsDbValidation =>
      'المضيف والمنفذ (١–٦٥٥٣٥) واسم المستخدم وقاعدة البيانات حقول مطلوبة.';

  @override
  String get composerOffline => 'أنت غير متصل. نصّك محفوظ.';

  @override
  String get appOfflineStrip => 'غير متصل. الإرسال يحتاج شبكة.';

  @override
  String get settingsBudgetTitle => 'ميزانية الإنفاق';

  @override
  String get settingsBudgetDescription =>
      'إيقاف صارم. يُرفض أي طلب للنموذج عند وصول الإنفاق إلى الحد اليومي، إلى أن توافق على التجاوز.';

  @override
  String get settingsBudgetCurrentLimit => 'الحد اليومي';

  @override
  String get settingsBudgetNoLimit => 'لا يوجد حد يومي';

  @override
  String get settingsBudgetSpent => 'المُنفَق';

  @override
  String get settingsBudgetLimitField => 'الحد اليومي بالدولار';

  @override
  String get settingsBudgetSave => 'حفظ الحد اليومي';

  @override
  String get settingsBudgetRemove => 'إزالة الحد اليومي';

  @override
  String get settingsBudgetSaved =>
      'تم حفظ الميزانية. أُلغيت موافقات التجاوز السابقة.';

  @override
  String get settingsBudgetInvalid => 'أدخل مبلغًا أكبر من صفر';

  @override
  String get settingsBudgetUnavailable => 'الميزانية غير متاحة على هذا الجهاز';

  @override
  String get settingsBudgetExceededTitle => 'تم الوصول إلى الميزانية';

  @override
  String get settingsBudgetApprove => 'الموافقة على التجاوز';

  @override
  String get settingsBudgetApproved => 'تمت الموافقة على التجاوز';

  @override
  String get settingsBudgetApprovedNote =>
      'تمت الموافقة على التجاوز. يمكن إرسال طلبات النموذج بعد بلوغ الحد.';

  @override
  String get settingsBudgetExceededMessage =>
      'تم الوصول إلى ميزانية الإنفاق، فتوقف طلب النموذج. وافق على التجاوز من الإعدادات، قسم إحصاءات الاستخدام للمتابعة.';

  @override
  String settingsBudgetExceededMessageWithAmounts(String spent, String limit) {
    return 'تم الوصول إلى ميزانية الإنفاق (⁨$spent⁩ من ⁨$limit⁩)، فتوقف طلب النموذج. وافق على التجاوز من الإعدادات، قسم إحصاءات الاستخدام للمتابعة.';
  }

  @override
  String get settingsBudgetCostLabel => 'إجمالي التكلفة';

  @override
  String get settingsBudgetCostEstimatedLabel => 'التكلفة التقديرية';

  @override
  String settingsBudgetCostUnpriced(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count طلب بدون سعر',
      many: '$count طلبًا بدون سعر',
      few: '$count طلبات بدون سعر',
      two: 'طلبان بدون سعر',
      one: 'طلب واحد بدون سعر',
      zero: 'لا طلبات بدون سعر',
    );
    return '$_temp0';
  }

  @override
  String shareIntakeFileRevoked(String name) {
    return 'تعذّر إضافة ⁨$name⁩: التطبيق الذي شاركه لم يعد يسمح بالوصول.';
  }

  @override
  String shareIntakeFileTooLarge(String name) {
    return 'تعذّر إضافة ⁨$name⁩: الملفات المشتركة تتجاوز 64 ميجابايت إجمالًا.';
  }

  @override
  String get composerMic => 'إملاء صوتي';

  @override
  String get composerMicStop => 'إيقاف الإملاء';

  @override
  String get composerSpeechFailed => 'تعذّر الإدخال الصوتي.';

  @override
  String composerSpeechFailedCode(String code) {
    return 'تعذّر الإدخال الصوتي (الرمز $code).';
  }

  @override
  String get composerSpeechNoMatch => 'لم يُسمع شيء. تحدّث مرة أخرى.';

  @override
  String get composerSpeechPermission =>
      'اسمح بالوصول إلى الميكروفون عندما يطلبه النظام.';

  @override
  String get composerSpeechPermissionBlocked =>
      'الميكروفون محظور لهذا التطبيق. اسمح به من إعدادات النظام.';

  @override
  String get composerSpeechNetwork =>
      'يحتاج الإملاء الصوتي إلى اتصال. تحقّق من الشبكة وحاول مرة أخرى.';

  @override
  String get composerSpeechLanguage =>
      'لغة الإملاء غير متاحة على هذا الجهاز. ثبّت حزمة اللغة من إعدادات النظام.';

  @override
  String get composerSpeechNoEngine =>
      'لا يوجد محرّك تعرّف صوتي على هذا الجهاز.';

  @override
  String get composerSpeechOnDevice =>
      'التعرّف على الجهاز غير متاح لهذه اللغة. أوقف الخيار أو ثبّت حزمة اللغة.';

  @override
  String get composerSpeechAudio =>
      'الميكروفون مشغول بتطبيق آخر. أغلقه وحاول مرة أخرى.';

  @override
  String get composerSpeechBusy => 'التعرّف الصوتي مشغول الآن. حاول بعد لحظة.';

  @override
  String reviewCommentTitleLine(String line) {
    return 'تعليق على السطر ⁨$line⁩';
  }

  @override
  String get reviewCommentHint => 'اكتب للوكيل ما يجب تغييره';

  @override
  String get reviewCommentSend => 'إرسال إلى الوكيل';

  @override
  String get reviewCommentCancel => 'إلغاء';

  @override
  String get reviewCommentSent => 'أُرسل التعليق إلى الوكيل';

  @override
  String get reviewCommentFailed => 'تعذّر إرسال التعليق.';

  @override
  String get codeHeaderComment => 'تعليق';

  @override
  String get settingsBudgetDailyLiftWarning =>
      'تؤدي الموافقة أيضًا إلى رفع الحد اليومي: يُسمح بالإنفاق فوقه لبقية اليوم، إلى أن تحفظ الحدود مجددًا.';

  @override
  String get settingsBudgetDailyLifted =>
      'تمت الموافقة. رُفع الحد اليومي لبقية اليوم.';

  @override
  String get settingsBudgetNoSession =>
      'افتح جلسة أولًا، ثم وافق على التجاوز من هناك.';

  @override
  String get settingsModelProviderAccountSignedIn => 'تم تسجيل الدخول';

  @override
  String settingsModelProviderAccountSignedInAs(String email) {
    return 'تم تسجيل الدخول باسم $email';
  }

  @override
  String get settingsModelProviderAccountUsageNotLoaded =>
      'لم يُحمَّل الاستخدام بعد';

  @override
  String settingsModelProviderAccountUsageSession(String percent) {
    return 'الجلسة: يتبقى ⁨$percent%⁩';
  }

  @override
  String get settingsModelProviderAccountUsageSessionLimit =>
      'الجلسة: تم بلوغ الحد';

  @override
  String settingsModelProviderAccountUsageWeekly(String percent) {
    return 'الأسبوع: يتبقى ⁨$percent%⁩';
  }

  @override
  String get settingsModelProviderAccountUsageWeeklyLimit =>
      'الأسبوع: تم بلوغ الحد';

  @override
  String settingsModelProviderAccountResetsIn(String time) {
    return 'يتجدد خلال $time';
  }

  @override
  String get settingsModelProviderAccountSignOut => 'تسجيل الخروج';

  @override
  String get settingsModelProviderAccountNoModelsYet =>
      'لا توجد نماذج بعد. اكتشف ما يمكن لهذا الحساب استخدامه.';

  @override
  String get settingsModelProviderDiscoveryNoneFound =>
      'لم يعثر الاكتشاف على أي نماذج لهذا الحساب.';

  @override
  String get settingsModelProviderDiscoveryNotSignedIn =>
      'هذا الحساب غير مسجّل الدخول، لذا تعذّر تحميل النماذج.';

  @override
  String get settingsModelProviderDiscoveryNetwork =>
      'تعذّر الوصول إلى الخادم. تحقق من الاتصال وحاول مرة أخرى.';

  @override
  String get settingsModelProviderDiscoveryNotJson =>
      'تعذّرت قراءة رد الخادم. حاول مرة أخرى.';

  @override
  String settingsModelProviderDiscoveryHttp(String status) {
    return 'أعاد الخادم الرمز $status أثناء سرد النماذج.';
  }

  @override
  String get settingsModelProviderAccountDiscoveryFailed =>
      'تعذّر الاكتشاف. حاول مرة أخرى.';

  @override
  String get settingsModelProviderRetry => 'إعادة المحاولة';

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

  @override
  String settingsModelProviderAccountUsageAge(String age) {
    return 'آخر تحديث ⁨$age⁩';
  }

  @override
  String get settingsPermissionTimeoutTitle => 'مهلة الإذن';

  @override
  String get settingsPermissionTimeoutSubtitle =>
      'المدة التي ينتظرها طلب الإذن دون رد قبل أن يُرفض تلقائيًا.';

  @override
  String settingsPermissionTimeoutDefaultLabel(String seconds) {
    return 'الافتراضي: $seconds ثانية';
  }

  @override
  String settingsPermissionTimeoutInvalidRange(String min, String max) {
    return 'أدخل عددًا صحيحًا من $min إلى $max ثانية.';
  }

  @override
  String get settingsPermissionTimeoutCannotSave =>
      'لا يمكن الحفظ الآن. لم تتغير المهلة الحالية.';

  @override
  String get commonSaved => 'تم الحفظ';

  @override
  String get commonUnitSeconds => 'ثانية';

  @override
  String get settingsDbPoolIdleTitle => 'مهلة خمول الاتصال الدافئ';

  @override
  String get settingsDbPoolIdleSubtitle =>
      'أغلق اتصال قاعدة بيانات 2P الدافئ بعد بقائه دون استخدام هذه المدة. القيمة 0 تبقيه مفتوحًا حتى إغلاق التطبيق.';

  @override
  String settingsDbPoolIdleDefaultLabel(String minutes) {
    return 'الافتراضي: $minutes دقيقة';
  }

  @override
  String get settingsDbPoolIdleNeverClosesLabel => 'لا يُغلق بمرور الوقت';

  @override
  String settingsDbPoolIdleInvalidNumber(String min, String max) {
    return 'أدخل عددًا صحيحًا من الدقائق بين $min و$max.';
  }

  @override
  String get settingsDbPoolIdleCannotSave =>
      'لا يمكن الحفظ الآن. لم تتغير مهلة الخمول.';

  @override
  String get settingsDbPoolIdleIgnored =>
      'القيمة المخزّنة ليست عددًا صحيحًا من الدقائق، لذا يُطبَّق الافتراضي.';

  @override
  String get commonUnitMinutes => 'دقيقة';

  @override
  String get memoryApprovalTitle => 'حفظ في الذاكرة؟';

  @override
  String get memoryApprovalDescription =>
      'يريد الوكيل الاحتفاظ بهذا في ذاكرة مساحة العمل. لا يُكتب شيء قبل موافقتك.';

  @override
  String get memoryApprovalSave => 'حفظ';

  @override
  String get memoryApprovalDiscard => 'عدم الحفظ';

  @override
  String memoryApprovalRedacted(int count) {
    return 'الأسرار المحجوبة: $count';
  }

  @override
  String get memoryApprovalSaved => 'تم الحفظ في الذاكرة';

  @override
  String get memoryApprovalUndo => 'تراجع';

  @override
  String memoryApprovalUndoFailed(String message) {
    return 'تعذر التراجع: $message';
  }

  @override
  String memoryApprovalFailed(String message) {
    return 'تعذر تحديث الذاكرة: $message';
  }

  @override
  String get memoryApprovalsEntry => 'موافقات الذاكرة';

  @override
  String memoryApprovalsWaiting(int count) {
    return 'في الانتظار: $count';
  }

  @override
  String memoryApprovalsPlace(String place) {
    return 'يُكتب في $place';
  }

  @override
  String commonDurationMinutes(int count) {
    return '$count د';
  }

  @override
  String commonDurationHours(int count) {
    return '$count س';
  }

  @override
  String commonDurationDays(int count) {
    return '$count ي';
  }

  @override
  String get storageUnattributed => 'غير منسوب';

  @override
  String get storageLabelChatHistory => 'سجل المحادثات';

  @override
  String get storageLabelRowSpill => 'بيانات الصفوف المنسكبة';

  @override
  String get storageLabelJobLogs => 'سجلات المهام';

  @override
  String get storageLabelSearchIndex => 'فهرس البحث';

  @override
  String get storageLabelCache => 'الذاكرة المؤقتة';

  @override
  String get storageLabelAppFiles => 'ملفات التطبيق';

  @override
  String get storageLabelAppCache => 'ذاكرة التطبيق المؤقتة';

  @override
  String get storageLabelAppRoot => 'جذر التطبيق';

  @override
  String storageEntryFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count ملف',
      many: '$count ملفًا',
      few: '$count ملفات',
      two: 'ملفان',
      one: 'ملف واحد',
      zero: 'لا ملفات',
    );
    return '$_temp0';
  }

  @override
  String storageFilesCounted(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'عُدّ $count ملف',
      many: 'عُدّ $count ملفًا',
      few: 'عُدّت $count ملفات',
      two: 'عُدّ ملفان',
      one: 'عُدّ ملف واحد',
      zero: 'لم يُعدّ أي ملف',
    );
    return '$_temp0, وتوقف الاستعراض عند حدّ الميزانية: هذه أرقام دنيا لا إجماليات.';
  }

  @override
  String commonDaysAgo(int count) {
    return 'منذ $count ي';
  }

  @override
  String get commonAnd => 'و';

  @override
  String get storageMaintenanceRunUnknown => 'غير معروف';

  @override
  String storageMaintenanceNewerBuild(String build, String expected) {
    return 'كُتبت الحالة بنسخة أحدث (الإصدار $build)، وهذه النسخة تقرأ الإصدار $expected';
  }

  @override
  String get storageMaintenanceNeverRan =>
      'لم تُشغَّل الدورة على هذا الجهاز بعد';

  @override
  String storageMaintenanceCouldNotFinish(String ago, String error) {
    return 'آخر تشغيل $ago، ولم تكتمل: $error';
  }

  @override
  String storageMaintenanceNoPassYet(int seconds) {
    return 'لا دورة بعد: تفحص الحلقة كل $seconds ث';
  }

  @override
  String storageMaintenanceNothingToDo(String ago) {
    return 'آخر تشغيل $ago، ولم يكن هناك ما يُفعل';
  }

  @override
  String storageMaintenanceDid(String ago, String did) {
    return 'آخر تشغيل $ago، و$did';
  }

  @override
  String get storageMaintenanceChangedNothing => 'لم يتغيّر شيء';

  @override
  String get storageMaintenanceFoldedIndex => 'طُوي فهرس البحث';

  @override
  String storageMaintenanceRemovedSnapshots(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'حُذف $count لقطة ($size)',
      many: 'حُذف $count لقطة ($size)',
      few: 'حُذفت $count لقطات ($size)',
      two: 'حُذفت لقطتان ($size)',
      one: 'حُذفت لقطة واحدة ($size)',
      zero: 'لم تُحذف لقطات ($size)',
    );
    return '$_temp0';
  }

  @override
  String storageMaintenanceTrimmedTranscripts(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'قُصّ أقدم مخرجات الأدوات في $count جلسة ($size)',
      many: 'قُصّ أقدم مخرجات الأدوات في $count جلسة ($size)',
      few: 'قُصّ أقدم مخرجات الأدوات في $count جلسات ($size)',
      two: 'قُصّ أقدم مخرجات الأدوات في جلستين ($size)',
      one: 'قُصّ أقدم مخرجات الأدوات في جلسة واحدة ($size)',
      zero: 'لم تُقَصّ مخرجات أدوات ($size)',
    );
    return '$_temp0';
  }

  @override
  String storageMaintenanceRemovedAttachments(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'حُذف $count نسخة مرفق ($size)',
      many: 'حُذف $count نسخة مرفق ($size)',
      few: 'حُذفت $count نسخ مرفقات ($size)',
      two: 'حُذفت نسختا مرفق ($size)',
      one: 'حُذفت نسخة مرفق واحدة ($size)',
      zero: 'لم تُحذف نسخ مرفقات ($size)',
    );
    return '$_temp0';
  }

  @override
  String storageMaintenanceStaleLoop(String ago) {
    return ' (آخر نظرة للحلقة $ago ولم تَعُد منذ ذلك الحين)';
  }

  @override
  String storageMaintenancePrefix(String body) {
    return 'الصيانة: $body';
  }

  @override
  String get storageCacheTrimUnverified =>
      'تعذّر تحديد الملفات التي ما زالت رسالة تستخدمها، لذا لم يُحذف شيء.';

  @override
  String get settingsPluginsReviewAwaiting => 'بانتظار المراجعة';

  @override
  String get settingsPluginsReviewApproved => 'تمت الموافقة';

  @override
  String get settingsPluginsReviewHooks => 'الخطافات';

  @override
  String get settingsPluginsReviewMcp => 'خوادم MCP';

  @override
  String get settingsPluginsReviewScripts => 'النصوص البرمجية';

  @override
  String get settingsPluginsReviewPendingHooks =>
      'تشغّل هذه الإضافة خطافات، وهي بانتظار مراجعتك';

  @override
  String settingsPluginsReviewPendingServers(int count, String names) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تضم هذه الإضافة $count خادم MCP (⁨$names⁩)، وهي بانتظار مراجعتك',
      many:
          'تضم هذه الإضافة $count خادمًا من خوادم MCP (⁨$names⁩)، وهي بانتظار مراجعتك',
      few: 'تضم هذه الإضافة $count خوادم MCP (⁨$names⁩)، وهي بانتظار مراجعتك',
      two: 'تضم هذه الإضافة خادمَي MCP (⁨$names⁩)، وهي بانتظار مراجعتك',
      one: 'تضم هذه الإضافة خادم MCP واحدًا (⁨$names⁩)، وهي بانتظار مراجعتك',
      zero: 'هذه الإضافة لا تضم خوادم MCP، وهي بانتظار مراجعتك',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsReviewPendingScripts(int count, String names) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'تضم هذه الإضافة $count نص برمجي (⁨$names⁩)، وهي بانتظار مراجعتك',
      many:
          'تضم هذه الإضافة $count نصًا برمجيًا (⁨$names⁩)، وهي بانتظار مراجعتك',
      few: 'تضم هذه الإضافة $count نصوص برمجية (⁨$names⁩)، وهي بانتظار مراجعتك',
      two: 'تضم هذه الإضافة نصين برمجيين (⁨$names⁩)، وهي بانتظار مراجعتك',
      one:
          'تضم هذه الإضافة نصًا برمجيًا واحدًا (⁨$names⁩)، وهي بانتظار مراجعتك',
      zero: 'هذه الإضافة لا تضم نصوصًا برمجية، وهي بانتظار مراجعتك',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsReviewAllowed(String kinds) {
    return 'المسموح: ⁨$kinds⁩';
  }

  @override
  String get sessionPaneRewindTitle => 'الرجوع للخلف';

  @override
  String get sessionPaneRewindHere => 'الرجوع إلى هنا';

  @override
  String get sessionPaneRewindSwipeHint => 'اسحب للرجوع إلى هذه الرسالة';

  @override
  String get sessionPaneRewindActions => 'خيارات الرجوع';

  @override
  String get sessionPaneActRestoreAll => 'استعادة الكود والمحادثة';

  @override
  String get sessionPaneActRestoreAllHint =>
      'تعود الملفات والمحادثة إلى هذه النقطة';

  @override
  String get sessionPaneActConversation => 'استعادة المحادثة فقط';

  @override
  String get sessionPaneActConversationHint =>
      'تعود المحادثة وتبقى الملفات كما هي';

  @override
  String get sessionPaneActCode => 'استعادة الكود فقط';

  @override
  String get sessionPaneActCodeHint => 'تعود الملفات وتبقى المحادثة كما هي';

  @override
  String get sessionPaneActSummarize => 'تلخيص من هنا';

  @override
  String get sessionPaneActSummarizeHint =>
      'استبدال الرسائل اللاحقة بملخص قصير';

  @override
  String get sessionPaneDryRun => 'الملفات التي ستتغير';

  @override
  String get sessionPaneDryRunNone => 'لن يتغير أي ملف';

  @override
  String get sessionPaneDryRunLoading => 'جارٍ فحص الملفات';

  @override
  String get sessionPaneConfirmRewind => 'رجوع';

  @override
  String get sessionPaneConfirmSummarize => 'تلخيص';

  @override
  String get sessionPaneChooseConflict => 'اختر طريقة التعامل مع التعارضات';

  @override
  String get sessionPaneTurnDone => 'مكتملة';

  @override
  String get sessionPaneTurnUpcoming => 'لم تُنفذ';

  @override
  String sessionPaneFilesSelected(String n, String total) {
    return 'تم تحديد $n من $total ملفات';
  }

  @override
  String get sessionPaneSession => 'هذه الجلسة';

  @override
  String get sessionPaneCacheHit => 'إصابة الذاكرة المؤقتة';

  @override
  String get sessionPaneModels => 'حسب النموذج';

  @override
  String get sessionPaneBudgets => 'الميزانيات';

  @override
  String sessionPaneBudgetOf(String spent, String limit) {
    return '$spent من $limit';
  }

  @override
  String get sessionPaneOverBudget => 'تجاوزت الميزانية';

  @override
  String get sessionPaneNearBudget => 'قريب من الحد';

  @override
  String get sessionPaneMobileData => 'بيانات الجوال';

  @override
  String get sessionPaneWifiOnly => 'واي فاي فقط';

  @override
  String get sessionPaneWifiOnlyHint =>
      'إيقاف التحويلات الكبيرة على بيانات الجوال';

  @override
  String get sessionPaneDataThisMonth => 'المستخدم هذا الشهر';

  @override
  String get sessionPaneRecorder => 'المسجّل';

  @override
  String sessionPaneShare(String pct) {
    return '⁨$pct%⁩ من التكلفة';
  }

  @override
  String get sessionPaneSubError => 'تعذّر تحميل الوكلاء الفرعيين';

  @override
  String sessionPaneSubSummary(String running, String done, String failed) {
    return '$running يعمل، $done مكتمل، $failed فشل';
  }

  @override
  String get sessionPaneTabInbox => 'الوارد';

  @override
  String get sessionPaneInboxEmpty => 'الوارد فارغ';

  @override
  String sessionPaneInboxUnread(String n) {
    return '$n غير مقروء';
  }

  @override
  String get sessionPaneNewAuto => 'أتمتة جديدة';

  @override
  String get sessionPaneTemplates => 'القوالب';

  @override
  String get sessionPaneEditAuto => 'تعديل الأتمتة';

  @override
  String get sessionPanePrompt => 'ماذا يجب أن تفعل؟';

  @override
  String get sessionPaneBudget => 'الميزانية لكل تشغيل (دولار)';

  @override
  String get sessionPaneDeleteAuto => 'حذف الأتمتة';

  @override
  String get sessionPaneDeleteAutoBody =>
      'سيؤدي هذا إلى إزالة الأتمتة وسجل تشغيلها.';

  @override
  String get sessionPaneProfile => 'الملف';

  @override
  String get sessionPaneWeekdays => 'أيام العمل';

  @override
  String get sessionPaneCronExpr => 'تعبير cron';

  @override
  String get sessionPaneCronInvalid => 'استخدم 5 حقول، مثل ⁨0 9 * * 1-5⁩';

  @override
  String get sessionPaneOnce => 'مرة واحدة';

  @override
  String sessionPaneEveryN(String n) {
    return 'كل $n دقيقة';
  }

  @override
  String get sessionPaneEveryOne => 'كل دقيقة';

  @override
  String get sessionPaneEveryTwo => 'كل دقيقتين';

  @override
  String get sessionPanePaused => 'متوقفة';

  @override
  String sessionPaneNextAt(String when) {
    return 'التالي: $when';
  }

  @override
  String sessionPaneLastAt(String when) {
    return 'الأخير: $when';
  }

  @override
  String get sessionPaneNeverRun => 'لم تعمل بعد';

  @override
  String sessionPaneMissed(String n) {
    return 'فائت $n';
  }

  @override
  String sessionPaneMissedHint(String n) {
    return 'فاتت $n تشغيلات بينما كان الجهاز مغلقا';
  }

  @override
  String get sessionPaneApprovalNeeded => 'تحتاج موافقة';

  @override
  String get sessionPaneExactCommand => 'الأمر كما هو';

  @override
  String get sessionPaneExactDiff => 'التغيير كما هو';

  @override
  String get sessionPaneRunFailed => 'فشل التشغيل';

  @override
  String get sessionPanePromptRequired => 'صف ما يجب أن تفعله';

  @override
  String get sessionPaneBudgetInvalid => 'أدخل رقما';

  @override
  String get sessionPaneUseTemplate => 'استخدام القالب';

  @override
  String sessionPaneFromAuto(String name) {
    return 'من $name';
  }

  @override
  String get sessionPaneHourly => 'كل ساعة';

  @override
  String get sessionPaneAt => 'عند';

  @override
  String get settingsPersonalizationTitle => 'التخصيص';

  @override
  String get settingsPersonalizationDescription =>
      'تنطبق التعليمات المكتوبة هنا على كل الجلسات على هذا الجهاز. يقرأ الوكيل هذا الملف في بداية كل جلسة، أما الجلسة الجارية فتبقى على النص الذي بدأت به.';

  @override
  String get settingsPersonalizationPlaceholder =>
      'اكتب تعليماتك الدائمة للوكيل…';

  @override
  String get settingsPersonalizationEditorLabel => 'تعليماتك';

  @override
  String get settingsPersonalizationSaved => 'تم الحفظ';

  @override
  String get settingsPersonalizationSaveFailed =>
      'تعذّر الحفظ. نصّك ما زال هنا؛ أعد المحاولة.';

  @override
  String get settingsPersonalizationLoadFailed => 'تعذّرت قراءة تعليماتك.';

  @override
  String settingsPersonalizationSaveNotLanded(String sent, String stored) {
    return 'لم يصل الحفظ: الملف يحتوي $stored بايت بدلًا من $sent.';
  }

  @override
  String settingsPersonalizationSizeCount(String used, String limit) {
    return '$used / $limit';
  }

  @override
  String get settingsPersonalizationSizeOverLimit =>
      'تجاوزت الحد. اختصر النص قبل الحفظ.';

  @override
  String get settingsPersonalizationDirty => 'تغييرات غير محفوظة';

  @override
  String get settingsPersonalizationCannotSave => 'لا يمكن الحفظ الآن.';

  @override
  String get settingsPersonalizationLoading => 'جارٍ قراءة تعليماتك…';

  @override
  String get settingsPersonalizationLocalOnly =>
      'هذا المحرّر متاح على هذا الجهاز. تعليماتك ملف على الجهاز الذي يعمل عليه الوكيل، فافتح الإعدادات على ذلك الجهاز لتغييرها.';

  @override
  String get settingsProjectsNav => 'المشاريع';

  @override
  String get settingsProjectsTitle => 'المشاريع';

  @override
  String get settingsProjectsDescription =>
      'تجمع المشاريع الجلسات حسب المجلد. إزالة مشروع تزيل التجميع فقط: جلساته تحتفظ بملفاتها وتبقى في السجل.';

  @override
  String get settingsProjectsSearchHint => 'ابحث في المشاريع';

  @override
  String get settingsProjectsClearSearch => 'مسح البحث';

  @override
  String get settingsProjectsSortLabel => 'الترتيب';

  @override
  String get settingsProjectsSortLastActive => 'آخر نشاط';

  @override
  String get settingsProjectsSortName => 'الاسم';

  @override
  String get settingsProjectsSortSessions => 'الجلسات';

  @override
  String settingsProjectsSessionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count جلسة',
      many: '$count جلسة',
      few: '$count جلسات',
      two: 'جلستان',
      one: 'جلسة واحدة',
      zero: 'لا جلسات',
    );
    return '$_temp0';
  }

  @override
  String settingsProjectsRootsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count مجلد',
      many: '$count مجلدًا',
      few: '$count مجلدات',
      two: 'مجلدان',
      one: 'مجلد واحد',
      zero: 'لا مجلدات',
    );
    return '$_temp0';
  }

  @override
  String get settingsProjectsNoRoot => 'بلا مجلد';

  @override
  String get settingsProjectsRemove => 'إزالة';

  @override
  String get settingsProjectsRemoveTitle => 'إزالة المشروع؟';

  @override
  String settingsProjectsRemoveDescription(String name, String sessions) {
    return 'إزالة $name تزيل المشروع لا جلساته. $sessions تحتفظ بملفاتها وتبقى في السجل.';
  }

  @override
  String get settingsProjectsRemoveFailed => 'تعذّرت إزالة المشروع.';

  @override
  String settingsProjectsRemoved(String name) {
    return 'تمت إزالة $name.';
  }

  @override
  String get settingsProjectsUndo => 'تراجع';

  @override
  String get settingsProjectsRestore => 'استعادة';

  @override
  String settingsProjectsRestored(String name) {
    return 'تمت استعادة $name.';
  }

  @override
  String get settingsProjectsRestoreFailed => 'تعذّرت استعادة المشروع.';

  @override
  String get settingsProjectsRemovalUnavailable =>
      'الإزالة غير متاحة: تعذّرت قراءة قائمة المشاريع.';

  @override
  String get settingsProjectsAlreadyGone => 'هذا المشروع لم يعد في القائمة.';

  @override
  String settingsProjectsRemovedSection(int count) {
    return 'المُزالة ($count)';
  }

  @override
  String get settingsProjectsRemovedTitle => 'المشاريع المُزالة';

  @override
  String get settingsProjectsLoadFailed => 'تعذّرت قراءة مشاريعك.';

  @override
  String get settingsProjectsLoading => 'جارٍ قراءة مشاريعك…';

  @override
  String get settingsProjectsEmpty => 'لا مشاريع بعد.';

  @override
  String get settingsProjectsEmptySearch => 'لا مشروع يطابق هذا البحث.';

  @override
  String get settingsProjectsLocalOnly =>
      'تُدار المشاريع على الجهاز الذي يستضيفها، فافتح الإعدادات على ذلك الجهاز.';
}
