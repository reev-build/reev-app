import 'package:reev_l10n/reev_l10n.dart';

import 'execution_profile.dart';

/// The line under "Bridge status", in the reader's language.
///
/// The phase is a machine token and the words come from the catalogue, so the Arabic is never a
/// second copy of an English sentence written in Rust. A guest failure leads with the consequence,
/// because what is true for the user right now is that commands are running in the built-in shell;
/// the reason follows, and the error itself stays raw and untranslated - it is a diagnostic, and a
/// translated diagnostic is one you cannot search for.
///
/// There is deliberately no "restart the app" line. The failures we know of are permanent (a rootfs
/// that will not unpack the same way every time), and telling someone to do something that cannot
/// work costs more than saying nothing: he does it, watches it fail, and stops believing the rest
/// of the message. A fix line belongs here once the app can tell a transient failure from a
/// permanent one.
String executionStatusLine(ReevL10n l, ExecutionStatus s) {
  if (s.phase == 'guest-failed') return l.settingsExecutionStatusGuestFailed(s.detail);
  return s.detail.isEmpty ? s.phase : '${s.phase}: ${s.detail}';
}
