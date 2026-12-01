/// Port of packages/ui/src/lib/markdownFileLink.ts (and the path-quote strip).
class ParsedFileLink {
  const ParsedFileLink(this.path, [this.line, this.column]);
  final String path;
  final int? line;
  final int? column;
  @override
  bool operator ==(Object other) =>
      other is ParsedFileLink &&
      other.path == path &&
      other.line == line &&
      other.column == column;
  @override
  int get hashCode => Object.hash(path, line, column);
  @override
  String toString() => 'ParsedFileLink($path, $line, $column)';
}

const _unixRoots = {
  'Applications',
  'Library',
  'System',
  'Users',
  'Volumes',
  'bin',
  'boot',
  'dev',
  'etc',
  'home',
  'lib',
  'lib64',
  'media',
  'mnt',
  'opt',
  'private',
  'proc',
  'root',
  'run',
  'sbin',
  'srv',
  'sys',
  'tmp',
  'usr',
  'var',
};

final _lineCol = RegExp(r'^(.+):(\d+):(\d+)$');
final _line = RegExp(r'^(.+):(\d+)$');
final _hashLine = RegExp(r'^(.+)#L(\d+)(?:-L?\d+)?$', caseSensitive: false);

bool isAbsoluteFilePath(String p) =>
    p.startsWith('/') ||
    RegExp(r'^[a-zA-Z]:[\\/]').hasMatch(p) ||
    p.startsWith(r'\\');

String decodeOnce(String p) {
  try {
    return Uri.decodeFull(p);
  } catch (_) {
    return p;
  }
}

const _open = '\'"“‘';

/// Strips balanced quote pairs, also behind a `./` or `/` prefix, and the
/// percent-encoded smart-quote form.
String stripBalancedPathQuotes(String s) {
  var v = s
      .replaceAll('%E2%80%9C', '“')
      .replaceAll('%E2%80%9D', '”')
      .replaceAll('%E2%80%98', '‘')
      .replaceAll('%E2%80%99', '’');
  String prefix = '';
  for (final pre in ['./', '/']) {
    if (v.startsWith(pre) &&
        v.length > pre.length &&
        _open.contains(v[pre.length])) {
      prefix = pre;
      v = v.substring(pre.length);
      break;
    }
  }
  if (v.length >= 2) {
    final o = _open.indexOf(v[0]);
    final c = v[v.length - 1];
    if (o != -1 && ('\'"”’'.contains(c))) {
      final inner = v.substring(1, v.length - 1);
      // '/“./docs/x”' form: the inner already starts with ./ so drop the outer slash
      return (prefix == '/' && inner.startsWith('./')) ? inner : prefix + inner;
    }
  }
  return prefix + v;
}

String _normalizePath(String path) {
  if (RegExp(r'^file://', caseSensitive: false).hasMatch(path)) {
    try {
      final u = Uri.parse(path);
      final dec = decodeOnce(u.path);
      if (RegExp(r'^/[a-zA-Z]:/').hasMatch(dec)) return dec.substring(1);
      if (u.host.isNotEmpty && u.host != 'localhost') return '//${u.host}$dec';
      return dec;
    } catch (_) {}
  }
  return decodeOnce(path);
}

ParsedFileLink parseFileLinkTarget(String href) {
  final n = stripBalancedPathQuotes(href).replaceAll(r'\', '/');
  var m = _hashLine.firstMatch(n);
  if (m != null) return ParsedFileLink(_normalizePath(m[1]!), int.parse(m[2]!));
  m = _lineCol.firstMatch(n);
  if (m != null)
    return ParsedFileLink(
      _normalizePath(m[1]!),
      int.parse(m[2]!),
      int.parse(m[3]!),
    );
  m = _line.firstMatch(n);
  if (m != null) return ParsedFileLink(_normalizePath(m[1]!), int.parse(m[2]!));
  return ParsedFileLink(_normalizePath(n));
}

/// Lexical normalisation; null when `..` escapes the root (checked BEFORE
/// joining, like the web).
String? normalizeRelative(String rel) {
  final segs = <String>[];
  for (final s in rel.replaceAll(r'\', '/').split('/')) {
    if (s.isEmpty || s == '.') continue;
    if (s == '..') {
      if (segs.isEmpty) return null;
      segs.removeLast();
      continue;
    }
    segs.add(s);
  }
  return segs.join('/');
}

String? _contained(String ws, String rel) {
  final n = normalizeRelative(rel);
  if (n == null) return null;
  final sep = ws.contains(r'\') && !ws.contains('/') ? r'\' : '/';
  final base = ws.endsWith('/') || ws.endsWith(r'\')
      ? ws.substring(0, ws.length - 1)
      : ws;
  return n.isEmpty ? base : '$base$sep${n.replaceAll('/', sep)}';
}

bool _insideRoot(String p, String ws) {
  String f(String s) => s.replaceAll(r'\', '/').replaceFirst(RegExp(r'/$'), '');
  final a = f(p), b = f(ws);
  return a == b || a.startsWith('$b/');
}

ParsedFileLink? resolveFileLink(
  String? workspacePath,
  String href, {
  String? homePath,
}) {
  final t = parseFileLinkTarget(href);
  final path = t.path;
  ParsedFileLink with_(String p) => ParsedFileLink(p, t.line, t.column);

  if (RegExp(r'^~[^\\/]+[\\/]').hasMatch(path)) return null;
  String? homeRel;
  if (path.startsWith('./~/') || path.startsWith(r'./~\')) {
    homeRel = path.substring(2);
  } else if (RegExp(r'^~[\\/]').hasMatch(path)) {
    homeRel = path;
  }
  if (homeRel != null) {
    if (homePath == null || !isAbsoluteFilePath(homePath)) return null;
    final rel = normalizeRelative(homeRel.substring(2));
    if (rel == null) return null;
    return with_('${homePath.replaceFirst(RegExp(r'/$'), '')}/$rel');
  }
  if (RegExp(r'^/[a-zA-Z]:/').hasMatch(path)) {
    if (workspacePath == null ||
        workspacePath.startsWith('/') ||
        !isAbsoluteFilePath(workspacePath))
      return null;
    return with_(path.substring(1));
  }
  final isDotRel = path.startsWith('./');
  final isBareRel =
      path.isNotEmpty &&
      !path.startsWith('/') &&
      !path.startsWith('#') &&
      !path.startsWith('../') &&
      !RegExp(r'^[a-zA-Z][a-zA-Z\d+.-]*:').hasMatch(path) &&
      (path.contains('/') || path.contains(r'\'));
  if (isDotRel || isBareRel) {
    if (workspacePath == null) return null;
    final rel = isDotRel ? path.substring(2) : path;
    if (rel.isEmpty) return null;
    final c = _contained(workspacePath, rel);
    return c == null ? null : with_(c);
  }
  if (workspacePath != null &&
      path.startsWith('/') &&
      !(path.startsWith('//')) == true) {
    final first = path.substring(1).split('/').first;
    final likelyUnix = first.isNotEmpty && _unixRoots.contains(first);
    if (!likelyUnix) {
      if (_insideRoot(path, workspacePath)) return t;
      final c = _contained(workspacePath, path.substring(1));
      return c == null ? null : with_(c);
    }
  }
  if (isAbsoluteFilePath(href) ||
      isAbsoluteFilePath(path) ||
      path.startsWith('//'))
    return t;
  return null;
}
