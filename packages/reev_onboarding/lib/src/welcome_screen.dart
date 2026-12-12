import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'hero_visual.dart';
import 'onboarding_strings.dart';

/// OAuth provider metadata (web: OAuthProviderMeta from @zcode/shared).
class ReevOAuthProvider {
  const ReevOAuthProvider({required this.id, required this.displayName});

  final String id;
  final String displayName;

  static const zaiId = 'zai';
  static const bigmodelId = 'bigmodel';
}

/// Login panel status (web: useOAuth status + store oauthError merged).
enum ReevLoginStatus { idle, waiting, error }

/// Why the login flow completed (web: LoginCompleteReason).
enum ReevLoginCompleteReason { oauth, apiKey, skip }

/// API key provider choice (web: ApiKeyProviderChoice).
enum ReevApiKeyProviderChoice { zai, bigmodel }

/// WelcomeScreen — OAuth / API Key login entry (port of WelcomeScreen.tsx).
///
/// Full-screen hero backdrop with a centered, max-width card. All service
/// calls (OAuth start/cancel, API key save/skip) are delegate callbacks; the
/// widget owns only local UI state (providers vs API key mode, busy flags),
/// exactly like the React component.
class ReevWelcomeScreen extends StatelessWidget {
  const ReevWelcomeScreen({
    super.key,
    required this.providers,
    required this.status,
    required this.onStartLogin,
    required this.onCancelLogin,
    required this.onComplete,
    this.loadingProviders = false,
    this.pendingProviderId,
    this.errorText,
    this.onSaveApiKey,
    this.onSkipApiKey,
    this.apiKeyManagementUrl,
    this.onOpenExternal,
    this.logo,
    this.signInAvailable = true,
  });

  final List<ReevOAuthProvider> providers;
  final bool loadingProviders;
  final ReevLoginStatus status;
  final String? pendingProviderId;
  final String? errorText;
  final ValueChanged<String> onStartLogin;
  final VoidCallback onCancelLogin;
  final ValueChanged<ReevLoginCompleteReason> onComplete;

  /// Save the entered API key. Returns null on success or an error message.
  final Future<String?> Function(
    ReevApiKeyProviderChoice choice,
    String apiKey,
  )?
  onSaveApiKey;

  /// Skip API key setup. Returns null on success or an error message.
  final Future<String?> Function(ReevApiKeyProviderChoice choice)? onSkipApiKey;

  /// Management URL for the "Get API Key" inline link, per choice.
  final String? Function(ReevApiKeyProviderChoice choice)? apiKeyManagementUrl;
  final ValueChanged<String>? onOpenExternal;

  /// Brand mark rendered inside the dark logo shell (defaults to a bolt glyph
  /// placeholder until the brand asset lands).
  final Widget? logo;

  /// False when this build has no sign-in to offer at all: no OAuth providers
  /// configured and no consumer for an API key. The screen then keeps the
  /// reference's header and offers its own `login.skip` action, which completes
  /// with [ReevLoginCompleteReason.skip]. It does not draw the provider list - a
  /// warning that providers are temporarily unavailable is a promise this build
  /// cannot keep - and it does not offer the API-key form, because a Save with
  /// nowhere to write the key would report a success that did not happen.
  final bool signInAvailable;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Scaffold(
      backgroundColor: colors.background,
      body: Stack(
        fit: StackFit.expand,
        children: [
          const ReevHeroVisual(),
          Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.symmetric(
                horizontal: ReevSpacing.s4,
                vertical: ReevSpacing.s6,
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 384), // max-w-sm
                child: Container(
                  padding: const EdgeInsets.all(ReevSpacing.s8),
                  decoration: BoxDecoration(
                    color: colors.background,
                    borderRadius: context.shape.x3lRadius,
                    border: Border.all(color: colors.popoverBorder),
                    boxShadow: context.elevation.md,
                  ),
                  child: signInAvailable
                      ? ReevLoginPanel(
                    providers: providers,
                    loadingProviders: loadingProviders,
                    status: status,
                    pendingProviderId: pendingProviderId,
                    errorText: errorText,
                    onStartLogin: onStartLogin,
                    onCancelLogin: onCancelLogin,
                    onComplete: onComplete,
                    onSaveApiKey: onSaveApiKey,
                    onSkipApiKey: onSkipApiKey,
                    apiKeyManagementUrl: apiKeyManagementUrl,
                    onOpenExternal: onOpenExternal,
                    logo: logo,
                  )
                      : _NoSignInPanel(
                          logo: logo,
                          onSkip: () =>
                              onComplete(ReevLoginCompleteReason.skip),
                        ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// What the welcome step shows when this build has no sign-in to offer: the
/// reference's header and its own skip action, and nothing that would imply a
/// login this build cannot perform.
class _NoSignInPanel extends StatelessWidget {
  const _NoSignInPanel({required this.logo, required this.onSkip});

  final Widget? logo;
  final VoidCallback onSkip;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Column(
          children: [
            ReevBrandLogoShell(
              size: 64,
              semanticLabel: 'Reev',
              child: logo ??
                  const Icon(Icons.bolt_rounded, color: Colors.white),
            ),
            const SizedBox(height: ReevSpacing.s3),
            Text(
              s.loginTitle,
              textAlign: TextAlign.center,
              style: typography.xl.copyWith(
                color: colors.foreground,
                fontWeight: FontWeight.w600,
                fontSize: 30,
                height: 36 / 30,
              ),
            ),
            // No subtitle: the reference's line here is "connect your account
            // to start", and this build has no account to connect. A screen
            // whose only action is Skip must not open by promising a login.
          ],
        ),
        const SizedBox(height: ReevSpacing.s6),
        ReevButton(label: s.loginSkip, onPressed: onSkip),
      ],
    );
  }
}

/// The login card content (web: LoginPanel).
class ReevLoginPanel extends StatefulWidget {
  const ReevLoginPanel({
    super.key,
    required this.providers,
    required this.status,
    required this.onStartLogin,
    required this.onCancelLogin,
    required this.onComplete,
    this.loadingProviders = false,
    this.pendingProviderId,
    this.errorText,
    this.onSaveApiKey,
    this.onSkipApiKey,
    this.apiKeyManagementUrl,
    this.onOpenExternal,
    this.logo,
  });

  final List<ReevOAuthProvider> providers;
  final bool loadingProviders;
  final ReevLoginStatus status;
  final String? pendingProviderId;
  final String? errorText;
  final ValueChanged<String> onStartLogin;
  final VoidCallback onCancelLogin;
  final ValueChanged<ReevLoginCompleteReason> onComplete;
  final Future<String?> Function(ReevApiKeyProviderChoice, String)?
  onSaveApiKey;
  final Future<String?> Function(ReevApiKeyProviderChoice)? onSkipApiKey;
  final String? Function(ReevApiKeyProviderChoice)? apiKeyManagementUrl;
  final ValueChanged<String>? onOpenExternal;
  final Widget? logo;

  @override
  State<ReevLoginPanel> createState() => _ReevLoginPanelState();
}

class _ReevLoginPanelState extends State<ReevLoginPanel> {
  bool _apiKeyMode = false;

  List<ReevOAuthProvider> get _visibleProviders {
    // web resolveVisibleLoginProviders: z.ai fixed first, BigModel second,
    // everything else after, in original order.
    final sorted = [...widget.providers];
    int priority(ReevOAuthProvider p) => switch (p.id) {
      ReevOAuthProvider.zaiId => 0,
      ReevOAuthProvider.bigmodelId => 1,
      _ => 10,
    };
    sorted.sort((a, b) => priority(a).compareTo(priority(b)));
    return sorted;
  }

  String? _regionTag(ReevOnboardingStrings s, String providerId) =>
      switch (providerId) {
        ReevOAuthProvider.zaiId => s.loginOauthRegionTagZai,
        ReevOAuthProvider.bigmodelId => s.loginOauthRegionTagBigmodel,
        _ => null,
      };

  String _buttonLabel(ReevOnboardingStrings s, ReevOAuthProvider p) =>
      switch (p.id) {
        ReevOAuthProvider.zaiId => s.loginOauthButtonZai,
        ReevOAuthProvider.bigmodelId => s.loginOauthButtonBigmodel,
        _ => s.loginOauthButton(p.displayName),
      };

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;

    final showProviders =
        widget.status == ReevLoginStatus.idle &&
        widget.errorText == null &&
        !_apiKeyMode;
    final showApiKey = widget.status == ReevLoginStatus.idle && _apiKeyMode;
    final showWaiting = widget.status == ReevLoginStatus.waiting;
    final showError =
        widget.status == ReevLoginStatus.error || widget.errorText != null;

    final pendingName = widget.pendingProviderId == null
        ? null
        : widget.providers
              .where((p) => p.id == widget.pendingProviderId)
              .map((p) => p.displayName)
              .firstOrNull;

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // Header (LoginPanelHeader): logo, title, description.
        Column(
          children: [
            ReevBrandLogoShell(
              size: 64,
              semanticLabel: 'Reev',
              child:
                  widget.logo ??
                  const Icon(Icons.bolt_rounded, color: Colors.white),
            ),
            const SizedBox(height: ReevSpacing.s3),
            Text(
              s.loginTitle,
              textAlign: TextAlign.center,
              style: typography.xl.copyWith(
                color: colors.foreground,
                fontWeight: FontWeight.w600,
                fontSize: 30, // text-3xl
                height: 36 / 30,
              ),
            ),
            const SizedBox(height: ReevSpacing.s1),
            Text(
              s.loginDescription,
              textAlign: TextAlign.center,
              style: typography.base.copyWith(
                color: colors.foregroundSubtle,
                height: 1.6,
              ),
            ),
          ],
        ),
        const SizedBox(height: ReevSpacing.s6),

        if (showProviders) ...[
          if (widget.loadingProviders)
            _StatusBox(spinning: true, label: s.loginOauthLoadingProviders)
          else ...[
            if (widget.providers.isEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: ReevSpacing.s4),
                child: ReevBanner(
                  kind: ReevBannerKind.warning,
                  message: s.loginOauthNoProviders,
                ),
              ),
            for (final provider in _visibleProviders) ...[
              _OAuthProviderButton(
                icon: _providerIcon(provider.id),
                label: _buttonLabel(s, provider),
                regionTag: _regionTag(s, provider.id),
                onPressed: () => widget.onStartLogin(provider.id),
              ),
              const SizedBox(height: ReevSpacing.s2),
            ],
            ReevButton(
              label: s.loginUseApiKey,
              variant: ReevButtonVariant.ghost,
              onPressed: () => setState(() => _apiKeyMode = true),
            ),
          ],
        ],

        if (showApiKey)
          ReevLoginApiKeyForm(
            onCancel: () => setState(() => _apiKeyMode = false),
            onSaved: () {
              setState(() => _apiKeyMode = false);
              widget.onComplete(ReevLoginCompleteReason.apiKey);
            },
            onSkipped: () {
              setState(() => _apiKeyMode = false);
              widget.onComplete(ReevLoginCompleteReason.skip);
            },
            onSave: widget.onSaveApiKey,
            onSkip: widget.onSkipApiKey,
            apiKeyManagementUrl: widget.apiKeyManagementUrl,
            onOpenExternal: widget.onOpenExternal,
          ),

        if (showWaiting) ...[
          _StatusBox(
            spinning: true,
            label: s.loginOauthWaiting(pendingName ?? 'OAuth'),
          ),
          const SizedBox(height: ReevSpacing.s4),
          ReevButton(
            label: s.loginOauthCancel,
            variant: ReevButtonVariant.ghost,
            onPressed: widget.onCancelLogin,
          ),
        ],

        if (showError) ...[
          ReevBanner(
            kind: ReevBannerKind.warning,
            message: widget.errorText ?? '',
          ),
          const SizedBox(height: ReevSpacing.s4),
          ReevButton(
            label: s.loginOauthRetry,
            onPressed: () {
              final retry =
                  widget.pendingProviderId ?? _visibleProviders.firstOrNull?.id;
              if (retry != null) widget.onStartLogin(retry);
            },
          ),
          const SizedBox(height: ReevSpacing.s2),
          ReevButton(
            label: s.loginOauthCancel,
            variant: ReevButtonVariant.ghost,
            onPressed: widget.onCancelLogin,
          ),
        ],
      ],
    );
  }

  IconData _providerIcon(String id) => switch (id) {
    ReevOAuthProvider.zaiId => Icons.auto_awesome,
    ReevOAuthProvider.bigmodelId => Icons.smart_toy_outlined,
    _ => Icons.key_outlined,
  };
}

/// Primary-styled OAuth provider button: icon + flexible (truncating)
/// label + optional region tag in one flex row, matching the web Button
/// layout so the tag never overlaps the label.
class _OAuthProviderButton extends StatelessWidget {
  const _OAuthProviderButton({
    required this.icon,
    required this.label,
    required this.regionTag,
    required this.onPressed,
  });

  final IconData icon;
  final String label;
  final String? regionTag;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final shape = context.shape;
    return InkWell(
      onTap: onPressed,
      borderRadius: shape.lgRadius,
      child: Container(
        constraints: const BoxConstraints(minHeight: 48),
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s4,
        ),
        decoration: BoxDecoration(
          color: colors.primary,
          borderRadius: shape.lgRadius,
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Icon(icon, size: 18, color: colors.primaryForeground),
            const SizedBox(width: ReevSpacing.s2),
            Flexible(
              child: Text(
                label,
                overflow: TextOverflow.ellipsis,
                style: typography.lg.copyWith(color: colors.primaryForeground),
              ),
            ),
            if (regionTag != null) ...[
              const SizedBox(width: ReevSpacing.s2),
              _RegionTag(label: regionTag!),
            ],
          ],
        ),
      ),
    );
  }
}

class _StatusBox extends StatelessWidget {
  const _StatusBox({required this.spinning, required this.label});

  final bool spinning;
  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: ReevSpacing.s4,
        vertical: ReevSpacing.s6,
      ),
      decoration: BoxDecoration(
        color: colors.surface,
        borderRadius: context.shape.xlRadius,
        border: Border.all(color: colors.border),
      ),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          if (spinning) ...[
            SizedBox(
              width: 16,
              height: 16,
              child: CircularProgressIndicator(
                strokeWidth: 2,
                color: colors.foregroundSubtle,
              ),
            ),
            const SizedBox(width: ReevSpacing.s2),
          ],
          Flexible(
            child: Text(
              label,
              textAlign: TextAlign.center,
              style: context.typography.base.copyWith(
                color: colors.foregroundSubtle,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _RegionTag extends StatelessWidget {
  const _RegionTag({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      height: 20,
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: ReevSpacing.s2,
      ),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(context.shape.full),
        border: Border.all(
          color: colors.primaryForeground.withValues(alpha: 0.3),
        ),
      ),
      alignment: Alignment.center,
      child: Text(
        label,
        style: context.typography.xs.copyWith(
          color: colors.primaryForeground.withValues(alpha: 0.6),
          fontWeight: FontWeight.w500,
          height: 1,
        ),
      ),
    );
  }
}

/// LoginApiKeyForm port: provider select + masked key input with an inline
/// "Get API Key" link (hidden once the user types), error banner, and
/// continue / cancel / skip actions.
class ReevLoginApiKeyForm extends StatefulWidget {
  const ReevLoginApiKeyForm({
    super.key,
    required this.onCancel,
    required this.onSaved,
    required this.onSkipped,
    this.onSave,
    this.onSkip,
    this.apiKeyManagementUrl,
    this.onOpenExternal,
  });

  final VoidCallback onCancel;
  final VoidCallback onSaved;
  final VoidCallback onSkipped;
  final Future<String?> Function(ReevApiKeyProviderChoice, String)? onSave;
  final Future<String?> Function(ReevApiKeyProviderChoice)? onSkip;
  final String? Function(ReevApiKeyProviderChoice)? apiKeyManagementUrl;
  final ValueChanged<String>? onOpenExternal;

  @override
  State<ReevLoginApiKeyForm> createState() => _ReevLoginApiKeyFormState();
}

class _ReevLoginApiKeyFormState extends State<ReevLoginApiKeyForm> {
  ReevApiKeyProviderChoice _choice = ReevApiKeyProviderChoice.zai;
  final TextEditingController _keyController = TextEditingController();
  bool _saving = false;
  bool _skipping = false;
  String? _error;

  @override
  void dispose() {
    _keyController.dispose();
    super.dispose();
  }

  bool get _busy => _saving || _skipping;

  Future<void> _save() async {
    final s = ReevOnboardingStrings.of(context);
    final apiKey = _keyController.text.trim();
    if (apiKey.isEmpty) {
      setState(() => _error = s.loginApiKeyEmptyError);
      return;
    }
    final save = widget.onSave;
    if (save == null) {
      // Nowhere to write the key: reporting success would tell the caller the
      // key was stored while dropping it. The button is disabled in this case;
      // this is the guard that keeps the two from drifting apart.
      return;
    }
    setState(() {
      _saving = true;
      _error = null;
    });
    final error = await save(_choice, apiKey);
    if (!mounted) return;
    setState(() => _saving = false);
    if (error == null) {
      widget.onSaved();
    } else {
      setState(() => _error = s.loginApiKeySaveError(error));
    }
  }

  Future<void> _skip() async {
    final s = ReevOnboardingStrings.of(context);
    setState(() {
      _skipping = true;
      _error = null;
    });
    final error = await widget.onSkip?.call(_choice);
    if (!mounted) return;
    setState(() => _skipping = false);
    if (error == null) {
      widget.onSkipped();
    } else {
      setState(() => _error = s.loginApiKeySkipError(error));
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;
    final managementUrl = widget.apiKeyManagementUrl?.call(_choice);
    final showGetLink =
        managementUrl != null && _keyController.text.trim().isEmpty;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          s.loginApiKeyTitle,
          style: typography.base.copyWith(
            color: colors.foreground,
            fontWeight: FontWeight.w500,
          ),
        ),
        const SizedBox(height: ReevSpacing.s2),
        _ProviderSelect(
          value: _choice,
          enabled: !_busy,
          zaiLabel: s.loginApiKeyProviderZai,
          bigmodelLabel: s.loginApiKeyProviderBigmodel,
          semanticLabel: s.loginApiKeyProviderLabel,
          onChanged: (choice) => setState(() => _choice = choice),
        ),
        const SizedBox(height: ReevSpacing.s2),
        Stack(
          alignment: AlignmentDirectional.centerEnd,
          children: [
            ReevTextField(
              controller: _keyController,
              hint: s.loginApiKeyPlaceholder,
              obscureText: true,
              onChanged: (_) => setState(() => _error = null),
              onSubmitted: (_) {
                if (_keyController.text.trim().isNotEmpty && !_busy) {
                  _save();
                }
              },
            ),
            if (showGetLink)
              Padding(
                padding: const EdgeInsetsDirectional.only(end: ReevSpacing.s3),
                child: GestureDetector(
                  onTap: _busy
                      ? null
                      : () => widget.onOpenExternal?.call(managementUrl),
                  child: Text(
                    s.loginApiKeyGetApiKey,
                    style: typography.base.copyWith(
                      color: colors.brand,
                      fontWeight: FontWeight.w500,
                      decoration: TextDecoration.underline,
                    ),
                  ),
                ),
              ),
          ],
        ),
        if (_error != null) ...[
          const SizedBox(height: ReevSpacing.s3),
          ReevBanner(kind: ReevBannerKind.destructive, message: _error!),
        ],
        const SizedBox(height: ReevSpacing.s4),
        ReevButton(
          label: _saving ? s.loading : s.loginApiKeyContinue,
          // No onSave is no Save: a control that cannot store the key must not
          // offer to.
          onPressed:
              widget.onSave == null || _keyController.text.trim().isEmpty || _busy
                  ? null
                  : _save,
        ),
        const SizedBox(height: ReevSpacing.s2),
        ReevButton(
          label: s.loginApiKeyCancel,
          variant: ReevButtonVariant.ghost,
          onPressed: _busy ? null : widget.onCancel,
        ),
        const SizedBox(height: ReevSpacing.s2),
        Center(
          child: TextButton(
            onPressed: _busy ? null : _skip,
            child: Text(
              _skipping ? s.loading : s.loginSkip,
              style: typography.base.copyWith(color: colors.foregroundSubtle),
            ),
          ),
        ),
      ],
    );
  }
}

/// Two-option provider select (web: Select with zai/bigmodel items).
class _ProviderSelect extends StatelessWidget {
  const _ProviderSelect({
    required this.value,
    required this.enabled,
    required this.zaiLabel,
    required this.bigmodelLabel,
    required this.semanticLabel,
    required this.onChanged,
  });

  final ReevApiKeyProviderChoice value;
  final bool enabled;
  final String zaiLabel;
  final String bigmodelLabel;
  final String semanticLabel;
  final ValueChanged<ReevApiKeyProviderChoice> onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    final shape = context.shape;

    Widget row(IconData icon, String label) => Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Icon(icon, size: 16, color: colors.foreground),
        const SizedBox(width: ReevSpacing.s2),
        Text(label, style: typography.base.copyWith(color: colors.foreground)),
      ],
    );

    return Semantics(
      label: semanticLabel,
      child: PopupMenuButton<ReevApiKeyProviderChoice>(
        enabled: enabled,
        onSelected: onChanged,
        itemBuilder: (context) => [
          PopupMenuItem(
            value: ReevApiKeyProviderChoice.zai,
            child: row(Icons.auto_awesome, zaiLabel),
          ),
          PopupMenuItem(
            value: ReevApiKeyProviderChoice.bigmodel,
            child: row(Icons.smart_toy_outlined, bigmodelLabel),
          ),
        ],
        child: Container(
          height: 40,
          padding: const EdgeInsetsDirectional.symmetric(
            horizontal: ReevSpacing.s3,
          ),
          decoration: BoxDecoration(
            color: colors.input,
            borderRadius: shape.lgRadius,
            border: Border.all(color: colors.inputBorder),
          ),
          child: Row(
            children: [
              Expanded(
                child: row(
                  value == ReevApiKeyProviderChoice.zai
                      ? Icons.auto_awesome
                      : Icons.smart_toy_outlined,
                  value == ReevApiKeyProviderChoice.zai
                      ? zaiLabel
                      : bigmodelLabel,
                ),
              ),
              Icon(Icons.unfold_more, size: 16, color: colors.foregroundSubtle),
            ],
          ),
        ),
      ),
    );
  }
}
