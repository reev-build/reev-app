import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/src/state/execution_profile.dart';

/// The default execution environment and the Debian row's lock.
///
/// Two false greens lived here on 2026-12-06:
///   * a saved `local-debian` showed a check mark on a build whose APK carried no proot runtime,
///     so the screen said "chosen" over an environment that could not start;
///   * the section always opened on Local, so a build that could run Debian still ran every
///     command in the built-in shell until the user found a setting.
/// Both are decided here, from the hub's own predicate, and both are tested without a widget tree.
ExecutionAvailability avail({
  bool proot = false,
  bool loader = false,
  bool rootfs = false,
  bool arch = true,
  bool runnable = false,
  String reason = '',
  String note = '',
}) => ExecutionAvailability(
  prootPresent: proot,
  loaderPresent: loader,
  rootfsInstalled: rootfs,
  archSupported: arch,
  debianRunnable: runnable,
  debianLockedReason: reason,
  debianNote: note,
);

void main() {
  test('a build that can start Debian opens on Debian', () {
    const b = ExecutionProfileBundle(
      availability: ExecutionAvailability(debianRunnable: true),
      defaultMode: ExecutionMode.localDebian,
    );
    expect(b.debianReady, isTrue);
    expect(b.effectiveMode, ExecutionMode.localDebian);
  });

  test('a build that cannot start Debian opens on Local', () {
    const b = ExecutionProfileBundle(
      availability: ExecutionAvailability(
        rootfsInstalled: true,
        debianRunnable: false,
        debianLockedReason: 'proot runtime missing from this build (the APK carries no libproot.so)',
      ),
      defaultMode: ExecutionMode.local,
    );
    expect(b.debianReady, isFalse);
    expect(b.effectiveMode, ExecutionMode.local);
    expect(b.availability.debianLockedReason, contains('proot runtime missing'));
  });

  test('a saved Debian mode is not shown as chosen where it cannot run', () {
    final b = ExecutionProfileBundle(
      profile: const ExecutionProfile(mode: ExecutionMode.localDebian),
      availability: avail(rootfs: true, runnable: false, reason: 'proot runtime missing from this build'),
      defaultMode: ExecutionMode.local,
    );
    expect(b.effectiveMode, ExecutionMode.local, reason: 'no check mark over an environment that cannot start');
  });

  test('an explicit Local choice survives a build that could run Debian', () {
    final b = ExecutionProfileBundle(
      profile: const ExecutionProfile(mode: ExecutionMode.local),
      availability: avail(proot: true, loader: true, rootfs: true, runnable: true),
      defaultMode: ExecutionMode.localDebian,
    );
    expect(b.effectiveMode, ExecutionMode.local, reason: 'the default never overrides a choice');
  });

  test('the wire shape carries the default and the lock reason', () {
    final b = ExecutionProfileBundle.fromJson({
      'profile': null,
      'defaultMode': 'local-debian',
      'availability': {'rootfsInstalled': true, 'debianRunnable': true, 'debianLockedReason': ''},
    });
    expect(b.defaultMode, ExecutionMode.localDebian);
    expect(b.debianReady, isTrue);
    expect(b.effectiveMode, ExecutionMode.localDebian);
  });

  test('a guest that did not start is named on a row that can still be picked', () {
    // 2026-12-06: every file was on the device, the probe exited 2, and the row said "the Debian
    // rootfs is not extracted yet". The row stays selectable - the probe only runs while Debian is
    // selected, so locking it would strand the user - and the sentence is the probe's own.
    final b = ExecutionProfileBundle(
      availability: avail(
        proot: true,
        loader: true,
        rootfs: true,
        runnable: true,
        note: 'Debian did not start: `printf reev-guest-ok` exited 2 - commands run in the built-in shell until this is fixed',
      ),
      defaultMode: ExecutionMode.localDebian,
    );
    expect(b.debianReady, isTrue);
    expect(b.effectiveMode, ExecutionMode.localDebian, reason: 'a failed probe must not move the default');
    expect(b.availability.debianNote, contains('exited 2'));
    expect(b.availability.debianNote, isNot(contains('not extracted')));
  });

  test('an older hub without the note still shows the lock reason', () {
    final b = ExecutionProfileBundle.fromJson({
      'availability': {'rootfsInstalled': false, 'debianRunnable': false, 'debianLockedReason': 'the Debian rootfs is not extracted yet'},
    });
    expect(b.availability.debianNote, 'the Debian rootfs is not extracted yet');
  });

  test('an older hub without the new fields still parses and stays on Local', () {
    final b = ExecutionProfileBundle.fromJson({'profile': null, 'availability': {'rootfsInstalled': true}});
    expect(b.defaultMode, ExecutionMode.local);
    expect(b.debianReady, isFalse);
    expect(b.effectiveMode, ExecutionMode.local);
  });
}
