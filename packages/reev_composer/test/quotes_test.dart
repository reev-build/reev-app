// Row 57 slice 2: the quoted passage reaches the send, and a quote removed
// before sending leaves no block behind.
//
// The block format is the reference's
// (packages/shared/src/conversationSelection.ts:24-36 @ REEV archive 2026-12-01
// (copy c7735821, 26,141 files)).
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_composer/reev_composer.dart';

void main() {
  const passage = ComposerQuote(id: 'q1', text: 'the refresh token was stale');

  group('outgoing text', () {
    test('a draft with no quotes is sent exactly as typed', () {
      expect(composerPromptText('why did it fail?', const []), 'why did it fail?');
    });

    test('a quote is appended as the reference fenced block', () {
      expect(
        composerPromptText('why did it fail?', const [passage]),
        'why did it fail?\n\n# userselect:\n```userselect\n'
        '[{"text":"the refresh token was stale"}]\n```',
      );
    });

    test('a file quote carries its path', () {
      expect(
        composerPromptText('', const [
          ComposerQuote(id: 'q2', text: 'lines 4-9', path: 'lib/auth.dart'),
        ]),
        '# userselect:\n```userselect\n'
        '[{"path":"lib/auth.dart","text":"lines 4-9"}]\n```',
      );
    });

    test('two quotes travel in one block, in the order they were added', () {
      expect(
        composerPromptText('', const [
          ComposerQuote(id: 'a', text: 'first'),
          ComposerQuote(id: 'b', text: 'second'),
        ]),
        '# userselect:\n```userselect\n'
        '[{"text":"first"},{"text":"second"}]\n```',
      );
    });
  });

  group('draft quotes', () {
    test('the same passage is not held twice', () {
      final once = withQuote(const [], passage);
      final twice = withQuote(
        once,
        const ComposerQuote(id: 'q9', text: 'the refresh token was stale'),
      );
      expect(twice.length, 1);
      expect(identical(once, twice), isTrue, reason: 'no change, no notify');
    });

    test('removing the last quote leaves the draft with no block', () {
      final held = withQuote(const [], passage);
      expect(composerPromptText('why?', held), contains('# userselect:'));

      final cleared = withoutQuote(held, passage.id);
      expect(cleared, isEmpty);
      expect(composerPromptText('why?', cleared), 'why?');
    });

    test('removing an id the draft never held changes nothing', () {
      final held = withQuote(const [], passage);
      expect(identical(withoutQuote(held, 'not-there'), held), isTrue);
    });

    test('two quotes clear together', () {
      var held = withQuote(const [], passage);
      held = withQuote(held, const ComposerQuote(id: 'q2', text: 'another'));
      held = withoutQuote(held, passage.id);
      held = withoutQuote(held, 'q2');
      expect(composerPromptText('why?', held), 'why?');
    });
  });
}
