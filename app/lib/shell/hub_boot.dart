import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Wall-clock instant this process's embedded hub started, or null when the
/// app talks to a hub it did not start (desktop CLI, tests). The session pane
/// uses it to tell a live turn from one that died with the previous process:
/// the engine restores an orphaned turn with `control.canStop` still true.
final hubBootedAtProvider = Provider<DateTime?>((ref) => embeddedHubBootedAt);

/// Set by main() when the embedded hub reports ready. Kept as a plain global
/// because the hub starts before any ProviderScope exists.
DateTime? embeddedHubBootedAt;

/// Record the boot instant; called from the hub start paths in main().
void markEmbeddedHubBootedAt([DateTime? at]) {
  embeddedHubBootedAt = at ?? DateTime.now();
}
