import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart' show Locale;
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart' show lookupReevL10n;
import 'package:reev_markdown/reev_markdown.dart';
import 'package:reev_screens/reev_screens.dart';

import '../l10n/package_strings.dart';
import '../router.dart' show rootKey;

/// Saves a table CSV (UTF-8 BOM already included in the text) and reports
/// whether the user can actually get the file: true when it was handed to the
/// system chooser with a read grant. Null = no "Download CSV" button. A saved
/// file nobody can reach is not a download, so the toast follows the answer
/// instead of assuming it.
typedef TableSaver = Future<bool> Function(String fileName, String csv);

final tableSaverProvider = Provider<TableSaver?>((_) => null);

/// The toast a table save produces. The sentence follows the outcome, because
/// a file written where nobody can reach it is not a download: [shared] is the
/// saver's answer, not an assumption about it.
String tableSaveToast(Locale locale, String name, {required bool shared}) =>
    shared
        ? lookupScreensL10n(locale).tableSaved(name)
        : lookupReevL10n(locale).markdownTableDownloadFailed;

/// Writes [csv] as UTF-8 (the text already starts with U+FEFF, so the file
/// has the EF BB BF BOM) under [dir], de-duplicating the name.
Future<File> writeCsv(Directory dir, String fileName, String csv) async {
  await dir.create(recursive: true);
  var f = File('${dir.path}/$fileName');
  for (var i = 1; await f.exists(); i++) {
    final dot = fileName.lastIndexOf('.');
    final base = dot < 0 ? fileName : fileName.substring(0, dot);
    final ext = dot < 0 ? '' : fileName.substring(dot);
    f = File('${dir.path}/$base ($i)$ext');
  }
  return f.writeAsBytes(utf8.encode(csv.startsWith('\uFEFF') ? csv : '\uFEFF$csv'));
}

/// REEV toast in the root overlay (original shows a toast, not a snackbar).
void notifyToast(String message) {
  final ctx = rootKey.currentState?.overlay?.context;
  if (ctx == null || !ctx.mounted) return;
  ReevToaster.show(ctx, message: message);
}

/// Stable per (language, saver, mermaid service) so the markdown block cache
/// survives rebuilds.
final _cache = <(String, TableSaver?, MermaidService?), MdContext>{};

MdContext markdownContextFor(
  String languageCode,
  TableSaver? saver, {
  MermaidService? mermaid,
}) => _cache.putIfAbsent(
  (languageCode, saver, mermaid),
  () => MdContext(
    mermaid: mermaid,
    labels: mdLabelsOf(Locale(languageCode)),
        onNotify: notifyToast,
        onSaveTable: saver == null
            ? null
            : (name, csv) async {
                final shared = await saver(name, csv);
                notifyToast(tableSaveToast(Locale(languageCode), name, shared: shared));
              },
      ),
    );
