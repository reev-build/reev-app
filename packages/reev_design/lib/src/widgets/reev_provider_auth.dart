import 'package:material_ui/material_ui.dart';

import '../theme/reev_theme.dart';
import '../tokens/reev_bidi.dart';
import '../tokens/reev_legible.dart';
import '../tokens/reev_spacing.dart';
import 'reev_badge.dart';
import 'reev_button.dart';
import 'reev_feedback.dart';
import 'reev_glass.dart';
import 'reev_text_field.dart';

/// ChatGPT-account sign-in UI (design only). The shell drives [ReevSignInStep]
/// from provider.auth.chatgpt.begin / complete; every string is passed in
/// (ScreensL10n) and technical text (loopback URL, error code) is pinned LTR.

/// Where the account stands, shown on the providers / settings entry.
enum ReevAccountStatus { signedOut, signedIn, expired }

/// Providers / settings entry for an account-based provider.
class ReevProviderAccountTile extends StatelessWidget {
  const ReevProviderAccountTile({
    super.key,
    required this.name,
    required this.status,
    required this.statusLabel,
    required this.actionLabel,
    this.detail,
    this.icon = Icons.account_circle_outlined,
    this.onAction,
  });

  /// "حساب ChatGPT".
  final String name;
  final ReevAccountStatus status;

  /// Spoken and visible status text ("Signed in", "Signed out", "Expired").
  final String statusLabel;

  /// "Sign in" / "Sign out" / "Sign in again".
  final String actionLabel;

  /// Account email / plan, shown pinned LTR when present.
  final String? detail;
  final IconData icon;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final badge = switch (status) {
      ReevAccountStatus.signedIn => ReevBadgeStatus.success,
      ReevAccountStatus.expired => ReevBadgeStatus.warning,
      ReevAccountStatus.signedOut => ReevBadgeStatus.idle,
    };
    return ReevFakeGlass(
      borderRadius: context.shape.xlRadius,
      padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Icon(icon, size: 22, color: colors.foregroundSubtle),
              const SizedBox(width: ReevSpacing.s3),
              Expanded(
                child: Text(
                  name,
                  textDirection: firstStrongDirection(name),
                  style: type.base.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: ReevSpacing.s2),
          ReevBadge(status: badge, label: statusLabel),
          if (detail != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            Text(
              detail!,
              textDirection: TextDirection.ltr,
              style: type.sm.copyWith(
                color: reevLegibleText(
                  colors.foregroundSubtle,
                  colors.background,
                  colors.foreground,
                ),
              ),
            ),
          ],
          const SizedBox(height: ReevSpacing.s3),
          ReevButton(
            label: actionLabel,
            variant: status == ReevAccountStatus.signedIn
                ? ReevButtonVariant.secondary
                : ReevButtonVariant.primary,
            size: ReevButtonSize.compact,
            onPressed: onAction,
          ),
        ],
      ),
    );
  }
}

/// Flow steps. [starting] = begin RPC in flight, [waiting] = browser opened
/// and the loopback is listening, [completing] = complete RPC in flight.
enum ReevSignInStep { start, starting, waiting, completing, success, error }

class ReevSignInLabels {
  const ReevSignInLabels({
    required this.startTitle,
    required this.startBody,
    required this.startAction,
    required this.startingTitle,
    required this.waitingTitle,
    required this.waitingBody,
    required this.loopbackCaption,
    required this.openAgain,
    required this.copyLink,
    required this.linkCopied,
    required this.pasteToggle,
    required this.pasteTitle,
    required this.pasteBody,
    required this.pasteHint,
    required this.pasteSubmit,
    required this.completingTitle,
    required this.successTitle,
    required this.successBody,
    required this.doneAction,
    required this.errorTitle,
    required this.errorDetailsLabel,
    required this.retryAction,
    required this.cancelAction,
    required this.progressLabel,
  });
  final String startTitle;
  final String startBody;
  final String startAction;
  final String startingTitle;
  final String waitingTitle;
  final String waitingBody;

  /// "Listening for the browser on" (the URL follows, LTR).
  final String loopbackCaption;
  final String openAgain;
  final String copyLink;
  final String linkCopied;

  /// "Signing in on another device? Paste the redirect URL".
  final String pasteToggle;
  final String pasteTitle;
  final String pasteBody;
  final String pasteHint;
  final String pasteSubmit;
  final String completingTitle;
  final String successTitle;

  /// Under the title, before the account line ("Signed in as").
  final String successBody;
  final String doneAction;
  final String errorTitle;
  final String errorDetailsLabel;
  final String retryAction;
  final String cancelAction;

  /// Spoken name of the indeterminate progress bar.
  final String progressLabel;
}

/// The sign-in panel (sheet or page content). Stateless: the shell owns the
/// step, the pasted text and the error. Technical strings are shown LTR.
class ReevSignIn extends StatelessWidget {
  const ReevSignIn({
    super.key,
    required this.step,
    required this.labels,
    this.loopbackUrl,
    this.accountLabel,
    this.errorMessage,
    this.errorDetails,
    this.pasteOpen = false,
    this.pasteController,
    this.pasteError,
    this.copied = false,
    this.onStart,
    this.onCancel,
    this.onOpenAgain,
    this.onCopyLink,
    this.onTogglePaste,
    this.onSubmitPaste,
    this.onRetry,
    this.onDone,
  });

  final ReevSignInStep step;
  final ReevSignInLabels labels;

  /// e.g. http://localhost:1455/auth/callback (shown LTR, selectable).
  final String? loopbackUrl;

  /// Signed-in account (email / plan), shown LTR on success.
  final String? accountLabel;

  /// Localized, human error line (the `errorTitle` is the headline).
  final String? errorMessage;

  /// Raw code / message for the selectable details box.
  final String? errorDetails;
  final bool pasteOpen;
  final TextEditingController? pasteController;

  /// Localized validation message under the paste field.
  final String? pasteError;

  /// True briefly after copying, swaps the copy label for [linkCopied].
  final bool copied;
  final VoidCallback? onStart;
  final VoidCallback? onCancel;
  final VoidCallback? onOpenAgain;
  final VoidCallback? onCopyLink;
  final VoidCallback? onTogglePaste;
  final ValueChanged<String>? onSubmitPaste;
  final VoidCallback? onRetry;
  final VoidCallback? onDone;

  @override
  Widget build(BuildContext context) {
    return AnimatedSwitcher(
      duration: context.motion.effective(context.motion.base),
      layoutBuilder: (cur, prev) => Stack(
        alignment: AlignmentDirectional.topStart,
        children: [...prev, ?cur],
      ),
      child: KeyedSubtree(
        key: ValueKey(step),
        child: switch (step) {
          ReevSignInStep.start => _start(context),
          ReevSignInStep.starting ||
          ReevSignInStep.completing => _busy(context),
          ReevSignInStep.waiting => _waiting(context),
          ReevSignInStep.success => _success(context),
          ReevSignInStep.error => _error(context),
        },
      ),
    );
  }

  Widget _head(
    BuildContext context, {
    required Widget leading,
    required String title,
    String? body,
  }) {
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      container: true,
      liveRegion: true,
      label: title,
      child: Column(
        children: [
          leading,
          const SizedBox(height: ReevSpacing.s3),
          Text(
            title,
            textAlign: TextAlign.center,
            style: t.lg.copyWith(
              color: c.foreground,
              fontWeight: FontWeight.w700,
            ),
          ),
          if (body != null) ...[
            const SizedBox(height: ReevSpacing.s2),
            Text(
              body,
              textAlign: TextAlign.center,
              style: t.base.copyWith(
                color: reevLegibleText(
                  c.foregroundSubtle,
                  c.background,
                  c.foreground,
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _badgeCircle(BuildContext context, IconData icon, Color color) =>
      Container(
        width: 56,
        height: 56,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: color.withValues(alpha: 0.14),
        ),
        child: Icon(icon, size: 28, color: color),
      );

  Widget _frame(List<Widget> children) => Padding(
    padding: const EdgeInsetsDirectional.all(ReevSpacing.s4),
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 420),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: children,
      ),
    ),
  );

  Widget _start(BuildContext context) {
    final colors = context.colors;
    return _frame([
      _head(
        context,
        leading: _badgeCircle(context, Icons.login, colors.brand),
        title: labels.startTitle,
        body: labels.startBody,
      ),
      const SizedBox(height: ReevSpacing.s4),
      ReevButton(
        label: labels.startAction,
        expand: true,
        icon: const Icon(Icons.open_in_new),
        onPressed: onStart,
      ),
      if (onCancel != null) ...[
        const SizedBox(height: ReevSpacing.s2),
        ReevButton(
          label: labels.cancelAction,
          variant: ReevButtonVariant.ghost,
          expand: true,
          onPressed: onCancel,
        ),
      ],
    ]);
  }

  Widget _busy(BuildContext context) {
    final colors = context.colors;
    final starting = step == ReevSignInStep.starting;
    return _frame([
      _head(
        context,
        leading: _badgeCircle(context, Icons.hourglass_empty, colors.brand),
        title: starting ? labels.startingTitle : labels.completingTitle,
      ),
      const SizedBox(height: ReevSpacing.s4),
      ReevProgress(semanticLabel: labels.progressLabel),
    ]);
  }

  Widget _waiting(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final muted = reevLegibleText(
      colors.foregroundSubtle,
      colors.background,
      colors.foreground,
    );
    return _frame([
      _head(
        context,
        leading: _badgeCircle(context, Icons.language, colors.brand),
        title: labels.waitingTitle,
        body: labels.waitingBody,
      ),
      const SizedBox(height: ReevSpacing.s4),
      ReevProgress(semanticLabel: labels.progressLabel),
      if (loopbackUrl != null) ...[
        const SizedBox(height: ReevSpacing.s3),
        Text(labels.loopbackCaption, style: type.sm.copyWith(color: muted)),
        const SizedBox(height: ReevSpacing.s1),
        Directionality(
          textDirection: TextDirection.ltr,
          child: Container(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
            decoration: BoxDecoration(
              color: colors.background,
              borderRadius: context.shape.lgRadius,
              border: Border.all(color: colors.border),
            ),
            child: Semantics(
              label: labels.loopbackCaption,
              child: SelectableText(
                loopbackUrl!,
                style: type.monoBase.copyWith(color: muted),
              ),
            ),
          ),
        ),
      ],
      const SizedBox(height: ReevSpacing.s3),
      Wrap(
        spacing: ReevSpacing.s2,
        runSpacing: ReevSpacing.s1,
        children: [
          ReevButton(
            label: labels.openAgain,
            variant: ReevButtonVariant.secondary,
            size: ReevButtonSize.compact,
            icon: const Icon(Icons.open_in_new),
            onPressed: onOpenAgain,
          ),
          ReevButton(
            label: copied ? labels.linkCopied : labels.copyLink,
            variant: ReevButtonVariant.ghost,
            size: ReevButtonSize.compact,
            icon: Icon(copied ? Icons.check : Icons.link),
            onPressed: onCopyLink,
          ),
        ],
      ),
      const SizedBox(height: ReevSpacing.s3),
      _pasteSection(context),
      if (onCancel != null) ...[
        const SizedBox(height: ReevSpacing.s3),
        ReevButton(
          label: labels.cancelAction,
          variant: ReevButtonVariant.ghost,
          expand: true,
          onPressed: onCancel,
        ),
      ],
    ]);
  }

  Widget _pasteSection(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    final muted = reevLegibleText(
      colors.foregroundSubtle,
      colors.background,
      colors.foreground,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          button: true,
          expanded: pasteOpen,
          label: labels.pasteToggle,
          onTap: onTogglePaste,
          excludeSemantics: true,
          child: InkWell(
            borderRadius: context.shape.lgRadius,
            onTap: onTogglePaste,
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                minHeight: ReevSpacing.minTouchTarget,
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      labels.pasteToggle,
                      style: type.base.copyWith(
                        color: colors.foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  Icon(
                    pasteOpen ? Icons.expand_less : Icons.expand_more,
                    color: colors.foregroundSubtle,
                  ),
                ],
              ),
            ),
          ),
        ),
        if (pasteOpen) ...[
          Text(labels.pasteBody, style: type.sm.copyWith(color: muted)),
          const SizedBox(height: ReevSpacing.s2),
          // URLs are LTR text: the field is pinned LTR inside RTL.
          Directionality(
            textDirection: TextDirection.ltr,
            child: Semantics(
              label: labels.pasteTitle,
              textField: true,
              child: ReevTextField(
                controller: pasteController,
                hint: labels.pasteHint,
                maxLines: 3,
                onSubmitted: onSubmitPaste,
              ),
            ),
          ),
          if (pasteError != null) ...[
            const SizedBox(height: ReevSpacing.s1),
            Semantics(
              liveRegion: true,
              child: Row(
                children: [
                  Icon(
                    Icons.error_outline,
                    size: 16,
                    color: colors.destructive,
                  ),
                  const SizedBox(width: ReevSpacing.s1),
                  Expanded(
                    child: Text(
                      pasteError!,
                      style: type.sm.copyWith(
                        color: context.legibleStatus(colors.destructive),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
          const SizedBox(height: ReevSpacing.s2),
          ReevButton(
            label: labels.pasteSubmit,
            expand: true,
            onPressed: onSubmitPaste == null
                ? null
                : () => onSubmitPaste!(pasteController?.text ?? ''),
          ),
        ],
      ],
    );
  }

  Widget _success(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return _frame([
      _head(
        context,
        leading: _badgeCircle(context, Icons.check_circle, colors.success),
        title: labels.successTitle,
        body: labels.successBody,
      ),
      if (accountLabel != null) ...[
        const SizedBox(height: ReevSpacing.s2),
        Text(
          accountLabel!,
          textAlign: TextAlign.center,
          textDirection: TextDirection.ltr,
          style: type.monoBase.copyWith(color: colors.foreground),
        ),
      ],
      const SizedBox(height: ReevSpacing.s4),
      ReevButton(label: labels.doneAction, expand: true, onPressed: onDone),
    ]);
  }

  Widget _error(BuildContext context) {
    final colors = context.colors;
    final type = context.typography;
    return _frame([
      _head(
        context,
        leading: _badgeCircle(context, Icons.error_outline, colors.destructive),
        title: labels.errorTitle,
        body: errorMessage,
      ),
      if (errorDetails != null) ...[
        const SizedBox(height: ReevSpacing.s3),
        Directionality(
          textDirection: TextDirection.ltr,
          child: Container(
            padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
            decoration: BoxDecoration(
              color: colors.background,
              borderRadius: context.shape.lgRadius,
              border: Border.all(color: colors.border),
            ),
            child: Semantics(
              label: labels.errorDetailsLabel,
              child: SelectionArea(
                child: Text(
                  errorDetails!,
                  maxLines: 4,
                  overflow: TextOverflow.ellipsis,
                  style: type.monoBase.copyWith(
                    color: reevLegibleText(
                      colors.foregroundSubtle,
                      colors.background,
                      colors.foreground,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
      const SizedBox(height: ReevSpacing.s4),
      ReevButton(
        label: labels.retryAction,
        expand: true,
        icon: const Icon(Icons.refresh),
        onPressed: onRetry,
      ),
      if (onCancel != null) ...[
        const SizedBox(height: ReevSpacing.s2),
        ReevButton(
          label: labels.cancelAction,
          variant: ReevButtonVariant.ghost,
          expand: true,
          onPressed: onCancel,
        ),
      ],
    ]);
  }
}
