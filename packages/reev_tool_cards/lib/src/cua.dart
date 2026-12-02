import 'dart:convert';
import 'package:material_ui/material_ui.dart';
import 'cua_strings.dart';
import 'model.dart';
import 'spec.dart';
import 'builders.dart' show effectiveInput;

/// Port of ToolCallBlocks/renderers/cua*.ts(x). Strings come from the reev_l10n
/// ARBs (chatToolCallCua*), ICU plurals evaluated by [cuaT].

const _sep = '\u0001';

String _plural(String locale, int n) {
  if (locale != 'ar') return n == 1 ? 'one' : 'other';
  if (n == 0) return 'zero';
  if (n == 1) return 'one';
  if (n == 2) return 'two';
  final m = n % 100;
  if (m >= 3 && m <= 10) return 'few';
  if (m >= 11) return 'many';
  return 'other';
}

String cuaT(String locale, String key, [Map<String, Object> v = const {}]) {
  var s = (locale == 'ar' ? cuaStringsAr : cuaStringsEn)[key] ??
      cuaStringsEn[key] ??
      key;
  final pm = RegExp(r'^\{(\w+), plural, (.*)\}$', dotAll: true).firstMatch(s);
  if (pm != null) {
    final n = (v[pm.group(1)] as num?)?.toInt() ?? 0;
    final body = pm.group(2)!;
    final forms = <String, String>{};
    var i = 0;
    while (i < body.length) {
      final m = RegExp(r'\s*(\w+)\{').matchAsPrefix(body, i);
      if (m == null) break;
      var depth = 1, j = m.end;
      while (j < body.length && depth > 0) {
        if (body[j] == '{') depth++;
        if (body[j] == '}') depth--;
        j++;
      }
      forms[m.group(1)!] = body.substring(m.end, j - 1);
      i = j;
    }
    s = forms[_plural(locale, n)] ?? forms['other'] ?? s;
  }
  v.forEach((k, x) => s = s.replaceAll('{$k}', '$x'));
  return s;
}

Map<String, Object?>? _rec(Object? o) =>
    o is Map ? o.map((k, v) => MapEntry('$k', v)) : null;
String? _txt(Map<String, Object?>? r, String k) {
  final v = r?[k];
  return v is String && v.trim().isNotEmpty ? v.trim() : null;
}

Map<String, Object?>? _parseRec(Object? v) {
  final d = _rec(v);
  if (d != null) return d;
  if (v is! String) return null;
  try {
    return _rec(jsonDecode(v));
  } catch (_) {
    return null;
  }
}

/// Official CUA tool name -> short action (`get_app_state`), else null.
String? cuaToolName(String name) {
  final n = name.trim().toLowerCase().replaceAll('-', '_');
  if (!n.contains('computer_use')) return null;
  final i = n.lastIndexOf('__');
  final short = i >= 0 ? n.substring(i + 2) : n;
  return RegExp(r'^[a-z0-9_]+$').hasMatch(short) ? short : null;
}

bool isCuaRow(ToolCallRow r) => cuaToolName(r.toolName) != null;

Map<String, Object?>? _display(ToolCallRow r) {
  final d = r.display;
  if (d is OtherDisplay && d.kind == 'cua')
    return d.raw.map((k, v) => MapEntry('$k', v));
  return null;
}

Map<String, Object?>? _parseResultState(String? value) {
  if (value == null) return null;
  const marker = 'Structured content:';
  final ss = value.lastIndexOf(marker);
  final js = value.lastIndexOf('\n\n{');
  final cands = ss >= 0
      ? [
          value.substring(ss + marker.length).trim(),
          value.substring(0, ss).trim()
        ]
      : js >= 0
          ? [value.substring(js + 2).trim(), value.trim()]
          : [value.trim()];
  for (final c in cands) {
    if (c.isEmpty) continue;
    try {
      final p = _rec(jsonDecode(c));
      if (p == null) continue;
      final w = p['result'];
      if (w is String) {
        try {
          return _rec(jsonDecode(w)) ?? p;
        } catch (_) {
          return p;
        }
      }
      return p;
    } catch (_) {
      final m = RegExp(
              r'^app:\s+([A-Za-z0-9.-]+)\s+pid=\d+\s+"([^"\r\n]+)"\s*$',
              multiLine: true)
          .firstMatch(c);
      if (m != null)
        return {
          'app': {'bundle_id': m.group(1), 'name': m.group(2)}
        };
    }
  }
  return null;
}

Map<String, Object?>? _resultState(ToolCallRow r) {
  final d = _display(r);
  final sc = d?['structuredContent'];
  if (sc != null) {
    final p = _parseResultState(sc is String ? sc : jsonEncode(sc));
    if (p != null) return p;
  }
  return _parseResultState(r.outputText);
}

String? _appName(Map<String, Object?> input, Map<String, Object?>? result) {
  final ia = _parseRec(input['app']) ?? _parseRec(input['app_ref']);
  final ra = _rec(result?['app']) ?? _rec(result?['owner']) ?? result;
  final name = _txt(ra, 'name') ?? _txt(ra, 'display_name') ?? _txt(ia, 'name');
  if (name != null) return name;
  final b = _txt(ra, 'bundle_id') ?? _txt(ia, 'bundle_id');
  return b == 'com.apple.finder' ? 'Finder' : b;
}

String? _formatShortcut(String v) {
  const sym = {
    'cmd': '⌘',
    'command': '⌘',
    'meta': '⌘',
    'shift': '⇧',
    'alt': '⌥',
    'option': '⌥',
    'ctrl': '⌃',
    'control': '⌃'
  };
  final parts =
      v.split('+').map((e) => e.trim()).where((e) => e.isNotEmpty).toList();
  if (parts.isEmpty) return v;
  return parts.map((p) => sym[p.toLowerCase()] ?? p.toUpperCase()).join();
}

String? _actionDetail(String? tool, Map<String, Object?> i) {
  if (tool == 'open_application') {
    final url = _txt(_rec(i['app']), 'url');
    if (url == null) return null;
    final u = Uri.tryParse(url);
    final seg = u?.pathSegments.where((s) => s.isNotEmpty).toList() ?? const [];
    return seg.isEmpty ? null : Uri.decodeComponent(seg.last).trim();
  }
  if (tool == 'key' || tool == 'hold_key') {
    final s = _txt(i, 'key') ?? _txt(i, 'text');
    return s == null ? null : _formatShortcut(s);
  }
  return null;
}

String? _stripRole(String v) => v.replaceFirst(RegExp(r'^\S+\s+'), '').trim();

String? _elementName(String line) {
  final content = line.replaceFirst(RegExp(r'\s+\([^)]*\)\s*$'), '').trim();
  final sep = content.lastIndexOf(' = ');
  if (sep < 0) {
    final s = _stripRole(content);
    return s == null || s.isEmpty ? null : s;
  }
  final left = content.substring(0, sep).trim();
  final right = content.substring(sep + 3).trim();
  if (RegExp(r'^textarea\s+', caseSensitive: false).hasMatch(left)) {
    final s = _stripRole(left);
    return s == null || s.isEmpty ? null : s;
  }
  if (RegExp(r'^(?:-?\d+(?:\.\d+)?|true|false|null)$', caseSensitive: false)
      .hasMatch(right)) {
    final s = _stripRole(left);
    return s == null || s.isEmpty ? null : s;
  }
  return right.isEmpty ? null : right;
}

String? _actionTargetName(ToolCallRow r, Map<String, Object?> input) {
  final t = _parseRec(input['target']);
  if (t == null || t['type'] != 'element' || t['index'] is! int) return null;
  final idx = t['index'] as int;
  final d = _display(r);
  final out = (d?['text'] is String && (d!['text'] as String).isNotEmpty)
      ? d['text'] as String
      : r.outputText;
  if (out == null || out.isEmpty) return null;
  final lines = out.split(RegExp(r'\r?\n'));
  final pat = RegExp('^\\s*\\[$idx\\]\\s+(.+)\$');
  final at = lines.indexWhere(pat.hasMatch);
  if (at < 0) return null;
  final el = pat.firstMatch(lines[at])!.group(1)!;
  final direct = _elementName(el);
  if (direct != '$idx') return direct;
  final kids = <String>[];
  final any = RegExp(r'^\s*\[\d+\]\s+(.+)$');
  for (final l in lines.skip(at + 1)) {
    final m = any.firstMatch(l)?.group(1);
    if (m == null || !RegExp(r'^text\s+', caseSensitive: false).hasMatch(m))
      break;
    final n = _elementName(m);
    if (n == null) break;
    kids.add(n);
  }
  return kids.isNotEmpty ? kids.join() : direct;
}

const _summaryIds = {
  'request_access': 'RequestAccess',
  'list_apps': 'ListApps',
  'list_windows': 'ListWindows',
  'get_app_state': 'GetAppState',
  'screenshot': 'Screenshot',
  'zoom': 'Zoom',
  'open_application': 'OpenApplication',
  'left_click': 'LeftClick',
  'double_click': 'DoubleClick',
  'triple_click': 'TripleClick',
  'right_click': 'RightClick',
  'middle_click': 'MiddleClick',
  'scroll': 'Scroll',
  'left_click_drag': 'Drag',
  'mouse_move': 'MouseMove',
  'type': 'Type',
  'set_value': 'SetValue',
  'select_text': 'SelectText',
  'key': 'Key',
  'hold_key': 'HoldKey',
  'perform_action': 'PerformAction',
  'wait': 'Wait',
  'read_clipboard': 'ReadClipboard',
  'write_clipboard': 'WriteClipboard',
  'stop_computer_control': 'Stop',
};

class CuaSummary {
  final String? tool;
  final String appName, description, title;
  final String? tag, failureText;
  final bool isFailed, generic;
  const CuaSummary(this.tool, this.appName, this.description, this.tag,
      this.title, this.isFailed, this.failureText, this.generic);
}

CuaSummary cuaSummary(ToolCallRow r, String locale) {
  final tool = cuaToolName(r.toolName);
  final input = effectiveInput(r);
  final d = _display(r);
  final failed =
      d != null ? d['status'] == 'failed' : r.status == ToolRowStatus.error;
  final failText = d != null && d['status'] == 'failed'
      ? (d['text'] is String ? d['text'] as String : r.errorMessage)
      : r.errorMessage;
  final result = _resultState(r);
  final generic = cuaT(locale, 'AppName');
  final tApp = _rec(d?['targetApp']);
  final app = _txt(tApp, 'displayName') ??
      _txt(_rec(result?['app']), 'name') ??
      _appName(input, result);
  final appName = app ?? generic;
  final raw = (tool == 'left_click' || tool == 'right_click' || tool == 'type')
      ? _actionTargetName(r, input)
      : null;
  final target = raw != null && RegExp(r'^\d+$').hasMatch(raw)
      ? cuaT(locale, 'ElementTarget', {'index': raw})
      : raw;
  final keyName =
      (tool == 'key' || tool == 'hold_key') ? _actionDetail(tool, input) : null;
  final authored = tool == 'get_app_state' ? _txt(input, 'title') : null;
  int? listCount;
  if (tool == 'list_windows') {
    final t =
        (d?['text'] is String ? d!['text'] as String : r.outputText) ?? '';
    final c = t.split('\n\nStructured content:').first.trim();
    try {
      final p = jsonDecode(c);
      if (p is List) listCount = p.length;
    } catch (_) {}
  }
  final actionId = tool == 'type'
      ? 'Type'
      : tool == 'right_click'
          ? 'RightClick'
          : 'LeftClick';
  final description = authored ??
      (target != null
          ? cuaT(locale, actionId)
          : keyName != null
              ? cuaT(locale, tool == 'hold_key' ? 'HoldKey' : 'PressKeyAction')
              : listCount != null
                  ? cuaT(locale, 'ListWindowsCount', {'count': listCount})
                  : cuaT(locale, _summaryIds[tool ?? ''] ?? 'Default'));
  final tag = authored != null ? null : (target ?? keyName);
  return CuaSummary(tool, appName, description, tag, '$appName $description',
      failed, failText, appName == generic);
}

List<String> _kv(List<List<Object>> rows) => [
      for (final r in rows)
        [r[0], r[1], if (r.length > 2 && r[2] == true) 'c' else ''].join(_sep)
    ];

/// Sections for the expanded body: Action, Result, Failure reason, Suggested action,
/// Screenshot meta, Permissions, Environment, App/Window list, State.
List<List<String>> cuaSections(ToolCallRow r, String locale) {
  final t =
      (String k, [Map<String, Object> v = const {}]) => cuaT(locale, k, v);
  final tool = cuaToolName(r.toolName);
  if (tool == null) return const [];
  final input = effectiveInput(r);
  final result = _resultState(r);
  final d = _display(r);
  final appName = _appName(input, result);
  final outText = (d?['text'] is String && (d!['text'] as String).isNotEmpty)
      ? d['text'] as String
      : r.outputText;
  // error
  Map<String, Object?>? err;
  final o = r.outputText ?? '';
  final mi = o.indexOf('Error executing tool');
  final js = mi >= 0 ? o.indexOf('{', mi) : -1;
  if (js >= 0) {
    try {
      final e = _rec(jsonDecode(o.substring(js)));
      if (_txt(e, 'error') != null) err = e;
    } catch (_) {}
  }
  final actionRows = <List<Object>>[];
  final typed = tool == 'type' ? _txt(input, 'text') : null;
  final openUrl = _txt(_rec(input['app']), 'url');
  final detail = _actionDetail(tool, input);
  final waitDur = tool == 'wait' && input['duration'] is num
      ? input['duration'] as num
      : null;
  final tgt = _parseRec(input['target']);
  // access (request_access)
  final access = tool == 'request_access' ? _access(r, t) : null;
  if (appName == null &&
      err != null &&
      _txt(_rec(err['target_app']), 'name') != null) {
    actionRows.add([t('DetailsApp'), _txt(_rec(err['target_app']), 'name')!]);
  }
  if (access == null && appName != null)
    actionRows.add([t('DetailsApp'), appName]);
  if (access == null && tool != 'list_apps' && tool != 'screenshot') {
    actionRows.add([t('DetailsOperation'), t(_summaryIds[tool] ?? 'Default')]);
  }
  if (detail != null || typed != null || openUrl != null) {
    actionRows.add([t('DetailsValue'), detail ?? typed ?? openUrl ?? '', true]);
  }
  if (waitDur != null)
    actionRows.add([
      t('DetailsDuration'),
      t('Seconds', {'duration': '$waitDur'})
    ]);
  if (tgt != null) {
    if (tgt['type'] == 'element' && tgt['index'] is num) {
      actionRows.add([
        t('DetailsTarget'),
        t('DetailsElementTarget', {'index': '${tgt['index']}'})
      ]);
    } else if (tgt['type'] == 'coordinate' &&
        tgt['x'] is num &&
        tgt['y'] is num) {
      actionRows.add([
        t('DetailsTarget'),
        t('DetailsCoordinateTarget', {'x': '${tgt['x']}', 'y': '${tgt['y']}'})
      ]);
    }
  }
  // state
  final stateRows = <List<Object>>[];
  final stateId = _txt(result, 'state_id');
  if (stateId == null && err != null && _txt(err, 'state_id') != null) {
    stateRows.add([t('DetailsStateId'), _txt(err, 'state_id')!, true]);
  }
  if (stateId != null) stateRows.add([t('DetailsStateId'), stateId, true]);
  final win = _txt(_rec(result?['window']), 'title');
  if (win != null) stateRows.add([t('DetailsWindow'), win]);
  if (result?['focused_element'] is num) {
    stateRows.add([
      t('DetailsFocus'),
      t('DetailsElementTarget', {'index': '${result!['focused_element']}'})
    ]);
  }
  final ch = _rec(result?['changes']);
  if (ch?['added_count'] is num || ch?['removed_count'] is num) {
    stateRows.add([
      t('DetailsChanges'),
      t('DetailsChangeCounts', {
        'added': '${ch?['added_count'] is num ? ch!['added_count'] : 0}',
        'removed': '${ch?['removed_count'] is num ? ch!['removed_count'] : 0}'
      })
    ]);
  }
  // list
  final listRows = <String>[];
  var listKind = '';
  if (tool == 'list_apps' || tool == 'list_windows') {
    List? rows;
    final sc = d?['structuredContent'];
    Object? dec(Object? v) {
      if (v is String) {
        try {
          return dec(jsonDecode(v));
        } catch (_) {
          return null;
        }
      }
      if (v is List) return v;
      if (v is Map) return v['result'] == null ? null : dec(v['result']);
      return null;
    }

    rows = dec(sc) as List?;
    if (rows == null && outText != null) {
      final c = outText.split('\n\nStructured content:').first.trim();
      if (c.startsWith('[')) {
        try {
          rows = jsonDecode(c) as List;
        } catch (_) {}
      }
    }
    rows ??= const [];
    if (tool == 'list_apps') {
      listKind = 'apps';
      final items = [
        for (final e in rows)
          if (_txt(_rec(e), 'name') != null)
            [_txt(_rec(e), 'name')!, _rec(e)!['active'] == true]
      ]..sort((a, b) => (b[1] == true ? 1 : 0) - (a[1] == true ? 1 : 0));
      for (final it in items) {
        listRows.add(
            [it[0], '', it[1] == true ? t('DetailsActive') : ''].join(_sep));
      }
    } else {
      listKind = 'windows';
      for (final e in rows) {
        final m = _rec(e);
        if (m == null) continue;
        final b = m['bounds'] is List ? m['bounds'] as List : const [];
        final flags = [
          if (m['main'] == true) t('DetailsMainWindow'),
          if (m['focused'] == true) t('DetailsFocused')
        ];
        listRows.add([
          _txt(m, 'title') ?? t('DetailsUntitledWindow'),
          flags.join(' · '),
          b.length > 3 && b[2] is num && b[3] is num ? '${b[2]} × ${b[3]}' : ''
        ].join(_sep));
      }
    }
  }
  // success
  final errorCode = _txt(d, 'errorCode') ?? _txt(err, 'error');
  final success = d?['status'] != 'failed' &&
      r.status != ToolRowStatus.error &&
      err == null &&
      (access?.ready ?? true);
  final n = listRows.length;
  final resultText = !success
      ? (access != null
          ? t('DetailsAccessIncomplete')
          : errorCode == 'element_stale'
              ? t('DetailsElementStale')
              : t('DetailsFailed'))
      : access != null
          ? t('DetailsAccessReady')
          : tool == 'type' && typed != null
              ? t('DetailsTyped', {'count': typed.length})
              : tool == 'key'
                  ? t('DetailsKeyPressed')
                  : tool == 'open_application'
                      ? t('DetailsOpened')
                      : tool == 'get_app_state'
                          ? t('DetailsObserved')
                          : tool == 'screenshot'
                              ? t('DetailsScreenshotCaptured')
                              : tool == 'wait' && waitDur != null
                                  ? t('DetailsWaited', {'duration': '$waitDur'})
                                  : tool == 'zoom'
                                      ? t('DetailsZoomed')
                                      : tool == 'list_apps'
                                          ? (n > 0
                                              ? t('DetailsAppsFound',
                                                  {'count': n})
                                              : t('DetailsNoApps'))
                                          : tool == 'list_windows'
                                              ? (n > 0
                                                  ? t('DetailsWindowsFound',
                                                      {'count': n})
                                                  : t('DetailsNoWindows'))
                                              : t('DetailsCompleted');
  final sections = <List<String>>[];
  if (actionRows.isNotEmpty)
    sections.add([t('DetailsAction'), _kv(actionRows).join('\n'), 'kv']);
  sections.add([
    t('DetailsResult'),
    '${success ? 'ok' : 'fail'}$_sep$resultText',
    'result'
  ]);
  if (errorCode == 'element_stale') {
    sections.add(
        [t('DetailsFailureReason'), t('DetailsElementStaleReason'), 'plain']);
    sections.add(
        [t('DetailsSuggestedAction'), t('DetailsElementStaleAction'), 'plain']);
  } else if (!success) {
    final reason = d?['status'] == 'failed'
        ? (_txt(d, 'text') ?? _txt(d, 'errorCode'))
        : null;
    if (reason != null)
      sections.add([t('DetailsFailureReason'), reason, 'plain']);
    final sug = _txt(d, 'suggestedAction');
    if (sug != null) sections.add([t('DetailsSuggestedAction'), sug, 'plain']);
  }
  if (success && (tool == 'screenshot' || tool == 'zoom')) {
    final text = '${r.outputText ?? ''}\n${outText ?? ''}';
    final dim = RegExp(
            r'(?:(?:Full-screen\s+)?screenshot|Zoom image)\s+(\d+)x(\d+)px',
            caseSensitive: false)
        .firstMatch(text);
    final mime =
        RegExp(r'\[Attached\s+(image/[a-z0-9.+-]+):', caseSensitive: false)
            .firstMatch(text)
            ?.group(1);
    final region =
        input['region'] is List && (input['region'] as List).length == 4
            ? (input['region'] as List).join(', ')
            : null;
    final full =
        RegExp(r'Full-screen screenshot\s+\d+x\d+px', caseSensitive: false)
            .hasMatch(text);
    final rows = <List<Object>>[
      if (full) [t('DetailsScope'), t('DetailsFullScreen')],
      if (region != null) [t('DetailsRegion'), region, true],
      if (dim != null)
        [t('DetailsDimensions'), '${dim.group(1)} × ${dim.group(2)}'],
      if (mime != null) [t('DetailsFormat'), mime],
      if (RegExp('Region clamped', caseSensitive: false).hasMatch(text))
        [t('DetailsBounds'), t('DetailsClamped')],
    ];
    final img =
        _findBase64(r.outputText) ?? _findBase64(jsonEncode(d ?? const {}));
    sections.add([
      tool == 'zoom' ? t('DetailsZoomPreview') : t('DetailsScreenshot'),
      img ??
          t(tool == 'zoom'
              ? 'DetailsZoomUnavailable'
              : 'DetailsScreenshotUnavailable'),
      img == null ? 'plain' : 'image'
    ]);
    if (rows.isNotEmpty) sections.add(['', _kv(rows).join('\n'), 'kv']);
  }
  if (access != null) {
    sections
        .add([t('DetailsPermissions'), access.permissions.join('\n'), 'kv']);
    if (access.env.isNotEmpty)
      sections.add([t('DetailsEnvironment'), access.env.join('\n'), 'kv']);
  }
  if (listRows.isNotEmpty) {
    sections.add([
      t(listKind == 'apps' ? 'DetailsAppList' : 'DetailsWindowList'),
      listRows.join('\n'),
      'list'
    ]);
  }
  if (stateRows.isNotEmpty)
    sections.add([t('DetailsState'), _kv(stateRows).join('\n'), 'kv']);
  return sections;
}

String? _findBase64(String? s) {
  if (s == null) return null;
  final m = RegExp(r'data:image/[a-z0-9.+-]+;base64,([A-Za-z0-9+/=]+)',
          caseSensitive: false)
      .firstMatch(s);
  return m?.group(1);
}

class _Access {
  final bool ready;
  final List<String> permissions, env;
  _Access(this.ready, this.permissions, this.env);
}

_Access _access(
    ToolCallRow r, String Function(String, [Map<String, Object>]) t) {
  var res = <String, Object?>{};
  final o = (r.outputText ?? '').split('\n\nStructured content:').first.trim();
  if (o.startsWith('{')) {
    try {
      res = _rec(jsonDecode(o)) ?? {};
    } catch (_) {}
  }
  final pr = _rec(res['permission_request']);
  bool? st(Object? v, Object? fb) {
    bool? s2(String? s) => (s == 'granted' || s == 'not_required')
        ? true
        : (s == 'denied' || s == 'not_granted' || s == 'blocked')
            ? false
            : null;
    if (v == true || v == 'granted') return true;
    if (v == false || v == 'denied') return false;
    return s2(_txt(_rec(v), 'status_after')) ??
        s2(_txt(_rec(fb), 'status_after'));
  }

  final acc = st(res['accessibility'], pr?['accessibility']);
  final scr = st(res['screen_recording'], pr?['screen_recording']);
  final guide = _rec(pr?['permission_guide']) ?? _rec(res['permission_guide']);
  final ready = guide?['all_required_granted'] is bool
      ? guide!['all_required_granted'] as bool
      : acc == true && scr == true;
  String sv(bool? b) => t(b == true
      ? 'DetailsGranted'
      : b == false
          ? 'DetailsDenied'
          : 'DetailsUnknown');
  String row(String l, String v, bool? ok) =>
      [l, v, '', ok == null ? '' : (ok ? '+' : '-')].join(_sep);
  final env = <String>[];
  final platform = _txt(res, 'platform');
  if (platform != null)
    env.add(row(
        t('DetailsPlatform'), platform == 'macos' ? 'macOS' : platform, null));
  final backend = _txt(res, 'backend');
  if (backend != null) env.add(row(t('DetailsBackend'), backend, null));
  final helper = _txt(_rec(res['authorization_subject']), 'display_name');
  if (helper != null) env.add(row(t('DetailsPermissionOwner'), helper, null));
  return _Access(
      ready,
      [
        row(t('DetailsAccessibility'), sv(acc), acc),
        row(t('DetailsScreenRecording'), sv(scr), scr),
      ],
      env);
}

/// Spec for a single CUA row (cua.tsx CuaToolCallBlock).
ToolCardSpec buildCuaCard(ToolCallRow r, ToolContext c) {
  final loc = c.l10n.locale;
  final s = cuaSummary(r, loc);
  final active = r.status == ToolRowStatus.running ||
      r.status == ToolRowStatus.inputStreaming ||
      r.status == ToolRowStatus.pendingApproval;
  final secs = s.tool == null ? const <List<String>>[] : cuaSections(r, loc);
  return ToolCardSpec(
    icon: s.generic ? Icons.mouse_outlined : Icons.apps,
    kindLabel: s.appName,
    primaryText: s.description,
    primaryTag: s.tag,
    status: active
        ? CardStatus.running
        : s.isFailed
            ? CardStatus.failed
            : CardStatus.done,
    statusLabel: s.isFailed ? cuaT(loc, 'StatusFailed') : '',
    errorText: s.isFailed ? s.failureText : null,
    showFailureStatus: s.isFailed,
    bodyKind: BodyKind.sections,
    bodyData: secs,
    canToggle: !active && secs.isNotEmpty,
    isRunning: r.status == ToolRowStatus.running,
    forceLtr: false,
  );
}
