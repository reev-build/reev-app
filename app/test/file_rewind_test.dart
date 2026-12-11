// The rewind preview's model, its refusals and its gate, at the level the app
// reads them: the engine's answer, the codes the host sends, and the sentences
// the catalog already carries.
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show Locale;
import 'package:reev_app/screens/file_rewind.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  late ReevL10n r;
  setUpAll(() async {
    r = await ReevL10n.delegate.load(const Locale('en'));
  });

  group('the preview the engine answers', () {
    // The engine's own answer shape: engine/ops.rs:287-299 and
    // reev-hub/src/rewind.rs:173-181 both answer {applied, preview, response}.
    final answer = <String, dynamic>{
      'applied': false,
      'response': 'File rewind preview.',
      'preview': {
        'canApply': false,
        'safeFiles': [
          {
            'path': 'lib/a.dart',
            'action': 'restore',
            'operationCount': 2,
            'toolNames': ['Edit'],
          }
        ],
        'unsafeFiles': [
          {
            'path': 'lib/b.dart',
            'operationCount': 1,
            'reason': 'external_modified',
            'toolNames': ['Edit'],
          }
        ],
        'ignoredFiles': [
          {
            'path': 'build/out.txt',
            'operationCount': 3,
            'reason': 'bash_ignored',
            'toolNames': ['Bash'],
          }
        ],
      },
    };

    test('is read out of the wrapper, with every list and the host reason', () {
      final p = FileRewindPreview.fromAnswer(answer);
      expect(p.canApply, isFalse);
      expect(p.safeFiles.single.path, 'lib/a.dart');
      expect(p.safeFiles.single.action, 'restore');
      expect(p.safeFiles.single.operationCount, 2);
      expect(p.unsafeFiles.single.reason, 'external_modified');
      expect(p.ignoredFiles.single.reason, 'bash_ignored');
    });

    test('a host that answers the preview object itself is read too', () {
      // The hub forwards its callback's value verbatim
      // (reev-protocol/src/hub.rs:1817), so both shapes reach the app.
      final p = FileRewindPreview.fromAnswer(
          (answer['preview'] as Map).cast<String, dynamic>());
      expect(p.canApply, isFalse);
      expect(p.unsafeFiles.single.path, 'lib/b.dart');
    });

    test('an answer with no preview at all is an empty, unappliable preview', () {
      final p = FileRewindPreview.fromAnswer(const {});
      expect(p.canApply, isFalse);
      expect(p.safeFiles, isEmpty);
    });
  });

  group('refusals', () {
    test('a running prompt is the engine BUSY code, wrapped by the host', () {
      // The chain: engine RpcError::BUSY (-32005, types.rs:388) -> the host
      // service maps it to fault.cli.remote with "-32005: <message>"
      // (reev-protocol/src/services/mod.rs:373) -> the transport keeps it.
      const code =
          'fault.cli.remote: -32005: Cannot preview a file rewind while a prompt is running';
      expect(fileRewindRefusalFor(code), FileRewindRefusal.running);
    });

    test('a row with no turn and an unserved host are their own refusals', () {
      expect(
        fileRewindRefusalFor('fault.fileRewindPreview.unresolved: the target row names no turn'),
        FileRewindRefusal.unresolved,
      );
      expect(
        fileRewindRefusalFor('fault.fileRewindPreview.unsupported: previewFileRewind is not served'),
        FileRewindRefusal.unsupported,
      );
    });

    test('a stale base is a retry, and anything else stays other', () {
      expect(fileRewindRefusalFor('proto.staleRevision: stale revision'),
          FileRewindRefusal.stale);
      expect(fileRewindRefusalFor('proto.staleLogEpoch: stale log epoch'),
          FileRewindRefusal.stale);
      expect(fileRewindRefusalFor('fault.cli.closed: gone'),
          FileRewindRefusal.other);
    });

    test('the three refusals are said in three different sentences', () {
      final running = fileRewindRefusalText(r, FileRewindRefusal.running);
      final unresolved = fileRewindRefusalText(r, FileRewindRefusal.unresolved);
      final unsupported =
          fileRewindRefusalText(r, FileRewindRefusal.unsupported);
      expect({running, unresolved, unsupported}, hasLength(3),
          reason: 'one generic failure would hide which of the three happened');
      expect(running, r.chatEditResetConversationAndFilesRunning);
      expect(unresolved, r.chatEditResetConversationAndFilesNoFiles);
      expect(unsupported, r.chatChangeSummaryRewindDialogHostUnavailable);
      expect(
        unsupported,
        isNot(r.chatEditResetConversationAndFilesUnavailable),
        reason: 'a host without the feature must not be told the cause is a '
            'compaction or a pending interaction',
      );
    });
  });

  group('the gate', () {
    FileRewindReason? reason(
            {int files = 2,
            bool reverted = false,
            bool running = false,
            bool claimed = true}) =>
        fileRewindAvailabilityFor(
          files: files,
          reverted: reverted,
          running: running,
          claimed: claimed,
        )?.reason;

    test('answers in the reference order', () {
      // v4/ConversationTurnGroup.tsx:1460-1469.
      expect(reason(files: 0, running: true), FileRewindReason.noFiles);
      expect(reason(reverted: true, running: true), FileRewindReason.reverted);
      expect(reason(running: true), FileRewindReason.running);
      // The one expectation that moved: a header that does not claim canRewindFiles now
      // draws nothing at all. It used to be a disabled control carrying the "unavailable"
      // reason, which is the client-side guess the header field replaces.
      expect(reason(claimed: false), isNull);
      expect(reason(), FileRewindReason.available);
    });

    test('only available enables the entry', () {
      expect(fileRewindAvailabilityFor(claimed: true, files: 1, reverted: false, running: false)!.enabled, isTrue);
      expect(fileRewindAvailabilityFor(claimed: true, files: 0, reverted: false, running: false)!.enabled, isFalse);
    });

    test('the tooltip carries the reason, and nothing when available', () {
      expect(
        const FileRewindAvailability(FileRewindReason.available).description(r),
        isNull,
        reason: 'the reference passes undefined for available '
            '(v4/ConversationRowView.tsx:989-994)',
      );
      expect(const FileRewindAvailability(FileRewindReason.noFiles).description(r),
          r.chatEditResetConversationAndFilesNoFiles);
      expect(const FileRewindAvailability(FileRewindReason.reverted).description(r),
          r.chatEditResetConversationAndFilesReverted);
      expect(const FileRewindAvailability(FileRewindReason.running).description(r),
          r.chatEditResetConversationAndFilesRunning);
      expect(
          const FileRewindAvailability(FileRewindReason.unavailable)
              .description(r),
          r.chatEditResetConversationAndFilesUnavailable);
    });
  });

  group('the host reason words', () {
    test('each known word is the catalog sentence', () {
      expect(fileRewindReasonText(r, 'external_modified'),
          r.chatChangeSummaryRewindDialogReasonExternalModified);
      expect(fileRewindReasonText(r, 'bash_ignored'),
          r.chatChangeSummaryRewindDialogReasonBashIgnored);
    });

    test('an unknown word falls back to the reference fallback', () {
      expect(fileRewindReasonText(r, 'something_new'),
          r.chatChangeSummaryRewindDialogReasonUnsupportedCheckpoint);
    });
  });
}
