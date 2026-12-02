import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_file_explorer/reev_file_explorer.dart';

import '../shell/host_services.dart';

/// Original ChatRemoteFolderSelection: picking a folder on the host starts a
/// new task there. On the phone this is a full-height sheet hosting the
/// file-explorer package's DirectoryBrowser over the hub file channel.
Future<void> showFolderPickerSheet({
  required BuildContext context,
  required WidgetRef ref,
  required void Function(String path) onSelect,
}) {
  final rpc = ref.read(hostRpcProvider);
  if (rpc == null) return Future.value();
  final ar = Localizations.localeOf(context).languageCode == 'ar';
  final strings = ar ? ExplorerStrings.ar : ExplorerStrings.en;
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    backgroundColor: context.colors.background,
    shape: RoundedRectangleBorder(
        borderRadius:
            BorderRadius.vertical(top: context.shape.xlRadius.topLeft)),
    builder: (sheetCtx) => SafeArea(
      child: SizedBox(
        height: MediaQuery.of(sheetCtx).size.height * 0.85,
        child: Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(12, 12, 12, 8),
          child: DirectoryBrowser(
            key: const ValueKey('folderpicker'),
            service: RpcDirectoryService(rpc),
            strings: strings,
            onSelect: (path) {
              Navigator.of(sheetCtx).pop();
              onSelect(path);
            },
            onCancel: () => Navigator.of(sheetCtx).pop(),
          ),
        ),
      ),
    ),
  );
}
