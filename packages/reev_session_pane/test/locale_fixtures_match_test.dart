// The two locale fixtures are never compared anywhere else, and that is how they
// drifted three rows apart without a test saying so: each locale renders against
// its own master, so an Arabic scene could describe a shorter transcript forever.
// One missing row cost five baselines to find.
//
// This compares kinds only - runtimeType names, never text - so it asks for no
// Arabic prose and never fails on a wording change. Nested rows are included, so
// a group that lost its tool call is a difference too.
//
// The one deliberate difference is named below rather than left implicit:
// ReasoningRow carries model prose, and its Arabic sentence is Ahmed's to
// approve. When that sentence lands, the second test fails and the exclusion in
// the first one has to go.
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/fixtures/fixtures.dart';
import 'package:reev_session_pane/src/model/rows.dart';
import 'package:reev_session_pane/src/model/state.dart';

/// Every row kind in a fixture, in order, with a group's own rows folded in.
List<String> kinds(SessionPaneState s) => [
      for (final r in s.rows) ...[
        r.runtimeType.toString(),
        if (r is WorkedForRow)
          for (final item in r.items) item.runtimeType.toString(),
      ],
    ];

/// The one row the Arabic fixture cannot carry yet, and why: it needs a sentence.
const withoutArabicProse = 'ReasoningRow';

void main() {
  test('the two locale fixtures carry the same row kinds, in the same order',
      () {
    final en = kinds(englishFixture())
        .where((k) => k != withoutArabicProse)
        .toList();
    final ar = kinds(arabicFixture());
    expect(ar, en,
        reason: 'en without the prose row:\n  ${en.join(", ")}\n'
            'ar:\n  ${ar.join(", ")}');
  });

  test('the one difference is still the prose row, and nothing else', () {
    expect(kinds(englishFixture()), contains(withoutArabicProse));
    expect(kinds(arabicFixture()), isNot(contains(withoutArabicProse)),
        reason: 'the Arabic sentence has landed: delete the exclusion in the '
            'first test so the guard compares the full sequences');
  });
}
