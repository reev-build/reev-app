import 'package:flutter/foundation.dart';

import 'runtime_channel.dart' show HubStartFailure;

/// Why the embedded hub is not running, or null when it started (or was never
/// attempted). Set by startEmbeddedHub; read by the bootstrap so a failed
/// start shows a real state instead of silently adopting a saved connection.
/// Holds a native/diagnostic reason only: never a token.
final ValueNotifier<String?> embeddedStartError = ValueNotifier<String?>(null);

/// Why the last embedded start failed, as a kind (null when it did not fail).
/// Set together with [embeddedStartError]; the text is a diagnostic, this is
/// what the UI branches on.
final ValueNotifier<HubStartFailure?> embeddedStartFailure =
    ValueNotifier<HubStartFailure?>(null);
