import 'package:flutter/foundation.dart';

/// Why the embedded hub is not running, or null when it started (or was never
/// attempted). Set by startEmbeddedHub; read by the bootstrap so a failed
/// start shows a real state instead of silently adopting a saved connection.
/// Holds a native/diagnostic reason only: never a token.
final ValueNotifier<String?> embeddedStartError = ValueNotifier<String?>(null);
