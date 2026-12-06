/// The 2P pool idle-window setting's wire types.
///
/// The worker reads `dbPoolIdleMinutes` from `<files>/agent/settings.json` and re-reads it at every
/// idle check, so a write lands on the next request with nothing to notify
/// (backend/crates/reev-services/src/db_profile.rs:10, backend/crates/reev-protocol/src/settings_file.rs:292-410:
/// integer minutes, default 90, accepted 0..=1440, and 0 means never close by age).
///
/// The app reads and writes it through `/api/mobile/db-pool-idle`
/// (backend/crates/reev-protocol/src/http_routes.rs:398 write, :461 read). These types are the
/// contract between the settings package, which draws the row, and the app, which owns the HTTP call,
/// so the package does not have to know about a hub.
library;

const int dbPoolIdleMinMinutes = 0;
const int dbPoolIdleMaxMinutes = 1440;
const int dbPoolIdleDefaultMinutes = 90;

/// What the route said the file holds.
class DbPoolIdleValue {
  const DbPoolIdleValue({
    required this.minutes,
    required this.isDefault,
    this.neverCloses = false,
    this.min = dbPoolIdleMinMinutes,
    this.max = dbPoolIdleMaxMinutes,
    this.defaultMinutes = dbPoolIdleDefaultMinutes,
    this.fault,
  });

  final int minutes;

  /// True when the file holds no usable key and [minutes] is the worker's default. A default is an
  /// absence, a setting is a decision, and the row words them differently.
  final bool isDefault;

  /// The file stores 0: the pool never closes a connection by age.
  final bool neverCloses;

  /// The range the route echoed, so the row never assumes it.
  final int min;
  final int max;
  final int defaultMinutes;

  /// Set when the file holds a value the rule cannot use (`settings.dbPoolIdle.unusable`). [minutes]
  /// is then the default, and the row says the stored value was ignored rather than showing a number
  /// the person never chose as if it were theirs.
  final String? fault;
}

/// The route refused the number and said why. [min] and [max] are what it echoed, and [value] is what
/// was asked for: it is never clamped on the way through.
class DbPoolIdleRejected implements Exception {
  const DbPoolIdleRejected({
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

/// The route is not there (503), the file could not be written (409/500), or the hub did not answer.
/// Distinct from a refusal on purpose: "cannot save right now" and "that number is not allowed" are
/// two different sentences to a person.
class DbPoolIdleUnavailable implements Exception {
  const DbPoolIdleUnavailable();
}

/// Reads with null, writes with a number. Implemented in the app over the hub route; a test passes a
/// closure.
typedef DbPoolIdleWire = Future<DbPoolIdleValue> Function(int? minutes);
