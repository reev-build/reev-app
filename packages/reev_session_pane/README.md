# reev_session_pane
Session screen: floating glass header (ReevGlassHeader, the one blur layer), tasks panel, reverse timeline, composer with IME-safe chips.
Depends on ../reev_design (path). Glass: header = ReevGlassHeader; task list, composer and banners = PaneGlass (ReevFakeGlass over a 93% background underlay so text behind is illegible; no BackdropFilter).
Interfaces to mock/replace: SessionPaneController, ToolCardBuilder, MarkdownBuilder, ChipSource, SessionPaneHost.

One dependency the pane is not supposed to need, kept on purpose: `rowBuilder` is
the seam, so the pane does not know what the shipped row is - except for
`ReevUnreadableRow`, imported in lib/src/widgets/row_view.dart. A kind this build
cannot read has to draw the same line on every host, and the pane's own arm used
to draw a blank one, which is how the pane and the app came to disagree about the
same input. Extracting the widget is the larger change (its text comes from
reev_timeline_rows' ReevRowStrings table, so the extraction drags the table with
it), so the import is the smaller cost. Do not "fix" this by copying the widget
into the pane: a copy is what drifted in the first place.
Tests: `flutter test` (16). Fonts for goldens come from test/flutter_test_config.dart, which loads ../reev_design/assets/fonts (same approach as reev_design), so there is no duplicated font copy.
Regenerate goldens: flutter test --update-goldens
