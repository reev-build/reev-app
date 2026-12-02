import 'builders.dart';
import 'identity.dart';
import 'model.dart';
import 'spec.dart';

/// Resolver order mirrors resolveRenderer.ts: MCP / name families, then fallback.
class ToolRendererRegistry {
  final Map<ToolFamily, SpecBuilder> _overrides;
  ToolRendererRegistry([Map<ToolFamily, SpecBuilder>? overrides])
      : _overrides = overrides ?? const {};

  /// Never throws: a builder failure degrades to the fallback card.
  ToolCardSpec build(ToolCallRow row, ToolContext ctx) {
    final f = familyOf(row.toolName);
    try {
      return (_overrides[f] ?? builderFor(f))(row, ctx);
    } catch (_) {
      return buildFallback(row, ctx);
    }
  }
}
