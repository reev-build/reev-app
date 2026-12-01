import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'hero_visual.dart';
import 'onboarding_strings.dart';

/// UI modes (web: InterfaceMode).
enum ReevInterfaceMode { coding, office }

/// Occupation values in the exact order of occupationOptions.ts.
enum ReevOccupation {
  developer,
  independent,
  infrastructure,
  product,
  design,
  student,
  finance,
  creator,
  operations,
  marketing,
  legal,
  other,
}

/// What the user answered (or skipped) in the occupation onboarding.
/// `null` occupation/mode means that step was skipped — the web records a
/// skip as an explicit null answer rather than a fallback value.
class ReevOnboardingAnswers {
  const ReevOnboardingAnswers({
    required this.occupation,
    required this.mode,
    required this.memory,
    required this.suggestions,
    required this.migration,
  });

  final ReevOccupation? occupation;
  final ReevInterfaceMode? mode;
  final bool memory;
  final bool suggestions;
  final bool migration;
}

const _occupationIcons = <ReevOccupation, IconData>{
  ReevOccupation.developer: Icons.code,
  ReevOccupation.independent: Icons.rocket_launch_outlined,
  ReevOccupation.infrastructure: Icons.verified_user_outlined,
  ReevOccupation.product: Icons.dashboard_outlined,
  ReevOccupation.design: Icons.design_services_outlined,
  ReevOccupation.student: Icons.school_outlined,
  ReevOccupation.finance: Icons.business_center_outlined,
  ReevOccupation.creator: Icons.videocam_outlined,
  ReevOccupation.operations: Icons.storefront_outlined,
  ReevOccupation.marketing: Icons.campaign_outlined,
  ReevOccupation.legal: Icons.balance_outlined,
  ReevOccupation.other: Icons.more_horiz,
};

/// OccupationOnboarding port: the first-run 3-step full-screen flow
/// (occupation grid → UI mode → preferences). Structure, skip semantics and
/// defaults mirror OccupationOnboarding.tsx; persistence, telemetry and the
/// onboarding-record RPC stay in the host via [onSave] / [onClose].
class ReevOccupationOnboarding extends StatefulWidget {
  const ReevOccupationOnboarding({
    super.key,
    required this.onSave,
    required this.onClose,
    this.initialOccupation = ReevOccupation.developer,
    this.initialMode,
    this.initialMemory = false,
    this.initialSuggestions = false,
    this.windowControls,
  });

  /// Persist the answers. [skipped] is true when the user skipped the
  /// preferences step (the web then stores conservative defaults). Returns
  /// true on success; on false the inline error is shown.
  final Future<bool> Function(ReevOnboardingAnswers answers, bool skipped)
  onSave;

  /// Close without saving (X button or Escape on the web).
  final VoidCallback onClose;

  final ReevOccupation? initialOccupation;
  final ReevInterfaceMode? initialMode;
  final bool initialMemory;
  final bool initialSuggestions;

  /// Desktop window controls slotted top-right (web: DesktopWindowControls).
  final Widget? windowControls;

  @override
  State<ReevOccupationOnboarding> createState() =>
      _ReevOccupationOnboardingState();
}

class _ReevOccupationOnboardingState extends State<ReevOccupationOnboarding> {
  int _step = 0; // 0 = role, 1 = mode, 2 = preferences
  ReevOccupation? _occupation = ReevOccupation.developer;
  ReevInterfaceMode? _mode;
  bool _memory = false;
  bool _suggestions = false;
  bool _suggestionsEdited = false;
  bool _migration = false;
  bool _saving = false;
  bool _error = false;

  @override
  void initState() {
    super.initState();
    _occupation = widget.initialOccupation;
    _mode = widget.initialMode;
    _memory = widget.initialMemory;
    _suggestions = widget.initialSuggestions;
  }

  bool get _preferences => _step == 2;

  void _selectMode(ReevInterfaceMode value) {
    setState(() {
      // Web rule: choosing a mode resets memory to the mode default, and a
      // fresh switch to office re-enables suggestions unless the user
      // already edited that toggle.
      _memory = value == ReevInterfaceMode.office;
      if (value != _mode &&
          value == ReevInterfaceMode.office &&
          !_suggestionsEdited) {
        _suggestions = true;
      }
      _mode = value;
    });
  }

  Future<void> _save({required bool skip}) async {
    if (_saving) return;
    setState(() {
      _saving = true;
      _error = false;
    });
    final answers = ReevOnboardingAnswers(
      occupation: _occupation,
      mode: _mode,
      memory: skip ? false : _memory,
      suggestions: !skip && _mode == ReevInterfaceMode.office && _suggestions,
      migration: _migration,
    );
    final ok = await widget.onSave(answers, skip);
    if (!mounted) return;
    setState(() {
      _saving = false;
      _error = !ok;
    });
  }

  void _skip(ReevOnboardingStrings s) {
    if (_preferences) {
      _save(skip: true);
    } else {
      setState(() {
        if (_step == 0) {
          _occupation = null;
          _step = 1;
        } else {
          _mode = null;
          _step = 2;
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;

    final title = _preferences
        ? s.occupationPreferences
        : _step == 1
        ? s.occupationModeTitle
        : s.occupationTitle;
    final description = _preferences
        ? s.occupationPreferencesDescription
        : _step == 1
        ? s.occupationModeDescription
        : s.occupationDescription;

    final content = SafeArea(
      child: Column(
        children: [
          ReevOnboardingFlowHeader(
            step: _step,
            saving: _saving,
            onBack: () => setState(() => _step = _step == 2 ? 1 : 0),
            onClose: _saving ? () {} : widget.onClose,
          ),
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s6,
                vertical: ReevSpacing.s4,
              ),
              child: Center(
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 512), // max-w-lg
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        title,
                        textAlign: TextAlign.center,
                        style: typography.xl.copyWith(
                          color: colors.foreground,
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                      const SizedBox(height: ReevSpacing.s3),
                      Text(
                        description,
                        textAlign: TextAlign.center,
                        style: typography.base.copyWith(
                          color: colors.foregroundSubtle,
                          height: 1.6,
                        ),
                      ),
                      const SizedBox(height: ReevSpacing.s8),
                      if (_step == 0)
                        _OccupationGrid(
                          occupation: _occupation,
                          saving: _saving,
                          labels: s.occupationOptions,
                          onSelect: (value) =>
                              setState(() => _occupation = value),
                        )
                      else if (_step == 1)
                        _ModeSelector(
                          mode: _mode,
                          saving: _saving,
                          onSelect: _selectMode,
                        )
                      else
                        _PreferencesList(
                          mode: _mode,
                          memory: _memory,
                          suggestions: _suggestions,
                          migration: _migration,
                          saving: _saving,
                          onMemory: (v) => setState(() => _memory = v),
                          onSuggestions: (v) => setState(() {
                            _suggestionsEdited = true;
                            _suggestions = v;
                          }),
                          onMigration: (v) => setState(() => _migration = v),
                        ),
                      if (_error) ...[
                        const SizedBox(height: ReevSpacing.s4),
                        Text(
                          s.occupationError,
                          style: typography.sm.copyWith(
                            color: colors.destructive,
                          ),
                        ),
                      ],
                      const SizedBox(height: ReevSpacing.s6),
                      ReevButton(
                        label: _saving
                            ? s.occupationSaving
                            : _preferences
                            ? s.occupationStart
                            : s.occupationContinue,
                        onPressed:
                            _saving || (_step == 0 && _occupation == null)
                            ? null
                            : () {
                                if (!_preferences) {
                                  setState(() => _step = _step == 0 ? 1 : 2);
                                } else {
                                  _save(skip: false);
                                }
                              },
                      ),
                      const SizedBox(height: ReevSpacing.s2),
                      Center(
                        child: TextButton(
                          onPressed: _saving ? null : () => _skip(s),
                          child: Text(
                            s.occupationSkip,
                            style: typography.base.copyWith(
                              color: colors.foregroundSubtle,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );

    final visual = _OccupationVisual(
      heroTitle: s.occupationHeroTitle,
      heroDescription: s.occupationHeroDescription,
    );

    return Scaffold(
      backgroundColor: colors.background,
      body: LayoutBuilder(
        builder: (context, constraints) {
          // Web: side visual only at lg (>=1024px); single column below that.
          final wide = constraints.maxWidth >= 1024;
          return Stack(
            children: [
              if (wide)
                Row(
                  children: [
                    Expanded(child: content),
                    Expanded(
                      child: Padding(
                        padding: const EdgeInsets.all(ReevSpacing.s1),
                        child: visual,
                      ),
                    ),
                  ],
                )
              else
                content,
              if (widget.windowControls != null)
                PositionedDirectional(
                  top: 4,
                  end: 4,
                  child: widget.windowControls!,
                ),
            ],
          );
        },
      ),
    );
  }
}

/// Header with back button, 3-step progress segments and close button
/// (web: OnboardingHeader).
class ReevOnboardingFlowHeader extends StatelessWidget {
  const ReevOnboardingFlowHeader({
    super.key,
    required this.step,
    required this.saving,
    required this.onBack,
    required this.onClose,
  });

  final int step;
  final bool saving;
  final VoidCallback onBack;
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final stepLabels = [
      s.occupationStepRole,
      s.occupationStepMode,
      s.occupationStepPreferences,
    ];

    return SizedBox(
      height: 56,
      child: Padding(
        padding: const EdgeInsetsDirectional.symmetric(
          horizontal: ReevSpacing.s6,
        ),
        child: Row(
          children: [
            SizedBox(
              width: 96,
              child: step > 0
                  ? Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: TextButton.icon(
                        onPressed: saving ? null : onBack,
                        icon: const Icon(
                          Icons.arrow_back,
                          size: 16,
                          textDirection: TextDirection.ltr,
                        ),
                        label: Text(s.occupationBack),
                        style: TextButton.styleFrom(
                          foregroundColor: colors.foregroundSubtle,
                        ),
                      ),
                    )
                  : null,
            ),
            Expanded(
              child: Semantics(
                label: stepLabels[step],
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    for (var i = 0; i < 3; i++) ...[
                      if (i > 0) const SizedBox(width: ReevSpacing.s2),
                      Expanded(
                        child: AnimatedContainer(
                          duration: const Duration(milliseconds: 150),
                          height: 4,
                          decoration: BoxDecoration(
                            color: i <= step ? colors.primary : colors.border,
                            borderRadius: BorderRadius.circular(
                              context.shape.full,
                            ),
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
            SizedBox(
              width: 96,
              child: Align(
                alignment: AlignmentDirectional.centerEnd,
                child: IconButton(
                  tooltip: s.occupationClose,
                  onPressed: saving ? null : onClose,
                  icon: const Icon(Icons.close, size: 16),
                  color: colors.foregroundSubtle,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _OccupationGrid extends StatelessWidget {
  const _OccupationGrid({
    required this.occupation,
    required this.saving,
    required this.labels,
    required this.onSelect,
  });

  final ReevOccupation? occupation;
  final bool saving;
  final List<String> labels;
  final ValueChanged<ReevOccupation> onSelect;

  @override
  Widget build(BuildContext context) {
    final values = ReevOccupation.values;
    return LayoutBuilder(
      builder: (context, constraints) {
        final twoColumns = constraints.maxWidth >= 640; // sm:grid-cols-2
        final tileWidth = twoColumns
            ? (constraints.maxWidth - ReevSpacing.s3) / 2
            : constraints.maxWidth;
        return Semantics(
          label: ReevOnboardingStrings.of(context).occupationTitle,
          container: true,
          child: Wrap(
            spacing: ReevSpacing.s3,
            runSpacing: ReevSpacing.s3,
            children: [
              for (var i = 0; i < values.length; i++)
                SizedBox(
                  width: tileWidth,
                  child: _OptionTile(
                    icon: _occupationIcons[values[i]] ?? Icons.more_horiz,
                    label: labels[i],
                    selected: occupation == values[i],
                    enabled: !saving,
                    onTap: () => onSelect(values[i]),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}

class _OptionTile extends StatelessWidget {
  const _OptionTile({
    required this.icon,
    required this.label,
    required this.selected,
    required this.enabled,
    required this.onTap,
  });

  final IconData icon;
  final String label;
  final bool selected;
  final bool enabled;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    final shape = context.shape;
    return InkWell(
      onTap: enabled ? onTap : null,
      borderRadius: shape.xlRadius,
      child: Container(
        constraints: const BoxConstraints(minHeight: 48),
        padding: const EdgeInsets.all(ReevSpacing.s3),
        decoration: BoxDecoration(
          color: selected ? colors.cardSelected : colors.card,
          borderRadius: shape.xlRadius,
          border: Border.all(
            color: selected
                ? colors.foreground.withValues(alpha: 0.6)
                : colors.cardBorder,
          ),
        ),
        child: Row(
          children: [
            Icon(
              icon,
              size: 20,
              color: selected ? colors.foreground : colors.foregroundSubtle,
            ),
            const SizedBox(width: ReevSpacing.s3),
            Expanded(
              child: Text(
                label,
                style: context.typography.base.copyWith(
                  color: colors.foreground,
                ),
              ),
            ),
            const SizedBox(width: ReevSpacing.s3),
            _CheckCircle(selected: selected),
          ],
        ),
      ),
    );
  }
}

class _CheckCircle extends StatelessWidget {
  const _CheckCircle({required this.selected});

  final bool selected;

  @override
  Widget build(BuildContext context) {
    final colors = context.colors;
    return Container(
      width: 16,
      height: 16,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: selected ? colors.primary : const Color(0x00000000),
        border: Border.all(color: selected ? colors.primary : colors.border),
      ),
      child: selected
          ? Icon(Icons.check, size: 12, color: colors.primaryForeground)
          : null,
    );
  }
}

class _ModeSelector extends StatelessWidget {
  const _ModeSelector({
    required this.mode,
    required this.saving,
    required this.onSelect,
  });

  final ReevInterfaceMode? mode;
  final bool saving;
  final ValueChanged<ReevInterfaceMode> onSelect;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;

    Widget card(
      ReevInterfaceMode value,
      IconData icon,
      String title,
      String description,
    ) {
      final selected = mode == value;
      return InkWell(
        onTap: saving ? null : () => onSelect(value),
        borderRadius: context.shape.xlRadius,
        child: Container(
          padding: const EdgeInsets.all(ReevSpacing.s5),
          decoration: BoxDecoration(
            color: selected ? colors.cardSelected : colors.card,
            borderRadius: context.shape.xlRadius,
            border: Border.all(
              color: selected
                  ? colors.foreground.withValues(alpha: 0.6)
                  : colors.cardBorder,
            ),
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Icon(icon, size: 20, color: colors.foregroundSubtle),
              const SizedBox(width: ReevSpacing.s4),
              Expanded(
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
                    Text(
                      description,
                      style: typography.sm.copyWith(
                        color: colors.foregroundSubtle,
                        height: 1.5,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: ReevSpacing.s3),
              _CheckCircle(selected: selected),
            ],
          ),
        ),
      );
    }

    return Semantics(
      label: s.occupationModeTitle,
      container: true,
      child: Column(
        children: [
          card(
            ReevInterfaceMode.coding,
            Icons.code,
            s.occupationCoding,
            s.occupationCodingDescription,
          ),
          const SizedBox(height: ReevSpacing.s3),
          card(
            ReevInterfaceMode.office,
            Icons.dashboard_outlined,
            s.occupationOffice,
            s.occupationOfficeDescription,
          ),
        ],
      ),
    );
  }
}

class _PreferencesList extends StatelessWidget {
  const _PreferencesList({
    required this.mode,
    required this.memory,
    required this.suggestions,
    required this.migration,
    required this.saving,
    required this.onMemory,
    required this.onSuggestions,
    required this.onMigration,
  });

  final ReevInterfaceMode? mode;
  final bool memory;
  final bool suggestions;
  final bool migration;
  final bool saving;
  final ValueChanged<bool> onMemory;
  final ValueChanged<bool> onSuggestions;
  final ValueChanged<bool> onMigration;

  @override
  Widget build(BuildContext context) {
    final s = ReevOnboardingStrings.of(context);
    final colors = context.colors;
    final typography = context.typography;

    Widget item(
      String title,
      String description,
      bool checked,
      ValueChanged<bool> onChanged,
    ) {
      return InkWell(
        onTap: saving ? null : () => onChanged(!checked),
        borderRadius: context.shape.xlRadius,
        child: Container(
          padding: const EdgeInsets.all(ReevSpacing.s5),
          decoration: BoxDecoration(
            color: colors.card,
            borderRadius: context.shape.xlRadius,
            border: Border.all(color: colors.cardBorder),
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ReevCheckbox(
                value: checked,
                onChanged: saving ? (_) {} : onChanged,
              ),
              const SizedBox(width: ReevSpacing.s4),
              Expanded(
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
                    const SizedBox(height: ReevSpacing.s1),
                    Text(
                      description,
                      style: typography.sm.copyWith(
                        color: colors.foregroundSubtle,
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

    return Column(
      children: [
        // Web rule: proactive suggestions only appear in office mode.
        if (mode == ReevInterfaceMode.office) ...[
          item(
            s.occupationSuggestions,
            s.occupationSuggestionsDescription,
            suggestions,
            onSuggestions,
          ),
          const SizedBox(height: ReevSpacing.s3),
        ],
        item(
          s.occupationMemory,
          s.occupationMemoryDescription,
          memory,
          onMemory,
        ),
        const SizedBox(height: ReevSpacing.s3),
        item(
          s.occupationMigration,
          s.occupationMigrationDescription,
          migration,
          onMigration,
        ),
      ],
    );
  }
}

/// Right-hand visual pane (web: OccupationOnboardingVisual): mesh backdrop,
/// logo badge with sweep, hero title/description. Hidden below lg on the web;
/// the parent only builds it in the wide layout.
class _OccupationVisual extends StatelessWidget {
  const _OccupationVisual({
    required this.heroTitle,
    required this.heroDescription,
  });

  final String heroTitle;
  final String heroDescription;

  @override
  Widget build(BuildContext context) {
    final palette = ReevHeroPalette.of(context);
    return ClipRRect(
      borderRadius: context.shape.xlRadius,
      child: Container(
        decoration: BoxDecoration(
          border: Border.all(color: context.colors.border),
          borderRadius: context.shape.xlRadius,
        ),
        child: ReevHeroVisual(
          child: Center(
            // Web: max-w-[640px] content column, start-aligned in both
            // directions so AR/EN blocks sit at the same inset.
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: Padding(
                padding: const EdgeInsetsDirectional.all(ReevSpacing.s8),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const ReevBrandLogoShell(
                      size: 72,
                      child: Icon(Icons.bolt_rounded, color: Colors.white),
                    ),
                    const SizedBox(height: ReevSpacing.s10),
                    Text(
                      heroTitle,
                      style: context.typography.xl.copyWith(
                        color: palette.heading,
                        fontWeight: FontWeight.w600,
                        fontSize: 32,
                        height: 1.15,
                      ),
                    ),
                    const SizedBox(height: ReevSpacing.s6),
                    Text(
                      heroDescription,
                      style: context.typography.base.copyWith(
                        color: palette.description,
                        height: 26 / 16,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
