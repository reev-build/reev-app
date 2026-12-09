import 'package:flutter/widgets.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart' show ExplorerEditLabels, ExplorerStrings;
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_markdown/reev_markdown.dart' show MdLabels;
import 'package:reev_screens/reev_screens.dart' show lookupScreensL10n;

/// Explorer strings from the reev_l10n catalog (explorer* keys mirror the
/// package fields 1:1; viewerTruncated* come from fileViewerTruncated*).
ExplorerStrings explorerStringsOf(ReevL10n r) => ExplorerStrings(
      workspaceTitle: r.explorerWorkspaceTitle,
      backToTasks: r.explorerBackToTasks,
      refresh: r.explorerRefresh,
      empty: r.explorerEmpty,
      noResults: r.explorerNoResults,
      searchLabel: r.explorerSearchLabel,
      searchPlaceholder: r.explorerSearchPlaceholder,
      clearSearch: r.explorerClearSearch,
      showChangedFiles: r.explorerShowChangedFiles,
      showAllFiles: r.explorerShowAllFiles,
      readFailed: r.explorerReadFailed,
      openWith: r.explorerOpenWith,
      openInBrowser: r.explorerOpenInBrowser,
      addToChat: r.explorerAddToChat,
      open: r.explorerOpen,
      reveal: r.explorerReveal,
      copyAbsolutePath: r.explorerCopyAbsolutePath,
      copyRelativePath: r.explorerCopyRelativePath,
      copyPath: r.explorerCopyPath,
      more: r.explorerMore,
      loading: r.explorerLoading,
      gitIgnored: r.explorerGitIgnored,
      gitModified: r.explorerGitModified,
      gitAdded: r.explorerGitAdded,
      gitDeleted: r.explorerGitDeleted,
      gitRenamed: r.explorerGitRenamed,
      gitUntracked: r.explorerGitUntracked,
      fileManagerTitle: r.explorerFileManagerTitle,
      showNavigation: r.explorerShowNavigation,
      hideNavigation: r.explorerHideNavigation,
      fileManagerEmpty: r.explorerFileManagerEmpty,
      resizeNavigation: r.explorerResizeNavigation,
      dirTitle: r.explorerDirTitle,
      dirPathPlaceholder: r.explorerDirPathPlaceholder,
      dirGo: r.explorerDirGo,
      dirShowHidden: r.explorerDirShowHidden,
      dirHideHidden: r.explorerDirHideHidden,
      dirNoSubdirs: r.explorerDirNoSubdirs,
      dirSelect: r.explorerDirSelect,
      dirOpening: r.explorerDirOpening,
      cancel: r.explorerCancel,
      tabClose: r.explorerTabClose,
      tabCloseOthers: r.explorerTabCloseOthers,
      tabCloseAll: r.explorerTabCloseAll,
      tabMoveLeft: r.explorerTabMoveLeft,
      tabMoveRight: r.explorerTabMoveRight,
      tabAdd: r.explorerTabAdd,
      tabOverview: r.explorerTabOverview,
      tabSearch: r.explorerTabSearch,
      tabsOpen: r.explorerTabsOpen,
      tabsRecentlyClosed: r.explorerTabsRecentlyClosed,
      tabNew: r.explorerTabNew,
      tabReview: r.explorerTabReview,
      tabCodeViewer: r.explorerTabCodeViewer,
      tabDiff: r.explorerTabDiff,
      viewerTruncated: r.fileViewerTruncatedChip,
      viewerClose: r.explorerViewerClose,
      viewerLoading: r.explorerViewerLoading,
      viewerMissing: r.explorerViewerMissing,
      viewerBinary: r.explorerViewerBinary,
      viewerImageUnavailable: r.explorerViewerImageUnavailable,
      viewerEdit: r.explorerViewerEdit,
      viewerOpenExternal: r.explorerViewerOpenExternal,
      viewerOpenExternalFailed: r.explorerViewerOpenExternalFailed,
      edit: ExplorerEditLabels(
        rename: r.settingsSourceRenameSource,
        delete: r.commonDelete,
        newFile: r.filesNewFile,
        newFolder: r.sourcePickerNewFolder,
        save: r.commonSave,
        cancel: r.commonCancel,
      ),
      viewerTruncatedDetail: r.fileViewerTruncatedDetail,
    );

/// Markdown labels from the catalogs. image/file/openImage/tableWrap are
/// ScreensL10n keys (no reference id).
///
/// tableCopyFailed goes through the package's builder hook, not its plain
/// string: the catalog's sentence carries the reason ({error}), so an Arabic
/// reader gets "فشل نسخ الجدول: `<reason>`" instead of the package's bare
/// Arabic default with no reason. [MdLabels.tableCopyFailed] stays set as the
/// fallback for a host that passes no hook.
MdLabels mdLabelsOf(Locale locale) {
  final r = lookupReevL10n(locale);
  final sc = lookupScreensL10n(locale);
  final base = locale.languageCode == 'ar' ? const MdLabels.ar() : const MdLabels();
  return MdLabels(
    copy: r.codeBlockCopyCode,
    wrap: r.codeBlockWrapLines,
    image: sc.mdImageLabel,
    openImage: sc.mdOpenImage,
    diagram: r.codeBlockMermaidAriaLabel,
    openDiagram: r.codeBlockMermaidOpenPreview,
    file: sc.mdFileLabel,
    tableCopy: r.markdownTableCopyMarkdown,
    tableDownload: r.markdownTableDownloadCsv,
    tablePreview: r.markdownTableOpenPreview,
    tableWrap: sc.mdTableWrap,
    tablePreviewTitle: r.markdownTablePreviewTitle,
    tablePreviewDescription: r.markdownTablePreviewDescription,
    tableCopied: r.markdownTableCopySucceeded,
    tableCopyFailed: base.tableCopyFailed,
    tableCopyFailedOf: r.markdownTableCopyFailed,
    tableDownloadFailed: r.markdownTableDownloadFailed,
    close: r.commonClose,
  );
}
