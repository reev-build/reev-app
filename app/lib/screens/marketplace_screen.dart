import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../shell/marketplace_hub.dart';
import '../shell/skills_hub.dart';

/// Plugin Marketplace: the installed plugins and skills the hub reports,
/// with an honest empty state (the hub has no catalog/installer yet).
class MarketplaceScreen extends ConsumerWidget {
  const MarketplaceScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final r = context.r;
    final c = context.colors;
    final t = context.typography;
    final plugins = ref.watch(installedPluginsProvider).valueOrNull ?? const [];
    final skills = ref.watch(skillsListProvider).valueOrNull ?? const [];
    Widget row(String title, String? sub, bool on) => Container(
      constraints: const BoxConstraints(minHeight: 56),
      margin: const EdgeInsets.only(bottom: 8),
      padding: const EdgeInsetsDirectional.symmetric(horizontal: 16, vertical: 10),
      decoration: BoxDecoration(
        color: c.card,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.border.withValues(alpha: 0.6)),
      ),
      child: Row(children: [
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(title, style: t.base.copyWith(color: c.foreground)),
              if (sub != null && sub.isNotEmpty)
                Text(sub, maxLines: 2, overflow: TextOverflow.ellipsis,
                    style: t.sm.copyWith(color: c.foregroundSubtle)),
            ],
          ),
        ),
        Icon(on ? Icons.check_circle_outline : Icons.circle_outlined,
            color: c.foregroundSubtle, size: 20),
      ]),
    );
    final empty = plugins.isEmpty && skills.isEmpty;
    return Scaffold(
      backgroundColor: c.background,
      appBar: AppBar(title: Text(r.settingsPluginsTitle)),
      body: SafeArea(
        child: empty
            ? Center(
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Text(
                    r.settingsPluginPluginsEmptyInstalledTitle,
                    textAlign: TextAlign.center,
                    style: t.base.copyWith(color: c.foregroundSubtle),
                  ),
                ),
              )
            : ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  for (final p in plugins) row(p.name, p.marketplace, p.enabled),
                  if (skills.isNotEmpty) ...[
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 8),
                      child: Text(r.settingsSkillsTitle,
                          style: t.base.copyWith(
                              color: c.foreground, fontWeight: FontWeight.w600)),
                    ),
                    for (final s in skills) row(s.name, s.description, s.enabled),
                  ],
                ],
              ),
      ),
    );
  }
}
