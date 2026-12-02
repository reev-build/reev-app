/// MCP Apps sandbox contract (Dart port of reev-protocol ext delta-30
/// mcp_apps.rs). Pure parsing/validation; zero IO. The wire names this host
/// consumes are produced by the hub; keep behavior identical to the Rust
/// reference so both sides agree on what a "descriptor" is.
library;

const kMcpAppsExtensionId = 'io.modelcontextprotocol/ui';
const kMcpAppsResourceMimeType = 'text/html;profile=mcp-app';
const kMcpAppsLegacyResourceUriMetaKey = 'ui/resourceUri';
const kMcpAppsUiResourceScheme = 'ui://';
const kMcpAppsResourceUriMaxChars = 2048;
const kMcpAppsSurfaceIdMaxChars = 128;
const kMcpAppsHandshakeTimeoutMs = 15000;
const kMcpAppsTeardownTimeoutMs = 500;
const kPluginSandboxPortName = 'plugin-sandbox-rpc';

/// DOM CustomEvent name for host->guest ui/* delivery (ext delta-38:
/// MCP_APPS_UI_DOM_EVENT). Stock @mcp-ui guest SDKs listen for this.
const kMcpAppsUiDomEvent = 'reev:ui-message';
const kMcpAppsSetWidgetStateMethod = 'ui/set-widget-state';

/// Declarable browser permissions (normalized order); undeclared are denied.
const kMcpAppsResourcePermissions = [
  'camera',
  'microphone',
  'geolocation',
  'clipboardWrite',
];

/// `_meta["zcode/csp"]` relaxation flags the host honors.
const kMcpAppsCspRelaxationMetaKey = 'zcode/csp';
const kMcpAppsCspRelaxationFlags = ['unsafeEval', 'wasmUnsafeEval'];

const kMcpAppsDefaultToolVisibility = ['model', 'app'];

/// `ui:` resource read MIME allowlist (entries ending in `/` are prefixes).
const kMcpAppsUiReadResourceMimeAllowlist = [
  'text/', 'application/json', 'application/xml', 'application/yaml',
  'application/x-yaml', 'application/pdf', 'application/rtf',
  'application/msword', 'application/vnd.ms-excel',
  'application/vnd.ms-powerpoint',
  'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
  'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
  'application/vnd.openxmlformats-officedocument.presentationml.presentation',
  'application/vnd.oasis.opendocument.text',
  'application/vnd.oasis.opendocument.spreadsheet',
  'application/vnd.oasis.opendocument.presentation',
  'image/png', 'image/jpeg', 'image/webp', 'image/svg+xml', 'image/gif',
  'image/avif', 'image/bmp', 'image/tiff', 'image/x-icon',
  'image/vnd.microsoft.icon', 'image/heic', 'image/heif',
  'audio/mpeg', 'audio/mp4', 'audio/ogg', 'audio/wav', 'audio/x-wav',
  'audio/webm', 'audio/aac', 'audio/flac',
  'video/mp4', 'video/webm', 'video/ogg', 'video/quicktime', 'video/mpeg',
  'application/zip', 'application/gzip', 'application/x-gzip',
  'application/x-tar', 'application/x-7z-compressed', 'application/vnd.rar',
  'font/woff', 'font/woff2', 'font/ttf', 'font/otf',
  'model/gltf+json', 'model/gltf-binary', 'application/octet-stream',
];

bool isMcpAppsUiReadResourceMimeAllowed(String mimeType) {
  final essence = mimeType.split(';').first.trim().toLowerCase();
  if (essence.isEmpty) return false;
  return kMcpAppsUiReadResourceMimeAllowlist
      .any((e) => e.endsWith('/') ? essence.startsWith(e) : essence == e);
}

/// Normalized tool UI descriptor (mcpToolUiDescriptorSchema).
class McpToolUiDescriptor {
  const McpToolUiDescriptor({
    required this.resourceUri,
    this.visibility = kMcpAppsDefaultToolVisibility,
    this.preferredDisplayMode,
    this.csp = const McpWidgetCsp(),
    this.prefersBorder,
    this.surface,
    this.showInline,
  });
  final String resourceUri;
  final List<String> visibility;
  final String? preferredDisplayMode; // inline | fullscreen | pip
  final McpWidgetCsp csp;
  final bool? prefersBorder;
  final String? surface;
  final bool? showInline;
}

class McpWidgetCsp {
  const McpWidgetCsp({
    this.connectDomains = const [],
    this.resourceDomains = const [],
    this.frameDomains = const [],
    this.baseUriDomains = const [],
  });
  final List<String> connectDomains;
  final List<String> resourceDomains;
  final List<String> frameDomains;
  final List<String> baseUriDomains;
  bool get isEmpty =>
      connectDomains.isEmpty &&
      resourceDomains.isEmpty &&
      frameDomains.isEmpty &&
      baseUriDomains.isEmpty;
}

/// Resource-level `_meta` (normalizeMcpAppResourceMeta).
class McpAppResourceMeta {
  const McpAppResourceMeta({
    this.csp = const McpWidgetCsp(),
    this.prefersBorder,
    this.heightHint,
    this.minFrameHeight,
    this.showInline,
    this.unsafeEval = false,
    this.wasmUnsafeEval = false,
    this.permissions = const [],
  });
  final McpWidgetCsp csp;
  final bool? prefersBorder;
  final int? heightHint;
  final int? minFrameHeight;
  final bool? showInline;
  final bool unsafeEval;
  final bool wasmUnsafeEval;
  final List<String> permissions;
}

Map<String, dynamic>? _obj(Object? v) =>
    v is Map ? v.cast<String, dynamic>() : null;

List<String> readMcpToolVisibility(Object? meta) {
  final v = _obj(_obj(meta)?['ui'])?['visibility'];
  final out = <String>[];
  if (v is List) {
    for (final item in v) {
      if ((item == 'model' || item == 'app') && !out.contains(item)) {
        out.add(item as String);
      }
    }
  }
  return out.isEmpty ? kMcpAppsDefaultToolVisibility : out;
}

String? _readResourceUri(Object? v) {
  if (v is! String) return null;
  final s = v.trim();
  if (!s.startsWith(kMcpAppsUiResourceScheme) ||
      s.length > kMcpAppsResourceUriMaxChars) {
    return null;
  }
  return s;
}

String? readSurfaceId(Object? v) {
  if (v is! String) return null;
  final t = v.trim();
  if (t.isEmpty || t.length > kMcpAppsSurfaceIdMaxChars) return null;
  if (!RegExp(r'^[A-Za-z0-9][A-Za-z0-9_.-]*$').hasMatch(t)) return null;
  return t;
}

/// Validate one CSP allowlist origin (https:/wss: any host; http:/ws: only
/// hostname exactly 127.0.0.1; no credentials/query/hash/non-root path).
String? normalizeCspOrigin(Object? v) {
  if (v is! String) return null;
  final raw = v.trim();
  final i = raw.indexOf('://');
  if (i <= 0) return null;
  final scheme = raw.substring(0, i);
  final rest = raw.substring(i + 3);
  final secure = scheme == 'https' || scheme == 'wss';
  var end = rest.length;
  for (final c in ['/', '?', '#']) {
    final j = rest.indexOf(c);
    if (j >= 0 && j < end) end = j;
  }
  final authority = rest.substring(0, end);
  final tail = rest.substring(end);
  if (authority.isEmpty || authority.contains('@')) return null;
  final host = authority.split(':').first;
  final loopback = (scheme == 'http' || scheme == 'ws') && host == '127.0.0.1';
  if (!secure && !loopback) return null;
  if (tail.isNotEmpty && tail != '/') return null;
  return '$scheme://$authority';
}

List<String>? _originList(Object? v) {
  if (v is! List) return null;
  final out = <String>[];
  for (final item in v) {
    final o = normalizeCspOrigin(item);
    if (o != null && !out.contains(o)) out.add(o);
  }
  return out;
}

McpWidgetCsp? _readCsp(
    Map<String, dynamic>? modern, Map<String, dynamic>? legacy) {
  List<String>? pick(String camel, String snake) =>
      _originList(modern?[camel]) ??
      _originList(legacy?[camel]) ??
      _originList(legacy?[snake]);
  final connect = pick('connectDomains', 'connect_domains');
  final resource = pick('resourceDomains', 'resource_domains');
  final frame = pick('frameDomains', 'frame_domains');
  final base = pick('baseUriDomains', 'base_uri_domains');
  if (connect == null && resource == null && frame == null && base == null) {
    return null;
  }
  return McpWidgetCsp(
    connectDomains: connect ?? const [],
    resourceDomains: resource ?? const [],
    frameDomains: frame ?? const [],
    baseUriDomains: base ?? const [],
  );
}

/// Tool `_meta` -> descriptor. resourceUri priority:
/// `_meta.ui.resourceUri` -> deprecated flat `ui/resourceUri` ->
/// `openai/outputTemplate`; an invalid resourceUri voids the whole
/// descriptor (null).
McpToolUiDescriptor? normalizeMcpToolUiMeta(Object? meta) {
  final root = _obj(meta);
  if (root == null) return null;
  final ui = _obj(root['ui']);
  final resourceUri = _readResourceUri(ui?['resourceUri']) ??
      _readResourceUri(root[kMcpAppsLegacyResourceUriMetaKey]) ??
      _readResourceUri(root['openai/outputTemplate']);
  if (resourceUri == null) return null;
  final mode = _obj(root['openai/ui'])?['preferredModelDisplayMode'];
  return McpToolUiDescriptor(
    resourceUri: resourceUri,
    visibility: readMcpToolVisibility(root),
    preferredDisplayMode:
        (mode == 'inline' || mode == 'fullscreen' || mode == 'pip')
            ? mode as String
            : null,
    csp: _readCsp(_obj(ui?['csp']), _obj(root['openai/widgetCSP'])) ??
        const McpWidgetCsp(),
    prefersBorder: ui?['prefersBorder'] is bool
        ? ui!['prefersBorder'] as bool
        : (root['openai/widgetPrefersBorder'] is bool
            ? root['openai/widgetPrefersBorder'] as bool
            : null),
    surface: readSurfaceId(ui?['surface']),
    showInline: ui?['showInline'] is bool
        ? ui!['showInline'] as bool
        : (root['openai/widgetShowCodexWidgetInline'] is bool
            ? root['openai/widgetShowCodexWidgetInline'] as bool
            : null),
  );
}

int? _positiveInt(Object? v) {
  if (v is! num) return null;
  final d = v.toDouble();
  if (!d.isFinite || d <= 0) return null;
  return d.round();
}

/// A `ui://` HTML resource's own `_meta`.
McpAppResourceMeta normalizeMcpAppResourceMeta(Object? meta) {
  final root = _obj(meta);
  if (root == null) return const McpAppResourceMeta();
  final ui = _obj(root['ui']);
  final permsRoot = _obj(ui?['permissions']);
  final permissions = <String>[
    for (final k in kMcpAppsResourcePermissions)
      if (permsRoot != null && permsRoot[k] is Map) k,
  ];
  final relax = _obj(root[kMcpAppsCspRelaxationMetaKey]);
  bool flag(String f) => relax != null && relax[f] == true;
  bool? boolOf(Object? v) => v is bool ? v : null;
  return McpAppResourceMeta(
    csp: _readCsp(_obj(ui?['csp']), _obj(root['openai/widgetCSP'])) ??
        const McpWidgetCsp(),
    prefersBorder:
        boolOf(ui?['prefersBorder']) ?? boolOf(root['openai/widgetPrefersBorder']),
    heightHint: _positiveInt(root['openai/widgetHeightHint']),
    minFrameHeight: _positiveInt(root['openai/widgetMinFrameHeight']),
    showInline: boolOf(ui?['showInline']) ??
        boolOf(root['openai/widgetShowCodexWidgetInline']),
    unsafeEval: flag('unsafeEval'),
    wasmUnsafeEval: flag('wasmUnsafeEval'),
    permissions: permissions,
  );
}

/// Spec-shaped iframe `allow` ("camera; clipboard-write"); '' when none.
String buildMcpAppsIframeAllow(List<String> permissions) {
  const tokens = {
    'camera': 'camera',
    'microphone': 'microphone',
    'geolocation': 'geolocation',
    'clipboardWrite': 'clipboard-write',
  };
  return kMcpAppsResourcePermissions
      .where(permissions.contains)
      .map((p) => tokens[p]!)
      .join('; ');
}

/// Sandbox scope ids (buildPluginSandboxScopeId).
String pluginSandboxScopeIdTool(String toolCallId) => 'tool:$toolCallId';
String pluginSandboxScopeIdSurface(String surfaceId) => 'surface:$surfaceId';

/// Effective CSP for the sandboxed webview. Tool-descriptor CSP and resource
/// CSP merge (union per directive, deduped); the base policy is default-deny
/// and only declared relaxations open it. Emitted as a <meta> policy string.
String buildMcpAppsCsp(McpWidgetCsp tool, McpAppResourceMeta res) {
  List<String> union(List<String> a, List<String> b) {
    final out = <String>[...a];
    for (final x in b) {
      if (!out.contains(x)) out.add(x);
    }
    return out;
  }

  final connect = union(tool.connectDomains, res.csp.connectDomains);
  final resource = union(tool.resourceDomains, res.csp.resourceDomains);
  final frame = union(tool.frameDomains, res.csp.frameDomains);
  final base = union(tool.baseUriDomains, res.csp.baseUriDomains);

  final script = ["'unsafe-inline'"];
  if (res.unsafeEval) script.add("'unsafe-eval'");
  if (res.wasmUnsafeEval) script.add("'wasm-unsafe-eval'");
  return [
    "default-src 'none'",
    'script-src ${script.join(' ')}',
    "style-src 'unsafe-inline'",
    "img-src data: blob: ${resource.join(' ')}".trim(),
    "font-src data: ${resource.join(' ')}".trim(),
    "media-src ${resource.join(' ')}".trim(),
    "connect-src ${connect.join(' ')}".trim(),
    "frame-src ${frame.join(' ')}".trim(),
    "worker-src blob:",
    "form-action 'none'",
    base.isEmpty ? "base-uri 'none'" : 'base-uri ${base.join(' ')}',
  ].join('; ');
}
