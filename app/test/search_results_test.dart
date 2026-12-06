import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/search_backend.dart';
import 'package:reev_app/sidebar/search_results.dart';

MessageHit _hit(String sessionId, String snippet,
        [List<(int, int)> spans = const []]) =>
    MessageHit(
      messageId: 'm-$sessionId-$snippet',
      sessionId: sessionId,
      sessionTitle: 'title $sessionId',
      seq: 1,
      role: 'user',
      ts: 0,
      score: 1,
      snippet: snippet,
      highlights: spans,
    );

SessionHit _session(String id, String title) =>
    SessionHit(sessionId: id, title: title, projectId: '', updatedAt: 0, score: 1);

void main() {
  group('mergeSearchResults', () {
    test('index title hits come first, then local matches that add context', () {
      final view = mergeSearchResults(
        indexSessions: [_session('s1', 'Login work'), _session('s1', 'duplicate')],
        messages: [_hit('s1', 'the login redirect fails')],
        local: [
          const SearchLocalRow(sessionId: 's1', title: 'Login work'),
          const SearchLocalRow(
              sessionId: 's2', title: 'Login styles', project: 'Mobile', time: '2h'),
        ],
        degraded: false,
        partial: false,
        behind: false,
        behindFailed: false,
      );

      expect(view.sessions.map((r) => r.sessionId), ['s1', 's2']);
      expect(view.sessions.first.fromIndex, isTrue);
      expect(view.sessions.last.fromIndex, isFalse);
      expect(view.sessions.last.project, 'Mobile');
      expect(view.sessions.last.time, '2h');
      expect(view.messages, hasLength(1));
      expect(view.isEmpty, isFalse);
    });

    test('drops message hits with no snippet and reports an empty view', () {
      final view = mergeSearchResults(
        indexSessions: const [],
        messages: [_hit('s1', '')],
        local: const [],
        degraded: false,
        partial: true,
        behind: false,
        behindFailed: false,
      );

      expect(view.messages, isEmpty);
      expect(view.sessions, isEmpty);
      expect(view.isEmpty, isTrue);
      expect(view.partial, isTrue);
    });

    test('an index that is behind survives the merge, even with no rows', () {
      final view = mergeSearchResults(
        indexSessions: const [],
        messages: const [],
        local: const [],
        degraded: false,
        partial: false,
        behind: true,
        behindFailed: true,
      );

      expect(view.behind, isTrue, reason: 'the sheet has to be able to say so');
      expect(view.behindFailed, isTrue, reason: 'a failed pass is not the same sentence as catching up');
      expect(view.isEmpty, isTrue);
    });
  });

  group('normalizeHighlights', () {
    test('clamps to the snippet, drops empties, sorts and merges overlaps', () {
      const snippet = 'the login redirect';
      final spans = normalizeHighlights(snippet, const [
        (12, 40), // clamped to the end
        (-3, 3), // clamped to the start
        (20, 25), // past the end: dropped
        (6, 6), // empty: dropped
        (4, 9),
        (8, 11), // overlaps the previous one
      ]);

      expect(spans, <(int, int)>[(0, 3), (4, 11), (12, 18)]);
    });

    test('keeps nothing when the ranges are unusable', () {
      expect(normalizeHighlights('abc', const [(5, 9)]), isEmpty);
    });
  });

  group('snippetSpans', () {
    const base = TextStyle(fontSize: 12);
    const mark = TextStyle(fontSize: 12, fontWeight: FontWeight.bold);

    test('reproduces the snippet exactly and marks only the hits', () {
      const snippet = 'the login redirect fails';
      final spans = snippetSpans(
        snippet: snippet,
        highlights: const [(4, 9)],
        base: base,
        mark: mark,
      );

      expect(spans.map((s) => s.text).join(), snippet);
      final marked = spans.where((s) => s.style == mark).toList();
      expect(marked, hasLength(1));
      expect(marked.single.text, 'login');
    });

    test('evidence labels drop terms that do not occur in the message', () {
      const e = HitExplain(terms: <TermEvidence>[
        TermEvidence(term: 'payment', count: 3, prefix: false, inTitle: 1),
        TermEvidence(term: 'retry', count: 0, prefix: true, inTitle: 0),
      ], inTitle: true);
      expect(evidenceParts(e), <String>['payment ×3']);
      expect(evidenceParts(HitExplain.empty), isEmpty);
    });

    test('falls back to one plain span without highlights', () {
      final spans = snippetSpans(
        snippet: 'plain',
        highlights: const [],
        base: base,
        mark: mark,
      );

      expect(spans, hasLength(1));
      expect(spans.single.text, 'plain');
      expect(spans.single.style, base);
    });
  });
}
