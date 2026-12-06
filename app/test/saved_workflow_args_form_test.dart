import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/saved_workflow_args_form.dart';

void main() {
  group('fields', () {
    test('a declared default is prefilled, and an initial value wins over it', () {
      final decl = <String, dynamic>{
        'depth': {'type': 'number', 'default': 2},
        'note': {'type': 'string'},
        'pretty': {'type': 'boolean', 'default': true},
        'bag': {
          'type': 'json',
          'default': {'a': 1}
        },
      };
      final fields = buildSavedWorkflowArgFields(decl);
      expect(fields.map((f) => f.value), ['2', '', 'true', '{\n  "a": 1\n}']);

      final rerun = buildSavedWorkflowArgFields(decl, initialArgs: {'depth': 7, 'note': 'hi'});
      expect(rerun.first.value, '7');
      expect(rerun[1].value, 'hi');
      // A key the declaration does not name never becomes a field.
      final extra = buildSavedWorkflowArgFields(decl, initialArgs: {'gone': 1});
      expect(extra.map((f) => f.name), ['depth', 'note', 'pretty', 'bag']);
    });

    test('a missing type reads as json, which is our host laxness, not the wire contract', () {
      final fields = buildSavedWorkflowArgFields({
        'x': {'default': {'k': 1}}
      });
      expect(fields.single.type, SavedWorkflowArgType.json);
    });
  });

  group('parse', () {
    SavedWorkflowArgField f(String value,
            {SavedWorkflowArgType type = SavedWorkflowArgType.string,
            bool required = false,
            bool hasDefault = false}) =>
        SavedWorkflowArgField(
            name: 'a', type: type, value: value, required: required, hasDefault: hasDefault);

    test('boolean is always sent, even when it reads false', () {
      final p = parseSavedWorkflowArgField(
          f('false', type: SavedWorkflowArgType.boolean));
      expect(p.omitted, isFalse);
      expect(p.value, false);
    });

    test('empty text omits the key so the server backfills the default', () {
      expect(parseSavedWorkflowArgField(f('  ', hasDefault: true)).omitted, isTrue);
      expect(parseSavedWorkflowArgField(f('')).omitted, isTrue);
      expect(parseSavedWorkflowArgField(f('', type: SavedWorkflowArgType.json)).omitted, isTrue);
    });

    test('required with no default is the only required error', () {
      final p = parseSavedWorkflowArgField(f('', required: true));
      expect(p.error, SavedWorkflowArgError.required);
      // With a default, empty is fine: the server fills it.
      expect(parseSavedWorkflowArgField(f('', required: true, hasDefault: true)).omitted, isTrue);
    });

    test('number and json parse, and refuse what the host would refuse', () {
      expect(parseSavedWorkflowArgField(f('3', type: SavedWorkflowArgType.number)).value, 3);
      expect(parseSavedWorkflowArgField(f('2.5', type: SavedWorkflowArgType.number)).value, 2.5);
      expect(parseSavedWorkflowArgField(f('abc', type: SavedWorkflowArgType.number)).error,
          SavedWorkflowArgError.invalidNumber);
      expect(parseSavedWorkflowArgField(f('Infinity', type: SavedWorkflowArgType.number)).error,
          SavedWorkflowArgError.invalidNumber);
      expect(parseSavedWorkflowArgField(f('{"a":1}', type: SavedWorkflowArgType.json)).value,
          {'a': 1});
      expect(parseSavedWorkflowArgField(f('{nope', type: SavedWorkflowArgType.json)).error,
          SavedWorkflowArgError.invalidJson);
    });

    test('the whole form collects every error at once', () {
      final r = collectSavedWorkflowArgs([
        f('', required: true),
        SavedWorkflowArgField(
            name: 'n', type: SavedWorkflowArgType.number, value: 'x'),
        SavedWorkflowArgField(
            name: 'j', type: SavedWorkflowArgType.json, value: '{'),
        SavedWorkflowArgField(
            name: 'ok', type: SavedWorkflowArgType.string, value: 'fine'),
      ]);
      expect(r.args, isNull);
      expect(r.errors, {
        'a': SavedWorkflowArgError.required,
        'n': SavedWorkflowArgError.invalidNumber,
        'j': SavedWorkflowArgError.invalidJson,
      });
    });

    test('a clean form yields the bag with no defaulting applied by us', () {
      final r = collectSavedWorkflowArgs([
        SavedWorkflowArgField(
            name: 'depth', type: SavedWorkflowArgType.number, hasDefault: true, value: ''),
        SavedWorkflowArgField(
            name: 'flag', type: SavedWorkflowArgType.boolean, value: 'true'),
      ]);
      expect(r.errors, isEmpty);
      expect(r.args, {'flag': true});
    });
  });
}
