import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:reev_state/reev_ws_io.dart';

import 'bootstrap.dart';
import 'shell/connection_store.dart';
import 'shell/file_kv_store.dart';
import 'shell/markdown_context.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final dir = await getApplicationSupportDirectory();
  final kv = await FileKvStore.open(File('${dir.path}/reev_prefs.json'));
  runApp(ReevBootstrap(
    repo: ConnectionRepository(kv),
    envFactory: wsEnvFactory(ioWsConnector),
    tableSaver: (name, csv) async {
      final tmp = await getTemporaryDirectory();
      await writeCsv(Directory('${tmp.path}/tables'), name, csv);
    },
  ));
}
