/// GenUiCard: renders a validated ::visualize reference as a sandboxed
/// WebView (option B of the gen-ui spec v2), wrapped in the kit's
/// ReevGenUiWebCard frame. The pane owns the WebView and the bridge; the
/// shell/hub supplies [GenUiHost] (documents, state store, follow-up send,
/// link opener).
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/strings.dart';
import '../logic/gen_ui_bridge.dart';
import '../logic/gen_ui_contract.dart';
import '../logic/gen_ui_wrapper.dart';
import 'gen_ui_webview.dart';
import 'group_open_memo.dart';

/// Everything the card needs from the host app. The hub implements this.
abstract class GenUiHost {
  /// Reads the fragment through the confined hub file service. Returns the
  /// (possibly normalized) path and the HTML fragment, or throws.
  Future<({String path, String html})> readDocument(GenUiStateTarget target);

  /// Latest stored widget state for this target, or null.
  Future<Object?> getState(GenUiStateTarget target);

  /// Persists a validated widget state.
  Future<void> setState(GenUiStateTarget target, GenUiWidgetState state);

  /// Notifies state changes for this target (durable, cross-instance).
  Stream<GenUiWidgetState?> onStateChanged(GenUiStateTarget target);

  /// True when the session binding can send (not read-only/stale/hidden).
  bool get canSendFollowUp;

  /// Sends the follow-up as a USER message tagged source.kind "genUi".
  Future<void> sendFollowUp(
      GenUiStateTarget target, String prompt, String? title);

  /// Platform opener for validated http(s) links.
  Future<void> openExternal(String url);

  /// Whether the device is online (the sandbox allows CDN scripts; offline
  /// with no cached library shows the library-missing state).
  bool get online;
}

/// Keeps at most [maxLive] WebViews mounted; further cards park their
/// WebView and re-acquire on visibility (spec: 1-2 live, rest snapshotted;
/// snapshot capture needs native support, see report).
class GenUiLiveRegistry {
  GenUiLiveRegistry({this.maxLive = 2});
  final int maxLive;
  final List<Object> _live = [];

  bool tryAcquire(Object token) {
    if (_live.contains(token)) return true;
    if (_live.length >= maxLive) return false;
    _live.add(token);
    return true;
  }

  void release(Object token) => _live.remove(token);
}

class GenUiCard extends StatefulWidget {
  const GenUiCard({
    super.key,
    required this.reference,
    required this.target,
    required this.host,
    this.registry,
    this.finalPreview = false,
    this.webViewFactory = createGenUiWebView,
  });

  final GenUiReference reference;

  /// Scope (workspace + session) + path + instance key.
  final GenUiStateTarget target;
  final GenUiHost host;
  final GenUiLiveRegistry? registry;

  /// §33.11: the last ui card of a completed reply gets the preview badge.
  final bool finalPreview;

  /// WebView construction seam: tests inject a fake, the app gets the real
  /// platform WebView.
  final GenUiWebViewFactory webViewFactory;

  @override
  State<GenUiCard> createState() => _GenUiCardState();
}

class _GenUiCardState extends State<GenUiCard> implements GenUiBridgeDelegate {
  GenUiBridgeHost? _bridge;
  GenUiWebViewHandle? _webView;
  Timer? _touchWindow;
  DateTime _lastTouch = DateTime.fromMillisecondsSinceEpoch(0);
  bool _expanded = false;
  bool _live = false;
  GroupOpenStore? _memo;
  String get _memoKey => 'genui:${buildGenUiStateKey(widget.target)}';
  String? _error;
  Object? _storedState;
  StreamSubscription<GenUiWidgetState?>? _stateSub;

  GenUiLiveRegistry get _registry => widget.registry ?? _sharedRegistry;
  static final _sharedRegistry = GenUiLiveRegistry();

  @override
  void initState() {
    super.initState();
    // The expanded flag lived in this State, so a row the lazy list disposed
    // brought an expanded card back collapsed. Same memo the turn groups and
    // the computer-use group use.
    _memo = GroupOpenMemo.maybeOf(context);
    final saved = _memo?.get(_memoKey);
    if (saved != null) _expanded = saved.open;
    _acquire();
  }

  @override
  void didUpdateWidget(GenUiCard oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.target.path != widget.target.path ||
        oldWidget.target.sessionId != widget.target.sessionId) {
      _teardown();
      _acquire();
    }
  }

  Future<void> _acquire() async {
    if (!_registry.tryAcquire(this)) {
      setState(() => _live = false);
      return;
    }
    _live = true;
    try {
      final document = await widget.host.readDocument(widget.target);
      _storedState = await widget.host.getState(widget.target);
      if (!mounted) return;
      _stateSub = widget.host.onStateChanged(widget.target).listen((state) {
        _storedState = state?.toJson();
        _bridge?.pushHostContext();
      });
      final direction = Directionality.of(context) == TextDirection.rtl
          ? TextDirectionLike.rtl
          : TextDirectionLike.ltr;
      final colors = context.colors;
      final styleVariables = <String, String>{
        '--gen-ui-foreground': _hex(colors.foreground),
        '--gen-ui-card': _hex(colors.card),
        '--gen-ui-border': _hex(colors.border),
        '--gen-ui-primary': _hex(colors.primary),
      };
      final html = buildGenUiWrapperHtml(
        fragment: document.html,
        theme: Theme.of(context).brightness == Brightness.dark
            ? 'dark'
            : 'light',
        direction: direction,
        styleVariables: styleVariables,
        title: widget.reference.title,
      );
      _webView = widget.webViewFactory(
        html: html,
        onGuestMessage: (payload) => _bridge?.handleGuestMessage(payload),
        onCrash: () => _bridge?.crash(),
        onTouch: () => _lastTouch = DateTime.now(),
        onNavigationBlocked: (_) {},
      );
      _bridge = GenUiBridgeHost(
        delegate: this,
        send: (message) =>
            _webView?.runJavaScript(genUiDeliverStatement(message)),
        onChanged: () => mounted ? setState(() {}) : null,
      );
      if (mounted) setState(() {});
    } catch (error) {
      if (mounted) {
        setState(() {
          _error = error.toString();
          _live = true; // keep the slot to show the error frame
        });
      }
    }
  }

  String _hex(Color color) =>
      '#${color.toARGB32().toRadixString(16).padLeft(8, '0').substring(2)}';

  void _teardown() {
    _stateSub?.cancel();
    _bridge?.dispose();
    _webView?.dispose();
    _bridge = null;
    _webView = null;
    _registry.release(this);
  }

  @override
  void dispose() {
    _teardown();
    _touchWindow?.cancel();
    super.dispose();
  }

  // --- GenUiBridgeDelegate -------------------------------------------------

  @override
  String get theme =>
      Theme.of(context).brightness == Brightness.dark ? 'dark' : 'light';

  @override
  Map<String, String> get styleVariables {
    final colors = context.colors;
    return {
      '--gen-ui-foreground': _hex(colors.foreground),
      '--gen-ui-card': _hex(colors.card),
      '--gen-ui-border': _hex(colors.border),
      '--gen-ui-primary': _hex(colors.primary),
    };
  }

  @override
  Object? get storedState => _storedState;

  @override
  Future<void> saveState(GenUiWidgetState state) =>
      widget.host.setState(widget.target, state);

  @override
  bool get canSendFollowUp => widget.host.canSendFollowUp;

  @override
  Future<void> sendFollowUp(String prompt, String? title) =>
      widget.host.sendFollowUp(widget.target, prompt, title);

  @override
  Future<void> openExternal(String url) => widget.host.openExternal(url);

  @override
  bool consumeUserGesture() =>
      DateTime.now().difference(_lastTouch) < const Duration(seconds: 1);

  @override
  Future<String?> confirmFollowUp(String prompt) async {
    final s = PaneStrings.of(context);
    final controller = TextEditingController(text: prompt);
    final result = await showReevSheet<String>(
      context: context,
      builder: (sheetContext) => ReevSheet(
        title: Text(s.t('genUiConfirm')),
        child: TextField(
          key: const Key('gen-ui-follow-up-field'),
          controller: controller,
          maxLines: 6,
          minLines: 3,
          autofocus: true,
        ),
        actions: [
          ReevButton(
            label: s.t('cancel'),
            variant: ReevButtonVariant.ghost,
            onPressed: () => Navigator.of(sheetContext).pop(),
          ),
          ReevButton(
            key: const Key('gen-ui-follow-up-send'),
            label: s.t('send'),
            onPressed: () =>
                Navigator.of(sheetContext).pop(controller.text),
          ),
        ],
      ),
    );
    controller.dispose();
    return result;
  }

  @override
  Future<bool> confirmOpenLink(String url) async {
    final s = PaneStrings.of(context);
    final result = await showReevSheet<bool>(
      context: context,
      builder: (sheetContext) => ReevSheet(
        title: Text(s.t('genUiOpenLink')),
        child: Text(url,
            style: TextStyle(fontSize: 13, color: context.colors.foregroundSubtle)),
        actions: [
          ReevButton(
            label: s.t('cancel'),
            variant: ReevButtonVariant.ghost,
            onPressed: () => Navigator.of(sheetContext).pop(false),
          ),
          ReevButton(
            key: const Key('gen-ui-open-link-go'),
            label: s.t('genUiOpenLinkGo'),
            onPressed: () => Navigator.of(sheetContext).pop(true),
          ),
        ],
      ),
    );
    return result ?? false;
  }

  // --- build ---------------------------------------------------------------

  @override
  Widget build(BuildContext context) {
    final s = PaneStrings.of(context);
    final snapshot = _bridge?.snapshot ?? const GenUiBridgeSnapshot();
    final labels = ReevGenUiWebLabels(
      loadingLabel: s.t('genUiLoading'),
      errorTitle: s.t('genUiFailed'),
      retryLabel: s.t('retry'),
      libraryMissingTitle: s.t('genUiOffline'),
      libraryMissingBody: s.t('genUiOfflineBody'),
      snapshotLabel: s.t('genUiSnapshot'),
      expandLabel: s.t('genUiExpand'),
      collapseLabel: s.t('genUiCollapse'),
    );
    final ReevGenUiWebState state;
    Widget? child;
    if (_error != null || snapshot.phase == GenUiPhase.error) {
      state = ReevGenUiWebState.error;
    } else if (!widget.host.online) {
      state = ReevGenUiWebState.libraryMissing;
    } else if (!_live || _webView == null) {
      state = ReevGenUiWebState.loading;
    } else {
      state = ReevGenUiWebState.content;
      child = Listener(
        onPointerDown: (_) => _lastTouch = DateTime.now(),
        child: _webView!.build(context),
      );
    }
    final height = snapshot.height.toDouble().clamp(240.0, 10000.0);
    return ReevGenUiWebCard(
      key: Key('gen-ui-card-${widget.reference.path}'),
      state: state,
      labels: labels,
      title: widget.reference.title ?? s.t('genUiTitle'),
      errorDetail: _error ?? snapshot.error,
      onRetry: () {
        setState(() => _error = null);
        _teardown();
        _acquire();
      },
      expanded: _expanded,
      onExpandChanged: (value) {
        setState(() => _expanded = value);
        _memo?.set(_memoKey, open: _expanded, userTouched: true);
      },
      collapsedHeight: _expanded ? 560 : height,
      expandedHeight: 560,
      child: child,
    );
  }
}
