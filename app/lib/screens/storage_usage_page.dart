import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../shell/cache_prune.dart'
    show CachePruneResult, formatCacheBytes, lastCachePrune, lastCachePruneUnverified;
import '../shell/storage_usage.dart';

/// Where the app's bytes are, by directory.
///
/// Read-only, and deliberately unopinionated: it shows the paths, the exact
/// byte counts and how many files each holds. It does not clear anything and
/// it does not tell anyone what to do about the numbers.
class StorageUsagePage extends StatefulWidget {
  const StorageUsagePage({super.key, required this.load, this.shareGrowth});

  final Future<StorageUsage> Function() load;

  /// Hands `<files>/disk-growth.json` to the system share sheet, and says which
  /// of the three outcomes it got. Null hides the action: a build whose platform
  /// has no share sheet has nothing to offer, and a button that cannot work is
  /// worse than no button.
  ///
  /// This is how the measurement leaves the phone. The document and the logcat
  /// line the ledger writes are both unreachable on a stock device, so one tap
  /// that sends the file itself is the whole delivery path.
  final Future<DiskGrowthShare> Function()? shareGrowth;

  @override
  State<StorageUsagePage> createState() => _StorageUsagePageState();
}

class _StorageUsagePageState extends State<StorageUsagePage> {
  StorageUsage? _usage;
  bool _loading = true;
  bool _failed = false;
  bool _sharing = false;

  @override
  void initState() {
    super.initState();
    _run();
  }

  Future<void> _run() async {
    setState(() {
      _loading = true;
      _failed = false;
    });
    try {
      final u = await widget.load();
      if (!mounted) return;
      setState(() {
        _usage = u;
        _loading = false;
      });
    } catch (_) {
      if (!mounted) return;
      setState(() {
        _loading = false;
        _failed = true;
      });
    }
  }

  /// Share the growth document. The check and the share both happen here, at the
  /// tap, rather than against what the page loaded: the ledger writes every
  /// twenty seconds, so a document that was absent when the page opened may be
  /// there now, and one the page saw may be mid-rewrite.
  Future<void> _share() async {
    final share = widget.shareGrowth;
    if (share == null || _sharing) return;
    setState(() => _sharing = true);
    DiskGrowthShare outcome;
    try {
      outcome = await share();
    } catch (_) {
      outcome = DiskGrowthShare.failed;
    }
    if (!mounted) return;
    setState(() => _sharing = false);
    final r = ReevL10n.of(context);
    final String? said = switch (outcome) {
      DiskGrowthShare.shared => null,
      DiskGrowthShare.absent => r.resourceManagerStorageIdle,
      DiskGrowthShare.failed => r.manualClaimPlanClaimShareActionFailed,
    };
    if (said == null) return;
    ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(said)));
  }

  @override
  Widget build(BuildContext context) {
    final r = ReevL10n.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Text(r.resourceManagerStorageSummaryTotal),
        actions: [
          if (!_loading && widget.shareGrowth != null)
            IconButton(
              tooltip: r.conversationShareTrigger,
              icon: _sharing
                  ? const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(strokeWidth: 2))
                  : const Icon(Icons.ios_share),
              onPressed: _sharing ? null : _share,
            ),
          if (!_loading)
            IconButton(
              tooltip: r.resourceManagerStorageRescan,
              icon: const Icon(Icons.refresh),
              onPressed: _run,
            ),
        ],
      ),
      body: _loading
          ? Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const CircularProgressIndicator(),
                  const SizedBox(height: ReevSpacing.s3),
                  Text(r.resourceManagerStorageScanning),
                ],
              ),
            )
          : _failed
              ? Center(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(r.resourceManagerStorageFailed),
                      const SizedBox(height: ReevSpacing.s3),
                      TextButton(
                        onPressed: _run,
                        child: Text(r.resourceManagerStorageRescan),
                      ),
                    ],
                  ),
                )
              : _body(context, r, _usage!),
    );
  }

  Widget _body(BuildContext context, ReevL10n r, StorageUsage u) {
    final colors = context.colors;
    final mono = context.typography.monoBase.copyWith(color: colors.foregroundSubtle);
    return ListView(
      padding: const EdgeInsets.all(ReevSpacing.s3),
      children: [
        for (final w in u.writers) _entry(context, w, mono),
        // The claim the maintenance wiring makes, in the pass's own words: it
        // ran, when, and what it did. "Never ran" is its own sentence rather
        // than a blank, because a missing line and a missing pass look alike.
        Padding(
          padding: const EdgeInsets.symmetric(vertical: ReevSpacing.s2),
          child: Text(maintenanceLine(u.maintenance, DateTime.now(), r),
              style: mono),
        ),
        const Divider(height: ReevSpacing.s6),
        _entry(context, u.files, mono),
        // What the five writers leave out: one measured row per top-level entry
        // of the files directory, then the residual, so the rows add up to the
        // total above them or the page says why they do not.
        for (final c in u.children) _entry(context, c, mono),
        if (u.unattributed != null) _entry(context, u.unattributed!, mono),
        _entry(context, u.cache, mono),
        // The same treatment as the files directory, for the row that is most
        // likely to grow without an explanation: what is inside the cache, by
        // its own entry names, then the residual.
        for (final c in u.cacheChildren) _entry(context, c, mono),
        if (u.cacheUnattributed != null) _entry(context, u.cacheUnattributed!, mono),
        // What lives beside files/ and cache/ in the app's own directory. The
        // WebView's data directory is one of these, and it is the one place a
        // browser cache can fill with nothing on this page to show it.
        if (u.appRoot != null) _entry(context, u.appRoot!, mono),
        for (final c in u.appRootChildren) _entry(context, c, mono),
        const Divider(height: ReevSpacing.s6),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: ReevSpacing.s2),
          child: Row(
            children: [
              Expanded(
                child: Text(r.resourceManagerStorageSummaryTotal,
                    style: context.typography.base),
              ),
              Text('${u.partial ? '≥ ' : ''}${formatBytes(u.totalBytes)}',
                  style: context.typography.base),
            ],
          ),
        ),
        const SizedBox(height: ReevSpacing.s2),
        const _CacheTrimLine(),
        if (u.partial)
          Padding(
            padding: const EdgeInsets.only(top: ReevSpacing.s2),
            child: Text(r.storageFilesCounted(u.totalFiles), style: mono),
          ),
      ],
    );
  }

  Widget _entry(BuildContext context, StorageEntry e, TextStyle mono) {
    final r = ReevL10n.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: ReevSpacing.s2),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Text(e.label == kUnattributedLabel
                    ? r.storageUnattributed
                    : e.label),
              ),
              Text('${e.partial ? '≥ ' : ''}${formatBytes(e.bytes)}'),
            ],
          ),
          Text('${e.path}  ·  ${r.storageEntryFiles(e.files)}', style: mono),
        ],
      ),
    );
  }
}

/// What the boot prune did, in the same units the page uses.
///
/// Four states, and they are deliberately four: a prune that could not tell
/// which files a message still uses deletes nothing, and that is NOT the same
/// as a prune that found nothing to delete. Saying "nothing to clean" for the
/// first would be the silent-success shape this page exists to avoid, so the
/// cannot-tell sentence is its own branch and never shares a word with the
/// clean one.
class _CacheTrimLine extends StatelessWidget {
  const _CacheTrimLine();

  @override
  Widget build(BuildContext context) {
    final r = ReevL10n.of(context);
    final mono = context.typography.monoBase
        .copyWith(color: context.colors.foregroundSubtle);
    return ValueListenableBuilder<bool>(
      valueListenable: lastCachePruneUnverified,
      builder: (context, unverified, _) => ValueListenableBuilder<CachePruneResult?>(
        valueListenable: lastCachePrune,
        builder: (context, result, child) {
          final String? text;
          if (unverified) {
            text = r.storageCacheTrimUnverified;
          } else if (result == null) {
            // The pruner has not run in this process yet: no claim either way.
            text = null;
          } else if (result.deletedFiles == 0) {
            text = r.resourceManagerStorageCleanNothing;
          } else {
            // A prune that ran: the before and after of one measurement, with
            // no prose to translate. The catalog's Freed keys take a `num`, so
            // they cannot carry a formatted size; the pair says the same thing
            // in the units this page already uses, and it is the number the
            // morning report wants.
            text = '${formatCacheBytes(result.beforeBytes)} → '
                '${formatCacheBytes(result.afterBytes)}';
          }
          if (text == null) return const SizedBox.shrink();
          return Padding(
            padding: const EdgeInsets.only(bottom: ReevSpacing.s2),
            child: Text(text,
                key: const ValueKey('storage.cacheTrim'),
                style: mono),
          );
        },
      ),
    );
  }
}
