import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_app/screens/state_session_controller.dart';

Future<ReevL10n> _load(String lang) => ReevL10n.delegate.load(Locale(lang));

void main() {
  test('emulator buttons localize in en and ar', () async {
    final en = await _load('en');
    final ar = await _load('ar');
    // The three buttons from the emulator run, engine English labels in.
    expect(permissionOptionLabel(en, 'allowOnce', 'Allow once'), 'Allow');
    expect(permissionOptionLabel(ar, 'allowOnce', 'Allow once'),
        ar.chatPermissionApprove);
    expect(permissionOptionLabel(en, 'allowAlways', 'Always allow in this session'),
        'Always allow in this session');
    expect(permissionOptionLabel(ar, 'allowAlways', 'Always allow in this session'),
        ar.chatPermissionWorkflowAllowForSession);
    expect(permissionOptionLabel(en, 'rejectOnce', 'Deny'), 'Deny');
    expect(permissionOptionLabel(ar, 'rejectOnce', 'Deny'), ar.chatPermissionDeny);
    // Arabic labels are actually Arabic, not the English passthrough.
    expect(ar.chatPermissionApprove, isNot('Allow'));
    expect(ar.chatPermissionDeny, isNot('Deny'));
  });

  test('known engine names map regardless of kind', () async {
    final en = await _load('en');
    expect(permissionOptionLabel(en, 'custom', 'Full access'), 'Full access');
    expect(permissionOptionLabel(en, 'custom', 'Always allow in this project'),
        'Always allow in this project');
    expect(permissionOptionLabel(en, 'allowAlways', 'Always allow in this session'),
        'Always allow in this session');
  });

  test('non-generic custom names stay verbatim (switch_mode case)', () async {
    final en = await _load('en');
    // Same allow_always kind, different semantics: the engine name wins so
    // the options are not flattened into two identical "Always allow" rows.
    expect(permissionOptionLabel(en, 'allowAlways', 'Switch to plan mode'),
        'Switch to plan mode');
    expect(permissionOptionLabel(en, 'custom', 'Run with --danger'),
        'Run with --danger');
  });

  test('generic kind labels cover approve/deny spellings', () async {
    final en = await _load('en');
    expect(permissionOptionLabel(en, 'approve_always', 'Approve always'),
        'Always allow');
    expect(permissionOptionLabel(en, 'deny', ''), 'Deny');
    expect(permissionOptionLabel(en, 'rejectAlways', 'Always deny'),
        en.chatPermissionDenyAlways);
  });
}
