import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';

/// Mark-unread is a command now (`setSessionUnread {unread, expectedUnreadAt?}`,
/// one mutation with two kinds like the reference's setTaskUnread,
/// useWorkspaceTaskNavigation.ts:158-195), and the row's dot is an optimistic
/// override that only survives while the index has not contradicted it.
///
/// The hub half is pending, so what is provable here is the contract the client
/// owes: the payload, and the rule that an override outliving its evidence is
/// not allowed to keep a dot up.
void main() {
  group('sessionUnreadPayload', () {
    test('marking unread carries no expected marker', () {
      expect(sessionUnreadPayload('s1', unread: true),
          {'sessionId': 's1', 'unread': true});
    });

    test('marking read passes the marker the row rendered', () {
      expect(sessionUnreadPayload('s1', unread: false, expectedUnreadAt: 42), {
        'sessionId': 's1',
        'unread': false,
        'expectedUnreadAt': 42,
      });
    });

    test('a read with no marker clears unconditionally', () {
      expect(sessionUnreadPayload('s1', unread: false),
          {'sessionId': 's1', 'unread': false});
    });
  });

  group('unreadAfterEvidence', () {
    const unread = {
      's1': {'unread': true},
    };

    test('the index answering drops the override, agree or disagree', () {
      // The marker arrived: the index has spoken, so our word is no longer the
      // one on screen.
      final (o, w) = unreadAfterEvidence(
          unread, const {'s1': unreadEvidenceSnapshots}, const {'s1': 7});
      expect(o['s1']?['unread'], isNot(true));
      expect(w, isEmpty);
    });

    test('a snapshot inside the window keeps it, and ticks the window down', () {
      final (o, w) = unreadAfterEvidence(
          unread, const {'s1': unreadEvidenceSnapshots}, const {'s1': null});
      expect(o['s1']?['unread'], isTrue);
      expect(w['s1'], unreadEvidenceSnapshots - 1);
    });

    test('an unchanged index past the window drops it: the dot cannot outlive '
        'the evidence', () {
      final (o, w) = unreadAfterEvidence(
          unread, const {'s1': 1}, const {'s1': null});
      expect(o['s1']?['unread'], isNot(true),
          reason: 'a refused or ignored command must not leave a dot up');
      expect(w, isEmpty);
    });

    test('nothing pending is a no-op', () {
      final (o, w) = unreadAfterEvidence(unread, const {}, const {'s1': null});
      expect(identical(o, unread), isTrue);
      expect(w, isEmpty);
    });
  });
}
