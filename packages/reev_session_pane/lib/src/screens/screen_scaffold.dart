import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Page frame shared by the four screens: back button at 44, wrapped title.
class ScreenScaffold extends StatelessWidget {
  const ScreenScaffold(
      {super.key,
      required this.title,
      required this.backLabel,
      required this.body,
      this.actions = const []});
  final String title;
  final String backLabel;
  final Widget body;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Scaffold(
      backgroundColor: c.background,
      appBar: AppBar(
        backgroundColor: c.background,
        elevation: 0,
        scrolledUnderElevation: 0,
        toolbarHeight: 56,
        leading: Semantics(
          button: true,
          label: backLabel,
          excludeSemantics: true,
          child: IconButton(
            key: const Key('screen-back'),
            tooltip: backLabel,
            constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
            icon: const BackButtonIcon(),
            onPressed: () => Navigator.maybePop(context),
          ),
        ),
        title: Text(title,
            maxLines: 2,
            style: context.typography.lg.copyWith(color: c.foreground)),
        actions: actions,
      ),
      body: SafeArea(top: false, child: body),
    );
  }
}

/// Section header text used by the screens.
class ScreenSectionTitle extends StatelessWidget {
  const ScreenSectionTitle(this.text, {super.key});
  final String text;
  @override
  Widget build(BuildContext context) => Padding(
        padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s2),
        child: Semantics(
          header: true,
          child: Text(text,
              style: context.typography.base.copyWith(
                  fontWeight: FontWeight.w600,
                  color: context.colors.foreground)),
        ),
      );
}

/// Glass-less card used for grouped content (solid fill, md radius).
class ScreenCard extends StatelessWidget {
  const ScreenCard(
      {super.key,
      required this.child,
      this.padding = const EdgeInsetsDirectional.all(ReevSpacing.s4)});
  final Widget child;
  final EdgeInsetsGeometry padding;
  @override
  Widget build(BuildContext context) => DecoratedBox(
        decoration: BoxDecoration(
          color: context.colors.input,
          border: Border.all(color: context.colors.border),
          borderRadius: BorderRadius.circular(16),
        ),
        child: Padding(padding: padding, child: child),
      );
}
