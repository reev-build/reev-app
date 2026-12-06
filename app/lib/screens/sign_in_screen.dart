import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:url_launcher/url_launcher.dart';

import '../l10n/app_localization.dart';
import '../shell/provider_auth.dart';

/// ChatGPT-account sign-in screen: account tile + the ReevSignIn step
/// machine driven by provider.auth.chatgpt.* (see shell/provider_auth.dart).
class SignInScreen extends ConsumerStatefulWidget {
  const SignInScreen({super.key, this.provider = 'ChatGPT'});
  final String provider;

  @override
  ConsumerState<SignInScreen> createState() => _SignInScreenState();
}

class _SignInScreenState extends ConsumerState<SignInScreen> {
  final _paste = TextEditingController();

  @override
  void dispose() {
    _paste.dispose();
    super.dispose();
  }

  Future<void> _start() async {
    final url =
        await ref.read(chatGptAuthProvider.notifier).begin();
    if (url != null) {
      await launchUrl(Uri.parse(url), mode: LaunchMode.externalApplication);
    }
  }

  @override
  Widget build(BuildContext context) {
    final r = context.r;
    final s = ref.watch(chatGptAuthProvider);
    final ctl = ref.read(chatGptAuthProvider.notifier);
    final status = s.signedIn
        ? ReevAccountStatus.signedIn
        : ReevAccountStatus.signedOut;
    return Scaffold(
      backgroundColor: context.colors.background,
      appBar: AppBar(title: Text(r.accountName(widget.provider))),
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsetsDirectional.all(16),
          children: [
            ReevProviderAccountTile(
              name: r.accountName(widget.provider),
              status: status,
              statusLabel:
                  s.signedIn ? r.accountSignedIn : r.accountSignedOut,
              actionLabel:
                  s.signedIn ? r.accountActionSignOut : r.accountActionSignIn,
              detail: s.email,
              onAction: () {
                if (s.signedIn) {
                  ctl.signOut();
                } else {
                  _start();
                }
              },
            ),
            const SizedBox(height: 16),
            if (!s.signedIn || s.step != ReevSignInStep.start)
              ReevSignIn(
                step: s.step,
                labels: signInLabels(r, widget.provider,
                    redirectUri: s.redirectUri),
                loopbackUrl: s.redirectUri,
                accountLabel: s.email,
                errorMessage: signInErrorMessageForCode(r, s.errorCode),
                errorDetails: s.errorDetails,
                pasteOpen: s.pasteOpen,
                pasteController: _paste,
                pasteError: s.pasteError ? r.signInErrorTitle : null,
                copied: s.copied,
                onStart: _start,
                onCancel: () {
                  ctl.cancelFlow();
                  Navigator.of(context).maybePop();
                },
                onOpenAgain: () {
                  final url = s.authorizeUrl;
                  if (url != null) {
                    launchUrl(Uri.parse(url),
                        mode: LaunchMode.externalApplication);
                  }
                },
                onCopyLink: () {
                  final url = s.authorizeUrl;
                  if (url != null) {
                    Clipboard.setData(ClipboardData(text: url));
                    ctl.markCopied();
                  }
                },
                onTogglePaste: ctl.togglePaste,
                onSubmitPaste: (text) => ctl.complete(text.trim()),
                onRetry: _start,
                onDone: () => Navigator.of(context).maybePop(),
              ),
          ],
        ),
      ),
    );
  }
}
