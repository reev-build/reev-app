/// The personalization document: read what `<files>/.zcode/AGENTS.md` holds, save a new one.
///
/// This is the app's half of the seam; the route owns the cap and the private atomic write
/// (`reev-protocol/src/user_instructions.rs`), and the engine is what makes the file matter at all
/// (`instr_glue.rs::project_instructions` puts it first in every session's system prompt).
///
/// Three failures are distinct and the editor must show them differently:
///   - a read that failed is not an empty document. The route answers 500 with a reason and this
///     throws [UserInstructionsUnavailable]; an editor that treated it as empty would offer a blank
///     baseline and the first save would overwrite a file the person never saw.
///   - a refused save comes back as a 400 with a code, and it is never clamped or truncated here:
///     saving 100 KB and silently keeping 99 would be the failure the cap exists to prevent.
///   - a save that answered 200 but did not land is a failed save. The route answers with the file
///     read back, so this compares what was sent with what the file now holds, and a mismatch throws
///     [UserInstructionsNotLanded] rather than returning a document that looks saved.
library;

import 'dart:convert';

import 'package:reev_settings/reev_settings.dart';

import 'hub_http.dart';

const userInstructionsPath = '/api/mobile/user-instructions';

/// `content == null` reads, a string writes.
Future<UserInstructionsDocument> userInstructions(
  HubHttp? http,
  String? content,
) async {
  if (http == null) throw const UserInstructionsUnavailable();
  final reply = content == null
      ? await http.send('GET', userInstructionsPath)
      : await http.send('POST', userInstructionsPath, {'content': content});
  final res = reply.body;
  if (reply.status == 400 || reply.status == 413) {
    // 413 should not happen for a document inside the cap - the route's own bound has room for the
    // largest legal one - but if it ever does, it is a refusal with no document, never a success.
    final body = res ?? const <String, dynamic>{};
    throw UserInstructionsRejected(
      '${body['fault'] ?? body['error'] ?? body['message'] ?? ''}',
      code: body['code'] is String ? body['code'] as String : null,
      bytes: body['bytes'] is num ? (body['bytes'] as num).toInt() : null,
      maxBytes: body['maxBytes'] is num
          ? (body['maxBytes'] as num).toInt()
          : null,
    );
  }
  if (!reply.ok || res == null) throw const UserInstructionsUnavailable();
  final text = res['content'];
  final max = res['maxBytes'];
  if (text is! String || max is! num) throw const UserInstructionsUnavailable();
  final doc = UserInstructionsDocument(
    content: text,
    exists: res['exists'] == true,
    bytes: utf8.encode(text).length,
    maxBytes: max.toInt(),
    filePath: res['filePath'] is String ? res['filePath'] as String : null,
  );
  if (content != null && doc.content != content) {
    // The route read the file back after writing it. If that is not what was sent, the write did not
    // land - report it instead of handing back a document that looks saved.
    throw UserInstructionsNotLanded(utf8.encode(content).length, doc.bytes);
  }
  return doc;
}
