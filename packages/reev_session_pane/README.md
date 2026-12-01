# reev_session_pane
Session screen: floating glass header (ReevGlassHeader, the one blur layer), tasks panel, reverse timeline, composer with IME-safe chips.
Depends on ../reev_design (path). Glass: header = ReevGlassHeader; task list, composer and banners = PaneGlass (ReevFakeGlass over a 93% background underlay so text behind is illegible; no BackdropFilter).
Interfaces to mock/replace: SessionPaneController, ToolCardBuilder, MarkdownBuilder, ChipSource, SessionPaneHost.
Tests: `flutter test` (16). Fonts for goldens come from test/flutter_test_config.dart, which loads ../reev_design/assets/fonts (same approach as reev_design), so there is no duplicated font copy.
Regenerate goldens: flutter test --update-goldens
