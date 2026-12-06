/// What is wrong with a reasoning map, or null when it is shaped like one.
///
/// Reference: ProviderModelMetadata.ts refuses a draft unless the map passes
/// `EnumOptionSpecConfig.validateComplete`, and that schema runs the source
/// through `compileModelOptionMap` (packages/shared/src/model-config.ts,
/// `optionMapSchema`). A map that does not compile is the worst kind of
/// control: the level can be picked in the menu and the request builder in
/// backend/crates/reev-agent-models/src/optmap.rs then rejects the map when a
/// turn is sent, so the user sees a model that does not work rather than a
/// field that is wrong.
///
/// The compiler itself lives in the engine (optmap.rs, a restricted CEL parser
/// that evaluates to a JSON object patch). This is the check the editor can
/// make without a second copy of that grammar: the source must be a balanced
/// expression with every string closed, and it must contain an object patch.
/// It refuses what the compiler refuses for shape - an empty field, a stray
/// brace, an unterminated quote, a bare variable name - and it does not claim
/// to know the rest of the grammar.
String? reasoningMapProblem(String source) {
  final src = source.trim();
  if (src.isEmpty) return 'empty';
  final open = <String>[];
  var inString = false;
  var escaped = false;
  var quote = '';
  var hasObject = false;
  for (var i = 0; i < src.length; i++) {
    final ch = src[i];
    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (ch == r'\') {
        escaped = true;
      } else if (ch == quote) {
        inString = false;
      } else if (ch == '\n' || ch == '\r') {
        return 'unterminated string at $i';
      }
      continue;
    }
    switch (ch) {
      case '"' || "'":
        inString = true;
        quote = ch;
      case '{':
        hasObject = true;
        open.add('}');
      case '[':
        open.add(']');
      case '(':
        open.add(')');
      case '}' || ']' || ')':
        if (open.isEmpty || open.removeLast() != ch) {
          return 'unbalanced "$ch" at $i';
        }
    }
  }
  if (inString) return 'unterminated string';
  if (open.isNotEmpty) return 'unclosed "${open.last}"';
  if (!hasObject) return 'no object patch';
  return null;
}
