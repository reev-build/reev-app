/// The permission-timeout setting's wire types.
///
/// The engine reads `permissionTimeoutSeconds` from the settings file (default
/// 120, accepted range 30-3600, inproc.rs:11-21). The app reads and writes it
/// through a hub route; these types are the contract between the settings
/// package (which draws the row) and the app (which owns the HTTP call), so the
/// package does not have to know about a hub.
library;

const int permissionTimeoutMinSeconds = 30;
const int permissionTimeoutMaxSeconds = 3600;
const int permissionTimeoutDefaultSeconds = 120;

/// What the route said the file holds.
class PermissionTimeoutValue {
  const PermissionTimeoutValue({
    required this.seconds,
    required this.isDefault,
  });

  final int seconds;

  /// True when the file has no key and the number is the engine's default.
  /// The row words this differently from a value the person set: a default is an
  /// absence, a setting is a decision.
  final bool isDefault;
}

/// The route refused the number, and said why. [min] and [max] are what it
/// echoed, so the row can show the range without assuming it.
class PermissionTimeoutRejected implements Exception {
  const PermissionTimeoutRejected({
    required this.message,
    required this.min,
    required this.max,
    required this.value,
  });
  final String message;
  final int min;
  final int max;
  final int value;
}

/// The route is not there (503) or the hub did not answer. Distinct from a
/// refusal on purpose: "cannot save right now" and "that number is not allowed"
/// are two different sentences to a person.
class PermissionTimeoutUnavailable implements Exception {
  const PermissionTimeoutUnavailable();
}

/// Reads with null, writes with a number. Implemented in the app over the hub
/// route; a test passes a closure.
typedef PermissionTimeoutWire =
    Future<PermissionTimeoutValue> Function(int? seconds);
