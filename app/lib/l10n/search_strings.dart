import 'package:flutter/widgets.dart';

/// Search-sheet strings that do not exist in the reev_l10n catalog yet.
///
/// packages/reev_l10n is generated from ARB files and is out of this change's
/// scope, so these live here with both languages until the keys are promoted
/// into app_en.arb / app_ar.arb. Arabic is a machine draft pending native
/// review, like the rest of the catalog.
class SearchStrings {
  const SearchStrings({
    required this.recentSection,
    required this.sessionsSection,
    required this.messagesSection,
    required this.noResultsHint,
    required this.searching,
    required this.unavailableTitle,
    required this.unavailableNoIndex,
    required this.unavailableNoChannel,
    required this.unavailableNoTransport,
    required this.unavailableFailed,
    required this.degradedNote,
    required this.partialNote,
    required this.behindNote,
    required this.behindEmptyTitle,
    required this.behindEmptyHint,
    required this.behindFailedNote,
    required this.behindFailedHint,
    required this.retry,
    required this.loadMore,
    required this.loadMoreFailed,
    required this.findPlaceholder,
    required this.findPrevious,
    required this.findNext,
    required this.findClose,
    required this.findNoResults,
    required this.findNotInPlace,
    required this.evidenceTitle,
  });

  final String recentSection;
  final String sessionsSection;
  final String messagesSection;
  final String noResultsHint;
  final String searching;
  final String unavailableTitle;
  final String unavailableNoIndex;
  final String unavailableNoChannel;
  final String unavailableNoTransport;
  final String unavailableFailed;
  final String degradedNote;
  final String partialNote;

  /// The index is behind the session store: the list may be missing matches that exist.
  final String behindNote;

  /// Empty list while the index is behind: what to say instead of "no results".
  final String behindEmptyTitle;
  final String behindEmptyHint;

  /// The feed pass failed: the index is not catching up, it stopped.
  final String behindFailedNote;
  final String behindFailedHint;
  final String retry;

  /// Label on the row that fetches the next page of message hits.
  final String loadMore;

  /// The next page failed; the rows already on screen are untouched.
  final String loadMoreFailed;

  /// Find inside one conversation.
  final String findPlaceholder;
  final String findPrevious;
  final String findNext;
  final String findClose;
  final String findNoResults;

  /// Said whenever a match is found but cannot be highlighted in place: the
  /// row is marked as a whole instead. One sentence for every reason (markdown,
  /// a multi-part message, a folded spelling), so there is one thing to read.
  final String findNotInPlace;

  /// Label on a hit whose session title also matches the query.
  final String evidenceTitle;

  static const SearchStrings english = SearchStrings(
    recentSection: 'Recent',
    sessionsSection: 'Sessions',
    messagesSection: 'Messages',
    noResultsHint: 'Nothing matches that word. Try another.',
    searching: 'Searching...',
    unavailableTitle: 'Search is not available yet',
    unavailableNoIndex:
        'The on-device index is empty, so only session titles can match.',
    unavailableNoChannel: 'This build cannot reach the search service.',
    unavailableNoTransport: 'Not connected. Session titles still match.',
    unavailableFailed: 'Search failed. Check the connection and try again.',
    degradedNote: 'Showing the newest matches.',
    partialNote: 'Some results may be missing.',
    behindNote: 'Some results may be missing: the index is still catching up.',
    behindEmptyTitle: 'Nothing found yet.',
    behindEmptyHint:
        'The index has not finished reading your sessions, so this is not a complete answer.',
    behindFailedNote: 'Search is not updating: the last index pass failed. Results may be missing.',
    behindFailedHint:
        'The index could not read your sessions on its last pass, so this is not a complete answer.',
    retry: 'Retry',
    loadMore: 'Load more',
    loadMoreFailed: 'Could not load more. Tap to retry.',
    findPlaceholder: 'Find in this conversation',
    findPrevious: 'Previous',
    findNext: 'Next',
    findClose: 'Close',
    findNoResults: 'No match in this conversation.',
    findNotInPlace: 'Found, but not highlighted in place.',
    evidenceTitle: 'title',
  );

  static const SearchStrings arabic = SearchStrings(
    recentSection: 'الأحدث',
    sessionsSection: 'الجلسات',
    messagesSection: 'الرسائل',
    noResultsHint: 'لا شيء يطابق هذه الكلمة. جرّب كلمة أخرى.',
    searching: 'جارٍ البحث...',
    unavailableTitle: 'البحث غير متاح بعد',
    unavailableNoIndex: 'فهرس الجهاز فارغ، لذا تُطابَق عناوين الجلسات فقط.',
    unavailableNoChannel: 'هذا الإصدار لا يستطيع الوصول إلى خدمة البحث.',
    unavailableNoTransport: 'لا يوجد اتصال. ما زالت عناوين الجلسات تُطابَق.',
    unavailableFailed: 'فشل البحث. تحقّق من الاتصال وحاول مرة أخرى.',
    degradedNote: 'يتم عرض أحدث النتائج.',
    partialNote: 'قد تكون بعض النتائج مفقودة.',
    behindNote: 'قد تكون بعض النتائج مفقودة: الفهرس ما زال يلحق بالجلسات.',
    behindEmptyTitle: 'لا نتائج بعد.',
    behindEmptyHint:
        'لم ينتهِ الفهرس من قراءة جلساتك، لذا هذه ليست إجابة كاملة.',
    behindFailedNote: 'البحث لا يتحدّث: فشلت آخر محاولة للفهرسة. قد تكون بعض النتائج مفقودة.',
    behindFailedHint:
        'تعذّر على الفهرس قراءة جلساتك في آخر محاولة، لذا هذه ليست إجابة كاملة.',
    retry: 'إعادة المحاولة',
    loadMore: 'تحميل المزيد',
    loadMoreFailed: 'تعذّر تحميل المزيد. اضغط للمحاولة.',
    findPlaceholder: 'ابحث في هذه المحادثة',
    findPrevious: 'السابق',
    findNext: 'التالي',
    findClose: 'إغلاق',
    findNoResults: 'لا يوجد تطابق في هذه المحادثة.',
    findNotInPlace: 'تم العثور عليه، لكن دون تظليل في مكانه.',
    evidenceTitle: 'العنوان',
  );

  /// Arabic is the app's default locale (see AppL10n.defaultLocale), so
  /// anything that is not English reads Arabic.
  static SearchStrings of(BuildContext context) =>
      Localizations.localeOf(context).languageCode == 'en' ? english : arabic;
}
