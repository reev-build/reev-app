import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/gen/app_localizations_ar.dart';
import 'package:reev_l10n/gen/app_localizations_en.dart';
import 'package:reev_settings/src/state/execution_profile.dart';
import 'package:reev_settings/src/state/execution_status_line.dart';

/// The line under "Bridge status".
///
/// 2026-12-06: the guest probe failed, the settings row said "the Debian rootfs is not extracted
/// yet", and the status line printed a raw "phase: detail" pair. The words are the catalogue's now,
/// keyed off the phase, and the error is the one thing that stays untranslated.
void main() {
  final en = ReevL10nEn();

  test('a guest failure leads with the consequence and keeps the error raw', () {
    const s = ExecutionStatus(
      phase: 'guest-failed',
      detail: '`printf reev-guest-ok` exited 2',
      executionEnv: 'local-debian',
    );
    final line = executionStatusLine(en, s);
    expect(line, startsWith('Commands are running in the built-in shell.'));
    expect(line, contains('`printf reev-guest-ok` exited 2'));
    expect(line, isNot(contains('Restart')), reason: 'a fix line that cannot work is worse than none');
    expect(line, isNot(contains('guest-failed')), reason: 'the machine token is not user-facing copy');
  });

  test('a working guest still reads as phase and detail', () {
    const s = ExecutionStatus(phase: 'ready', detail: 'Debian guest ready (apt, gcc and Python install inside it)');
    expect(executionStatusLine(en, s), 'ready: Debian guest ready (apt, gcc and Python install inside it)');
  });

  test('the Arabic line is Arabic, and only the diagnostic stays Latin', () {
    // The catalogue's word for the shell is الصدفة المدمجة (settingsExecutionModeLocalHint); a second
    // word for the same thing is the inconsistency Ahmed notices first.
    final line = executionStatusLine(
      ReevL10nAr(),
      const ExecutionStatus(
        phase: 'guest-failed',
        detail: '`printf reev-guest-ok` exited 2',
        executionEnv: 'local-debian',
      ),
    );
    expect(line, contains('الصدفة المدمجة'));
    expect(line, contains('حاوية Debian'));
    expect(line, contains('`printf reev-guest-ok` exited 2'), reason: 'the diagnostic is never translated');
    expect(line, isNot(contains('built-in shell')), reason: 'no English sentence may leak into the Arabic line');
  });

  test('an older status file with no detail does not print a trailing colon', () {
    const s = ExecutionStatus(phase: 'unknown');
    expect(executionStatusLine(en, s), 'unknown');
  });
}
