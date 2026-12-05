import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../shell/storage_usage.dart';

/// Where the app's bytes are, by directory.
///
/// Read-only, and deliberately unopinionated: it shows the paths, the exact
/// byte counts and how many files each holds. It does not clear anything and
/// it does not tell anyone what to do about the numbers.
class StorageUsagePage extends StatefulWidget {
  const StorageUsagePage({super.key, required this.load});

  final Future<StorageUsage> Function() load;

  @override
  State<StorageUsagePage> createState() => _StorageUsagePageState();
}

class _StorageUsagePageState extends State<StorageUsagePage> {
  StorageUsage? _usage;
  bool _loading = true;
  bool _failed = false;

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

  @override
  Widget build(BuildContext context) {
    final r = ReevL10n.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Text(r.resourceManagerStorageSummaryTotal),
        actions: [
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
        const Divider(height: ReevSpacing.s6),
        _entry(context, u.files, mono),
        _entry(context, u.cache, mono),
        const Divider(height: ReevSpacing.s6),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: ReevSpacing.s2),
          child: Row(
            children: [
              Expanded(
                child: Text(r.resourceManagerStorageSummaryTotal,
                    style: context.typography.base),
              ),
              Text(formatBytes(u.totalBytes), style: context.typography.base),
            ],
          ),
        ),
        if (u.partial)
          Padding(
            padding: const EdgeInsets.only(top: ReevSpacing.s2),
            child: Text('${u.totalFiles} files counted, walk stopped at the '
                'entry budget: these are floors, not totals.', style: mono),
          ),
      ],
    );
  }

  Widget _entry(BuildContext context, StorageEntry e, TextStyle mono) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: ReevSpacing.s2),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(child: Text(e.label)),
              Text('${e.partial ? '≥ ' : ''}${formatBytes(e.bytes)}'),
            ],
          ),
          Text('${e.path}  ·  ${e.files} files', style: mono),
        ],
      ),
    );
  }
}
