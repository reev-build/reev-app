import 'package:reev_markdown/reev_markdown.dart';

MdTheme testTheme({bool dark = false}) =>
    dark ? MdTheme.dark() : MdTheme.light();
