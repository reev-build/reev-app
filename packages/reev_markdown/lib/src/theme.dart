import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart' show ReevTypography;

import 'artifact_images.dart';
import 'mermaid.dart';
import 'file_link.dart';
import 'citation.dart';

/// Visual tokens for the renderer. The design-system package can build one of
/// these from its tokens; [MdTheme.fromTheme] derives a default.
@immutable
class MdTheme {
  const MdTheme({
    required this.text,
    required this.muted,
    required this.link,
    required this.codeBg,
    required this.codeHeaderBg,
    required this.border,
    required this.inlineCodeBg,
    required this.quoteBar,
    required this.syntax,
    this.fontSize = 15,
    this.codeFontSize = 13,
    this.monoFamily = 'monospace',
    this.monoFallback = const ['Noto Sans Arabic', 'Noto Sans'],
    this.bodyFamily = 'Noto Sans',
    this.bodyFallback = const ['Noto Sans Arabic', 'Noto Kufi Arabic'],
    this.lineHeight = 1.55,
    this.fontPackage = 'reev_design',
  });

  final Color text,
      muted,
      link,
      codeBg,
      codeHeaderBg,
      border,
      inlineCodeBg,
      quoteBar;
  final Map<String, Color> syntax;
  final double fontSize, codeFontSize, lineHeight;
  final String monoFamily;
  final List<String> monoFallback;
  final String? bodyFamily;
  final List<String> bodyFallback;

  /// Fonts are bundled by reev_design (registered as packages/reev_design/<family>);
  /// TextStyles pass `package:` so the prefix applies to family and fallbacks.
  /// Apps must NOT redeclare these fonts. Set null to use plain family names.
  final String? fontPackage;

  TextStyle get body => TextStyle(
    color: text,
    fontSize: fontSize,
    height: lineHeight,
    fontFamily: bodyFamily,
    package: fontPackage,
    fontFamilyFallback: bodyFallback,
    // Body text is the plain weight (reference v4/ConversationRowView.tsx:1664
    // draws prose at text-ui-base, no weight override); only emphasis carries
    // weight. Drawing the body at w500 made the reference's font-medium
    // strong spans invisible and left the whole transcript heavier than it
    // reads in the reference.
    fontWeight: FontWeight.w400,
  );
  TextStyle get mono => TextStyle(
    color: text,
    fontSize: codeFontSize,
    height: 1.45,
    fontFamily: monoFamily,
    package: fontPackage,
    fontFamilyFallback: monoFallback,
  );

  static const _light = {
    'keyword': Color(0xFFD73A49),
    'string': Color(0xFF032F62),
    'comment': Color(0xFF6A737D),
    'number': Color(0xFF005CC5),
    'title': Color(0xFF6F42C1),
    'built_in': Color(0xFF005CC5),
    'type': Color(0xFF005CC5),
    'attr': Color(0xFF005CC5),
    'literal': Color(0xFF005CC5),
    'meta': Color(0xFF6A737D),
    'variable': Color(0xFFE36209),
    'symbol': Color(0xFF005CC5),
  };
  static const _dark = {
    'keyword': Color(0xFFFF7B72),
    'string': Color(0xFFA5D6FF),
    'comment': Color(0xFF8B949E),
    'number': Color(0xFF79C0FF),
    'title': Color(0xFFD2A8FF),
    'built_in': Color(0xFF79C0FF),
    'type': Color(0xFF79C0FF),
    'attr': Color(0xFF79C0FF),
    'literal': Color(0xFF79C0FF),
    'meta': Color(0xFF8B949E),
    'variable': Color(0xFFFFA657),
    'symbol': Color(0xFF79C0FF),
  };

  factory MdTheme.light() => const MdTheme(
    text: Color(0xFF1F2328),
    muted: Color(0xFF656D76),
    link: Color(0xFF0969DA),
    codeBg: Color(0xFFF6F8FA),
    codeHeaderBg: Color(0xFFEAEEF2),
    border: Color(0xFFD0D7DE),
    inlineCodeBg: Color(0x1F818B98),
    quoteBar: Color(0xFFD0D7DE),
    syntax: _light,
  );
  factory MdTheme.dark() => const MdTheme(
    text: Color(0xFFE6EDF3),
    muted: Color(0xFF8B949E),
    link: Color(0xFF58A6FF),
    codeBg: Color(0xFF161B22),
    codeHeaderBg: Color(0xFF21262D),
    border: Color(0xFF30363D),
    inlineCodeBg: Color(0x33818B98),
    quoteBar: Color(0xFF3D444D),
    syntax: _dark,
  );

  /// Colors by brightness; sizes follow the design system's type scale
  /// (compact base 13 by default) when the theme carries [ReevTypography].
  factory MdTheme.fromTheme(ThemeData t) {
    final base = t.brightness == Brightness.dark
        ? MdTheme.dark()
        : MdTheme.light();
    final ui = t.extension<ReevTypography>()?.uiFontSize;
    return ui == null
        ? base
        : base.copyWith(fontSize: ui, codeFontSize: ui - 1);
  }

  MdTheme copyWith({
    double? fontSize,
    double? codeFontSize,
    String? monoFamily,
    String? bodyFamily,
  }) => MdTheme(
    text: text,
    muted: muted,
    link: link,
    codeBg: codeBg,
    codeHeaderBg: codeHeaderBg,
    border: border,
    inlineCodeBg: inlineCodeBg,
    quoteBar: quoteBar,
    syntax: syntax,
    fontSize: fontSize ?? this.fontSize,
    codeFontSize: codeFontSize ?? this.codeFontSize,
    monoFamily: monoFamily ?? this.monoFamily,
    bodyFamily: bodyFamily ?? this.bodyFamily,
    monoFallback: monoFallback,
    bodyFallback: bodyFallback,
    lineHeight: lineHeight,
    fontPackage: fontPackage,
  );

  MdTheme withFallbacks({List<String>? body, List<String>? mono}) => MdTheme(
    text: text,
    muted: muted,
    link: link,
    codeBg: codeBg,
    codeHeaderBg: codeHeaderBg,
    border: border,
    inlineCodeBg: inlineCodeBg,
    quoteBar: quoteBar,
    syntax: syntax,
    fontSize: fontSize,
    codeFontSize: codeFontSize,
    monoFamily: monoFamily,
    bodyFamily: bodyFamily,
    monoFallback: mono ?? monoFallback,
    bodyFallback: body ?? bodyFallback,
    lineHeight: lineHeight,
    fontPackage: fontPackage,
  );
}

/// Host callbacks and per-message context (design 2.5 `ctx`).
class MdContext {
  const MdContext({
    this.workspacePath,
    this.homePath,
    this.onOpenFile,
    this.onOpenUrl,
    this.wrapCode = true,
    this.forceCodeWrap = false,
    this.highlight = true,
    this.mermaidBuilder,
    this.mermaid,
    this.imageBuilder,
    this.images,
    this.labels = const MdLabels(),
    this.renderCitations = false,
    this.citationCardBuilder,
    this.documentPreviewBuilder,
    this.maxHighlightLines = 2000,
    this.onSaveTable,
    this.onNotify,
  });
  final String? workspacePath, homePath;
  final void Function(ParsedFileLink link)? onOpenFile;
  final void Function(String url)? onOpenUrl;
  final bool wrapCode, forceCodeWrap, highlight;

  /// Host hook for the table "Download CSV" action: save [csv] (UTF-8 with
  /// BOM already included) as [fileName] (share sheet / file saver). The
  /// download button is shown only when this is set; it may throw to report
  /// failure. The package has no file-system dependency of its own.
  final Future<void> Function(String fileName, String csv)? onSaveTable;

  /// Host hook for transient feedback (the original shows a toast). Falls
  /// back to a SnackBar when null and a ScaffoldMessenger exists.
  final void Function(String message)? onNotify;
  final int maxHighlightLines;

  /// Optional hook (mermaid worker slice). Called for closed diagram fences
  /// when not streaming; return null to fall back to the code block.
  final Widget? Function(String code)? mermaidBuilder;

  /// Mermaid worker service (queue, cache, budget). Preferred over mermaidBuilder.
  final MermaidService? mermaid;

  /// Optional hook for http(s)/artifact images; default shows alt text.
  final Widget Function(String src, String alt)? imageBuilder;

  /// Host image services (artifact reader, local workspace image reader).
  final MdImageResolver? images;

  /// Opt-in (TS `renderZCodeFileCitations`): turn zcode-file-citation
  /// directives into file links and hide an unclosed one while streaming.
  final bool renderCitations;

  /// Accessibility / tooltip strings (en by default; `MdLabels.ar()`).
  final MdLabels labels;

  /// Optional replacement for the default citation card. Called only when the
  /// row is final (not streaming) and the preview kind is valid.
  final Widget Function(CitationCardData data)? citationCardBuilder;

  /// Optional preview body for a tapped citation card (PDF/DOCX/XLSX/PPTX
  /// via reev_doc_preview's DocumentPreviewPane). When set, tapping the card
  /// pushes a full-screen route titled with the file name that shows this
  /// widget; otherwise the tap calls onOpenFile.
  final Widget Function(CitationCardData data)? documentPreviewBuilder;
}

class CitationCardData {
  const CitationCardData({
    required this.link,
    required this.label,
    required this.kind,
    this.purpose,
    required this.open,
  });
  final ParsedFileLink link;
  final String label;
  final CitationPreviewKind kind;
  final String? purpose;
  final VoidCallback? open;
}

class MdLabels {
  const MdLabels({
    this.copy = 'Copy',
    this.wrap = 'Toggle line wrap',
    this.image = 'image',
    this.openImage = 'Open image full screen',
    this.diagram = 'Diagram',
    this.openDiagram = 'Open diagram full screen',
    this.file = 'File',
    this.tableCopy = 'Copy Markdown',
    this.tableDownload = 'Download CSV',
    this.tablePreview = 'Preview table',
    this.tableWrap = 'Toggle cell wrap',
    this.tableExpandScroll = 'Expand table scroll area',
    this.tableCollapseScroll = 'Collapse table scroll area',
    this.tablePreviewTitle = 'Table preview',
    this.tablePreviewDescription =
        'Review the table in a larger scrollable view.',
    this.tableCopied = 'Markdown table copied',
    this.tableCopyFailed = 'Failed to copy table',
    this.tableCopyFailedOf,
    this.tableDownloadFailed = 'Failed to download table',
    this.close = 'Close',
  });
  const MdLabels.ar()
    : copy = 'نسخ',
      wrap = 'تبديل التفاف الأسطر',
      image = 'صورة',
      openImage = 'فتح الصورة بملء الشاشة',
      diagram = 'مخطط',
      openDiagram = 'فتح المخطط بملء الشاشة',
      file = 'ملف',
      tableCopy = 'نسخ Markdown',
      tableDownload = 'تنزيل CSV',
      tablePreview = 'معاينة الجدول',
      tableWrap = 'تبديل التفاف الخلايا',
      tableExpandScroll = 'توسيع مساحة تمرير الجدول',
      tableCollapseScroll = 'تصغير مساحة تمرير الجدول',
      tablePreviewTitle = 'معاينة الجدول',
      tablePreviewDescription = 'راجع الجدول في عرض أكبر قابل للتمرير.',
      tableCopied = 'تم نسخ الجدول بصيغة Markdown',
      tableCopyFailed = 'تعذر نسخ الجدول',
      tableCopyFailedOf = null,
      tableDownloadFailed = 'تعذر تنزيل الجدول',
      close = 'إغلاق';
  /// Builds the "copy failed" sentence from the failure, for a host whose
  /// catalog carries the reason as a placeholder. Null falls back to
  /// [tableCopyFailed], which is what a host with no catalog gets.
  final String Function(String error)? tableCopyFailedOf;
  final String copy, wrap, image, openImage, diagram, openDiagram, file;
  final String tableCopy,
      tableDownload,
      tablePreview,
      tableWrap,
      tableExpandScroll,
      tableCollapseScroll,
      tablePreviewTitle,
      tablePreviewDescription,
      tableCopied,
      tableCopyFailed,
      tableDownloadFailed,
      close;
}
