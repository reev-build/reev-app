import 'package:markdown/markdown.dart' as md;

import 'blocks.dart';
import 'prepass.dart';
import 'citation.dart';
import 'repair.dart';
import 'inline_syntaxes.dart';
import 'artifact_images.dart';

/// One top-level block with identity, cached AST and a content hash.
class MdBlock {
  MdBlock({
    required this.id,
    required this.raw,
    required this.nodes,
    required this.hash,
    required this.open,
  });
  final int id;
  final RawBlock raw;
  final List<md.Node> nodes;
  final int hash;
  final bool open;
  BlockKind get kind => raw.kind;
}

int fnv1a(String s) {
  var h = 0x811c9dc5;
  for (final u in s.codeUnits) {
    h ^= u;
    h = (h * 0x01000193) & 0xFFFFFFFF;
  }
  return h;
}

/// Non-whitespace run length above which a block is not inline-parsed.
final unbrokenRunGuard = RegExp(r'\S{512,}');

md.Document newDocument() =>
    md.Document(extensionSet: reevExtensionSet(), encodeHtml: false);

/// Incremental engine. Feed the full text on every delta (or replacement);
/// closed blocks whose source is unchanged keep their parsed AST and id and
/// are never reparsed. Only the open tail is reparsed (with virtual repair).
/// When `streaming` flips to false, one full static parse runs with no repair
/// (mirrors web: history/completed = static, fixes the `./src/**/*` bug).
class MdEngine {
  MdEngine({this.hideCitations = false, this.workspacePath, this.homePath});
  final bool hideCitations;
  final String? workspacePath, homePath;
  List<MdBlock> _blocks = const [];
  int _nextId = 1;
  bool? _lastStreaming;
  int reparsedBlocks = 0; // test/perf counter
  int fullParses = 0;

  List<MdBlock> get blocks => _blocks;

  List<MdBlock> update(String text, {required bool streaming}) {
    var t = text;
    if (hideCitations) {
      t = projectCitationsForStreaming(t, streaming: streaming);
      t = citationsToLinks(t, workspacePath: workspacePath, homePath: homePath);
    }
    t = normalizeSingleDollarMath(t);
    t = rewriteArtifactImageSources(t);
    final raws = splitBlocks(t);

    if (_lastStreaming == true && !streaming) {
      // Streaming ended: ONE full static parse of everything, no repair.
      _blocks = const [];
      fullParses++;
    }
    _lastStreaming = streaming;

    final prev = _blocks;
    final next = <MdBlock>[];
    for (var i = 0; i < raws.length; i++) {
      final r = raws[i];
      final isTail = streaming && i == raws.length - 1;
      final reusable =
          i < prev.length &&
          !prev[i].open &&
          prev[i].raw.src == r.src &&
          prev[i].kind == r.kind &&
          prev[i].raw.closed == r.closed &&
          !isTail;
      if (reusable) {
        next.add(prev[i]);
        continue;
      }
      reparsedBlocks++;
      final keepId = i < prev.length && prev[i].kind == r.kind
          ? prev[i].id
          : _nextId++;
      next.add(
        MdBlock(
          id: keepId,
          raw: r,
          nodes: _parse(r, repair: isTail),
          hash: fnv1a(r.src),
          open: isTail,
        ),
      );
    }
    _blocks = next;
    return next;
  }

  List<md.Node> _parse(RawBlock r, {required bool repair}) {
    switch (r.kind) {
      case BlockKind.fence:
      case BlockKind.math:
      case BlockKind.blank:
        return const [];
      default:
    }
    var src = r.src;
    if (repair) {
      if (r.kind == BlockKind.table && !src.endsWith('\n')) {
        final ls = src.split('\n');
        if (ls.length >= 3) src = ls.sublist(0, ls.length - 1).join('\n');
      }
      src = repairIncomplete(src);
    }
    // Guard: the Dart `markdown` inline parser is quadratic on long runs
    // without whitespace (SP-2: 16KB=4.5s, 100KB hangs). Such a block is
    // base64/minified data, not prose: show it as plain text, unparsed.
    if (unbrokenRunGuard.hasMatch(src)) {
      return [
        md.Element('p', [md.Text(src)]),
      ];
    }
    final doc = newDocument();
    return doc.parseLines(src.split('\n'));
  }
}
