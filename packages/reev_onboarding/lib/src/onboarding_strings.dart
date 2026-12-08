import 'package:flutter/widgets.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// Strings for the onboarding / login / purchase-entry flows.
///
/// English values are verbatim from packages/ui/src/i18n/locales/en-US.ts
/// (key names kept in comments). Arabic is machine-drafted and MUST go
/// through the native review list before ship (same status as the i18n
/// pipeline's phase-1 Arabic).
///
/// Integration: the app-level i18n pipeline owns ARB files; wire its lookups
/// by subclassing [ReevOnboardingStrings] or wrapping the tree in a
/// [ReevOnboardingStringsScope] that serves ARB-backed values.
class ReevOnboardingStrings {
  const ReevOnboardingStrings();

  static ReevOnboardingStrings of(BuildContext context) {
    final scoped = context
        .dependOnInheritedWidgetOfExactType<ReevOnboardingStringsScope>();
    if (scoped != null) return scoped.strings;
    final locale = Localizations.maybeLocaleOf(context);
    if (locale != null && locale.languageCode.toLowerCase() == 'ar') {
      return const ReevOnboardingStringsAr();
    }
    return const ReevOnboardingStrings();
  }

  // ---- common ----
  String get back => 'Back'; // common.back
  String get cancel => 'Cancel'; // common.cancel
  String get loading => 'Loading...'; // common.loading

  // ---- login (WelcomeScreen + LoginApiKeyForm) ----
  String get loginTitle => 'Welcome to Reev'; // login.title
  String get loginDescription =>
      'Connect your account to start using Reev'; // login.description
  String get loginOauthLoadingProviders =>
      'Loading account providers...'; // login.oauth.loadingProviders
  String get loginOauthNoProviders =>
      'No account providers are available right now. Please try again later.'; // login.oauth.noProviders
  String loginOauthButton(String provider) =>
      'Continue with $provider'; // login.oauth.button
  String get loginOauthButtonZai => 'Connect to Z.ai'; // login.oauth.button.zai
  String get loginOauthButtonBigmodel =>
      'Connect to BigModel'; // login.oauth.button.bigmodel
  String get loginOauthRegionTagZai => 'Global'; // login.oauth.regionTag.zai
  String get loginOauthRegionTagBigmodel =>
      'CN'; // login.oauth.regionTag.bigmodel
  String loginOauthWaiting(String provider) =>
      'Waiting for $provider authentication...'; // login.oauth.waiting
  String get loginOauthCancel => 'Cancel'; // login.oauth.cancel
  String get loginOauthRetry => 'Retry login'; // login.oauth.retry
  String get loginUseApiKey => 'Use API key'; // login.useApiKey
  String get loginSkip => 'Skip for now'; // login.skip
  String get loginApiKeyTitle => 'API Key'; // login.apiKey.title
  String get loginApiKeyPlaceholder =>
      'Enter API key'; // login.apiKey.placeholder
  String get loginApiKeyProviderLabel =>
      'API key provider'; // login.apiKey.providerLabel
  String get loginApiKeyProviderZai => 'Z.ai'; // login.apiKey.provider.zai
  String get loginApiKeyProviderBigmodel =>
      'BigModel'; // login.apiKey.provider.bigmodel
  String get loginApiKeyGetApiKey => 'Get API Key'; // login.apiKey.getApiKey
  String get loginApiKeyCancel => 'Cancel'; // login.apiKey.cancel
  String get loginApiKeyContinue => 'Continue'; // login.apiKey.continue
  String get loginApiKeyEmptyError =>
      'Enter an API key.'; // login.apiKey.emptyError
  String loginApiKeyProviderMissingError(String provider) =>
      'Built-in provider configuration for $provider was not found. Please try again later.'; // login.apiKey.providerMissingError
  String loginApiKeySaveError(String error) =>
      'Failed to save API key: $error'; // login.apiKey.saveError
  String loginApiKeySkipError(String error) =>
      'Failed to skip API key setup: $error'; // login.apiKey.skipError

  // ---- occupation onboarding (first-run 3-step flow) ----
  String get occupationTitle => 'What do you do?'; // occupationOnboarding.title
  String get occupationDescription =>
      'Choose the closest match to your everyday work.'; // occupationOnboarding.description
  String get occupationModeTitle =>
      'Choose your UI mode'; // occupationOnboarding.modeTitle
  String get occupationModeDescription =>
      'How would you like Reev to show its work?'; // occupationOnboarding.modeDescription
  String get occupationPreferences =>
      'Personalize your work assistant'; // occupationOnboarding.preferences
  String get occupationPreferencesDescription =>
      'Choose which features to enable.'; // occupationOnboarding.preferencesDescription
  String get occupationCoding => 'Coding mode'; // occupationOnboarding.coding
  String get occupationCodingDescription =>
      'I want to see code, command output, and change details throughout the development process.'; // occupationOnboarding.codingDescription
  String get occupationOffice =>
      'Office mode'; // occupationOnboarding.officeMode
  String get occupationOfficeDescription =>
      'I focus on task progress and results, without needing code, command output, or other technical details.'; // occupationOnboarding.officeModeDescription
  String get occupationMigration =>
      'Migrate conversations'; // occupationOnboarding.migration
  String get occupationMigrationDescription =>
      'Bring your existing Claude Code chats into Reev.'; // occupationOnboarding.migrationDescription
  String get occupationMemory => 'Work memory'; // occupationOnboarding.memory
  String get occupationMemoryDescription =>
      'Reev remembers context across tasks to help you faster.'; // occupationOnboarding.memoryDescription
  String get occupationSuggestions =>
      'Proactive suggestions'; // occupationOnboarding.suggestions
  String get occupationSuggestionsDescription =>
      'Get suggestions for next steps while you work.'; // occupationOnboarding.suggestionsDescription
  String get occupationSkip => 'Skip'; // occupationOnboarding.skip
  String get occupationStart => 'Get started'; // occupationOnboarding.start
  String get occupationContinue => 'Next'; // occupationOnboarding.continue
  String get occupationSaving => 'Saving…'; // occupationOnboarding.saving
  String get occupationBack => 'Back'; // occupationOnboarding.back
  String get occupationError =>
      'Failed to save. Please try again.'; // occupationOnboarding.error
  String get occupationClose => 'Close'; // occupationOnboarding.close
  String get occupationStepRole => 'Your work'; // occupationOnboarding.stepRole
  String get occupationStepMode => 'UI mode'; // occupationOnboarding.stepMode
  String get occupationStepPreferences =>
      'Preferences'; // occupationOnboarding.stepPreferences
  String get occupationHeroTitle =>
      'Simple, Fast, Vibe‑Ready!'; // occupationOnboarding.heroTitle
  String get occupationHeroDescription =>
      'Tackle complex goals with multiple agents.\nStay in control, wherever you are.'; // occupationOnboarding.heroDescription
  // Occupation options, keyed by OccupationValue order in occupationOptions.ts.
  List<String> get occupationOptions => const [
    'Software / Data / AI', // developer
    'Entrepreneurship / Freelancing / OPC', // independent
    'QA / Operations / Security', // infrastructure
    'Product / Project / Solutions', // product
    'UI / UX / Visual Design', // design
    'Students / Teaching / Research', // student
    'Finance / Accounting / Consulting', // finance
    'Media / Content Creation', // creator
    'Operations / Commerce / Customer Service', // operations
    'Marketing / Brand / PR', // marketing
    'Legal / Administration / HR', // legal
    'Other professions', // other
  ];

  // ---- migration wizard (OnboardingDialog) ----
  String get wizardLabel => 'Migration guide'; // onboarding.wizard.label
  String get wizardDialogTitle => 'Welcome to Reev'; // onboarding.dialog.title
  String get wizardDialogDescription =>
      'Choose how to start your first session.'; // onboarding.dialog.description
  String get welcomeEyebrow => 'First run setup'; // onboarding.welcome.eyebrow
  String get welcomeTitle => 'Welcome to Reev'; // onboarding.welcome.title
  String get welcomeStart => 'Start Reev'; // onboarding.welcome.start
  String get welcomeMigrate => 'Migration Guide'; // onboarding.welcome.migrate
  String get welcomeHelper =>
      'Import existing tool settings now, or skip and continue later from Settings.'; // onboarding.welcome.helper
  String get stepSession => 'Sessions'; // onboarding.step.session
  String get stepSkillsImport => 'Skills'; // onboarding.step.skillsImport
  String get stepMcpImport => 'MCP servers'; // onboarding.step.mcpImport
  String get stepCommandsImport => 'Commands'; // onboarding.step.commandsImport
  String get stepAgentsFile => 'AGENTS.md'; // onboarding.step.agentsFile
  String get stepMigration => 'Migration'; // onboarding.step.migration
  String get stepDescSession =>
      'Review what we found and choose sessions and workspaces to migrate.'; // onboarding.stepDescription.session
  String get stepDescSkillsImport =>
      'Import selected skills from external agents before the final migration.'; // onboarding.stepDescription.skillsImport
  String get stepDescMcpImport =>
      'Import selected MCP server definitions from external agent configs.'; // onboarding.stepDescription.mcpImport
  String get stepDescCommandsImport =>
      'Import selected commands from external agents before the final migration.'; // onboarding.stepDescription.commandsImport
  String get stepDescMigration =>
      'Start migration and wait while Reev imports your selections.'; // onboarding.stepDescription.migration
  String get sessionsEmpty =>
      'No workspaces yet. Scan local history, then pick workspaces to migrate.'; // onboarding.sessions.empty
  String sessionsCount(int count) =>
      '$count sessions'; // onboarding.sessions.count
  String get sessionsUnlimited => 'Unlimited'; // onboarding.sessions.unlimited
  String get sessionsChooseWorkspace =>
      'Choose workspace'; // onboarding.sessions.chooseWorkspace
  String get agentsFileCopyTitle =>
      'Copy CLAUDE.md to AGENTS.md'; // onboarding.agentsFile.copyTitle
  String get agentsFileSourceLabel =>
      'Source'; // onboarding.agentsFile.sourceLabel
  String get agentsFileTargetLabel =>
      'Target'; // onboarding.agentsFile.targetLabel
  String get agentsFileLoading =>
      'Checking...'; // onboarding.agentsFile.loading
  String get agentsFileMissingSource =>
      'Could not find ~/.claude/CLAUDE.md, so Claude user memory cannot be migrated.'; // onboarding.agentsFile.missingSource
  String agentsFileError(String error) =>
      'Could not check AGENTS.md migration status: $error'; // onboarding.agentsFile.error
  String get agentsFileConfirmTitle =>
      'Overwrite default AGENTS.md?'; // onboarding.agentsFile.confirmTitle
  String agentsFileConfirmDescription(String source, String target) =>
      'Reev will copy $source to $target.\nIf the target file already exists, the Reev default AGENTS configuration will be overwritten.'; // onboarding.agentsFile.confirmDescription
  String get agentsFileConfirmAction =>
      'Overwrite and migrate'; // onboarding.agentsFile.confirmAction
  String get footerHelper =>
      'Skip anytime and resume migration from Settings later.'; // onboarding.footer.helper
  String footerWorkspaceSelection(int count) =>
      '$count workspaces selected'; // onboarding.footer.workspaceSelection
  String get actionContinue => 'Continue'; // onboarding.action.continue
  String get actionBeginMigration =>
      'Begin migration'; // onboarding.action.beginMigration
  String migrationProgress(int progress) =>
      'Migrating... $progress%'; // onboarding.migration.progress
  String get migrationReady =>
      'Preparing migration plan...'; // onboarding.migration.ready
  String get migrationConfirmCloseTitle =>
      'Migration still running'; // onboarding.migration.confirmCloseTitle
  String get migrationConfirmCloseDescription =>
      'History migration is still in progress. Closing now will interrupt the current import flow. Close anyway?'; // onboarding.migration.confirmCloseDescription
  String get migrationConfirmCloseConfirm =>
      'Close anyway'; // onboarding.migration.confirmCloseConfirm
  String get finishDone => 'Migration complete'; // onboarding.finish.done
  String get finishReady =>
      'Review what was imported before you continue.'; // onboarding.finish.ready
  String get finishSummarySessions =>
      'Session migration'; // onboarding.finish.summary.sessions
  String get finishSummaryAgentsFile =>
      'AGENTS.md'; // onboarding.finish.summary.agentsFile
  String get finishSummarySettings =>
      'Settings import'; // onboarding.finish.summary.settings
  String get finishLabelImported =>
      'Imported'; // onboarding.finish.summary.label.imported
  String get finishLabelSkipped =>
      'Skipped'; // onboarding.finish.summary.label.skipped
  String get finishLabelFailed =>
      'Failed'; // onboarding.finish.summary.label.failed
  String get finishAction => 'Start using Reev'; // settingsSync.action.finish

  // ---- sessions step controls ----
  String get range7d => 'Last 7 days'; // settings.migration.range.7d
  String get range30d => 'Last 30 days'; // settings.migration.range.30d
  String get range90d => 'Last 90 days'; // settings.migration.range.90d
  String get rangeAll => 'All time'; // settings.migration.range.all
  String get scanSessions => 'Scan sessions'; // settings.migration.scan
  String scanFailedDescription(String error) =>
      'Failed to read Claude native history: $error'; // settings.migration.scanFailedDescription
  String get selectAll => 'Select all'; // settingsSync.selection.selectAll
  String get clearAll => 'Clear all'; // settingsSync.selection.clearAll
  String get rescan => 'Scan again'; // settingsSync.action.rescan
  String get overallProgressLabel =>
      'Overall progress'; // settingsSync.importing.progressLabel

  // ---- hero (projectSelector hero shown inside the welcome visual) ----
  String get heroTitle =>
      'Open fast. Stay focused.'; // projectSelector.heroTitle
  String get heroDescription =>
      'Pick a workspace, jump back in, and keep the surface clean.'; // projectSelector.heroDescription

  // ---- purchase entry ----
  String get purchaseEntryLoading => 'Loading plans…'; // purchase.entry.loading
  String get purchaseEntryRetry =>
      'Could not load plans. Retry'; // purchase.entry.retry
  String get purchaseDialogTitle =>
      'Upgrade plan'; // purchase.dialog.title (shell title; webview owns content)
  String get purchaseLoadErrorGoToWebsite =>
      'The purchase page could not be loaded in the app. Continue on the website to finish your purchase.'; // webview fallback copy (loadError path)
  String get purchaseOpenWebsite => 'Open website'; // fallback action
}

/// Arabic (machine-drafted; pending native review).
class ReevOnboardingStringsAr extends ReevOnboardingStrings {
  const ReevOnboardingStringsAr();

  @override
  String get back => 'رجوع';
  @override
  String get cancel => 'إلغاء';
  @override
  String get loading => 'جارٍ التحميل...';

  @override
  String get loginTitle => 'مرحبًا بك في Reev';
  @override
  String get loginDescription => 'اربط حسابك لبدء استخدام Reev';
  @override
  String get loginOauthLoadingProviders => 'جارٍ تحميل مزوّدي الحساب...';
  @override
  String get loginOauthNoProviders =>
      'لا يوجد مزوّدو حساب متاحون الآن. حاول مرة أخرى لاحقًا.';
  @override
  String loginOauthButton(String provider) => 'المتابعة عبر $provider';
  @override
  String get loginOauthButtonZai => 'الاتصال بـ Z.ai';
  @override
  String get loginOauthButtonBigmodel => 'الاتصال بـ BigModel';
  @override
  String get loginOauthRegionTagZai => 'عالمي';
  @override
  String get loginOauthRegionTagBigmodel => 'الصين';
  @override
  String loginOauthWaiting(String provider) => 'في انتظار مصادقة $provider...';
  @override
  String get loginOauthCancel => 'إلغاء';
  @override
  String get loginOauthRetry => 'إعادة محاولة تسجيل الدخول';
  @override
  String get loginUseApiKey => 'استخدام مفتاح API';
  @override
  String get loginSkip => 'التخطي الآن';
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
  String get loginApiKeyGetApiKey => 'احصل على مفتاح API';
  @override
  String get loginApiKeyCancel => 'إلغاء';
  @override
  String get loginApiKeyContinue => 'متابعة';
  @override
  String get loginApiKeyEmptyError => 'أدخل مفتاح API.';
  @override
  String loginApiKeyProviderMissingError(String provider) =>
      'تعذّر العثور على إعداد المزوّد المدمج لـ $provider. حاول مرة أخرى لاحقًا.';
  @override
  String loginApiKeySaveError(String error) => 'فشل حفظ مفتاح API: $error';
  @override
  String loginApiKeySkipError(String error) =>
      'فشل تخطي إعداد مفتاح API: $error';

  @override
  String get occupationTitle => 'ما طبيعة عملك؟';
  @override
  String get occupationDescription => 'اختر الأقرب لعملك اليومي.';
  @override
  String get occupationModeTitle => 'اختر وضع الواجهة';
  @override
  String get occupationModeDescription => 'كيف تريد أن يعرض Reev عمله؟';
  @override
  String get occupationPreferences => 'خصّص مساعد عملك';
  @override
  String get occupationPreferencesDescription =>
      'اختر الميزات التي تريد تفعيلها.';
  @override
  String get occupationCoding => 'وضع البرمجة';
  @override
  String get occupationCodingDescription =>
      'أريد رؤية الكود ومخرجات الأوامر وتفاصيل التغييرات طوال عملية التطوير.';
  @override
  String get occupationOffice => 'وضع المكتب';
  @override
  String get occupationOfficeDescription =>
      'أركّز على تقدّم المهام ونتائجها، دون الحاجة إلى الكود أو مخرجات الأوامر أو التفاصيل التقنية.';
  @override
  String get occupationMigration => 'نقل المحادثات';
  @override
  String get occupationMigrationDescription =>
      'انقل محادثات Claude Code الحالية إلى Reev.';
  @override
  String get occupationMemory => 'ذاكرة العمل';
  @override
  String get occupationMemoryDescription =>
      'يتذكّر Reev السياق بين المهام ليساعدك أسرع.';
  @override
  String get occupationSuggestions => 'اقتراحات استباقية';
  @override
  String get occupationSuggestionsDescription =>
      'احصل على اقتراحات للخطوات التالية أثناء عملك.';
  @override
  String get occupationSkip => 'تخطٍّ';
  @override
  String get occupationStart => 'ابدأ الآن';
  @override
  String get occupationContinue => 'التالي';
  @override
  String get occupationSaving => 'جارٍ الحفظ…';
  @override
  String get occupationBack => 'رجوع';
  @override
  String get occupationError => 'فشل الحفظ. حاول مرة أخرى.';
  @override
  String get occupationClose => 'إغلاق';
  @override
  String get occupationStepRole => 'عملك';
  @override
  String get occupationStepMode => 'وضع الواجهة';
  @override
  String get occupationStepPreferences => 'التفضيلات';
  @override
  String get occupationHeroTitle => 'بسيط، سريع، وجاهز!';
  @override
  String get occupationHeroDescription =>
      'أنجز الأهداف المعقدة مع عدة وكلاء.\nوابقَ متحكمًا أينما كنت.';
  @override
  List<String> get occupationOptions => const [
    'برمجيات / بيانات / ذكاء اصطناعي',
    'ريادة أعمال / عمل حر / مشروع فردي',
    'جودة / عمليات / أمن',
    'منتجات / مشاريع / حلول',
    'تصميم واجهات / تجربة مستخدم / تصميم بصري',
    'طلاب / تدريس / بحث',
    'مالية / محاسبة / استشارات',
    'إعلام / صناعة محتوى',
    'عمليات / تجارة / خدمة عملاء',
    'تسويق / علامة تجارية / علاقات عامة',
    'قانون / إدارة / موارد بشرية',
    'مهن أخرى',
  ];

  @override
  String get wizardLabel => 'دليل النقل';
  @override
  String get wizardDialogTitle => 'مرحبًا بك في Reev';
  @override
  String get wizardDialogDescription => 'اختر كيف تبدأ جلستك الأولى.';
  @override
  String get welcomeEyebrow => 'إعداد أول تشغيل';
  @override
  String get welcomeTitle => 'مرحبًا بك في Reev';
  @override
  String get welcomeStart => 'ابدأ Reev';
  @override
  String get welcomeMigrate => 'دليل النقل';
  @override
  String get welcomeHelper =>
      'استورد إعدادات أدواتك الحالية الآن، أو تخطَّ وتابع لاحقًا من الإعدادات.';
  @override
  String get stepSession => 'الجلسات';
  @override
  String get stepSkillsImport => 'المهارات';
  @override
  String get stepMcpImport => 'خوادم MCP';
  @override
  String get stepCommandsImport => 'الأوامر';
  @override
  String get stepAgentsFile => 'AGENTS.md';
  @override
  String get stepMigration => 'النقل';
  @override
  String get stepDescSession =>
      'راجع ما وجدناه واختر الجلسات ومساحات العمل لنقلها.';
  @override
  String get stepDescSkillsImport =>
      'استورد المهارات المحددة من الوكلاء الخارجيين قبل النقل النهائي.';
  @override
  String get stepDescMcpImport =>
      'استورد تعريفات خوادم MCP المحددة من إعدادات الوكلاء الخارجيين.';
  @override
  String get stepDescCommandsImport =>
      'استورد الأوامر المحددة من الوكلاء الخارجيين قبل النقل النهائي.';
  @override
  String get stepDescMigration =>
      'ابدأ النقل وانتظر بينما يستورد Reev اختياراتك.';
  @override
  String get sessionsEmpty =>
      'لا توجد مساحات عمل بعد. افحص السجل المحلي، ثم اختر مساحات العمل لنقلها.';
  @override
  String sessionsCount(int count) {
    if (count == 0) return 'لا جلسات';
    if (count == 1) return 'جلسة واحدة';
    if (count == 2) return 'جلستان';
    if (count <= 10) return '$count جلسات';
    return '$count جلسة';
  }

  @override
  String get sessionsUnlimited => 'بلا حدود';
  @override
  String get sessionsChooseWorkspace => 'اختر مساحة العمل';
  @override
  String get agentsFileCopyTitle => 'نسخ CLAUDE.md إلى AGENTS.md';
  @override
  String get agentsFileSourceLabel => 'المصدر';
  @override
  String get agentsFileTargetLabel => 'الهدف';
  @override
  String get agentsFileLoading => 'جارٍ الفحص...';
  @override
  String get agentsFileMissingSource =>
      'تعذّر العثور على ~/.claude/CLAUDE.md، لذا لا يمكن نقل ذاكرة مستخدم Claude.';
  @override
  String agentsFileError(String error) =>
      'تعذّر فحص حالة نقل AGENTS.md: $error';
  @override
  String get agentsFileConfirmTitle => 'استبدال AGENTS.md الافتراضي؟';
  @override
  String agentsFileConfirmDescription(String source, String target) =>
      'سينسخ Reev $source إلى $target.\nإذا كان الملف الهدف موجودًا بالفعل، فسيُستبدل إعداد AGENTS الافتراضي في Reev.';
  @override
  String get agentsFileConfirmAction => 'استبدال ونقل';
  @override
  String get footerHelper =>
      'تخطَّ في أي وقت واستأنف النقل لاحقًا من الإعدادات.';
  @override
  String footerWorkspaceSelection(int count) {
    if (count == 0) return 'لم تُختر مساحات عمل';
    if (count == 1) return 'مساحة عمل واحدة محددة';
    if (count == 2) return 'مساحتا عمل محددتان';
    if (count <= 10) return '$count مساحات عمل محددة';
    return '$count مساحة عمل محددة';
  }

  @override
  String get actionContinue => 'متابعة';
  @override
  String get actionBeginMigration => 'بدء النقل';
  @override
  String migrationProgress(int progress) =>
      'جارٍ النقل... ${percentRun(progress)}';
  @override
  String get migrationReady => 'جارٍ تجهيز خطة النقل...';
  @override
  String get migrationConfirmCloseTitle => 'النقل ما زال جاريًا';
  @override
  String get migrationConfirmCloseDescription =>
      'نقل السجل ما زال قيد التقدم. الإغلاق الآن سيقطع عملية الاستيراد الحالية. هل تريد الإغلاق على أي حال؟';
  @override
  String get migrationConfirmCloseConfirm => 'إغلاق على أي حال';
  @override
  String get finishDone => 'اكتمل النقل';
  @override
  String get finishReady => 'راجع ما استُورد قبل المتابعة.';
  @override
  String get finishSummarySessions => 'نقل الجلسات';
  @override
  String get finishSummaryAgentsFile => 'AGENTS.md';
  @override
  String get finishSummarySettings => 'استيراد الإعدادات';
  @override
  String get finishLabelImported => 'مستورَد';
  @override
  String get finishLabelSkipped => 'متخطَّى';
  @override
  String get finishLabelFailed => 'فاشل';
  @override
  String get finishAction => 'ابدأ استخدام Reev';

  @override
  String get range7d => 'آخر 7 أيام';
  @override
  String get range30d => 'آخر 30 يومًا';
  @override
  String get range90d => 'آخر 90 يومًا';
  @override
  String get rangeAll => 'كل الفترات';
  @override
  String get scanSessions => 'فحص الجلسات';
  @override
  String scanFailedDescription(String error) =>
      'فشلت قراءة سجل Claude الأصلي: $error';
  @override
  String get selectAll => 'تحديد الكل';
  @override
  String get clearAll => 'إلغاء تحديد الكل';
  @override
  String get rescan => 'إعادة الفحص';
  @override
  String get overallProgressLabel => 'التقدم الكلي';

  @override
  String get heroTitle => 'افتح بسرعة. وحافظ على تركيزك.';
  @override
  String get heroDescription =>
      'اختر مساحة عمل، وعد إليها سريعًا، وحافظ على سطح نظيف.';

  @override
  String get purchaseEntryLoading => 'جارٍ تحميل الخطط…';
  @override
  String get purchaseEntryRetry => 'تعذّر تحميل الخطط. إعادة المحاولة';
  @override
  String get purchaseDialogTitle => 'ترقية الخطة';
  @override
  String get purchaseLoadErrorGoToWebsite =>
      'تعذّر تحميل صفحة الشراء داخل التطبيق. تابع على الموقع لإتمام عملية الشراء.';
  @override
  String get purchaseOpenWebsite => 'فتح الموقع';
}

/// Overrides the strings served to the onboarding subtree (ARB wiring point).
class ReevOnboardingStringsScope extends InheritedWidget {
  const ReevOnboardingStringsScope({
    super.key,
    required this.strings,
    required super.child,
  });

  final ReevOnboardingStrings strings;

  @override
  bool updateShouldNotify(ReevOnboardingStringsScope oldWidget) =>
      oldWidget.strings != strings;
}
