/// The AskUserQuestion auto-resolution switch's wire types.
///
/// The engine seeds this switch from `<files>/agent/settings.json` when a session starts and reads it
/// live after that (inproc.rs:14-18 -> `auto_resolution().initialize`, and the route's apply hook ->
/// `set_enabled`). The app reads and writes that same file through a hub route; these types are the
/// contract between the settings package (which draws the row) and the app (which owns the HTTP call),
/// so the package does not have to know about a hub.
library;

/// What the settings file holds, and whether the file holds it or the engine is on its default.
class AskAutoResolutionValue {
  const AskAutoResolutionValue({
    required this.enabled,
    required this.isDefault,
  });

  final bool enabled;

  /// True when the file has no key and the value is the engine's default (on). The row words this
  /// differently from a value the person chose: a default is an absence, a setting is a decision.
  final bool isDefault;
}

/// The route refused the value and said why in [message].
class AskAutoResolutionRejected implements Exception {
  const AskAutoResolutionRejected(this.message);
  final String message;
}

/// The route is not there (503) or the hub did not answer at all. Distinct from a refusal on
/// purpose: "cannot save right now" and "that value is not allowed" are two different sentences.
class AskAutoResolutionUnavailable implements Exception {
  const AskAutoResolutionUnavailable();
}

/// Reads with null, writes with the wanted value. Implemented in the app over the hub route; a test
/// passes a closure.
typedef AskAutoResolutionWire =
    Future<AskAutoResolutionValue> Function(bool? enabled);
