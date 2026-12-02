import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../l10n/app_localization.dart';
import '../router.dart' show Routes;
import 'provider_hub.dart';

/// True once the hub answered and no provider has a model: sending would
/// do nothing, so say so and link to the model settings.
final noModelConfiguredProvider = Provider<bool>((ref) {
  final list = ref.watch(providersListProvider).valueOrNull;
  return list != null && !list.any((p) => p.models.isNotEmpty);
});

class NoModelBanner extends ConsumerWidget {
  const NoModelBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    if (!ref.watch(noModelConfiguredProvider)) return const SizedBox.shrink();
    final r = context.r;
    final c = context.colors;
    final t = context.typography;
    return Semantics(
      container: true,
      liveRegion: true,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 4, 12, 4),
        child: Material(
          color: c.card,
          shape: RoundedRectangleBorder(
            borderRadius: context.shape.lgRadius,
            side: BorderSide(color: c.border),
          ),
          child: InkWell(
            key: const ValueKey('nomodel.banner'),
            borderRadius: context.shape.lgRadius,
            onTap: () => context.push(Routes.settingsModels),
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(12, 8, 8, 8),
                child: Row(children: [
                  Icon(Icons.info_outline, size: 18, color: c.foregroundSubtle),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(r.settingsModelProviderEmptyState,
                        style: t.sm.copyWith(color: c.foreground)),
                  ),
                  const SizedBox(width: 8),
                  Text(r.settingsModelProviderAddProviderTitle,
                      style: t.sm.copyWith(
                          color: c.foreground, fontWeight: FontWeight.w600)),
                  Icon(Icons.chevron_right, size: 18, color: c.foregroundSubtle),
                ]),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
