/// 1:1 port of packages/ui/src/lib/mermaidRenderBudget.ts. The budget must be
/// checked BEFORE render: OOM in the WebView cannot be caught afterwards.
const mermaidMaxSourceChars = 20000;
const mermaidMaxLines = 600;
const mermaidMaxComplexity = 1500;

enum MermaidSkipReason {
  appBackgrounded,
  sourceTooLarge,
  lineCountTooLarge,
  complexityTooLarge,
}

class MermaidMetrics {
  const MermaidMetrics(
    this.sourceChars,
    this.lineCount,
    this.edgeTokens,
    this.nodeTokens,
  );
  final int sourceChars, lineCount, edgeTokens, nodeTokens;
  int get complexity => lineCount + edgeTokens + nodeTokens;
}

class MermaidDecision {
  const MermaidDecision.render(this.metrics) : reason = null;
  const MermaidDecision.skip(this.reason, this.metrics);
  final MermaidSkipReason? reason;
  final MermaidMetrics metrics;
  bool get shouldRender => reason == null;
}

final _edge = RegExp(r'(?:<-->|<--|-->|---|-\.->|==>|--x|--o|x--|o--)');
final _node = RegExp(
  r'(?:^|\n)\s*[A-Za-z][\w-]*(?:\[[^\]\n]{0,200}\]|\([^)\n]{0,200}\)|\{[^}\n]{0,200}\})',
);

MermaidMetrics measureMermaid(String s) {
  final lines = s.isEmpty ? 0 : '\n'.allMatches(s).length + 1;
  return MermaidMetrics(
    s.length,
    lines,
    _edge.allMatches(s).length,
    _node.allMatches(s).length,
  );
}

MermaidDecision resolveMermaidDecision(
  String source, {
  bool appVisible = true,
  int maxChars = mermaidMaxSourceChars,
  int maxLines = mermaidMaxLines,
  int maxComplexity = mermaidMaxComplexity,
}) {
  final m = measureMermaid(source);
  if (!appVisible)
    return MermaidDecision.skip(MermaidSkipReason.appBackgrounded, m);
  if (m.sourceChars > maxChars)
    return MermaidDecision.skip(MermaidSkipReason.sourceTooLarge, m);
  if (m.lineCount > maxLines)
    return MermaidDecision.skip(MermaidSkipReason.lineCountTooLarge, m);
  if (m.complexity > maxComplexity)
    return MermaidDecision.skip(MermaidSkipReason.complexityTooLarge, m);
  return MermaidDecision.render(m);
}
