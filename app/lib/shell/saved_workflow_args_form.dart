import 'dart:convert';

/// The launch form's argument logic, ported from the reference's `savedWorkflowArgsForm.ts`.
///
/// Pure functions on purpose: declaration -> editable fields, fields -> the argument bag. The rules
/// here are the same ones the host applies in `validate_args`
/// (backend/crates/reev-agent-tools/src/saved_workflow_store.rs:358-410), so the form and the
/// server agree about what a value is and who fills a default:
///
/// - a `default` is prefilled into the control, and an empty text field OMITS the key, so the
///   server backfills the default. The form never applies a default to the payload itself.
/// - `required: true` with no default is the only "you must fill this in" case.
/// - a key with neither default nor required is simply omitted when left empty.
/// - an unknown key is refused by the server ("`<k>` is not an argument of this workflow"), which is
///   why the form only ever builds fields the declaration names.
/// - boolean is ALWAYS sent: there is no empty state for a switch.
enum SavedWorkflowArgType { string, number, boolean, json }

/// The declaration's `type` word. A missing type reads as json, which is what our host assumes
/// (`validate_args` defaults to "json"). That laxness is ours, not the wire's: the reference's
/// protocol schema requires `type` (`zcodeSavedWorkflowArgTypeSchema`), so anything we ever EMIT
/// must carry an explicit type or we produce a file the reference would reject.
SavedWorkflowArgType savedWorkflowArgType(Object? raw) => switch ('$raw') {
      'string' => SavedWorkflowArgType.string,
      'number' => SavedWorkflowArgType.number,
      'boolean' => SavedWorkflowArgType.boolean,
      _ => SavedWorkflowArgType.json,
    };

/// One row of the form: the argument's name, its type, and the text the control holds.
class SavedWorkflowArgField {
  const SavedWorkflowArgField({
    required this.name,
    required this.type,
    this.description,
    this.required = false,
    this.hasDefault = false,
    this.value = '',
  });

  final String name;
  final SavedWorkflowArgType type;
  final String? description;
  final bool required;

  /// Used by validation only, never by rendering: the default is already in [value].
  final bool hasDefault;

  /// The editor's text. A boolean carries "true" / "false".
  final String value;

  SavedWorkflowArgField withValue(String v) => SavedWorkflowArgField(
      name: name,
      type: type,
      description: description,
      required: required,
      hasDefault: hasDefault,
      value: v);
}

/// A default (or an already-used value) as the control's text.
String formatSavedWorkflowArgValue(SavedWorkflowArgType type, Object? value) {
  if (value == null) {
    return type == SavedWorkflowArgType.boolean ? 'false' : '';
  }
  switch (type) {
    case SavedWorkflowArgType.string:
      return value is String ? value : jsonEncode(value);
    case SavedWorkflowArgType.number:
      return '$value';
    case SavedWorkflowArgType.boolean:
      return value == true ? 'true' : 'false';
    case SavedWorkflowArgType.json:
      return const JsonEncoder.withIndent('  ').convert(value);
  }
}

/// Declaration -> fields. `initialArgs` (what a "run again" would pass) wins over the declared
/// default per key; a key the declaration does not name never becomes a field, because the form's
/// shape is the declaration's.
List<SavedWorkflowArgField> buildSavedWorkflowArgFields(
  Map<String, dynamic>? declaration, {
  Map<String, Object?>? initialArgs,
}) {
  if (declaration == null) return const [];
  return [
    for (final e in declaration.entries)
      if (e.value is Map)
        SavedWorkflowArgField(
          name: e.key,
          type: savedWorkflowArgType((e.value as Map)['type']),
          description: (e.value as Map)['description'] is String
              ? (e.value as Map)['description'] as String
              : null,
          required: (e.value as Map)['required'] == true,
          hasDefault: (e.value as Map).containsKey('default'),
          value: formatSavedWorkflowArgValue(
            savedWorkflowArgType((e.value as Map)['type']),
            initialArgs != null && initialArgs.containsKey(e.key)
                ? initialArgs[e.key]
                : (e.value as Map)['default'],
          ),
        )
      // A declaration entry that is not an object is not a spec this form can render. It stays out
      // rather than becoming a text box that sends a value the server will refuse.
      else
        SavedWorkflowArgField(name: e.key, type: SavedWorkflowArgType.json),
  ];
}

/// The three errors the reference has, and only three.
enum SavedWorkflowArgError { required, invalidNumber, invalidJson }

/// One field -> the value to send, `omitted`, or an error.
class SavedWorkflowArgParse {
  const SavedWorkflowArgParse.value(this.value)
      : omitted = false,
        error = null;
  const SavedWorkflowArgParse.omit()
      : value = null,
        omitted = true,
        error = null;
  const SavedWorkflowArgParse.invalid(this.error)
      : value = null,
        omitted = false;

  final Object? value;
  final bool omitted;
  final SavedWorkflowArgError? error;
}

SavedWorkflowArgParse parseSavedWorkflowArgField(SavedWorkflowArgField field) {
  final raw = field.value;
  if (field.type == SavedWorkflowArgType.boolean) {
    // Never omitted: a switch has no empty state.
    return SavedWorkflowArgParse.value(raw == 'true');
  }
  if (raw.trim().isEmpty) {
    if (field.required && !field.hasDefault) {
      return const SavedWorkflowArgParse.invalid(SavedWorkflowArgError.required);
    }
    return const SavedWorkflowArgParse.omit();
  }
  switch (field.type) {
    case SavedWorkflowArgType.string:
      return SavedWorkflowArgParse.value(raw);
    case SavedWorkflowArgType.number:
      final parsed = num.tryParse(raw.trim());
      // NaN and Infinity do not survive JSON and the host's number check rejects them; they stop
      // here. (JS Number() also takes hex; num.tryParse does not - a hex string is refused here and
      // by the host alike.)
      if (parsed == null || !parsed.isFinite) {
        return const SavedWorkflowArgParse.invalid(SavedWorkflowArgError.invalidNumber);
      }
      return SavedWorkflowArgParse.value(parsed);
    case SavedWorkflowArgType.json:
      try {
        return SavedWorkflowArgParse.value(jsonDecode(raw));
      } on FormatException {
        return const SavedWorkflowArgParse.invalid(SavedWorkflowArgError.invalidJson);
      }
    case SavedWorkflowArgType.boolean:
      return SavedWorkflowArgParse.value(raw == 'true');
  }
}

/// The whole form -> the argument bag, collecting EVERY error at once (the host reports all of
/// them, so a form that stops at the first one makes the user resubmit to find the second).
({Map<String, Object?>? args, Map<String, SavedWorkflowArgError> errors})
    collectSavedWorkflowArgs(Iterable<SavedWorkflowArgField> fields) {
  final args = <String, Object?>{};
  final errors = <String, SavedWorkflowArgError>{};
  for (final f in fields) {
    final parsed = parseSavedWorkflowArgField(f);
    final error = parsed.error;
    if (error != null) {
      errors[f.name] = error;
      continue;
    }
    if (!parsed.omitted) args[f.name] = parsed.value;
  }
  return (args: errors.isEmpty ? args : null, errors: errors);
}
