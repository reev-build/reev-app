import 'builders.dart';
import 'cua.dart';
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
      // CUA tools ride the mcp__ naming but have their own renderer.
      if (readCuaToolName(row.toolName) != null) return buildCua(row, ctx);
      return (_overrides[f] ?? builderFor(f))(row, ctx);
    } catch (_) {
      return buildFallback(row, ctx);
    }
  }
}
