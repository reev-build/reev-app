import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import 'l10n/app_localization.dart';
import 'shell/connection.dart';
import 'perf/perf_trace.dart';
import 'shell/connection_store.dart';

/// Where the launch actually is. The splash names these steps with the startup
/// strings the app already ships, so nothing here invents user-facing text.
enum LaunchPhase { preparing, startingServices, waiting, ready, failed }

/// What [ReevLaunch.boot] hands back once the hub is reachable.
class LaunchReady {
  const LaunchReady({required this.repo, this.connection});
  final ConnectionRepository repo;

  /// The embedded hub connection, or null when the app runs against a saved
  /// connection / the connect screen (demo, non-Android, failed start).
  final HubConnection? connection;
}

/// Starts everything the app needs, reporting each step as it begins, and
/// reporting the saved language the moment it can be read if it was not known
/// before the first frame.
typedef LaunchBoot = Future<LaunchReady> Function(
    void Function(LaunchPhase phase) onPhase,
    void Function(Locale locale) onLocale);

/// Milliseconds from the top of main() to the first painted frame. Set once;
/// read by the first-frame log and by tests.
final ValueNotifier<int?> firstFrameMs = ValueNotifier<int?>(null);

/// Paints the first frame, then starts the hub.
///
/// main() used to await the embedded hub before calling runApp, and the
/// runtime channel waits up to 20 s for it, so a cold start was a blank window
/// with no splash: on a slow start the user saw nothing, then an error screen
/// instead of an app. Now the frame paints immediately and this widget reports
/// the step the launch is on, with elapsed seconds, and turns into a failure
/// state carrying the real reason the moment the runtime reports one.
class ReevLaunch extends StatefulWidget {
  const ReevLaunch({
    super.key,
    required this.boot,
    required this.readyBuilder,
    this.startedAt,
    this.initialLocale,
  });

  final LaunchBoot boot;

  /// The language saved in the app's preferences, read before the first frame
  /// so the splash is already in the user's language instead of the phone's.
  /// Null when the preference could not be read yet: the boot then reports it
  /// through onLocale and the splash rebuilds once.
  final Locale? initialLocale;

  /// Built once the launch is ready. main() passes ReevBootstrap; a test can
  /// pass anything.
  final Widget Function(LaunchReady ready) readyBuilder;

  /// Stopwatch started at the top of main(): the first-frame log measures from
  /// there, so it covers everything main() does before runApp.
  final Stopwatch? startedAt;

  @override
  State<ReevLaunch> createState() => _ReevLaunchState();
}

class _ReevLaunchState extends State<ReevLaunch> {
  LaunchPhase _phase = LaunchPhase.preparing;
  LaunchReady? _ready;
  late Locale? _locale = widget.initialLocale;
  String? _error;
  Duration _elapsed = Duration.zero;
  Timer? _ticker;
  bool _loggedFirstFrame = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_loggedFirstFrame) return;
      _loggedFirstFrame = true;
      final sw = widget.startedAt;
      if (sw == null) return;
      final ms = sw.elapsedMilliseconds;
      firstFrameMs.value = ms;
      if (kPerfEnabled) PerfTrace.instance.mark('first_frame');
      debugPrint('REEV first frame: $ms ms after main()');
    });
    _ticker = Timer.periodic(const Duration(milliseconds: 250), (_) {
      if (!mounted) return;
      final sw = widget.startedAt;
      if (sw == null) return;
      setState(() => _elapsed = sw.elapsed);
    });
    _boot();
  }

  @override
  void dispose() {
    _ticker?.cancel();
    super.dispose();
  }

  Future<void> _boot() async {
    if (mounted) {
      setState(() {
        _phase = LaunchPhase.preparing;
        _error = null;
        _ready = null;
      });
    }
    try {
      final ready = await widget.boot((phase) {
        if (!mounted || _ready != null) return;
        setState(() => _phase = phase);
      }, (locale) {
        // One rebuild, and only when the language actually changed: the
        // preference arrived after the first frame, which is the fallback case.
        if (!mounted || _ready != null || _locale?.languageCode == locale.languageCode) {
          return;
        }
        setState(() => _locale = locale);
      });
      if (!mounted) return;
      setState(() {
        _ready = ready;
        _phase = LaunchPhase.ready;
      });
      _ticker?.cancel();
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _phase = LaunchPhase.failed;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final ready = _ready;
    if (ready != null) return widget.readyBuilder(ready);
    return LaunchSplash(
      phase: _phase,
      elapsed: _elapsed,
      error: _error,
      locale: _locale,
      onRetry: _phase == LaunchPhase.failed ? _boot : null,
    );
  }
}

/// The launch screen: the wordmark, the step the launch is on, how long it has
/// been there, and, on failure, the reason and a retry. No spinner that lies
/// about progress, and no "please wait" that hides a failure.
class LaunchSplash extends StatelessWidget {
  const LaunchSplash({
    super.key,
    required this.phase,
    this.elapsed = Duration.zero,
    this.error,
    this.locale,
    this.onRetry,
  });

  final LaunchPhase phase;
  final Duration elapsed;
  final String? error;

  /// The app's saved language. Null only when it could not be read before the
  /// first frame; the platform locale resolves it then.
  final Locale? locale;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    // Its own MaterialApp: the real one is built by ReevApp inside the
    // bootstrap, which does not exist yet at first frame. Same delegates and
    // the same default locale resolution, so the splash is already in the
    // user's language and direction.
    return MaterialApp(
      title: 'REEV',
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiDark(),
      locale: locale,
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      localeResolutionCallback: (l, supported) => supported.firstWhere(
        (s) => s.languageCode == l?.languageCode,
        orElse: () => AppL10n.defaultLocale,
      ),
      home: Builder(builder: (context) => _body(context, ReevL10n.of(context))),
    );
  }

  Widget _body(BuildContext context, ReevL10n r) {
    final colors = context.colors;
    final failed = phase == LaunchPhase.failed;
    final label = switch (phase) {
      LaunchPhase.preparing => r.startupGlobalStarting,
      LaunchPhase.startingServices => r.startupGlobalStartingServices,
      LaunchPhase.waiting => r.startupGlobalStartingServices,
      LaunchPhase.ready => r.startupGlobalReady,
      LaunchPhase.failed => r.startupGlobalFailed,
    };
    return Directionality(
      textDirection: Directionality.of(context),
      // A Material, not a bare ColoredBox: this screen is painted before the
      // app's own MaterialApp exists, so without it every line of text here is
      // drawn with Flutter's debug marker for text outside a Material (red,
      // double-underlined) - the first frame of a debug build, and the first
      // thing anyone sees. The colour is the same one the box carried.
      child: Material(
        color: colors.background,
        child: Center(
          child: Padding(
            padding: const EdgeInsets.all(ReevSpacing.s6),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.center,
              children: [
                Text('REEV', style: context.typography.settingsTitleLg),
                const SizedBox(height: ReevSpacing.s4),
                Text(label, style: context.typography.base),
                if (!failed) ...[
                  const SizedBox(height: ReevSpacing.s2),
                  // Elapsed seconds: the only progress this launch can state
                  // without inventing a percentage.
                  Text('${elapsed.inSeconds}s',
                      style: context.typography.sm
                          .copyWith(color: colors.foregroundSubtle)),
                  const SizedBox(height: ReevSpacing.s4),
                  Text(r.startupGlobalHelp,
                      textAlign: TextAlign.center,
                      style: context.typography.sm
                          .copyWith(color: colors.foregroundSubtle)),
                ],
                if (failed) ...[
                  const SizedBox(height: ReevSpacing.s3),
                  // A launch failure has no typed kind: it is whatever the boot
                  // threw. So the reader gets one sentence, and the wire text is
                  // kept behind a tap instead of being the message - an English
                  // exception as the sentence is not a message, and the person
                  // who reports the failure can still read it.
                  Text(r.startupGlobalFailedReason,
                      key: const Key('launch-failed-sentence'),
                      textAlign: TextAlign.center,
                      style: context.typography.base),
                  if (error != null) ...[
                    const SizedBox(height: ReevSpacing.s2),
                    _LaunchFailureDetails(reason: error!),
                  ],
                  const SizedBox(height: ReevSpacing.s4),
                  if (onRetry != null)
                    TextButton(onPressed: onRetry, child: Text(r.commonRetry)),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// The raw launch failure, behind a tap. The sentence above it is what every
/// reader gets; this is for the one who is going to report it, and it keeps the
/// direction the exception was written in.
class _LaunchFailureDetails extends StatefulWidget {
  const _LaunchFailureDetails({required this.reason});

  final String reason;

  @override
  State<_LaunchFailureDetails> createState() => _LaunchFailureDetailsState();
}

class _LaunchFailureDetailsState extends State<_LaunchFailureDetails> {
  bool _details = false;

  @override
  Widget build(BuildContext context) {
    final r = ReevL10n.of(context);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        // A tap, not a hover: this is a phone. Secondary to the retry beside it:
        // on a failure screen there is one obvious move, and the reason is not
        // it - so the toggle is dimmer and a step smaller than the retry.
        TextButton(
          key: const Key('launch-error-details-toggle'),
          onPressed: () => setState(() => _details = !_details),
          style: TextButton.styleFrom(
            foregroundColor: context.colors.foregroundSubtle,
            textStyle: context.typography.sm,
          ),
          child: Text(r.runtimeErrorDetails),
        ),
        if (_details)
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 320),
            child: Directionality(
              textDirection: TextDirection.ltr,
              child: Text(
                widget.reason,
                key: const Key('launch-error-reason'),
                textAlign: TextAlign.center,
                style: context.typography.sm
                    .copyWith(color: context.colors.foregroundSubtle),
              ),
            ),
          ),
      ],
    );
  }
}
