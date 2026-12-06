import 'package:reev_l10n/reev_l10n.dart';

/// Certificate-trust words as they appear in the hub's error text. Matched on
/// tokens rather than whole messages because the wrapper ("connection_failed:
/// ") is stable and the TLS library's wording is not.
const _certTokens = <String>[
  'certificate',
  'ca cert',
  'unknown issuer',
  'invalid peer',
  'handshake',
  'self-signed',
  'self signed',
  'webpki',
  'tls alert',
];

/// True when a failed 2P database connection failed on certificate trust
/// rather than on credentials, reachability or SQL.
bool isDbCertificateFailure(String? raw) {
  if (raw == null) return false;
  final s = raw.toLowerCase();
  return _certTokens.any(s.contains);
}

/// The line under "Test connection" for a failed connection.
///
/// The hub sends the TLS stack's own sentence ("no usable CA certificates
/// found in the platform trust store", a handshake `InvalidCertificate`
/// reason, a hostname mismatch). A reader cannot act on any of it, so a
/// certificate failure gets a sentence that says what happened and what to do
/// instead. Every other failure keeps the hub's text: it names the host, the
/// login or the query, and that detail is worth showing as it arrived.
String dbTestFailureText(ReevL10n l, String? raw) {
  if (raw == null || raw.trim().isEmpty) return l.settingsDbTestFailed;
  if (isDbCertificateFailure(raw)) return l.settingsDbTestCertFailed;
  return '${l.settingsDbTestFailed}: $raw';
}
