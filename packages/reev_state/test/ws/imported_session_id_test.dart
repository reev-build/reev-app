import 'package:test/test.dart';
import 'package:reev_state/reev_state.dart';

void main() {
  test('the import id is a pure function of the source uuid', () {
    const uuid = '2f9c1b3a-0000-4000-8000-abcdefabcdef';
    // Nothing but the uuid goes in, so two scans of the same session - at different times, on
    // different paths - derive the same id, and the host's "already imported" is what makes a
    // re-import a skip rather than a duplicate.
    expect(
      ZcodeSessionApi.importedSessionId(uuid),
      ZcodeSessionApi.importedSessionId(uuid),
    );
    expect(ZcodeSessionApi.importedSessionId(uuid), 'ses_claude-$uuid');
    expect(
      ZcodeSessionApi.importedSessionId(uuid),
      isNot(ZcodeSessionApi.importedSessionId('3a8d')),
    );
  });

  test('the derived id stays inside the alphabet the engine adopts', () {
    // The engine refuses an id it cannot adopt rather than aliasing it, so a source id with a
    // slash or a space in it must not produce one.
    final id = ZcodeSessionApi.importedSessionId('a/b c:d');
    expect(id, matches(RegExp(r'^ses_[A-Za-z0-9._-]+$')));
  });
}
