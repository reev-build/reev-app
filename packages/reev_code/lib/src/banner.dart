import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'strings.dart';

/// "Agent changed this file" banner, shown when the watcher reports a newer
/// revision than the one the editor loaded. Never replaces the user's text on
/// its own: the user picks Reload (take disk), Keep mine (save will conflict
/// with the loaded revision, so the host asks again) or Show diff.
class CodeFileChangedBanner extends StatelessWidget {
  const CodeFileChangedBanner({
    super.key,
    required this.onReload,
    required this.onKeepMine,
    this.onShowDiff,
  });
  final VoidCallback onReload;
  final VoidCallback onKeepMine;
  final VoidCallback? onShowDiff;

  @override
  Widget build(BuildContext context) {
    final s = CodeStrings.of(context);
    return Semantics(
      liveRegion: true,
      container: true,
      child: ReevBanner(
        kind: ReevBannerKind.warning,
        message: s.t('changed'),
        action: Wrap(
          spacing: 8,
          children: [
            ReevButton(
              label: s.t('reload'),
              size: ReevButtonSize.compact,
              onPressed: onReload,
            ),
            ReevButton(
              label: s.t('keepMine'),
              size: ReevButtonSize.compact,
              variant: ReevButtonVariant.secondary,
              onPressed: onKeepMine,
            ),
            if (onShowDiff != null)
              ReevButton(
                label: s.t('showDiff'),
                size: ReevButtonSize.compact,
                variant: ReevButtonVariant.ghost,
                onPressed: onShowDiff,
              ),
          ],
        ),
      ),
    );
  }
}
