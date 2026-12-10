/// The personalization document's wire types.
///
/// The engine puts `<files>/.zcode/AGENTS.md` first in every session's system prompt
/// (`instr_glue.rs::project_instructions` -> `reev_extensions::instructions::load_order`), so this
/// file is the person's standing instructions for every conversation. The app reads and writes it
/// through a hub route; these types are the contract between the settings package (which draws the
/// editor) and the app (which owns the HTTP call), so the package does not have to know about a hub.
///
/// The file's path is deliberately not a field the editor uses: it is shown in the route's answer for
/// a log line, and nothing in the UI writes anywhere else.
library;

/// What the route said the file holds.
class UserInstructionsDocument {
  const UserInstructionsDocument({
    required this.content,
    required this.exists,
    required this.bytes,
    required this.maxBytes,
    this.filePath,
  });

  final String content;

  /// False when the file has never been written. Distinct from a file that holds an empty string:
  /// the first is "you have not written anything yet", the second is "you cleared it", and the
  /// editor words them differently.
  final bool exists;

  /// The content's size in UTF-8 bytes, counted the way [maxBytes] is counted. Never the string's
  /// `length`: 60,000 Arabic letters are 60,000 code units and 120,000 bytes, and a counter that
  /// disagrees with the limit is how someone types under the counter and gets a refusal.
  final int bytes;
  final int maxBytes;
  final String? filePath;
}

/// The route refused the save and said why. [code] is the route's own code
/// (`user_instructions_too_large`), so the editor can say which refusal it was instead of showing
/// one generic failure for both.
class UserInstructionsRejected implements Exception {
  const UserInstructionsRejected(
    this.message, {
    this.code,
    this.bytes,
    this.maxBytes,
  });
  final String message;
  final String? code;
  final int? bytes;
  final int? maxBytes;
}

/// The route is not there (503) or the hub did not answer. Distinct from a refusal on purpose:
/// "cannot save right now" and "that document is too large" are two different sentences.
class UserInstructionsUnavailable implements Exception {
  const UserInstructionsUnavailable();
}

/// The route answered 200 but the file does not hold what was sent. A save that silently wrote
/// nothing is the same failure as a read that silently returned empty, and it is the one people
/// find out about later, so it is its own exception rather than a success.
class UserInstructionsNotLanded implements Exception {
  const UserInstructionsNotLanded(this.expectedBytes, this.storedBytes);
  final int expectedBytes;
  final int storedBytes;
}

/// Reads with null, writes with the whole document. Implemented in the app over the hub route; a
/// test passes a closure.
typedef UserInstructionsWire =
    Future<UserInstructionsDocument> Function(String? content);
