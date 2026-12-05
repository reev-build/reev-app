import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'flow.dart' show ComposerKey;

/// Handle on the composer's model menu, so the host can open it from
/// somewhere else: the model-config banner's action opens this menu (the
/// reference puts the reasoning levels beside the model, not in a screen of
/// their own). The composer registers [open] while it is mounted.
class ComposerModelMenuHandle {
  void Function()? open;
}

final composerModelMenuProvider =
    Provider.family<ComposerModelMenuHandle, ComposerKey>(
        (ref, key) => ComposerModelMenuHandle());
