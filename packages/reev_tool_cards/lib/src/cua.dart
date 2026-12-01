import 'dart:convert';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'model.dart';
import 'theme.dart';

// ---- strings ----

class CuaStrings {
  final String locale;
  const CuaStrings(this.locale);
  static const _en = {
    'appName': 'Computer Use',
    'requestAccess': 'Check Computer Use access',
    'listApps': 'List running apps',
    'getAppState': 'Read app interface',
    'listWindows': 'List app windows',
    'listWindowsCount': '{count} windows',
    'screenshot': 'Capture full screen',
    'zoom': 'Zoom screen region',
    'openApplication': 'Open application',
    'leftClick': 'Click',
    'doubleClick': 'Double-click',
    'tripleClick': 'Triple-click',
    'rightClick': 'Right-click',
    'middleClick': 'Middle-click',
    'scroll': 'Scroll',
    'drag': 'Drag',
    'mouseMove': 'Move pointer',
    'type': 'Type text',
    'setValue': 'Fill value',
    'selectText': 'Select text',
    'key': 'Press key',
    'holdKey': 'Hold key',
    'pressKeyAction': 'Press',
    'performAction': 'Perform interface action',
    'wait': 'Wait for interface',
    'seconds': '{duration} seconds',
    'readClipboard': 'Read clipboard',
    'writeClipboard': 'Write clipboard',
    'stop': 'Stop computer control',
    'default': 'Use Computer Use',
    'elementTarget': 'Element #{index}',
    'd.action': 'Action',
    'd.result': 'Result',
    'd.state': 'Returned interface state',
    'd.app': 'App',
    'd.operation': 'Operation',
    'd.value': 'Value',
    'd.target': 'Target',
    'd.window': 'Window',
    'd.focus': 'Focus',
    'd.stateId': 'State ID',
    'd.changes': 'Interface changes',
    'd.elementTarget': 'Interface element #{index}',
    'd.coordinateTarget': 'Coordinate {x}, {y}',
    'd.changeCounts': '{added} added, {removed} removed',
    'd.completed': 'Action completed',
    'd.failed': 'Action failed',
    'd.typed': 'Typed {count} characters',
    'd.keyPressed': 'Shortcut sent',
    'd.opened': 'Target opened',
    'd.observed': 'App interface read',
    'd.appsFound': 'Found {count} running apps',
    'd.noApps': 'No running apps found',
    'd.windowsFound': 'Found {count} windows',
    'd.noWindows': 'No windows found',
    'd.appList': 'App list',
    'd.windowList': 'Window list',
    'd.active': 'Active',
    'd.mainWindow': 'Main window',
    'd.focused': 'Focused',
    'd.untitledWindow': 'Untitled window',
    'd.accessReady': 'Computer Use is ready',
    'd.accessIncomplete': 'Computer Use permissions are incomplete',
    'd.permissions': 'Permission status',
    'd.environment': 'Environment',
    'd.accessibility': 'Accessibility',
    'd.screenRecording': 'Screen Recording',
    'd.granted': 'Granted',
    'd.denied': 'Not granted',
    'd.unknown': 'Unknown',
    'd.platform': 'Platform',
    'd.backend': 'Connection',
    'd.permissionOwner': 'Permission owner',
    'd.elementStale': 'Element is stale',
    'd.failureReason': 'Failure reason',
    'd.elementStaleReason':
        'The interface changed and the original element is no longer available.',
    'd.suggestedAction': 'Suggested action',
    'd.elementStaleAction':
        'Read the app interface again, then select the target from the new state.',
    'd.duration': 'Wait duration',
    'd.waited': 'Waited {duration} seconds',
    'd.screenshotCaptured': 'Screen captured',
    'd.screenshot': 'Screenshot',
    'd.screenshotUnavailable': 'Screenshot data unavailable',
    'd.scope': 'Scope',
    'd.fullScreen': 'Full screen',
    'd.dimensions': 'Dimensions',
    'd.format': 'Format',
    'd.zoomed': 'Screen region zoomed',
    'd.zoomPreview': 'Zoom preview',
    'd.zoomUnavailable': 'Zoom image data unavailable',
    'd.region': 'Source region',
    'd.bounds': 'Bounds handling',
    'd.clamped': 'Clamped to screen bounds',
    'group.completedLabel': 'Computer Use',
    'group.event.one': '{count} event',
    'group.event.other': '{count} events',
    'group.message.one': '{count} message',
    'group.message.other': '{count} messages',
  };
  static const _ar = {
    'appName': 'التحكم بالحاسوب',
    'requestAccess': 'فحص صلاحيات التحكم بالحاسوب',
    'listApps': 'سرد التطبيقات العاملة',
    'getAppState': 'قراءة واجهة التطبيق',
    'listWindows': 'سرد نوافذ التطبيق',
    'listWindowsCount': '{count} نوافذ',
    'screenshot': 'التقاط الشاشة كاملة',
    'zoom': 'تكبير منطقة من الشاشة',
    'openApplication': 'فتح تطبيق',
    'leftClick': 'نقرة',
    'doubleClick': 'نقرة مزدوجة',
    'tripleClick': 'نقرة ثلاثية',
    'rightClick': 'نقرة يمين',
    'middleClick': 'نقرة وسطى',
    'scroll': 'تمرير',
    'drag': 'سحب',
    'mouseMove': 'تحريك المؤشر',
    'type': 'كتابة نص',
    'setValue': 'تعبئة قيمة',
    'selectText': 'تحديد نص',
    'key': 'ضغط مفتاح',
    'holdKey': 'تثبيت مفتاح',
    'pressKeyAction': 'ضغط',
    'performAction': 'تنفيذ إجراء في الواجهة',
    'wait': 'انتظار الواجهة',
    'seconds': '{duration} ثوانٍ',
    'readClipboard': 'قراءة الحافظة',
    'writeClipboard': 'كتابة الحافظة',
    'stop': 'إيقاف التحكم بالحاسوب',
    'default': 'استخدام التحكم بالحاسوب',
    'elementTarget': 'العنصر رقم {index}',
    'd.action': 'الإجراء',
    'd.result': 'النتيجة',
    'd.state': 'حالة الواجهة المُرجعة',
    'd.app': 'التطبيق',
    'd.operation': 'العملية',
    'd.value': 'القيمة',
    'd.target': 'الهدف',
    'd.window': 'النافذة',
    'd.focus': 'التركيز',
    'd.stateId': 'معرّف الحالة',
    'd.changes': 'تغييرات الواجهة',
    'd.elementTarget': 'عنصر الواجهة رقم {index}',
    'd.coordinateTarget': 'الإحداثيان {x}، {y}',
    'd.changeCounts': 'أُضيف {added}، حُذف {removed}',
    'd.completed': 'اكتمل الإجراء',
    'd.failed': 'فشل الإجراء',
    'd.typed': 'كُتب {count} حرفًا',
    'd.keyPressed': 'أُرسل الاختصار',
    'd.opened': 'فُتح الهدف',
    'd.observed': 'قُرئت واجهة التطبيق',
    'd.appsFound': 'وُجد {count} تطبيقات عاملة',
    'd.noApps': 'لم يُعثر على تطبيقات عاملة',
    'd.windowsFound': 'وُجد {count} نوافذ',
    'd.noWindows': 'لم يُعثر على نوافذ',
    'd.appList': 'قائمة التطبيقات',
    'd.windowList': 'قائمة النوافذ',
    'd.active': 'نشط',
    'd.mainWindow': 'النافذة الرئيسية',
    'd.focused': 'مركّزة',
    'd.untitledWindow': 'نافذة بلا عنوان',
    'd.accessReady': 'التحكم بالحاسوب جاهز',
    'd.accessIncomplete': 'صلاحيات التحكم بالحاسوب غير مكتملة',
    'd.permissions': 'حالة الصلاحيات',
    'd.environment': 'البيئة',
    'd.accessibility': 'إمكانية الوصول',
    'd.screenRecording': 'تسجيل الشاشة',
    'd.granted': 'ممنوحة',
    'd.denied': 'غير ممنوحة',
    'd.unknown': 'غير معروف',
    'd.platform': 'المنصة',
    'd.backend': 'الاتصال',
    'd.permissionOwner': 'مالك الصلاحية',
    'd.elementStale': 'العنصر لم يعد صالحًا',
    'd.failureReason': 'سبب الفشل',
    'd.elementStaleReason': 'تغيّرت الواجهة ولم يعد العنصر الأصلي متاحًا.',
    'd.suggestedAction': 'الإجراء المقترح',
    'd.elementStaleAction': 'اقرأ واجهة التطبيق من جديد ثم اختر الهدف من الحالة الجديدة.',
    'd.duration': 'مدة الانتظار',
    'd.waited': 'انتظر {duration} ثوانٍ',
    'd.screenshotCaptured': 'التُقطت الشاشة',
    'd.screenshot': 'لقطة الشاشة',
    'd.screenshotUnavailable': 'بيانات اللقطة غير متاحة',
    'd.scope': 'النطاق',
    'd.fullScreen': 'الشاشة كاملة',
    'd.dimensions': 'الأبعاد',
    'd.format': 'الصيغة',
    'd.zoomed': 'كُبّرت منطقة الشاشة',
    'd.zoomPreview': 'معاينة التكبير',
    'd.zoomUnavailable': 'بيانات صورة التكبير غير متاحة',
    'd.region': 'المنطقة المصدر',
    'd.bounds': 'معالجة الحدود',
    'd.clamped': 'قُيّدت بحدود الشاشة',
    'group.completedLabel': 'التحكم بالحاسوب',
    'group.event.one': 'حدث واحد',
    'group.event.other': '{count} أحداث',
    'group.message.one': 'رسالة واحدة',
    'group.message.other': '{count} رسائل',
  };
  String t(String id, [Map<String, Object?> v = const {}]) {
    var s = (locale == 'ar' ? _ar : _en)[id] ?? _en[id] ?? id;
    v.forEach((k, x) => s = s.replaceAll('{$k}', '$x'));
    return s;
  }
}

/// Action verb per tool name (CUA_TOOL_SUMMARY_IDS).
const _summaryIds = {
  'request_access': 'requestAccess',
  'list_apps': 'listApps',
  'list_windows': 'listWindows',
  'get_app_state': 'getAppState',
  'screenshot': 'screenshot',
  'zoom': 'zoom',
  'open_application': 'openApplication',
  'left_click': 'leftClick',
  'double_click': 'doubleClick',
  'triple_click': 'tripleClick',
  'right_click': 'rightClick',
  'middle_click': 'middleClick',
  'scroll': 'scroll',
  'left_click_drag': 'drag',
  'mouse_move': 'mouseMove',
  'type': 'type',
  'set_value': 'setValue',
  'select_text': 'selectText',
  'key': 'key',
  'hold_key': 'holdKey',
  'perform_action': 'performAction',
  'wait': 'wait',
  'read_clipboard': 'readClipboard',
  'write_clipboard': 'writeClipboard',
  'stop_computer_control': 'stop',
};

// ---- small readers (asRecord/readText conventions from cua.tsx) ----

Map<String, Object?>? _rec(Object? v) =>
    v is Map ? v.cast<String, Object?>() : null;

String? _txt(Object? v) {
  if (v is! String) return null;
  final t = v.trim();
  return t.isEmpty ? null : t;
}

/// mcp__computer_use__left_click / mcp__plugin_zcode_cua_computer_use__type →
/// the trailing action; null when this is not a CUA tool name.
String? readCuaToolName(String? value) {
  final normalized = value?.trim().toLowerCase().replaceAll('-', '_') ?? '';
  if (!normalized.contains('computer_use')) return null;
  final sep = normalized.lastIndexOf('__');
  final short = sep >= 0 ? normalized.substring(sep + 2) : normalized;
  return RegExp(r'^[a-z0-9_]+$').hasMatch(short) ? short : null;
}

Map<String, Object?>? _parseRec(Object? v) {
  final direct = _rec(v);
  if (direct != null) return direct;
  if (v is! String) return null;
  try {
    return _rec(jsonDecode(v));
  } catch (_) {
    return null;
  }
}

/// parseCuaResultState: handles the "Structured content:" marker and the MCP
/// {result: "...json..."} wrapper.
Map<String, Object?>? _parseCuaResultState(Object? value) {
  if (value is! String) return null;
  const marker = 'Structured content:';
  final structuredStart = value.lastIndexOf(marker);
  final jsonStart = value.lastIndexOf('\n\n{');
  final candidates = structuredStart >= 0
      ? [
          value.substring(structuredStart + marker.length).trim(),
          value.substring(0, structuredStart).trim(),
        ]
      : jsonStart >= 0
          ? [value.substring(jsonStart + 2).trim(), value.trim()]
          : [value.trim()];
  for (final candidate in candidates) {
    if (candidate.isEmpty) continue;
    try {
      final parsed = _rec(jsonDecode(candidate));
      if (parsed == null) continue;
      final wrapped = parsed['result'];
      if (wrapped is String) {
        try {
          return _rec(jsonDecode(wrapped)) ?? parsed;
        } catch (_) {
          return parsed;
        }
      }
      return parsed;
    } catch (_) {
      // get_app_state text state: `app: <bundle> pid=123 "Name"`
      final m = RegExp(r'^app:\s+([A-Za-z0-9.-]+)\s+pid=\d+\s+"([^"\r\n]+)"\s*$',
              multiLine: true)
          .firstMatch(candidate);
      if (m != null) {
        return {
          'app': {'bundle_id': m.group(1), 'name': m.group(2)}
        };
      }
    }
  }
  return null;
}

class _CuaError {
  final String code;
  final String? stateId, targetAppName, targetBundleId;
  final int? elementIndex;
  const _CuaError(this.code,
      {this.stateId, this.targetAppName, this.targetBundleId, this.elementIndex});
}

_CuaError? _readCuaError(String output) {
  const marker = 'Error executing tool';
  final mi = output.indexOf(marker);
  final js = mi >= 0 ? output.indexOf('{', mi) : -1;
  if (js < 0) return null;
  try {
    final e = _rec(jsonDecode(output.substring(js)));
    final code = _txt(e?['error']);
    if (code == null) return null;
    final app = _rec(e?['target_app']);
    return _CuaError(code,
        stateId: _txt(e?['state_id']),
        elementIndex: (e?['index'] as num?)?.toInt(),
        targetAppName: _txt(app?['name']),
        targetBundleId: _txt(app?['bundle_id']));
  } catch (_) {
    return null;
  }
}

const _macKeySymbols = {
  'cmd': '⌘', 'command': '⌘', 'meta': '⌘',
  'shift': '⇧', 'alt': '⌥', 'option': '⌥',
  'ctrl': '⌃', 'control': '⌃',
};

String _formatShortcut(String value) {
  final parts =
      value.split('+').map((p) => p.trim()).where((p) => p.isNotEmpty).toList();
  if (parts.isEmpty) return value;
  return parts
      .map((p) => _macKeySymbols[p.toLowerCase()] ?? p.toUpperCase())
      .join('');
}

String? _readCuaActionDetail(String toolName, Map<String, Object?> input) {
  if (toolName == 'open_application') {
    final url = _txt(_rec(input['app'])?['url']);
    if (url == null) return null;
    try {
      final segs = Uri.parse(url).pathSegments.where((s) => s.isNotEmpty);
      final leaf = segs.isEmpty ? '' : Uri.decodeComponent(segs.last);
      return leaf.trim().isEmpty ? null : leaf.trim();
    } catch (_) {
      return null;
    }
  }
  if (toolName == 'key' || toolName == 'hold_key') {
    final shortcut = _txt(input['key']) ?? _txt(input['text']);
    return shortcut == null ? null : _formatShortcut(shortcut);
  }
  return null;
}

String _stripElementRole(String v) =>
    v.replaceFirst(RegExp(r'^\S+\s+'), '').trim();

String? _readElementName(String elementLine) {
  final content =
      elementLine.replaceAll(RegExp(r'\s+\([^)]*\)\s*$'), '').trim();
  final sep = content.lastIndexOf(' = ');
  if (sep < 0) return _stripElementRole(content).isEmpty ? null : _stripElementRole(content);
  final left = content.substring(0, sep).trim();
  final right = content.substring(sep + 3).trim();
  if (RegExp(r'^textarea\s+', caseSensitive: false).hasMatch(left)) {
    return _stripElementRole(left).isEmpty ? null : _stripElementRole(left);
  }
  return RegExp(r'^(?:-?\d+(?:\.\d+)?|true|false|null)$', caseSensitive: false)
          .hasMatch(right)
      ? (_stripElementRole(left).isEmpty ? null : _stripElementRole(left))
      : (right.isEmpty ? null : right);
}

/// readCuaActionTargetName: resolve the readable name of the tapped element
/// from the returned interface listing.
String? readCuaActionTargetName(Map<String, Object?> input, String? output) {
  final target = _parseRec(input['target']);
  final index = target?['index'];
  if (target?['type'] != 'element' || index is! num || index != index.roundToDouble()) {
    return null;
  }
  if (output == null) return null;
  final lines = output.split(RegExp(r'\r?\n'));
  final pattern = RegExp('^\\s*\\[${index.toInt()}\\]\\s+(.+)\$');
  final lineIndex = lines.indexWhere((l) => pattern.hasMatch(l));
  if (lineIndex < 0) return null;
  final elementLine = pattern.firstMatch(lines[lineIndex])?.group(1);
  if (elementLine == null) return null;
  final direct = _readElementName(elementLine);
  if (direct != '${index.toInt()}') return direct;
  final childNames = <String>[];
  final anyPattern = RegExp(r'^\s*\[\d+\]\s+(.+)$');
  for (final line in lines.sublist(lineIndex + 1)) {
    final child = anyPattern.firstMatch(line)?.group(1);
    if (child == null ||
        !RegExp(r'^text\s+', caseSensitive: false).hasMatch(child)) {
      break;
    }
    final name = _readElementName(child);
    if (name == null) break;
    childNames.add(name);
  }
  return childNames.isNotEmpty ? childNames.join('') : direct;
}

// ---- display accessor ----

Map<String, Object?>? _cuaDisplay(ToolCallRow r) {
  final d = r.display;
  if (d is OtherDisplay && d.kind == 'cua') return d.raw;
  return null;
}

// ============================================================
// Summary (buildCuaSummaryPresentation)
// ============================================================

class CuaSummary {
  final String? toolName;
  final String appName;
  final bool genericApp;
  final String description;
  final String? tag; // element name or shortcut chip
  final bool isFailed;
  final String? failureText;
  const CuaSummary({
    required this.toolName,
    required this.appName,
    required this.genericApp,
    required this.description,
    this.tag,
    required this.isFailed,
    this.failureText,
  });
}

CuaSummary buildCuaSummary(ToolCallRow r, CuaStrings l) {
  final toolName = readCuaToolName(r.toolName);
  final display = _cuaDisplay(r);
  final isFailed = display != null
      ? display['status'] == 'failed'
      : r.status == ToolRowStatus.error;
  final failureText = display?['status'] == 'failed'
      ? (_txt(display?['text']) ?? r.errorMessage)
      : r.errorMessage;
  final result = _readCuaResultState(r, display);
  final resultApp = _rec(result?['app']) ?? _rec(result?['owner']) ?? result;
  final genericName = l.t('appName');
  final appName = _txt(_rec(display?['targetApp'])?['displayName']) ??
      _txt(resultApp?['name']) ??
      _txt(resultApp?['display_name']) ??
      _txt(_parseRec(r.inputMap['app'])?['name']) ??
      genericName;

  final output = _txt(display?['text']) ?? r.outputText;
  String? actionTarget;
  if (toolName == 'left_click' || toolName == 'right_click' || toolName == 'type') {
    final raw = readCuaActionTargetName(r.inputMap, output);
    if (raw != null) {
      actionTarget = RegExp(r'^\d+$').hasMatch(raw)
          ? l.t('elementTarget', {'index': raw})
          : raw;
    }
  }
  final keyName = toolName == 'key' || toolName == 'hold_key'
      ? _readCuaActionDetail(toolName!, r.inputMap)
      : null;
  final authored =
      toolName == 'get_app_state' ? _txt(r.inputMap['title']) : null;
  final listCount = toolName == 'list_windows' ? _readListCount(r, display) : null;
  final actionId = toolName == 'type'
      ? 'type'
      : toolName == 'right_click'
          ? 'rightClick'
          : 'leftClick';
  final description = authored ??
      (actionTarget != null
          ? l.t(actionId)
          : keyName != null
              ? l.t(toolName == 'hold_key' ? 'holdKey' : 'pressKeyAction')
              : listCount != null
                  ? l.t('listWindowsCount', {'count': listCount})
                  : l.t(_summaryIds[toolName] ?? 'default'));
  return CuaSummary(
    toolName: toolName,
    appName: appName,
    genericApp: appName == genericName,
    description: description,
    tag: authored != null ? null : (actionTarget ?? keyName),
    isFailed: isFailed,
    failureText: failureText,
  );
}

int? _readListCount(ToolCallRow r, Map<String, Object?>? display) {
  int? parseLen(Object? v) {
    if (v is! String) return null;
    final marker = v.lastIndexOf('\n\nStructured content:');
    final candidate = (marker >= 0 ? v.substring(0, marker) : v).trim();
    if (candidate.isEmpty) return null;
    try {
      final p = jsonDecode(candidate);
      return p is List ? p.length : null;
    } catch (_) {
      return null;
    }
  }

  return parseLen(display?['text']) ?? parseLen(r.outputText);
}

Map<String, Object?>? _readCuaResultState(
    ToolCallRow r, Map<String, Object?>? display) {
  final structured = display?['structuredContent'];
  if (structured != null) {
    final parsed = _parseCuaResultState(
        structured is String ? structured : jsonEncode(structured));
    if (parsed != null) return parsed;
  }
  return _parseCuaResultState(r.outputText);
}

// ============================================================
// Details model (buildCuaDetailsModel)
// ============================================================

class CuaDetailRow {
  final String label, value;
  final bool mono;
  final bool? status;
  const CuaDetailRow(this.label, this.value, {this.mono = false, this.status});
}

class CuaScreenshotView {
  final String? dataUrl;
  final int? width, height;
  final String? mimeType, region;
  final bool fullScreen, zoom, clamped;
  const CuaScreenshotView({
    this.dataUrl,
    this.width,
    this.height,
    this.mimeType,
    this.region,
    this.fullScreen = false,
    this.zoom = false,
    this.clamped = false,
  });
}

class CuaDetailsView {
  final List<CuaDetailRow> actionRows, stateRows, permissionRows, environmentRows;
  final String resultText;
  final bool success;
  final String? failureReason, suggestedAction;
  final CuaScreenshotView? screenshot;
  final List<CuaAppItem>? apps;
  final List<CuaWindowItem>? windows;
  const CuaDetailsView({
    this.actionRows = const [],
    this.stateRows = const [],
    this.permissionRows = const [],
    this.environmentRows = const [],
    required this.resultText,
    required this.success,
    this.failureReason,
    this.suggestedAction,
    this.screenshot,
    this.apps,
    this.windows,
  });
}

class CuaAppItem {
  final String name;
  final String? bundleId;
  final bool active;
  const CuaAppItem(this.name, {this.bundleId, this.active = false});
}

class CuaWindowItem {
  final String? title;
  final int? width, height;
  final bool main, focused;
  const CuaWindowItem(
      {this.title, this.width, this.height, this.main = false, this.focused = false});
}

List<Object?>? _parseCuaResultList(Object? value) {
  if (value is List) return value;
  if (value is! String) return null;
  final candidate = value.split('\n\nStructured content:').first.trim();
  if (!candidate.startsWith('[')) return null;
  try {
    final p = jsonDecode(candidate);
    return p is List ? p : null;
  } catch (_) {
    return null;
  }
}

List<Object?>? _parseStructuredList(Object? value) {
  if (value is List) return value;
  if (value is String) {
    try {
      return _parseStructuredList(jsonDecode(value));
    } catch (_) {
      return null;
    }
  }
  final result = _rec(value)?['result'];
  return result == null ? null : _parseStructuredList(result);
}

String? _findImageDataUrl(Object? v, [int depth = 0]) {
  if (depth > 5 || v == null) return null;
  if (v is String) {
    return RegExp(r'^data:image/[a-z0-9.+-]+;base64,', caseSensitive: false)
            .hasMatch(v)
        ? v
        : null;
  }
  if (v is List) {
    for (final item in v) {
      final found = _findImageDataUrl(item, depth + 1);
      if (found != null) return found;
    }
    return null;
  }
  final rec = _rec(v);
  if (rec == null) return null;
  final mime = _txt(rec['mimeType']) ?? _txt(rec['mime_type']);
  final data = _txt(rec['data']);
  if (mime != null &&
      mime.startsWith('image/') &&
      data != null &&
      !data.startsWith('data:')) {
    return 'data:$mime;base64,$data';
  }
  for (final child in rec.values) {
    final found = _findImageDataUrl(child, depth + 1);
    if (found != null) return found;
  }
  return null;
}

CuaScreenshotView? _buildScreenshot(ToolCallRow r, Map<String, Object?>? display) {
  final out = r.outputText ?? '';
  final dims = RegExp(
          r'(?:(?:Full-screen\s+)?screenshot|Zoom image)\s+(\d+)x(\d+)px',
          caseSensitive: false)
      .firstMatch(out);
  final attached = RegExp(r'\[Attached\s+(image/[a-z0-9.+-]+):', caseSensitive: false)
      .firstMatch(out)
      ?.group(1);
  String? dataUrl;
  final structured = display?['structuredContent'];
  final structuredParsed = structured is String ? _parseRec(structured) : _rec(structured);
  final inner = _txt(structuredParsed?['result']);
  final sources = <Object?>[
    display,
    structuredParsed,
    if (inner != null) _parseRec(inner),
    _parseRec(r.outputText),
  ];
  for (final source in sources) {
    dataUrl = _findImageDataUrl(source);
    if (dataUrl != null) break;
  }
  final dataMime =
      RegExp(r'^data:(image/[a-z0-9.+-]+);base64,', caseSensitive: false)
          .firstMatch(dataUrl ?? '')
          ?.group(1);
  final region = r.inputMap['region'];
  final regionText = region is List &&
          region.length == 4 &&
          region.every((v) => v is num)
      ? region.join(', ')
      : null;
  final zoom = RegExp(r'Zoom image', caseSensitive: false).hasMatch(out);
  return CuaScreenshotView(
    dataUrl: dataUrl,
    width: dims == null ? null : int.tryParse(dims.group(1)!),
    height: dims == null ? null : int.tryParse(dims.group(2)!),
    mimeType: dataMime ?? attached,
    region: regionText,
    fullScreen:
        RegExp(r'Full-screen screenshot\s+\d+x\d+px', caseSensitive: false)
            .hasMatch(out),
    zoom: zoom,
    clamped: RegExp(r'Region clamped', caseSensitive: false).hasMatch(out),
  );
}

class _CuaAccess {
  final bool ready;
  final List<CuaDetailRow> permissionRows, environmentRows;
  const _CuaAccess(this.ready, this.permissionRows, this.environmentRows);
}

_CuaAccess _buildAccess(ToolCallRow r, CuaStrings l) {
  Map<String, Object?>? primary(Object? v) {
    if (v is Map) return _rec(v);
    if (v is! String) return null;
    final candidate = v.split('\n\nStructured content:').first.trim();
    if (!candidate.startsWith('{')) return null;
    try {
      return _rec(jsonDecode(candidate));
    } catch (_) {
      return null;
    }
  }

  final result = primary(r.outputText) ?? const <String, Object?>{};
  final request = _rec(result['permission_request']);
  bool? statusOf(Object? v, Object? fallback) {
    bool? after(Object? s) {
      final t = _txt(_rec(s)?['status_after']);
      if (t == 'granted' || t == 'not_required') return true;
      if (t == 'denied' || t == 'not_granted' || t == 'blocked') return false;
      return null;
    }

    if (v == true || v == 'granted') return true;
    if (v == false || v == 'denied') return false;
    return after(v) ?? after(fallback);
  }

  final accessibility =
      statusOf(result['accessibility'], request?['accessibility']);
  final screenRecording =
      statusOf(result['screen_recording'], request?['screen_recording']);
  final guide = _rec(request?['permission_guide']) ?? _rec(result['permission_guide']);
  final ready = guide?['all_required_granted'] is bool
      ? guide!['all_required_granted'] as bool
      : accessibility == true && screenRecording == true;
  String word(bool? s) => l.t(s == true
      ? 'd.granted'
      : s == false
          ? 'd.denied'
          : 'd.unknown');
  final permissionRows = [
    CuaDetailRow(l.t('d.accessibility'), word(accessibility), status: accessibility),
    CuaDetailRow(l.t('d.screenRecording'), word(screenRecording), status: screenRecording),
  ];
  final environmentRows = <CuaDetailRow>[];
  final platform = _txt(result['platform']);
  if (platform != null) {
    environmentRows.add(CuaDetailRow(
        l.t('d.platform'), platform == 'macos' ? 'macOS' : platform));
  }
  final backend = _txt(result['backend']);
  if (backend != null) environmentRows.add(CuaDetailRow(l.t('d.backend'), backend));
  final helper = _txt(_rec(result['authorization_subject'])?['display_name']);
  if (helper != null) {
    environmentRows.add(CuaDetailRow(l.t('d.permissionOwner'), helper));
  }
  return _CuaAccess(ready, permissionRows, environmentRows);
}

CuaDetailsView buildCuaDetails(ToolCallRow r, CuaStrings l, CuaSummary summary) {
  final toolName = summary.toolName!;
  final input = r.inputMap;
  final display = _cuaDisplay(r);
  final result = _readCuaResultState(r, display);
  final resultApp = _rec(result?['app']) ?? _rec(result?['owner']) ?? result;
  final error = _readCuaError(r.outputText ?? '');
  final access = toolName == 'request_access' ? _buildAccess(r, l) : null;
  // readCuaAppName: result name/display_name, input app name, then the
  // bundle id (com.apple.finder renders as the macOS name "Finder").
  final inputApp = _parseRec(input['app']) ?? _parseRec(input['app_ref']);
  final detailsAppName = _txt(resultApp?['name']) ??
      _txt(resultApp?['display_name']) ??
      _txt(inputApp?['name']) ??
      (() {
        final b =
            _txt(resultApp?['bundle_id']) ?? _txt(inputApp?['bundle_id']);
        return b == 'com.apple.finder' ? 'Finder' : b;
      })();
  final typedText = toolName == 'type' ? _txt(input['text']) : null;
  final openUrl = _txt(_rec(input['app'])?['url']);
  final waitDuration = toolName == 'wait'
      ? (input['duration'] as num?)?.toInt() ?? (input['duration'] as num?)?.toDouble()
      : null;

  final actionRows = <CuaDetailRow>[];
  if (access == null && detailsAppName == null && error?.targetAppName != null) {
    actionRows.add(CuaDetailRow(l.t('d.app'), error!.targetAppName!));
  }
  if (access == null && detailsAppName != null) {
    actionRows.add(CuaDetailRow(l.t('d.app'), detailsAppName));
  }
  if (access == null && toolName != 'list_apps' && toolName != 'screenshot') {
    actionRows.add(CuaDetailRow(
        l.t('d.operation'), l.t(_summaryIds[toolName] ?? 'default')));
  }
  final detail = _readCuaActionDetail(toolName, input) ?? typedText ?? openUrl;
  if (detail != null) {
    actionRows.add(CuaDetailRow(l.t('d.value'), detail, mono: true));
  }
  if (waitDuration != null) {
    actionRows.add(CuaDetailRow(
        l.t('d.duration'), l.t('seconds', {'duration': waitDuration})));
  }
  final target = _rec(input['target']);
  if (target?['type'] == 'element' && target?['index'] is num) {
    actionRows.add(CuaDetailRow(l.t('d.target'),
        l.t('d.elementTarget', {'index': (target!['index'] as num).toInt()})));
  } else if (target?['type'] == 'coordinate' &&
      target?['x'] is num &&
      target?['y'] is num) {
    actionRows.add(CuaDetailRow(l.t('d.target'),
        l.t('d.coordinateTarget', {'x': target!['x'], 'y': target['y']})));
  }

  final stateRows = <CuaDetailRow>[];
  final stateId = _txt(result?['state_id']);
  if (stateId != null) {
    stateRows.add(CuaDetailRow(l.t('d.stateId'), stateId, mono: true));
  } else if (error?.stateId != null) {
    stateRows.add(CuaDetailRow(l.t('d.stateId'), error!.stateId!, mono: true));
  }
  final windowTitle = _txt(_rec(result?['window'])?['title']);
  if (windowTitle != null) {
    stateRows.add(CuaDetailRow(l.t('d.window'), windowTitle));
  }
  final focused = result?['focused_element'];
  if (focused is num) {
    stateRows.add(CuaDetailRow(
        l.t('d.focus'), l.t('d.elementTarget', {'index': focused.toInt()})));
  }
  final changes = _rec(result?['changes']);
  if (changes?['added_count'] is num || changes?['removed_count'] is num) {
    stateRows.add(CuaDetailRow(
        l.t('d.changes'),
        l.t('d.changeCounts', {
          'added': (changes?['added_count'] as num?) ?? 0,
          'removed': (changes?['removed_count'] as num?) ?? 0,
        })));
  }

  final errorCode = _txt(display?['errorCode']) ?? error?.code;
  final success = display?['status'] != 'failed' &&
      r.status != ToolRowStatus.error &&
      error == null &&
      (access?.ready ?? true);

  final list = _listItems(toolName, r, display);
  final resultValues = list != null
      ? {'count': list.length}
      : waitDuration != null
          ? {'duration': waitDuration}
          : {'count': typedText?.length ?? 0};
  final resultId = !success
      ? (access != null
          ? 'd.accessIncomplete'
          : errorCode == 'element_stale'
              ? 'd.elementStale'
              : 'd.failed')
      : access != null
          ? 'd.accessReady'
          : toolName == 'type' && typedText != null
              ? 'd.typed'
              : toolName == 'key'
                  ? 'd.keyPressed'
                  : toolName == 'open_application'
                      ? 'd.opened'
                      : toolName == 'get_app_state'
                          ? 'd.observed'
                          : toolName == 'screenshot'
                              ? 'd.screenshotCaptured'
                              : toolName == 'wait' && waitDuration != null
                                  ? 'd.waited'
                                  : toolName == 'zoom'
                                      ? 'd.zoomed'
                                      : toolName == 'list_apps'
                                          ? (list != null && list.isNotEmpty
                                              ? 'd.appsFound'
                                              : 'd.noApps')
                                          : toolName == 'list_windows'
                                              ? (list != null && list.isNotEmpty
                                                  ? 'd.windowsFound'
                                                  : 'd.noWindows')
                                              : 'd.completed';

  return CuaDetailsView(
    actionRows: actionRows,
    stateRows: stateRows,
    permissionRows: access?.permissionRows ?? const [],
    environmentRows: access?.environmentRows ?? const [],
    resultText: l.t(resultId, resultValues),
    success: success,
    failureReason: errorCode == 'element_stale'
        ? l.t('d.elementStaleReason')
        : display?['status'] == 'failed'
            ? (_txt(display?['text']) ?? _txt(display?['errorCode']))
            : null,
    suggestedAction: errorCode == 'element_stale'
        ? l.t('d.elementStaleAction')
        : _txt(display?['suggestedAction']),
    screenshot: success && (toolName == 'screenshot' || toolName == 'zoom')
        ? _buildScreenshot(r, display)
        : null,
    apps: list == null
        ? null
        : toolName == 'list_apps'
            ? list.cast<CuaAppItem>()
            : null,
    windows: list == null
        ? null
        : toolName == 'list_windows'
            ? list.cast<CuaWindowItem>()
            : null,
  );
}

List<Object?>? _listItems(
    String toolName, ToolCallRow r, Map<String, Object?>? display) {
  if (toolName != 'list_apps' && toolName != 'list_windows') return null;
  final rows = _parseStructuredList(display?['structuredContent']) ??
      _parseCuaResultList(r.outputText) ??
      const [];
  if (toolName == 'list_apps') {
    final items = <CuaAppItem>[];
    for (final v in rows) {
      final rec = _rec(v);
      final name = _txt(rec?['name']);
      if (name == null) continue;
      items.add(CuaAppItem(name,
          bundleId: _txt(rec?['bundle_id']), active: rec?['active'] == true));
    }
    items.sort((a, b) => (b.active ? 1 : 0) - (a.active ? 1 : 0));
    return items;
  }
  final items = <CuaWindowItem>[];
  for (final v in rows) {
    final rec = _rec(v);
    if (rec == null) continue;
    final bounds = rec['bounds'];
    items.add(CuaWindowItem(
      title: _txt(rec['title']),
      width: bounds is List && bounds.length > 2 && bounds[2] is num
          ? (bounds[2] as num).toInt()
          : null,
      height: bounds is List && bounds.length > 3 && bounds[3] is num
          ? (bounds[3] as num).toInt()
          : null,
      main: rec['main'] == true,
      focused: rec['focused'] == true,
    ));
  }
  return items;
}

// ============================================================
// Details widget (CuaToolCallDetails + sections)
// ============================================================

class CuaDetailsBody extends StatelessWidget {
  final CuaDetailsView view;
  final CuaStrings l;
  const CuaDetailsBody({super.key, required this.view, required this.l});

  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final kids = <Widget>[];
    void section(String title, Widget child, {bool first = false}) {
      kids.add(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        if (!first) ...[
          Divider(
              height: 17, thickness: 1, color: c.border.withValues(alpha: 0.25)),
        ],
        Text(title, style: TextStyle(color: c.subtle, fontSize: 12)),
        const SizedBox(height: 6),
        child,
      ]));
    }

    if (view.actionRows.isNotEmpty) {
      section(l.t('d.action'), _CuaRows(rows: view.actionRows), first: true);
    }
    section(
        l.t('d.result'),
        Row(children: [
          Icon(
              view.success
                  ? Icons.check_circle_outline
                  : Icons.cancel_outlined,
              size: 14,
              color: view.success ? c.success : c.destructive),
          const SizedBox(width: 6),
          Expanded(
              child: Text(view.resultText,
                  style: TextStyle(
                      color: view.success ? c.foreground : c.destructive,
                      fontSize: 12.5))),
        ]),
        first: view.actionRows.isEmpty);
    if (view.failureReason != null) {
      section(l.t('d.failureReason'),
          Text(view.failureReason!,
              style: TextStyle(color: c.foreground, fontSize: 12.5)));
    }
    if (view.suggestedAction != null) {
      section(l.t('d.suggestedAction'),
          Text(view.suggestedAction!,
              style: TextStyle(color: c.foreground, fontSize: 12.5)));
    }
    if (view.screenshot != null) {
      section(l.t(view.screenshot!.zoom ? 'd.zoomPreview' : 'd.screenshot'),
          _CuaScreenshot(view: view.screenshot!, l: l));
    }
    if (view.permissionRows.isNotEmpty) {
      section(l.t('d.permissions'), _CuaRows(rows: view.permissionRows));
    }
    if (view.environmentRows.isNotEmpty) {
      section(l.t('d.environment'), _CuaRows(rows: view.environmentRows));
    }
    if (view.apps != null && view.apps!.isNotEmpty) {
      section(l.t('d.appList'), _CuaAppList(items: view.apps!, l: l));
    }
    if (view.windows != null && view.windows!.isNotEmpty) {
      section(l.t('d.windowList'), _CuaWindowList(items: view.windows!, l: l));
    }
    if (view.stateRows.isNotEmpty) {
      section(l.t('d.state'), _CuaRows(rows: view.stateRows));
    }
    return ReevFakeGlass(
      borderRadius: BorderRadius.circular(14),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
      child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (var i = 0; i < kids.length; i++)
              Padding(
                  padding:
                      EdgeInsets.only(bottom: i == kids.length - 1 ? 0 : 8),
                  child: kids[i]),
          ]),
    );
  }
}

class _CuaRows extends StatelessWidget {
  final List<CuaDetailRow> rows;
  const _CuaRows({required this.rows});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      for (final r in rows)
        Padding(
          padding: const EdgeInsets.only(bottom: 4),
          child:
              Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            SizedBox(
                width: 92,
                child: Text(r.label,
                    style: TextStyle(color: c.subtlest, fontSize: 12))),
            Expanded(
                child: Row(children: [
              if (r.status != null) ...[
                Icon(
                    r.status! ? Icons.check_circle : Icons.cancel,
                    size: 13,
                    color: r.status! ? c.success : c.destructive),
                const SizedBox(width: 4),
              ],
              Expanded(
                  child: Text(r.value,
                      style: TextStyle(
                          color: c.foreground,
                          fontSize: 12.5,
                          fontFamily: r.mono
                              ? ReevTypography.monoFamily
                              : null,
                          package: 'reev_design',
                          fontFamilyFallback:
                              r.mono ? ReevTypography.monoFallback : null))),
            ])),
          ]),
        ),
    ]);
  }
}

class _CuaScreenshot extends StatelessWidget {
  final CuaScreenshotView view;
  final CuaStrings l;
  const _CuaScreenshot({required this.view, required this.l});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    final meta = <(String, String)>[];
    if (view.fullScreen) meta.add((l.t('d.scope'), l.t('d.fullScreen')));
    if (view.region != null) meta.add((l.t('d.region'), view.region!));
    if (view.width != null && view.height != null) {
      meta.add((l.t('d.dimensions'), '${view.width} × ${view.height}'));
    }
    if (view.mimeType != null) {
      meta.add((l.t('d.format'),
          view.mimeType!.replaceFirst(RegExp('^image/'), '').toUpperCase()));
    }
    if (view.clamped) meta.add((l.t('d.bounds'), l.t('d.clamped')));
    Widget image;
    final dataUrl = view.dataUrl;
    if (dataUrl != null) {
      final base64 = dataUrl.substring(dataUrl.indexOf(',') + 1);
      try {
        final bytes = base64Decode(base64);
        image = ClipRRect(
          borderRadius: BorderRadius.circular(8),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxHeight: 320),
            child: Image.memory(bytes, fit: BoxFit.contain),
          ),
        );
      } catch (_) {
        image = _unavailable(c);
      }
    } else {
      image = _unavailable(c);
    }
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      image,
      if (meta.isNotEmpty) ...[
        const SizedBox(height: 6),
        _CuaRows(rows: [for (final m in meta) CuaDetailRow(m.$1, m.$2)]),
      ],
    ]);
  }

  Widget _unavailable(ToolCardColors c) => Container(
        height: 96,
        decoration: BoxDecoration(
          border: Border.all(
              color: c.border.withValues(alpha: 0.35),
              style: BorderStyle.solid),
          borderRadius: BorderRadius.circular(8),
        ),
        child: Center(
            child: Column(mainAxisSize: MainAxisSize.min, children: [
          Icon(Icons.image_outlined, size: 18, color: c.subtlest),
          const SizedBox(height: 4),
          Text(
              l.t(view.zoom
                  ? 'd.zoomUnavailable'
                  : 'd.screenshotUnavailable'),
              style: TextStyle(color: c.subtle, fontSize: 12)),
        ])),
      );
}

class _CuaAppList extends StatelessWidget {
  final List<CuaAppItem> items;
  final CuaStrings l;
  const _CuaAppList({required this.items, required this.l});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return ConstrainedBox(
      constraints: const BoxConstraints(maxHeight: 240),
      child: ListView(shrinkWrap: true, children: [
        for (final item in items)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 3),
            child: Row(children: [
              Icon(Icons.web_asset_outlined, size: 14, color: c.subtle),
              const SizedBox(width: 6),
              Expanded(
                  child: Text(item.name,
                      overflow: TextOverflow.ellipsis,
                      style:
                          TextStyle(color: c.foreground, fontSize: 12.5))),
              if (item.active)
                Text(l.t('d.active'),
                    style: TextStyle(color: c.subtle, fontSize: 12)),
            ]),
          ),
      ]),
    );
  }
}

class _CuaWindowList extends StatelessWidget {
  final List<CuaWindowItem> items;
  final CuaStrings l;
  const _CuaWindowList({required this.items, required this.l});
  @override
  Widget build(BuildContext context) {
    final c = ToolCardTheme.of(context);
    return ConstrainedBox(
      constraints: const BoxConstraints(maxHeight: 240),
      child: ListView(shrinkWrap: true, children: [
        for (final item in items)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 3),
            child: Row(children: [
              Icon(Icons.web_asset_outlined, size: 14, color: c.subtle),
              const SizedBox(width: 6),
              Expanded(
                  child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                    Text(item.title ?? l.t('d.untitledWindow'),
                        overflow: TextOverflow.ellipsis,
                        style:
                            TextStyle(color: c.foreground, fontSize: 12.5)),
                    if (item.main || item.focused)
                      Text(
                          [
                            if (item.main) l.t('d.mainWindow'),
                            if (item.focused) l.t('d.focused'),
                          ].join(' · '),
                          style: TextStyle(color: c.subtle, fontSize: 11.5)),
                  ])),
              if (item.width != null && item.height != null)
                Text('${item.width} × ${item.height}',
                    style: TextStyle(
                        color: c.subtle,
                        fontSize: 11.5,
                        fontFamily: ReevTypography.monoFamily,
                        package: 'reev_design',
                        fontFamilyFallback: ReevTypography.monoFallback)),
            ]),
          ),
      ]),
    );
  }
}
