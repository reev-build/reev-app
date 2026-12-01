import 'package:markdown/markdown.dart' as md;

/// Inline `$...$` math. The pre-pass has already escaped non-math `$` as `\$`.
class InlineMathSyntax extends md.InlineSyntax {
  InlineMathSyntax() : super(r'(?<!\\)\$([^$\n]+?)(?<!\\)\$');
  @override
  bool onMatch(md.InlineParser parser, Match match) {
    final el = md.Element.text('math-inline', match[1]!);
    parser.addNode(el);
    return true;
  }
}

/// Strikethrough with `~~` only (web: singleTilde:false).
class DoubleTildeSyntax extends md.DelimiterSyntax {
  DoubleTildeSyntax()
    : super(
        '~~',
        requiresDelimiterRun: true,
        allowIntraWord: true,
        startCharacter: 0x7e,
        tags: [md.DelimiterTag('del', 2)],
      );
}

md.ExtensionSet reevExtensionSet() {
  final gfm = md.ExtensionSet.gitHubFlavored;
  return md.ExtensionSet(
    [...gfm.blockSyntaxes],
    [
      InlineMathSyntax(),
      DoubleTildeSyntax(),
      md.AutolinkExtensionSyntax(),
      // raw inline HTML is NOT enabled: it renders as text (security rule).
    ],
  );
}
