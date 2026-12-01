import 'package:material_ui/material_ui.dart';

import 'citation.dart';
import 'theme.dart';

IconData citationIcon(CitationPreviewKind k) => switch (k) {
  CitationPreviewKind.pdf => Icons.picture_as_pdf_outlined,
  CitationPreviewKind.docx => Icons.description_outlined,
  CitationPreviewKind.xlsx => Icons.table_chart_outlined,
  CitationPreviewKind.pptx => Icons.slideshow_outlined,
  CitationPreviewKind.video => Icons.movie_outlined,
  CitationPreviewKind.audio => Icons.audiotrack_outlined,
};

/// Default card for a final-row file citation. Hosts can replace it with
/// MdContext.citationCardBuilder (e.g. to open the preview pane).
class CitationCard extends StatelessWidget {
  const CitationCard({super.key, required this.data, required this.theme});
  final CitationCardData data;
  final MdTheme theme;

  @override
  Widget build(BuildContext context) {
    final t = theme;
    return Directionality(
      textDirection: TextDirection.ltr,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 420, minWidth: 160),
        child: Material(
          color: t.codeBg,
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(10),
            side: BorderSide(color: t.border),
          ),
          child: Semantics(
            button: true,
            excludeSemantics: true,
            label:
                '${data.label}, ${data.kind.name.toUpperCase()}${data.purpose != null ? ', ${data.purpose}' : ''}',
            onTap: data.open,
            child: InkWell(
              key: const ValueKey('citation-card'),
              borderRadius: BorderRadius.circular(10),
              onTap: data.open,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 48),
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 8,
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(citationIcon(data.kind), size: 22, color: t.link),
                      const SizedBox(width: 8),
                      Flexible(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(
                              data.label,
                              style: t.body.copyWith(
                                color: t.link,
                                fontWeight: FontWeight.w600,
                              ),
                              maxLines: 2,
                              overflow: TextOverflow.ellipsis,
                            ),
                            Text(
                              [
                                data.kind.name.toUpperCase(),
                                if (data.purpose != null) data.purpose!,
                              ].join(' · '),
                              style: t.body.copyWith(
                                color: t.muted,
                                fontSize: (t.body.fontSize ?? 14) * 0.8,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
