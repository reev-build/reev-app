import 'package:flutter/foundation.dart' show debugPrint;
import 'package:reev_l10n/reev_l10n.dart';

/// A failed share as the user reads it: the sentence, and what the sheet lets
/// them do next.
class ShareFailure {
  const ShareFailure({this.text, this.stillWorking = false, this.canRetry = true});

  /// The sentence to show, or null when this code has no honest sentence in
  /// the app: the sheet then shows its generic line instead of a cause nobody
  /// verified.
  final String? text;

  /// The service is still checking (`safety_check_pending`). Not a failure and
  /// not shown as one: the hub polls it to a verdict (service.rs:1498), so the
  /// sheet says it is working rather than offering a retry.
  final bool stillWorking;

  /// False when pressing Share again is not the fix (a safety rejection, or a
  /// check still running). The button goes inert instead of inviting the same
  /// request a second time.
  final bool canRetry;
}

/// Codes the conversation-share hub really raises, mapped to the sentences the
/// app already carries. The list is the fault set of
/// `backend/crates/reev-services/src/conversation_share/api.rs:566-584` plus
/// the codes the service, hub and bridge sites raise around it. Codes that are
/// in that set but have no sentence here (unsupported_schema_version,
/// unsafe_structure, fault.service.share, fault.service.notSupported,
/// fault.bridge.badResult, fault.connection.closed) keep the generic line on
/// purpose: a wrong specific is worse than an honest generic.
///
/// `disclosure_required` is the one failure whose right answer is an action,
/// not a retry: the sentence says confirm the review and share again, and the
/// sheet leaves the tick and the button in the user's hands.
ShareFailure shareFailureFor(ReevL10n l, Object? error) {
  final raw = error?.toString().trim() ?? '';
  if (raw.isEmpty) return const ShareFailure();
  debugPrint('[reev.share] failed: $raw');
  switch (_codeOf(raw)) {
    // --- still working -----------------------------------------------------
    case '3215':
    case 'safety_check_pending':
      return const ShareFailure(stillWorking: true, canRetry: false);

    // --- refused on purpose: retrying is not the fix -----------------------
    case '3216':
    case 'safety_check_rejected':
      return ShareFailure(
          text: l.conversationShareErrorSafetyCheckRejected, canRetry: false);

    // --- a request the hub refused ----------------------------------------
    case '3001':
    case '3204':
    case 'invalid_contract':
      return ShareFailure(text: l.conversationShareErrorInvalidContract);
    case '3002':
    case 'rate_limited':
      return ShareFailure(text: l.conversationShareErrorRateLimited);
    case '3200':
    case 'feature_disabled':
      return ShareFailure(text: l.conversationShareErrorFeatureDisabled);
    case '3201':
    case '3213':
    case 'authentication_required':
      return ShareFailure(text: l.conversationShareErrorAuthenticationRequired);
    case '3205':
    case 'invalid_conversation':
      return ShareFailure(text: l.conversationShareErrorInvalidConversation);
    case '3206':
    case 'disclosure_required':
      return ShareFailure(text: l.conversationShareErrorDisclosureRequired);
    case '3208':
    case 'artifact_not_allowed':
      return ShareFailure(text: l.conversationShareErrorArtifactNotAllowed);
    case '3209':
    case 'limit_exceeded':
      return ShareFailure(text: l.conversationShareErrorLimitExceeded);
    case '3210':
    case 'upload_incomplete':
      return ShareFailure(text: l.conversationShareErrorUploadFailed);
    case '3211':
    case 'not_found':
      return ShareFailure(text: l.conversationShareErrorPreparationNotFound);
    case '3212':
    case 'expired':
      return ShareFailure(text: l.conversationShareErrorPreparationExpired);
    case '3217':
    case 'safety_check_unavailable':
      return ShareFailure(text: l.conversationShareErrorSafetyCheckUnavailable);
    // --- hub-level codes the share path can hit before the service does ---
    case 'NOT_SIGNED_IN':
      return ShareFailure(text: l.hubErrorNotSignedIn);
    case 'invalid_selection':
      return ShareFailure(text: l.conversationShareErrorInvalidSelection);
    case 'fault.service.unavailable':
      return ShareFailure(text: l.conversationShareErrorServiceUnavailable);
  }
  return const ShareFailure();
}

/// The code inside an error string. The hub sends `reev.error.<CODE>` (marker
/// form), some sites raise a bare `fault.*` name, and a few raise the numeric
/// id alone, so all three are read. Nothing else is guessed from prose.
String? _codeOf(String raw) {
  const marker = 'reev.error.';
  final at = raw.indexOf(marker);
  if (at >= 0) {
    final rest = raw.substring(at + marker.length);
    final end = rest.indexOf(RegExp(r'[^A-Za-z0-9_.]'));
    final code = end < 0 ? rest : rest.substring(0, end);
    if (code.isNotEmpty) return code;
  }
  for (final name in _snakeNames) {
    if (raw.contains(name)) return name;
  }
  final fault = RegExp(r'fault\.[a-z]+(?:\.[A-Za-z]+)+').firstMatch(raw);
  if (fault != null) return fault.group(0);
  final num = RegExp(r'\b3\d{3}\b').firstMatch(raw);
  return num?.group(0);
}

/// Names raised without the marker prefix.
const _snakeNames = [
  'safety_check_pending',
  'safety_check_rejected',
  'safety_check_unavailable',
  'disclosure_required',
  'invalid_selection',
  'invalid_contract',
  'invalid_conversation',
  'artifact_not_allowed',
  'upload_incomplete',
  'limit_exceeded',
  'rate_limited',
  'feature_disabled',
  'authentication_required',
  'not_found',
  'expired',
];
