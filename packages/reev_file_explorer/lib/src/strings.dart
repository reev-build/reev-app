/// UI strings for the explorer package. Keys mirror the original i18n ids
/// (workspaceFileTree.*, fileManager.*, directoryBrowser.*, sidePane.*,
/// codeViewer.*). The app wires these from the generated ARB; the Arabic
/// set below is a machine draft for native review and is used by goldens.
String _viewerTruncatedDetailEn(String size) => 'showing the first $size';
String _viewerTruncatedDetailAr(String size) => 'يُعرض أول $size';

/// Optional file-management labels (row menu + dialogs). Null `edit` on
/// [ExplorerStrings] keeps the original read-only menu.
class ExplorerEditLabels {
  const ExplorerEditLabels({
    required this.rename,
    required this.delete,
    required this.newFile,
    required this.newFolder,
    required this.save,
    required this.cancel,
  });
  final String rename, delete, newFile, newFolder, save, cancel;
}

class ExplorerStrings {
  const ExplorerStrings({
    required this.workspaceTitle,
    required this.backToTasks,
    required this.refresh,
    required this.empty,
    required this.noResults,
    required this.searchLabel,
    required this.searchPlaceholder,
    required this.clearSearch,
    required this.showChangedFiles,
    required this.showAllFiles,
    required this.readFailed,
    required this.openWith,
    required this.openInBrowser,
    required this.addToChat,
    required this.open,
    required this.reveal,
    required this.copyAbsolutePath,
    required this.copyRelativePath,
    required this.copyPath,
    required this.more,
    required this.loading,
    required this.gitIgnored,
    required this.gitModified,
    required this.gitAdded,
    required this.gitDeleted,
    required this.gitRenamed,
    required this.gitUntracked,
    required this.fileManagerTitle,
    required this.showNavigation,
    required this.hideNavigation,
    required this.fileManagerEmpty,
    required this.resizeNavigation,
    required this.dirTitle,
    required this.dirPathPlaceholder,
    required this.dirGo,
    required this.dirShowHidden,
    required this.dirHideHidden,
    required this.dirNoSubdirs,
    required this.dirSelect,
    required this.dirOpening,
    required this.cancel,
    required this.tabClose,
    required this.tabCloseOthers,
    required this.tabCloseAll,
    required this.tabMoveLeft,
    required this.tabMoveRight,
    required this.tabAdd,
    required this.tabOverview,
    required this.tabSearch,
    required this.tabsOpen,
    required this.tabsRecentlyClosed,
    required this.tabNew,
    required this.tabReview,
    required this.tabCodeViewer,
    required this.tabDiff,
    required this.viewerTruncated,
    required this.viewerTruncatedDetail,
    required this.viewerClose,
    required this.viewerLoading,
    required this.viewerMissing,
    required this.viewerBinary,
    required this.viewerImageUnavailable,
    required this.viewerEdit,
    required this.viewerOpenExternal,
    required this.viewerOpenExternalFailed,
    this.edit,
  });

  final ExplorerEditLabels? edit;

  final String workspaceTitle, backToTasks, refresh, empty, noResults;
  final String searchLabel, searchPlaceholder, clearSearch;
  final String showChangedFiles, showAllFiles, readFailed;
  final String openWith, openInBrowser, addToChat, open, reveal;
  final String copyAbsolutePath, copyRelativePath, copyPath, more, loading;
  final String gitIgnored, gitModified, gitAdded, gitDeleted, gitRenamed, gitUntracked;
  final String fileManagerTitle, showNavigation, hideNavigation, fileManagerEmpty;
  final String resizeNavigation;
  final String dirTitle, dirPathPlaceholder, dirGo, dirShowHidden, dirHideHidden;
  final String dirNoSubdirs, dirSelect, dirOpening, cancel;
  final String tabClose, tabCloseOthers, tabCloseAll, tabAdd, tabOverview;
  // The long-press menu pair that does what a drag does without a pointer that
  // can hold and travel. Left and right are what the user sees.
  final String tabMoveLeft, tabMoveRight;
  final String tabSearch, tabsOpen, tabsRecentlyClosed, tabNew, tabReview;
  final String tabCodeViewer, tabDiff;
  final String viewerClose, viewerLoading, viewerMissing, viewerBinary;
  final String viewerImageUnavailable, viewerEdit;
  final String viewerOpenExternal, viewerOpenExternalFailed;

  /// Truncated-file chip: label + detail with {size} interpolation
  /// (canonical: fileViewerTruncatedChip / fileViewerTruncatedDetail).
  final String viewerTruncated;
  final String Function(String size) viewerTruncatedDetail;

  static const en = ExplorerStrings(
    workspaceTitle: 'Workspace',
    backToTasks: 'Back to tasks',
    refresh: 'Refresh file tree',
    empty: 'This directory is empty.',
    noResults: 'No matching files.',
    searchLabel: 'Search files',
    searchPlaceholder: 'Search files...',
    clearSearch: 'Clear file search',
    showChangedFiles: 'Show changed files only',
    showAllFiles: 'Show all files',
    readFailed: 'Failed to read directory',
    openWith: 'Open with',
    openInBrowser: 'Open in built-in browser',
    addToChat: 'Add to chat',
    open: 'Open',
    reveal: 'Open in file manager',
    copyAbsolutePath: 'Copy absolute path',
    copyRelativePath: 'Copy relative path',
    copyPath: 'Copy path',
    more: 'More',
    loading: 'Loading...',
    gitIgnored: 'Ignored',
    gitModified: 'Modified',
    gitAdded: 'Added',
    gitDeleted: 'Deleted',
    gitRenamed: 'Renamed',
    gitUntracked: 'Untracked',
    fileManagerTitle: 'Files',
    showNavigation: 'Show file navigation',
    hideNavigation: 'Hide file navigation',
    fileManagerEmpty: 'Select a file from the navigation',
    resizeNavigation: 'Resize file navigation',
    dirTitle: 'Choose directory',
    dirPathPlaceholder: 'Enter path',
    dirGo: 'Jump',
    dirShowHidden: 'Show hidden directories',
    dirHideHidden: 'Hide hidden directories',
    dirNoSubdirs: 'No subdirectories',
    dirSelect: 'Open workspace here',
    dirOpening: 'Opening…',
    cancel: 'Cancel',
    tabClose: 'Close tab',
    tabCloseOthers: 'Close other tabs',
    tabCloseAll: 'Close all tabs',
    tabMoveLeft: 'Move left',
    tabMoveRight: 'Move right',
    tabAdd: 'Add tab',
    tabOverview: 'Search tabs',
    tabSearch: 'Search tabs...',
    tabsOpen: 'Open tabs',
    tabsRecentlyClosed: 'Recently closed tabs',
    tabNew: 'New tab',
    tabReview: 'Review',
    tabCodeViewer: 'Code viewer',
    tabDiff: 'Diff',
    viewerTruncated: 'Truncated',
    viewerTruncatedDetail: _viewerTruncatedDetailEn,
    viewerClose: 'Close code viewer',
    viewerLoading: 'Loading file...',
    viewerMissing: 'The file does not exist, or this environment cannot access that path.',
    viewerBinary: 'This file looks like binary data and cannot be previewed as code yet.',
    viewerImageUnavailable: 'This image preview is currently unavailable.',
    viewerEdit: 'Edit file',
    viewerOpenExternal: 'Open in another app',
    viewerOpenExternalFailed: 'No app was found to open this file.',
  );

  /// Arabic (MSA) machine draft. Needs native review (todo-translate list).
  static const ar = ExplorerStrings(
    workspaceTitle: 'مساحة العمل',
    backToTasks: 'العودة إلى المهام',
    refresh: 'تحديث شجرة الملفات',
    empty: 'هذا المجلد فارغ.',
    noResults: 'لا توجد ملفات مطابقة.',
    searchLabel: 'البحث في الملفات',
    searchPlaceholder: 'ابحث في الملفات...',
    clearSearch: 'مسح البحث',
    showChangedFiles: 'عرض الملفات المتغيرة فقط',
    showAllFiles: 'عرض كل الملفات',
    readFailed: 'تعذّرت قراءة المجلد',
    openWith: 'فتح باستخدام',
    openInBrowser: 'فتح في المتصفح المدمج',
    addToChat: 'إضافة إلى المحادثة',
    open: 'فتح',
    reveal: 'فتح في مدير الملفات',
    copyAbsolutePath: 'نسخ المسار الكامل',
    copyRelativePath: 'نسخ المسار النسبي',
    copyPath: 'نسخ المسار',
    more: 'المزيد',
    loading: 'جارٍ التحميل...',
    gitIgnored: 'متجاهَل',
    gitModified: 'معدَّل',
    gitAdded: 'مضاف',
    gitDeleted: 'محذوف',
    gitRenamed: 'أُعيدت تسميته',
    gitUntracked: 'غير متتبَّع',
    fileManagerTitle: 'الملفات',
    showNavigation: 'إظهار التنقل بين الملفات',
    hideNavigation: 'إخفاء التنقل بين الملفات',
    fileManagerEmpty: 'اختر ملفًا من قائمة التنقل',
    resizeNavigation: 'تغيير حجم قائمة الملفات',
    dirTitle: 'اختيار مجلد',
    dirPathPlaceholder: 'أدخل المسار',
    dirGo: 'انتقال',
    dirShowHidden: 'إظهار المجلدات المخفية',
    dirHideHidden: 'إخفاء المجلدات المخفية',
    dirNoSubdirs: 'لا توجد مجلدات فرعية',
    dirSelect: 'فتح مساحة العمل هنا',
    dirOpening: 'جارٍ الفتح…',
    cancel: 'إلغاء',
    tabClose: 'إغلاق التبويب',
    tabCloseOthers: 'إغلاق التبويبات الأخرى',
    tabCloseAll: 'إغلاق كل التبويبات',
    tabMoveLeft: 'تحريك لليسار',
    tabMoveRight: 'تحريك لليمين',
    tabAdd: 'إضافة تبويب',
    tabOverview: 'البحث في التبويبات',
    tabSearch: 'ابحث في التبويبات...',
    tabsOpen: 'التبويبات المفتوحة',
    tabsRecentlyClosed: 'التبويبات المغلقة مؤخرًا',
    tabNew: 'تبويب جديد',
    tabReview: 'مراجعة',
    tabCodeViewer: 'عارض الشيفرة',
    tabDiff: 'فرق',
    viewerTruncated: 'مقتطع',
    viewerTruncatedDetail: _viewerTruncatedDetailAr,
    viewerClose: 'إغلاق عارض الشيفرة',
    viewerLoading: 'جارٍ تحميل الملف...',
    viewerMissing: 'الملف غير موجود، أو لا يمكن لهذه البيئة الوصول إلى هذا المسار.',
    viewerBinary: 'يبدو أن هذا الملف بيانات ثنائية ولا يمكن عرضه كشيفرة بعد.',
    viewerImageUnavailable: 'معاينة الصورة غير متاحة حاليًا.',
    viewerEdit: 'تعديل الملف',
    viewerOpenExternal: 'فتح في تطبيق آخر',
    viewerOpenExternalFailed: 'لم يتم العثور على تطبيق لفتح هذا الملف.',
  );

  String gitLabel(String status) => switch (status) {
    'modified' => gitModified,
    'added' => gitAdded,
    'deleted' => gitDeleted,
    'renamed' => gitRenamed,
    'untracked' => gitUntracked,
    _ => gitIgnored,
  };
}
