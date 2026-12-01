import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';

/// Default body for a slot no track has filled yet.
class SlotPlaceholder extends StatelessWidget {
  const SlotPlaceholder(this.title, {super.key});
  final String title;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return ColoredBox(
      color: c.background,
      child: SafeArea(
        child: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(title, style: Theme.of(context).textTheme.titleLarge),
              const SizedBox(height: 8),
              Text(
                context.r.botsNewBotComingSoon,
                style: TextStyle(color: c.foregroundSubtle),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
