import 'dart:math' as math;
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'hero_visual.dart';
import 'onboarding_strings.dart';
import 'package:reev_l10n/reev_l10n.dart';

/// Wizard steps, in the exact enabled order of OnboardingDialog.tsx
/// (plugins-import and agent-settings are disabled upstream).
enum ReevWizardStep {
  session,
  skillsImport,
  mcpImport,
  commandsImport,
  agentsFile,
  migration,
}

/// Workspace candidate found by the session scan.
class ReevWorkspaceCandidate {
  const ReevWorkspaceCandidate({
    required this.workspacePath,
    required this.label,
    required this.sessionCount,
  });

  final String workspacePath;
  final String label;
  final int sessionCount;
}

/// Execution state for the final migration step (web: FinishExecutionState).
class ReevMigrationExecution {
  const ReevMigrationExecution({
    this.running = false,
    this.finished = false,
    this.progress = 0,
    this.currentTaskLabel,
    this.error,
    this.sessionImported = 0,
    this.sessionSkipped = 0,
    this.sessionFailed = 0,
    this.agentsFileImported = 0,
    this.agentsFileSkipped = 0,
    this.agentsFileFailed = 0,
    this.settingsImported = 0,
    this.settingsSkipped = 0,
    this.settingsFailed = 0,
  });

  final bool running;
  final bool finished;
  final int progress;
  final String? currentTaskLabel;
  final String? error;
  final int sessionImported, sessionSkipped, sessionFailed;
  final int agentsFileImported, agentsFileSkipped, agentsFileFailed;
  final int settingsImported, settingsSkipped, settingsFailed;
}

/// OnboardingDialog port: the first-run data-migration wizard.
/// View 1 is the welcome split (actions + hero); view 2 is the wizard with
/// sidebar, per-step body and footer. Scanning, migration execution and
/// settings sync stay in the host through the callbacks.
class ReevMigrationOnboardingDialog extends StatefulWidget {
  const ReevMigrationOnboardingDialog({
    super.key,
    required this.onStart,
    required this.onFinish,
    required this.onClose,
    this.candidates = const [],
    this.scanning = false,
    this.scanError,
    this.onScan,
    this.range = '7d',
    this.onRangeChanged,
    this.limit = '30',
    this.onLimitChanged,
    this.agentsFileSupported = false,
    this.agentsFileLoading = false,
    this.agentsFileSourcePath,
    this.agentsFileTargetPath,
    this.agentsFileError,
    this.onRescanAgentsFile,
    this.onBeginMigration,
    this.execution = const ReevMigrationExecution(),
    this.externalImportSteps = const {},
  });

  /// Welcome view: "Start Reev".
  final VoidCallback onStart;

  /// Finish step: "Start using Reev".
  final VoidCallback onFinish;

  /// Close (web confirms first while migration runs).
  final VoidCallback onClose;

  // Sessions step data.
  final List<ReevWorkspaceCandidate> candidates;
  final bool scanning;
  final String? scanError;
  final VoidCallback? onScan;
  final String range;
  final ValueChanged<String>? onRangeChanged;
  final String limit;
  final ValueChanged<String>? onLimitChanged;

  // AGENTS.md step data.
  final bool agentsFileSupported;
  final bool agentsFileLoading;
  final String? agentsFileSourcePath;
  final String? agentsFileTargetPath;
  final String? agentsFileError;
  final VoidCallback? onRescanAgentsFile;

  /// Called with the selected workspace paths and whether AGENTS.md copy is
  /// selected, when the user confirms "Begin migration".
  final void Function(Set<String> workspacePaths, bool agentsFileSelected)?
  onBeginMigration;

  final ReevMigrationExecution execution;

  /// Optional host-supplied bodies for the external-import steps
  /// (skills/MCP/commands). When absent a placeholder empty state shows.
  final Map<ReevWizardStep, Widget> externalImportSteps;

  @override
  State<ReevMigrationOnboardingDialog> createState() =>
      _ReevMigrationOnboardingDialogState();
}

class _ReevMigrationOnboardingDialogState
    extends State<ReevMigrationOnboardingDialog> {
  bool _wizard = false;
  ReevWizardStep _step = ReevWizardStep.session;
  final Set<String> _selected = {};
  bool _agentsFileSelected = false;

  static const _order = ReevWizardStep.values;

  @override
  void initState() {
    super.initState();
    // Web rule: all discovered workspaces start selected.
    _selected.addAll(widget.candidates.map((c) => c.workspacePath));
  }

  @override
  void didUpdateWidget(covariant ReevMigrationOnboardingDialog old) {
    super.didUpdateWidget(old);
    // The scan is asynchronous, so on the real first run the candidates arrive AFTER this
    // dialog is built and initState has already run on an empty list: every discovered
    // workspace then stayed unticked, and "Begin migration" stayed disabled with nothing on
    // screen saying why. Select what is new to this build; never re-select one the person
    // has unticked, so a rescan does not overrule a choice.
    final known = old.candidates.map((c) => c.workspacePath).toSet();
    for (final c in widget.candidates) {
      if (!known.contains(c.workspacePath)) _selected.add(c.workspacePath);
    }
  }

  String _stepTitle(ReevOnboardingStrings s, ReevWizardStep step) =>
      switch (step) {
        ReevWizardStep.session => s.stepSession,
        ReevWizardStep.skillsImport => s.stepSkillsImport,
        ReevWizardStep.mcpImport => s.stepMcpImport,
        ReevWizardStep.commandsImport => s.stepCommandsImport,
        ReevWizardStep.agentsFile => s.stepAgentsFile,
        ReevWizardStep.migration => s.stepMigration,
      };

  String _stepDescription(ReevOnboardingStrings s, ReevWizardStep step) =>
      switch (step) {
        ReevWizardStep.session => s.stepDescSession,
        ReevWizardStep.skillsImport => s.stepDescSkillsImport,
        ReevWizardStep.mcpImport => s.stepDescMcpImport,
        ReevWizardStep.commandsImport => s.stepDescCommandsImport,
        ReevWizardStep.agentsFile => '',
        ReevWizardStep.migration => s.stepDescMigration,
      };

  void _next() {
    final i = _order.indexOf(_step);
    if (i + 1 < _order.length && _order[i + 1] != ReevWizardStep.migration) {
      setState(() => _step = _order[i + 1]);
    }
  }

  void _back() {
    final i = _order.indexOf(_step);
    if (i <= 0) {
      setState(() => _wizard = false);
    } else {
      setState(() => _step = _order[i - 1]);
    }
  }

  Future<void> _beginMigration(ReevOnboardingStrings s) async {
    if (_agentsFileSelected && widget.agentsFileSupported) {
      final confirmed = await showReevConfirm(
        context: context,
        title: s.agentsFileConfirmTitle,
        message: s.agentsFileConfirmDescription(
          widget.agentsFileSourcePath ?? '~/.claude/CLAUDE.md',
          widget.agentsFileTargetPath ?? '~/.zcode/AGENTS.md',
        ),
        confirmLabel: s.agentsFileConfirmAction,
        cancelLabel: s.cancel,
        destructive: true,
      );
      if (confirmed != true) return;
    }
    setState(() => _step = ReevWizardStep.migration);
    widget.onBeginMigration?.call(_selected, _agentsFileSelected);
  }

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    return Dialog(
      backgroundColor: colors.background,
      insetPadding: const EdgeInsets.all(24),
      shape: RoundedRectangleBorder(borderRadius: context.shape.x3lRadius),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 896), // max-w-4xl
        child: SizedBox(
          height: math.min(640, MediaQuery.sizeOf(context).height - 48),
          child: _wizard ? _buildWizard(s) : _buildWelcome(s),
        ),
      ),
    );
  }

  Widget _buildWelcome(ReevOnboardingStrings s) {
    final colors = context.colors;
    final typography = context.typography;
    return Row(
      children: [
        Expanded(
          child: Padding(
            padding: const EdgeInsets.all(ReevSpacing.s8),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: Container(
                    padding: const EdgeInsetsDirectional.symmetric(
                      horizontal: ReevSpacing.s3,
                      vertical: ReevSpacing.s1,
                    ),
                    decoration: BoxDecoration(
                      color: colors.backgroundAlt,
                      borderRadius: BorderRadius.circular(context.shape.full),
                      border: Border.all(color: colors.border),
                    ),
                    child: Text(
                      s.welcomeEyebrow,
                      style: typography.base.copyWith(
                        color: colors.foregroundSubtle,
                      ),
                    ),
                  ),
                ),
                const SizedBox(height: ReevSpacing.s6),
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: const ReevBrandLogoShell(
                    size: 56,
                    semanticLabel: 'Reev',
                    child: Icon(Icons.bolt_rounded, color: Colors.white),
                  ),
                ),
                const SizedBox(height: ReevSpacing.s2),
                Text(
                  s.welcomeTitle,
                  style: typography.xl.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w700,
                    fontSize: 36,
                  ),
                ),
                const Spacer(),
                ReevButton(
                  label: s.welcomeStart,
                  icon: const Icon(
                    Icons.arrow_forward,
                    textDirection: TextDirection.ltr,
                  ),
                  onPressed: widget.onStart,
                ),
                const SizedBox(height: ReevSpacing.s4),
                ReevButton(
                  label: s.welcomeMigrate,
                  variant: ReevButtonVariant.ghost,
                  icon: const Icon(
                    Icons.arrow_forward,
                    textDirection: TextDirection.ltr,
                  ),
                  onPressed: () => setState(() => _wizard = true),
                ),
                const Spacer(),
                Text(
                  s.welcomeHelper,
                  style: typography.base.copyWith(
                    color: colors.foregroundSubtle,
                    height: 1.5,
                  ),
                ),
              ],
            ),
          ),
        ),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.all(ReevSpacing.s2),
            child: ReevHeroVisual(
              borderRadius: context.shape.xlRadius,
              child: Center(
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      s.heroTitle,
                      textAlign: TextAlign.center,
                      style: typography.xl.copyWith(
                        color: ReevHeroPalette.of(context).heading,
                        fontWeight: FontWeight.w600,
                        fontSize: 30,
                        height: 1.08,
                      ),
                    ),
                    const SizedBox(height: ReevSpacing.s2),
                    Text(
                      s.heroDescription,
                      textAlign: TextAlign.center,
                      style: typography.base.copyWith(
                        color: ReevHeroPalette.of(context).description,
                        height: 1.5,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildWizard(ReevOnboardingStrings s) {
    final colors = context.colors;
    final typography = context.typography;
    return Row(
      children: [
        // Sidebar (hidden below md on the web; kept here because the dialog
        // targets desktop widths).
        if (MediaQuery.sizeOf(context).width >= 768)
          Container(
            width: 224,
            padding: const EdgeInsets.all(ReevSpacing.s1),
            child: Container(
              padding: const EdgeInsets.all(ReevSpacing.s4),
              decoration: BoxDecoration(
                color: colors.surface,
                borderRadius: context.shape.xlRadius,
                border: Border.all(color: colors.border),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    s.wizardLabel.toUpperCase(),
                    style: typography.base.copyWith(
                      color: colors.foregroundSubtle,
                      fontWeight: FontWeight.w500,
                      letterSpacing: 0.6,
                    ),
                  ),
                  const SizedBox(height: ReevSpacing.s4),
                  for (final step in _order) _sidebarRow(s, step),
                ],
              ),
            ),
          ),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.all(ReevSpacing.s6),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(
                  _stepTitle(s, _step),
                  style: typography.lg.copyWith(
                    color: colors.foreground,
                    fontWeight: FontWeight.w500,
                    fontSize: 18,
                  ),
                ),
                if (_stepDescription(s, _step).isNotEmpty) ...[
                  const SizedBox(height: ReevSpacing.s2),
                  Text(
                    _stepDescription(s, _step),
                    style: typography.base.copyWith(
                      color: colors.foregroundSubtle,
                      height: 1.5,
                    ),
                  ),
                ],
                const SizedBox(height: ReevSpacing.s5),
                Expanded(child: _stepBody(s)),
                const SizedBox(height: ReevSpacing.s5),
                _footer(s),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _sidebarRow(ReevOnboardingStrings s, ReevWizardStep step) {
    final colors = context.colors;
    final typography = context.typography;
    final index = _order.indexOf(step);
    final currentIndex = _order.indexOf(_step);
    final isCurrent = step == _step;
    final isCompleted = index < currentIndex;
    return Container(
      margin: const EdgeInsets.only(bottom: ReevSpacing.s2),
      padding: const EdgeInsets.all(ReevSpacing.s3),
      decoration: BoxDecoration(
        color: isCurrent
            ? colors.card
            : isCompleted
            ? colors.backgroundAlt
            : const Color(0x00000000),
        borderRadius: context.shape.xlRadius,
      ),
      child: Row(
        children: [
          Container(
            width: 24,
            height: 24,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: isCurrent
                  ? colors.primary
                  : isCompleted
                  ? colors.success
                  : colors.background,
              border: isCurrent || isCompleted
                  ? null
                  : Border.all(color: colors.border),
            ),
            child: isCompleted
                ? Icon(Icons.check, size: 16, color: colors.successForeground)
                : Text(
                    '${index + 1}',
                    style: typography.base.copyWith(
                      color: isCurrent
                          ? colors.primaryForeground
                          : colors.foregroundSubtle,
                      fontWeight: FontWeight.w600,
                      fontFamily: 'monospace',
                    ),
                  ),
          ),
          const SizedBox(width: ReevSpacing.s3),
          Expanded(
            child: Text(
              _stepTitle(s, step),
              overflow: TextOverflow.ellipsis,
              style: typography.base.copyWith(
                color: isCurrent || isCompleted
                    ? colors.foreground
                    : colors.foregroundSubtle,
                fontWeight: FontWeight.w500,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _stepBody(ReevOnboardingStrings s) {
    switch (_step) {
      case ReevWizardStep.session:
        return _SessionsStep(
          candidates: widget.candidates,
          selected: _selected,
          scanning: widget.scanning,
          scanError: widget.scanError,
          range: widget.range,
          limit: widget.limit,
          onScan: widget.onScan,
          onRangeChanged: widget.onRangeChanged,
          onLimitChanged: widget.onLimitChanged,
          onToggle: (path) => setState(
            () => _selected.contains(path)
                ? _selected.remove(path)
                : _selected.add(path),
          ),
          onSelectAll: () => setState(
            () => _selected
              ..clear()
              ..addAll(widget.candidates.map((c) => c.workspacePath)),
          ),
          onClear: () => setState(_selected.clear),
        );
      case ReevWizardStep.skillsImport:
      case ReevWizardStep.mcpImport:
      case ReevWizardStep.commandsImport:
        return widget.externalImportSteps[_step] ??
            Center(
              child: Text(
                ReevOnboardingStrings.of(context).sessionsEmpty,
                textAlign: TextAlign.center,
                style: context.typography.base.copyWith(
                  color: context.colors.foregroundSubtle,
                ),
              ),
            );
      case ReevWizardStep.agentsFile:
        return _AgentsFileStep(
          supported: widget.agentsFileSupported,
          loading: widget.agentsFileLoading,
          sourcePath: widget.agentsFileSourcePath,
          targetPath: widget.agentsFileTargetPath,
          error: widget.agentsFileError,
          selected: _agentsFileSelected,
          onSelected: (v) => setState(() => _agentsFileSelected = v),
          onRescan: widget.onRescanAgentsFile,
        );
      case ReevWizardStep.migration:
        return widget.execution.finished
            ? _FinishStep(execution: widget.execution)
            : _MigrationStep(execution: widget.execution);
    }
  }

  Widget _footer(ReevOnboardingStrings s) {
    final beginDisabled = _selected.isEmpty && !_agentsFileSelected;
    final caption = Text(
      _step == ReevWizardStep.session
          ? s.footerWorkspaceSelection(_selected.length)
          : s.footerHelper,
      style: context.typography.base.copyWith(
        color: context.colors.foregroundSubtle,
      ),
    );
    final buttons = <Widget>[
      if (_step == ReevWizardStep.migration) ...[
        if (widget.execution.finished)
          ReevButton(
            label: s.finishAction,
            onPressed: widget.execution.running ? null : widget.onFinish,
          ),
      ] else ...[
        ReevButton(
          label: s.back,
          variant: ReevButtonVariant.secondary,
          onPressed: _back,
        ),
        const SizedBox(width: ReevSpacing.s2),
        if (_step == ReevWizardStep.agentsFile)
          // A host with no import route passes no onBeginMigration, and a button that would
          // only move the wizard onto a progress bar that cannot move is not offered: the
          // control is disabled rather than left to lie about what pressing it does.
          ReevButton(
            label: s.actionBeginMigration,
            onPressed: beginDisabled || widget.onBeginMigration == null
                ? null
                : () => _beginMigration(s),
          )
        else
          ReevButton(label: s.actionContinue, onPressed: _next),
      ],
    ];
    // Narrow (phone) widths: caption gets its own line above the buttons so it
    // never truncates.
    if (MediaQuery.sizeOf(context).width < 560) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          caption,
          const SizedBox(height: ReevSpacing.s2),
          Row(mainAxisAlignment: MainAxisAlignment.end, children: buttons),
        ],
      );
    }
    return Row(
      children: [
        Expanded(child: caption),
        ...buttons,
      ],
    );
  }
}

class _SessionsStep extends StatelessWidget {
  const _SessionsStep({
    required this.candidates,
    required this.selected,
    required this.scanning,
    required this.scanError,
    required this.range,
    required this.limit,
    required this.onScan,
    required this.onRangeChanged,
    required this.onLimitChanged,
    required this.onToggle,
    required this.onSelectAll,
    required this.onClear,
  });

  final List<ReevWorkspaceCandidate> candidates;
  final Set<String> selected;
  final bool scanning;
  final String? scanError;
  final String range;
  final String limit;
  final VoidCallback? onScan;
  final ValueChanged<String>? onRangeChanged;
  final ValueChanged<String>? onLimitChanged;
  final ValueChanged<String> onToggle;
  final VoidCallback onSelectAll;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;
    final allSelected =
        candidates.isNotEmpty && selected.length == candidates.length;

    return Column(
      children: [
        Align(
          alignment: AlignmentDirectional.centerStart,
          child: Wrap(
            spacing: ReevSpacing.s3,
            runSpacing: ReevSpacing.s2,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _ChipSelect(
                value: range,
                options: {
                  '7d': s.range7d,
                  '30d': s.range30d,
                  '90d': s.range90d,
                  'all': s.rangeAll,
                },
                onChanged: onRangeChanged,
              ),
              _ChipSelect(
                value: limit,
                options: {
                  '30': s.sessionsCount(30),
                  '50': s.sessionsCount(50),
                  '100': s.sessionsCount(100),
                  'unlimited': s.sessionsUnlimited,
                },
                onChanged: onLimitChanged,
              ),
              ReevButton(
                label: scanning ? s.loading : s.scanSessions,
                variant: ReevButtonVariant.secondary,
                onPressed: scanning ? null : onScan,
              ),
            ],
          ),
        ),
        if (scanError != null) ...[
          const SizedBox(height: ReevSpacing.s3),
          ReevBanner(
            kind: ReevBannerKind.warning,
            message: s.scanFailedDescription(scanError!),
          ),
        ],
        const SizedBox(height: ReevSpacing.s4),
        Expanded(
          child: Container(
            decoration: BoxDecoration(
              color: colors.background,
              borderRadius: context.shape.xlRadius,
              border: Border.all(color: colors.border),
            ),
            child: Column(
              children: [
                Container(
                  padding: const EdgeInsetsDirectional.symmetric(
                    horizontal: ReevSpacing.s4,
                    vertical: ReevSpacing.s3,
                  ),
                  decoration: BoxDecoration(
                    color: colors.backgroundAlt,
                    border: Border(bottom: BorderSide(color: colors.border)),
                  ),
                  child: Row(
                    children: [
                      Icon(
                        Icons.folder_outlined,
                        size: 16,
                        color: colors.foregroundSubtle,
                      ),
                      const SizedBox(width: ReevSpacing.s2),
                      Expanded(
                        child: Text(
                          s.sessionsChooseWorkspace,
                          style: typography.base.copyWith(
                            color: colors.foreground,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                      ),
                      TextButton(
                        onPressed: candidates.isEmpty
                            ? null
                            : allSelected
                            ? onClear
                            : onSelectAll,
                        child: Text(allSelected ? s.clearAll : s.selectAll),
                      ),
                    ],
                  ),
                ),
                Expanded(
                  child: candidates.isEmpty
                      ? Center(
                          child: Padding(
                            padding: const EdgeInsets.all(ReevSpacing.s4),
                            child: Text(
                              s.sessionsEmpty,
                              textAlign: TextAlign.center,
                              style: typography.base.copyWith(
                                color: colors.foregroundSubtle,
                              ),
                            ),
                          ),
                        )
                      : ListView(
                          padding: const EdgeInsets.all(ReevSpacing.s2),
                          children: [
                            for (final c in candidates)
                              _WorkspaceRow(
                                candidate: c,
                                checked: selected.contains(c.workspacePath),
                                countLabel: s.sessionsCount(c.sessionCount),
                                onTap: () => onToggle(c.workspacePath),
                              ),
                          ],
                        ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

class _WorkspaceRow extends StatelessWidget {
  const _WorkspaceRow({
    required this.candidate,
    required this.checked,
    required this.countLabel,
    required this.onTap,
  });

  final ReevWorkspaceCandidate candidate;
  final bool checked;
  final String countLabel;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final typography = context.typography;
    return InkWell(
      onTap: onTap,
      borderRadius: context.shape.lgRadius,
      child: Padding(
        padding: const EdgeInsets.all(ReevSpacing.s3),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            ReevCheckbox(value: checked, onChanged: (_) => onTap()),
            const SizedBox(width: ReevSpacing.s3),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Flexible(
                        child: Text(
                          candidate.label,
                          overflow: TextOverflow.ellipsis,
                          style: typography.base.copyWith(
                            color: colors.foreground,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                      ),
                      const SizedBox(width: ReevSpacing.s3),
                      ReevBadge(
                        status: ReevBadgeStatus.idle,
                        label: countLabel,
                      ),
                    ],
                  ),
                  const SizedBox(height: ReevSpacing.s1),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: Text(
                      candidate.workspacePath,
                      overflow: TextOverflow.ellipsis,
                      style: typography.base.copyWith(
                        color: colors.foregroundSubtlest,
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _ChipSelect extends StatelessWidget {
  const _ChipSelect({
    required this.value,
    required this.options,
    required this.onChanged,
  });

  final String value;
  final Map<String, String> options;
  final ValueChanged<String>? onChanged;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return PopupMenuButton<String>(
      onSelected: onChanged,
      itemBuilder: (context) => [
        for (final entry in options.entries)
          PopupMenuItem(value: entry.key, child: Text(entry.value)),
      ],
      child: Container(
        height: 36,
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s3,
        ),
        decoration: BoxDecoration(
          color: colors.input,
          borderRadius: context.shape.lgRadius,
          border: Border.all(color: colors.inputBorder),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              options[value] ?? value,
              style: context.typography.base.copyWith(color: colors.foreground),
            ),
            const SizedBox(width: ReevSpacing.s2),
            Icon(Icons.unfold_more, size: 14, color: colors.foregroundSubtle),
          ],
        ),
      ),
    );
  }
}

class _AgentsFileStep extends StatelessWidget {
  const _AgentsFileStep({
    required this.supported,
    required this.loading,
    required this.sourcePath,
    required this.targetPath,
    required this.error,
    required this.selected,
    required this.onSelected,
    required this.onRescan,
  });

  final bool supported;
  final bool loading;
  final String? sourcePath;
  final String? targetPath;
  final String? error;
  final bool selected;
  final ValueChanged<bool> onSelected;
  final VoidCallback? onRescan;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;
    final effectiveSelected = selected && supported;

    return Column(
      children: [
        Align(
          alignment: AlignmentDirectional.centerEnd,
          child: ReevButton(
            label: loading ? s.loading : s.rescan,
            variant: ReevButtonVariant.secondary,
            icon: const Icon(Icons.refresh, size: 14),
            onPressed: loading ? null : onRescan,
          ),
        ),
        if (error != null) ...[
          const SizedBox(height: ReevSpacing.s3),
          ReevBanner(
            kind: ReevBannerKind.warning,
            message: s.agentsFileError(error!),
          ),
        ],
        const SizedBox(height: ReevSpacing.s4),
        InkWell(
          onTap: supported ? () => onSelected(!effectiveSelected) : null,
          borderRadius: context.shape.xlRadius,
          child: Opacity(
            opacity: supported ? 1 : 0.7,
            child: Container(
              padding: const EdgeInsets.all(ReevSpacing.s4),
              decoration: BoxDecoration(
                color: colors.background,
                borderRadius: context.shape.xlRadius,
                border: Border.all(color: colors.border),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Row(
                    children: [
                      ReevCheckbox(
                        value: effectiveSelected,
                        onChanged: supported ? (v) => onSelected(v) : (_) {},
                      ),
                      const SizedBox(width: ReevSpacing.s3),
                      Icon(
                        Icons.description_outlined,
                        size: 16,
                        color: colors.foregroundSubtle,
                      ),
                      const SizedBox(width: ReevSpacing.s2),
                      Expanded(
                        child: Text(
                          s.agentsFileCopyTitle,
                          style: typography.base.copyWith(
                            color: colors.foreground,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: ReevSpacing.s4),
                  Container(
                    padding: const EdgeInsets.all(ReevSpacing.s3),
                    decoration: BoxDecoration(
                      color: colors.surface,
                      borderRadius: context.shape.lgRadius,
                      border: Border.all(color: colors.border),
                    ),
                    child: Column(
                      children: [
                        _pathRow(
                          s.agentsFileSourceLabel,
                          sourcePath ?? s.agentsFileLoading,
                        ),
                        const SizedBox(height: ReevSpacing.s2),
                        _pathRow(
                          s.agentsFileTargetLabel,
                          targetPath ?? s.agentsFileLoading,
                        ),
                      ],
                    ),
                  ),
                  if (!supported && !loading) ...[
                    const SizedBox(height: ReevSpacing.s4),
                    ReevBanner(
                      kind: ReevBannerKind.warning,
                      message: s.agentsFileMissingSource,
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _pathRow(String label, String path) {
    return Builder(
      builder: (context) {
        final colors = context.colors;
        final typography = context.typography;
        return Row(
          children: [
            SizedBox(
              width: 80,
              child: Text(
                label,
                style: typography.base.copyWith(color: colors.foregroundSubtle),
              ),
            ),
            Expanded(
              child: Directionality(
                textDirection: TextDirection.ltr,
                child: Text(
                  path,
                  overflow: TextOverflow.ellipsis,
                  style: typography.monoBase.copyWith(color: colors.foreground),
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _MigrationStep extends StatelessWidget {
  const _MigrationStep({required this.execution});

  final ReevMigrationExecution execution;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 576),
        child: Container(
          padding: const EdgeInsets.all(ReevSpacing.s6),
          decoration: BoxDecoration(
            color: colors.background,
            borderRadius: context.shape.xlRadius,
            border: Border.all(color: colors.border),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Text(
                    s.overallProgressLabel,
                    style: typography.base.copyWith(
                      color: colors.foregroundSubtle,
                    ),
                  ),
                  Text(
                    percentRun(execution.progress),
                    style: typography.base.copyWith(
                      color: colors.foregroundSubtle,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: ReevSpacing.s2),
              ReevProgress(
                value: execution.progress / 100,
                semanticLabel: s.overallProgressLabel,
              ),
              const SizedBox(height: ReevSpacing.s5),
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    width: 20,
                    height: 20,
                    child: CircularProgressIndicator(
                      strokeWidth: 2,
                      color: colors.foregroundSubtle,
                    ),
                  ),
                  const SizedBox(width: ReevSpacing.s3),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          s.migrationProgress(execution.progress),
                          style: typography.base.copyWith(
                            color: colors.foreground,
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                        const SizedBox(height: ReevSpacing.s1),
                        Text(
                          execution.currentTaskLabel ?? s.migrationReady,
                          style: typography.base.copyWith(
                            color: colors.foregroundSubtle,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _FinishStep extends StatelessWidget {
  const _FinishStep({required this.execution});

  final ReevMigrationExecution execution;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;

    Widget summaryCard(String title, int imported, int skipped, int failed) {
      return Container(
        padding: const EdgeInsets.all(ReevSpacing.s4),
        decoration: BoxDecoration(
          color: colors.card,
          borderRadius: context.shape.xlRadius,
          border: Border.all(color: colors.border),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              title,
              style: typography.base.copyWith(
                color: colors.foreground,
                fontWeight: FontWeight.w500,
              ),
            ),
            const SizedBox(height: ReevSpacing.s2),
            for (final row in [
              (s.finishLabelImported, imported),
              (s.finishLabelSkipped, skipped),
              (s.finishLabelFailed, failed),
            ])
              Padding(
                padding: const EdgeInsets.only(top: ReevSpacing.s1),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text(
                      row.$1,
                      style: typography.base.copyWith(
                        color: colors.foregroundSubtle,
                      ),
                    ),
                    Text(
                      '${row.$2}',
                      style: typography.base.copyWith(
                        color: colors.foregroundSubtle,
                      ),
                    ),
                  ],
                ),
              ),
          ],
        ),
      );
    }

    return Column(
      children: [
        const SizedBox(height: ReevSpacing.s8),
        Container(
          width: 56,
          height: 56,
          decoration: BoxDecoration(
            color: colors.success,
            shape: BoxShape.circle,
          ),
          child: Icon(Icons.check, size: 28, color: colors.successForeground),
        ),
        const SizedBox(height: ReevSpacing.s4),
        Text(
          s.finishDone,
          style: typography.xl.copyWith(
            color: colors.foreground,
            fontWeight: FontWeight.w500,
            fontSize: 24,
          ),
        ),
        const SizedBox(height: ReevSpacing.s2),
        Text(
          s.finishReady,
          style: typography.base.copyWith(color: colors.foregroundSubtle),
        ),
        if (execution.error != null) ...[
          const SizedBox(height: ReevSpacing.s4),
          ReevBanner(kind: ReevBannerKind.warning, message: execution.error!),
        ],
        const SizedBox(height: ReevSpacing.s8),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(
              child: summaryCard(
                s.finishSummarySessions,
                execution.sessionImported,
                execution.sessionSkipped,
                execution.sessionFailed,
              ),
            ),
            const SizedBox(width: ReevSpacing.s3),
            Expanded(
              child: summaryCard(
                s.finishSummaryAgentsFile,
                execution.agentsFileImported,
                execution.agentsFileSkipped,
                execution.agentsFileFailed,
              ),
            ),
            const SizedBox(width: ReevSpacing.s3),
            Expanded(
              child: summaryCard(
                s.finishSummarySettings,
                execution.settingsImported,
                execution.settingsSkipped,
                execution.settingsFailed,
              ),
            ),
          ],
        ),
      ],
    );
  }
}
