import 'dart:convert';
import 'dart:typed_data';

import 'package:archive/archive.dart';
import 'package:xml/xml.dart';

/// Values-only XLSX reader (design: native read-only grid; no formulas, charts
/// or styles beyond date/percent detection). Hard caps protect against zip
/// bombs and huge sheets.
class XlsxLimits {
  const XlsxLimits({
    this.maxRows = 5000,
    this.maxCols = 200,
    this.maxPartBytes = 40 * 1024 * 1024,
    this.maxTotalBytes = 120 * 1024 * 1024,
    this.maxSheets = 64,
    this.maxCellChars = 2000,
  });
  final int maxRows, maxCols, maxPartBytes, maxTotalBytes, maxSheets, maxCellChars;
}

class XlsxSheet {
  XlsxSheet(this.name, this.rows, this.colCount, {this.truncatedRows = false, this.truncatedCols = false});
  final String name;
  final List<List<String>> rows;
  final int colCount;
  final bool truncatedRows, truncatedCols;
}

class XlsxWorkbook {
  XlsxWorkbook(this.sheets);
  final List<XlsxSheet> sheets;
}

class XlsxFormatException implements Exception {
  XlsxFormatException(this.message);
  final String message;
  @override
  String toString() => 'XlsxFormatException: $message';
}

XlsxWorkbook parseXlsx(Uint8List bytes, {XlsxLimits limits = const XlsxLimits()}) {
  final Archive zip;
  try {
    zip = ZipDecoder().decodeBytes(bytes);
  } catch (e) {
    throw XlsxFormatException('not a zip: $e');
  }
  var total = 0;
  final files = <String, ArchiveFile>{};
  for (final f in zip) {
    if (!f.isFile) continue;
    if (f.size > limits.maxPartBytes) throw XlsxFormatException('part too large: ${f.name}');
    total += f.size;
    if (total > limits.maxTotalBytes) throw XlsxFormatException('archive too large');
    files[f.name.replaceAll('\\', '/')] = f;
  }
  XmlDocument? doc(String name) {
    final f = files[name];
    if (f == null) return null;
    return XmlDocument.parse(utf8.decode(f.content, allowMalformed: true));
  }

  final wb = doc('xl/workbook.xml');
  if (wb == null) throw XlsxFormatException('missing workbook.xml');
  final rels = doc('xl/_rels/workbook.xml.rels');
  final relTarget = <String, String>{};
  if (rels != null) {
    for (final r in rels.findAllElements('Relationship')) {
      final id = r.getAttribute('Id'), t = r.getAttribute('Target');
      if (id != null && t != null) relTarget[id] = t;
    }
  }
  final date1904 = wb.findAllElements('workbookPr').any((e) => e.getAttribute('date1904') == '1' || e.getAttribute('date1904') == 'true');
  final shared = _sharedStrings(doc('xl/sharedStrings.xml'), limits);
  final styles = _Styles.parse(doc('xl/styles.xml'));

  final sheets = <XlsxSheet>[];
  var idx = 0;
  for (final s in wb.findAllElements('sheet')) {
    if (sheets.length >= limits.maxSheets) break;
    idx++;
    final state = s.getAttribute('state');
    if (state == 'hidden' || state == 'veryHidden') continue;
    final name = s.getAttribute('name') ?? 'Sheet$idx';
    String? rid;
    for (final a in s.attributes) {
      if (a.name.local == 'id') rid = a.value;
    }
    var target = rid == null ? null : relTarget[rid];
    target ??= 'worksheets/sheet$idx.xml';
    final path = target.startsWith('/') ? target.substring(1) : 'xl/$target';
    final sd = doc(_normalize(path));
    if (sd == null) continue;
    sheets.add(_parseSheet(name, sd, shared, styles, date1904, limits));
  }
  return XlsxWorkbook(sheets);
}

String _normalize(String p) {
  final out = <String>[];
  for (final s in p.split('/')) {
    if (s == '..') {
      if (out.isNotEmpty) out.removeLast();
    } else if (s != '.' && s.isNotEmpty) {
      out.add(s);
    }
  }
  return out.join('/');
}

List<String> _sharedStrings(XmlDocument? d, XlsxLimits l) {
  if (d == null) return const [];
  return [for (final si in d.findAllElements('si')) _clip(_siText(si), l.maxCellChars)];
}

String _siText(XmlElement si) {
  final b = StringBuffer();
  for (final c in si.childElements) {
    if (c.name.local == 't') {
      b.write(c.innerText);
    } else if (c.name.local == 'r') {
      for (final t in c.childElements.where((e) => e.name.local == 't')) {
        b.write(t.innerText);
      }
    }
  }
  return b.toString();
}

String _clip(String s, int n) => s.length > n ? '${s.substring(0, n)}…' : s;

class _Styles {
  _Styles(this.xfFmt, this.custom);
  final List<int> xfFmt;
  final Map<int, String> custom;
  static _Styles parse(XmlDocument? d) {
    if (d == null) return _Styles(const [], const {});
    final custom = <int, String>{};
    for (final n in d.findAllElements('numFmt')) {
      final id = int.tryParse(n.getAttribute('numFmtId') ?? '');
      final code = n.getAttribute('formatCode');
      if (id != null && code != null) custom[id] = code;
    }
    final xfs = <int>[];
    final cx = d.findAllElements('cellXfs').firstOrNull;
    if (cx != null) {
      for (final xf in cx.childElements.where((e) => e.name.local == 'xf')) {
        xfs.add(int.tryParse(xf.getAttribute('numFmtId') ?? '') ?? 0);
      }
    }
    return _Styles(xfs, custom);
  }

  int fmtOf(int? s) => s == null || s < 0 || s >= xfFmt.length ? 0 : xfFmt[s];
}

enum _Kind { none, date, time, dateTime, percent }

_Kind _kindOf(int fmt, Map<int, String> custom) {
  if (fmt == 9 || fmt == 10) return _Kind.percent;
  if (fmt == 14 || (fmt >= 15 && fmt <= 17)) return _Kind.date;
  if (fmt == 22) return _Kind.dateTime;
  if ((fmt >= 18 && fmt <= 21) || (fmt >= 45 && fmt <= 47)) return _Kind.time;
  final code = custom[fmt];
  if (code == null) return _Kind.none;
  final c = code
      .replaceAll(RegExp(r'"[^"]*"'), '')
      .replaceAll(RegExp(r'\[[^\]]*\]'), '')
      .replaceAll(RegExp(r'\\.'), '')
      .toLowerCase();
  final hasTime = RegExp(r'[hs]').hasMatch(c);
  final hasDate = RegExp(r'[yd]').hasMatch(c) || (c.contains('m') && !hasTime);
  if (hasDate && hasTime) return _Kind.dateTime;
  if (hasDate) return _Kind.date;
  if (hasTime) return _Kind.time;
  if (c.contains('%')) return _Kind.percent;
  return _Kind.none;
}

String _two(int n) => n.toString().padLeft(2, '0');

String _fmtDate(double serial, _Kind k, bool d1904) {
  var days = serial.floor();
  var frac = serial - days;
  DateTime base;
  if (d1904) {
    base = DateTime.utc(1904, 1, 1);
  } else {
    base = DateTime.utc(1899, 12, 30);
    if (days < 60) days += 1; // Excel's phantom 1900-02-29
  }
  final secs = (frac * 86400).round();
  final dt = base.add(Duration(days: days, seconds: secs));
  final d = '${dt.year.toString().padLeft(4, '0')}-${_two(dt.month)}-${_two(dt.day)}';
  final t = '${_two(dt.hour)}:${_two(dt.minute)}${dt.second != 0 ? ':${_two(dt.second)}' : ''}';
  return switch (k) {
    _Kind.date => d,
    _Kind.time => t.length == 5 ? '$t:00' : t,
    _ => '$d $t',
  };
}

String _fmtNum(String raw) {
  final v = double.tryParse(raw);
  if (v == null) return raw;
  if (v == v.truncateToDouble() && v.abs() < 1e15) return v.toInt().toString();
  final r = double.parse(v.toStringAsPrecision(12));
  return r.toString();
}

int _colIndex(String ref) {
  var n = 0;
  for (final u in ref.codeUnits) {
    if (u >= 65 && u <= 90) {
      n = n * 26 + (u - 64);
    } else if (u >= 97 && u <= 122) {
      n = n * 26 + (u - 96);
    } else {
      break;
    }
  }
  return n - 1;
}

XlsxSheet _parseSheet(String name, XmlDocument d, List<String> shared, _Styles styles, bool d1904, XlsxLimits l) {
  final rows = <int, Map<int, String>>{};
  var maxRow = -1, maxCol = -1;
  var truncRows = false, truncCols = false;
  var autoRow = 0;
  for (final row in d.findAllElements('row')) {
    final rAttr = int.tryParse(row.getAttribute('r') ?? '');
    final ri = rAttr != null ? rAttr - 1 : autoRow;
    autoRow = ri + 1;
    if (ri >= l.maxRows) {
      truncRows = true;
      break;
    }
    var autoCol = 0;
    for (final c in row.childElements.where((e) => e.name.local == 'c')) {
      final ref = c.getAttribute('r');
      final ci = ref != null ? _colIndex(ref) : autoCol;
      autoCol = ci + 1;
      if (ci < 0) continue;
      if (ci >= l.maxCols) {
        truncCols = true;
        continue;
      }
      final text = _cellText(c, shared, styles, d1904, l);
      if (text.isEmpty) continue;
      rows.putIfAbsent(ri, () => {})[ci] = text;
      if (ri > maxRow) maxRow = ri;
      if (ci > maxCol) maxCol = ci;
    }
  }
  final cols = maxCol + 1;
  final out = <List<String>>[
    for (var r = 0; r <= maxRow; r++) [for (var c = 0; c < cols; c++) rows[r]?[c] ?? ''],
  ];
  return XlsxSheet(name, out, cols, truncatedRows: truncRows, truncatedCols: truncCols);
}

String _cellText(XmlElement c, List<String> shared, _Styles styles, bool d1904, XlsxLimits l) {
  final t = c.getAttribute('t');
  if (t == 'inlineStr') {
    final is_ = c.childElements.where((e) => e.name.local == 'is').firstOrNull;
    return is_ == null ? '' : _clip(_siText(is_), l.maxCellChars);
  }
  final v = c.childElements.where((e) => e.name.local == 'v').firstOrNull?.innerText ?? '';
  if (v.isEmpty) return '';
  switch (t) {
    case 's':
      final i = int.tryParse(v);
      return i != null && i >= 0 && i < shared.length ? shared[i] : '';
    case 'b':
      return v == '1' ? 'TRUE' : 'FALSE';
    case 'e':
    case 'str':
      return _clip(v, l.maxCellChars);
    case 'd':
      return v;
  }
  final num = double.tryParse(v);
  if (num == null) return _clip(v, l.maxCellChars);
  final kind = _kindOf(styles.fmtOf(int.tryParse(c.getAttribute('s') ?? '')), styles.custom);
  switch (kind) {
    case _Kind.date:
    case _Kind.time:
    case _Kind.dateTime:
      if (num < 0 || num > 2958465) return _fmtNum(v);
      return _fmtDate(num, kind, d1904);
    case _Kind.percent:
      return '${_fmtNum((num * 100).toString())}%';
    case _Kind.none:
      return _fmtNum(v);
  }
}
