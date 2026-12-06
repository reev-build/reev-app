/// One-shot notice for a lost credential key.
///
/// The hub proves at every boot that `credentials.json` still decrypts with this boot's cipher
/// (backend/crates/reev-services/src/credential.rs, CredentialService::check_key). When it does not -
/// the Android Keystore key that wraps the hub secret is gone, or the store was restored from another
/// device - the hub writes `<files>/.zcode/credential-key-lost.json` and logs the reason
/// (backend/crates/reev-android/src/lib.rs, write_key_loss_notice). Without this, the loss reaches the
/// user as one provider after another showing as signed out, with nothing tying them together.
///
/// This reads the marker once, shows one sentence, and deletes the marker, so it is said once rather
/// than at every launch. Nothing else is lost: sessions, files, the workspace and the database profile
/// survive; only the stored secrets are unreadable, and signing in again replaces them.
library;

import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:reev_design/reev_design.dart' show ReevToastKind, ReevToaster;

/// The approved sentence, in both languages the app ships. Deliberately outside the ARB pipeline:
/// adding a key there means regenerating packages/reev_l10n/lib/gen, which needs the Flutter toolchain.
const String _enMessage =
    'Saved sign-ins on this device can no longer be unlocked. Sign in again to restore them.';
const String _arMessage =
    'لم يعد بالإمكان فتح تسجيلات الدخول المحفوظة على هذا الجهاز. سجّل الدخول مرة أخرى لاستعادتها.';

String credentialKeyLossMessage(BuildContext context) =>
    Localizations.localeOf(context).languageCode == 'ar' ? _arMessage : _enMessage;

/// Reads and consumes the marker. True when a loss was recorded and has not been shown yet.
Future<bool> takeCredentialKeyLossMarker() async {
  try {
    final dir = await getApplicationSupportDirectory();
    final f = File('${dir.path}/.zcode/credential-key-lost.json');
    if (!await f.exists()) return false;
    // Delete before showing: a crash between the two costs the sentence, never a repeat on every
    // launch, which is the failure mode the user would actually notice.
    await f.delete();
    return true;
  } catch (_) {
    return false;
  }
}

/// Wraps the home slot so the notice can reach the router's Overlay after the first frame.
class CredentialKeyLossNotice extends StatefulWidget {
  const CredentialKeyLossNotice({super.key, required this.child});

  final Widget child;

  @override
  State<CredentialKeyLossNotice> createState() => _CredentialKeyLossNoticeState();
}

class _CredentialKeyLossNoticeState extends State<CredentialKeyLossNotice> {
  @override
  void initState() {
    super.initState();
    // After the first frame: the toast needs an Overlay, and the router has one by then.
    WidgetsBinding.instance.addPostFrameCallback((_) => _show());
  }

  Future<void> _show() async {
    if (!await takeCredentialKeyLossMarker()) return;
    if (!mounted) return;
    ReevToaster.show(
      context,
      message: credentialKeyLossMessage(context),
      kind: ReevToastKind.warning,
      duration: const Duration(seconds: 12),
    );
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
