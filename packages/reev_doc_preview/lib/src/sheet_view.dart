import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'host.dart';
import 'xlsx.dart';

bool _hasRtl(String s) => RegExp(r'[\u0590-\u08FF\uFB1D-\uFEFF]').hasMatch(s);

String columnLabel(int i) {
  var n = i + 1;
  final b = <int>[];
  while (n > 0) {
    final r = (n - 1) % 26;
    b.add(65 + r);
    n = (n - 1) ~/ 26;
  }
  return String.fromCharCodes(b.reversed);
}

/// Read-only grid with sheet tabs. Always LTR (a spreadsheet's column order
/// is not mirrored); each cell picks its own text direction.
class SheetGridView extends StatefulWidget {
  const SheetGridView({super.key, required this.workbook, this.labels = const DocPreviewLabels()});
  final XlsxWorkbook workbook;
  final DocPreviewLabels labels;
  @override
  State<SheetGridView> createState() => _SheetGridViewState();
}

class _SheetGridViewState extends State<SheetGridView> {
  int _tab = 0;
  static const _rowH = 28.0, _gutterW = 44.0;

  List<double> _widths(XlsxSheet s, double charW) {
    final w = List<double>.filled(s.colCount, 64);
    for (final row in s.rows.take(200)) {
      for (var c = 0; c < row.length; c++) {
        final len = math.min(row[c].length, 40);
        w[c] = math.max(w[c], len * charW + 20);
      }
    }
    return [for (final x in w) math.min(x, 280.0)];
  }

  @override
  Widget build(BuildContext context) {
    final sheets = widget.workbook.sheets;
    final th = Theme.of(context);
    if (sheets.isEmpty) return Center(child: Text(widget.labels.noData));
    final sheet = sheets[_tab.clamp(0, sheets.length - 1)];
    final border = th.dividerColor;
    final style = (th.textTheme.bodyMedium ?? const TextStyle()).copyWith(fontSize: 13);
    final head = style.copyWith(color: th.hintColor, fontWeight: FontWeight.w600);
    final widths = _widths(sheet, 7.2);
    final totalW = _gutterW + widths.fold<double>(0, (a, b) => a + b);
    return Directionality(
      textDirection: TextDirection.ltr,
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        if (sheets.length > 1)
          SizedBox(
            height: 56,
            child: ListView.separated(
              key: const ValueKey('sheet-tabs'),
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.symmetric(horizontal: 8),
              itemCount: sheets.length,
              separatorBuilder: (_, __) => const SizedBox(width: 4),
              itemBuilder: (c, i) => Center(child: ConstrainedBox(constraints: const BoxConstraints(minHeight: 48), child: ChoiceChip(
                key: ValueKey('sheet-tab-$i'),
                label: Text(sheets[i].name, overflow: TextOverflow.ellipsis),
                selected: i == _tab,
                shape: const StadiumBorder(),
                showCheckmark: false,
                materialTapTargetSize: MaterialTapTargetSize.padded,
                onSelected: (_) => setState(() => _tab = i),
              ))),
            ),
          ),
        if (sheet.truncatedRows || sheet.truncatedCols)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
            child: Text([if (sheet.truncatedRows) widget.labels.truncatedRows, if (sheet.truncatedCols) widget.labels.truncatedCols].join(' '),
                style: style.copyWith(color: th.hintColor)),
          ),
        Expanded(
          child: sheet.rows.isEmpty
              ? Center(child: Text(widget.labels.emptySheet))
              : SingleChildScrollView(
                  scrollDirection: Axis.horizontal,
                  child: SizedBox(
                    width: totalW,
                    child: Column(children: [
                      _row(null, 0, widths, head, border, th, header: true, sheet: sheet),
                      Expanded(
                        child: ListView.builder(
                          key: const ValueKey('sheet-rows'),
                          itemExtent: _rowH,
                          itemCount: sheet.rows.length,
                          itemBuilder: (c, r) => _row(sheet.rows[r], r + 1, widths, style, border, th, sheet: sheet),
                        ),
                      ),
                    ]),
                  ),
                ),
        ),
      ]),
    );
  }

  Widget _row(List<String>? cells, int n, List<double> widths, TextStyle style, Color border, ThemeData th,
      {bool header = false, required XlsxSheet sheet}) {
    Widget cell(double w, String text, {bool gutter = false}) {
      final rtl = _hasRtl(text);
      return Container(
        width: w,
        height: _rowH,
        alignment: gutter ? Alignment.center : (rtl ? Alignment.centerRight : Alignment.centerLeft),
        padding: const EdgeInsets.symmetric(horizontal: 6),
        decoration: BoxDecoration(
          color: header || gutter ? th.colorScheme.surfaceContainerHighest.withValues(alpha: 0.5) : null,
          border: Border(right: BorderSide(color: border), bottom: BorderSide(color: border)),
        ),
        child: Text(text,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
            style: style),
      );
    }

    return Row(children: [
      cell(_gutterW, header ? '' : '$n', gutter: true),
      for (var c = 0; c < widths.length; c++) cell(widths[c], header ? columnLabel(c) : (c < cells!.length ? cells[c] : '')),
    ]);
  }
}
