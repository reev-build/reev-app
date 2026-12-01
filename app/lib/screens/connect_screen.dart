import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../shell/connection.dart';

/// Strings for the direct-connect screen. This screen does not exist in the
/// original app (it connects through hosted-relay pairing), so these are not
/// in the ARB catalog. Arabic is a draft: needs native review.
class ConnectStrings {
  const ConnectStrings._(this.title, this.subtitle, this.url, this.urlHint, this.token,
      this.origin, this.originHint, this.connect, this.errEmpty, this.errUrl, this.errScheme,
      this.errToken, this.relay);
  final String title,
      subtitle,
      url,
      urlHint,
      token,
      origin,
      originHint,
      connect,
      errEmpty,
      errUrl,
      errScheme,
      errToken,
      relay;

  static const en = ConnectStrings._(
    'Connect to your server',
    'Enter the address and access token of your Reev server.',
    'Server address',
    'wss://host:port',
    'Access token',
    'Origin (optional)',
    'https://host',
    'Connect',
    'Enter the server address.',
    'That is not a valid address.',
    'Use a ws://, wss://, http:// or https:// address.',
    'Enter the access token.',
    "Hosted-relay links aren't supported in this build. Use your server's direct address and token.",
  );
  static const ar = ConnectStrings._(
    'اتصل بالخادم',
    'اكتب عنوان خادم Reev ورمز الدخول.',
    'عنوان الخادم',
    'wss://host:port',
    'رمز الدخول',
    'Origin (اختياري)',
    'https://host',
    'اتصال',
    'اكتب عنوان الخادم.',
    'العنوان ده مش صالح.',
    'استخدم عنوان بيبدأ بـ ws:// أو wss:// أو http:// أو https://.',
    'اكتب رمز الدخول.',
    'روابط الريلاي المستضاف مش مدعومة في النسخة دي. استخدم العنوان المباشر للخادم والرمز.',
  );

  static ConnectStrings of(BuildContext c) =>
      Localizations.localeOf(c).languageCode == 'ar' ? ar : en;
}

/// Direct-connect form: server URL (ws/wss), access token, optional origin.
/// Relay-v2 pairing links are detected and rejected with a clear message.
class ConnectScreen extends StatefulWidget {
  const ConnectScreen({
    super.key,
    required this.clientId,
    required this.onConnect,
    this.initial,
  });
  final String clientId;
  final HubConnection? initial;
  final void Function(HubConnection) onConnect;
  @override
  State<ConnectScreen> createState() => _ConnectScreenState();
}

class _ConnectScreenState extends State<ConnectScreen> {
  late final _url = TextEditingController(text: widget.initial?.uri.toString() ?? '');
  late final _token = TextEditingController(text: widget.initial?.token ?? '');
  late final _origin = TextEditingController(text: widget.initial?.origin ?? '');
  String? _error;

  @override
  void dispose() {
    _url.dispose();
    _token.dispose();
    _origin.dispose();
    super.dispose();
  }

  void _submit() {
    final s = ConnectStrings.of(context);
    final parsed = parseServerUrl(_url.text);
    final String? err = switch (parsed) {
      ConnectRelayUnsupported() => s.relay,
      ConnectInvalid(:final reason) => switch (reason) {
          'empty' => s.errEmpty,
          'scheme' => s.errScheme,
          _ => s.errUrl,
        },
      ConnectOk() => _token.text.trim().isEmpty ? s.errToken : null,
    };
    if (err != null) {
      setState(() => _error = err);
      return;
    }
    final origin = _origin.text.trim();
    widget.onConnect(HubConnection(
      uri: (parsed as ConnectOk).uri,
      token: _token.text.trim(),
      clientId: widget.clientId,
      origin: origin.isEmpty ? null : origin,
    ));
  }

  @override
  Widget build(BuildContext context) {
    final s = ConnectStrings.of(context);
    final colors = context.colors;
    final type = context.typography;
    Widget label(String t) => Padding(
          padding: const EdgeInsetsDirectional.only(start: 4, bottom: 6, top: 14),
          child: Text(t, style: type.sm.copyWith(color: colors.foregroundSubtle)),
        );
    return ColoredBox(
      color: colors.background,
      child: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 440),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Semantics(
                    header: true,
                    child: Text(s.title, style: type.xl.copyWith(color: colors.foreground)),
                  ),
                  const SizedBox(height: 6),
                  Text(s.subtitle, style: type.sm.copyWith(color: colors.foregroundSubtle)),
                  label(s.url),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    // Merge so the text field node itself carries the
                    // label/hint (the visual label is a sibling Text).
                    child: MergeSemantics(
                      child: Semantics(
                        label: s.url,
                        hint: s.urlHint,
                        child: ReevTextField(
                          key: const ValueKey('connect.url'),
                          controller: _url,
                          hint: s.urlHint,
                          onSubmitted: (_) => _submit(),
                        ),
                      ),
                    ),
                  ),
                  label(s.token),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: MergeSemantics(
                      child: Semantics(
                        label: s.token,
                        child: ReevTextField(
                          key: const ValueKey('connect.token'),
                          controller: _token,
                          obscureText: true,
                          onSubmitted: (_) => _submit(),
                        ),
                      ),
                    ),
                  ),
                  label(s.origin),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: MergeSemantics(
                      child: Semantics(
                        label: s.origin,
                        hint: s.originHint,
                        child: ReevTextField(
                          key: const ValueKey('connect.origin'),
                          controller: _origin,
                          hint: s.originHint,
                          mobileInputSafe: false,
                          onSubmitted: (_) => _submit(),
                        ),
                      ),
                    ),
                  ),
                  if (_error != null)
                    Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: Semantics(
                        liveRegion: true,
                        child: Text(_error!,
                            key: const ValueKey('connect.error'),
                            style: type.sm.copyWith(color: colors.destructive)),
                      ),
                    ),
                  const SizedBox(height: 20),
                  // 48dp minimum tap target (Android a11y); visual height
                  // grows from the button's own 44.
                  ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: 48),
                    child: ReevButton(
                      key: const ValueKey('connect.submit'),
                      label: s.connect,
                      onPressed: _submit,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
