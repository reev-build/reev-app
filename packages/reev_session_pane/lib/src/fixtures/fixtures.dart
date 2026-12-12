import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';
import '../interfaces/controller.dart';
import '../model/rows.dart';
import '../model/state.dart';
import '../widgets/pane_markdown.dart';

class FixtureController implements SessionPaneController {
  final questionAnswers = <String>[];

  /// Model-config banner action: how many times the picker was asked for.
  int pickerOpened = 0;
  @override
  void openModelPicker() => pickerOpened++;
  @override
  Future<void> answerQuestion(String promptId, List<QuestionAnswer> answers,
      {bool decline = false}) async {
    if (decline) {
      questionAnswers.add('$promptId:DECLINE');
      _s.value = _rebuild(clearQuestion: true);
      return;
    }
    questionAnswers.add(
        '$promptId:${answers.map((a) => '${a.itemId}=${a.selected.join('+')}${a.otherText ?? ''}').join(',')}');
    _s.value = _rebuild(clearQuestion: true);
  }

  FixtureController(SessionPaneState initial) : _s = ValueNotifier(initial);
  final ValueNotifier<SessionPaneState> _s;
  final sent = <String>[];
  var stopped = 0;
  @override
  ValueListenable<SessionPaneState> get state => _s;
  @override
  Future<void> sendText(String text, List<ComposerChip> chips) async {
    sent.add(text);
    final n = _s.value.rows.length;
    _s.value =
        _rebuild(rows: [..._s.value.rows, UserInputRow('u$n', text: text)]);
  }

  @override
  Future<void> stop() async => stopped++;
  @override
  Future<void> setMode(ApprovalMode m) async => _s.value = _rebuild(mode: m);
  @override
  Future<void> loadOlder() async {}
  final answers = <String>[];
  final queuedActions = <String>[];
  @override
  Future<void> cancelQueued(String rowId) async {
    queuedActions.add('cancel:$rowId');
    _s.value =
        _rebuild(rows: _s.value.rows.where((r) => r.id != rowId).toList());
  }

  @override
  Future<void> sendQueued(String rowId) async =>
      queuedActions.add('send:$rowId');
  @override
  Future<void> editQueued(String rowId, String newText) async =>
      queuedActions.add('edit:$rowId:$newText');
  @override
  Future<void> moveQueued(String rowId, int delta) async =>
      queuedActions.add('move:$rowId:$delta');
  final retried = <String>[];
  var retries = 0, reconnects = 0;
  List<ComposerChip> picked = const [];
  @override
  Future<void> retrySend(String rowId) async => retried.add(rowId);
  @override
  Future<void> retry() async => retries++;
  @override
  Future<void> reconnect() async => reconnects++;
  @override
  Future<List<ComposerChip>> pickAttachments() async => picked;
  @override
  Future<void> retryAttachment(String chipId) async =>
      retried.add('att:$chipId');
  @override
  Future<void> resumeQueue() async => queuedActions.add('resume');

  @override
  void dismissQuotaBanner() => queuedActions.add('quota-dismiss');

  @override
  void quotaBannerAction() => queuedActions.add('quota-action');

  final hookActions = <String>[];
  @override
  Future<void> reviewWorkspaceHooks() async => hookActions.add('review');
  @override
  Future<void> dismissWorkspaceHooks() async {
    hookActions.add('dismiss');
    _s.value = _rebuild(clearHookAdmission: true);
  }

  @override
  Future<void> answerPermission(String promptId, String optionId,
      {String? text}) async {
    answers.add('$promptId:$optionId:${text ?? ''}');
    _s.value = _rebuild(clearPermission: true);
  }

  @override
  void dismissBanner(String id) => _s.value =
      _rebuild(banners: _s.value.banners.where((b) => b.id != id).toList());

  SessionPaneState _rebuild(
          {List<ConversationRow>? rows,
          ApprovalMode? mode,
          List<SessionBanner>? banners,
          bool clearPermission = false,
          bool clearHookAdmission = false,
          bool clearQuestion = false}) =>
      SessionPaneState(
        connection: _s.value.connection,
        apiRetry: _s.value.apiRetry,
        title: _s.value.title,
        rows: rows ?? _s.value.rows,
        tasks: _s.value.tasks,
        capabilities: _s.value.capabilities,
        mode: mode ?? _s.value.mode,
        banners: banners ?? _s.value.banners,
        hasOlder: _s.value.hasOlder,
        modelLabel: _s.value.modelLabel,
        contextUsage: _s.value.contextUsage,
        permission: clearPermission ? null : _s.value.permission,
        hookAdmission: clearHookAdmission ? null : _s.value.hookAdmission,
        question: clearQuestion ? null : _s.value.question,
      );
}

const _longTask =
    'Migrate the session pane to Flutter, keeping every task title fully visible on a narrow phone screen without truncation';

/// The transcript fixtures, with their own prose in one language each.
///
/// [modelChangedLabel] is the one string in a fixture that reads like a missed
/// catalog entry, so it is a parameter rather than a constant: production
/// builds that divider from the catalog (reev_timeline_rows' chat.modelChange
/// keys, in both languages), and a fixture cut for an Arabic frame has to carry
/// the Arabic label. The defaults are what that call site draws for this
/// fixture's own [modelLabel]: marker_rows.dart:151 renders the source-less
/// variant as chat.modelChange.using with the model name substituted, so it is
/// 'Using GLM 4.6' and 'استخدام GLM 4.6', not the 'Model changed' placeholder
/// that used to stand here.
SessionPaneState englishFixture({String modelChangedLabel = 'Using GLM 4.6'}) =>
    SessionPaneState(
      title: 'Fix login bug',
      modelLabel: 'GLM 4.6',
      contextUsage: 0.35,
      tasks: [
        TaskItem('t1', 'Read auth module', TaskStatus.done),
        TaskItem('t2', _longTask, TaskStatus.inProgress),
        TaskItem('t3', 'Add widget tests', TaskStatus.pending),
      ],
      rows: [
        TurnHeaderRow('h1', turnIndex: 1),
        UserInputRow('u1', text: 'Why does login fail on Android?'),
        ReasoningRow('r1', text: 'Checking the token refresh path.'),
        WorkedForRow('w1', seconds: 12, items: [
          ToolCallRow('c0', toolName: 'Grep'),
        ]),
        ToolCallRow('c1', toolName: 'Read', payload: {'path': 'auth.dart'}),
        // Mid-turn text: the turn keeps working after it (a model marker, a
        // running tool), so it is not the tail and carries no action row. The
        // pane used to infer that from the absence of a timestamp.
        AssistantTextRow('a1',
            markdown: 'The refresh token is never persisted.',
            hideActions: true),
        TimelineMarkerRow('m1',
            type: MarkerType.modelChange, label: modelChangedLabel),
        ToolCallRow('c2', toolName: 'Bash', running: true),
        UnknownRow('x1', 'futureKind'),
      ],
    );

SessionPaneState arabicFixture(
        {String modelChangedLabel = 'استخدام GLM 4.6'}) =>
    SessionPaneState(
      title: 'إصلاح مشكلة تسجيل الدخول',
      modelLabel: 'GLM 4.6',
      contextUsage: 0.35,
      tasks: [
        TaskItem('t1', 'قراءة وحدة المصادقة', TaskStatus.done),
        TaskItem(
            't2',
            'ترحيل واجهة الجلسة إلى فلاتر مع إبقاء عناوين المهام كاملة وظاهرة على شاشة الهاتف الضيقة دون اقتطاع',
            TaskStatus.inProgress),
        TaskItem('t3', 'إضافة اختبارات الواجهة', TaskStatus.pending),
      ],
      rows: [
        TurnHeaderRow('h1', turnIndex: 1),
        UserInputRow('u1', text: 'لماذا يفشل تسجيل الدخول على أندرويد؟'),
        // The three rows below are prose-free and were simply never added to
        // this fixture: the group, the second tool call and the payload on the
        // first. They are here so the two locales draw the same transcript;
        // ReasoningRow is the one row still missing, because it needs an Arabic
        // sentence and that is Ahmed's to approve (Arabic strings row).
        WorkedForRow('w1', seconds: 12, items: [
          ToolCallRow('c0', toolName: 'Grep'),
        ]),
        ToolCallRow('c1', toolName: 'Read', payload: {'path': 'auth.dart'}),
        AssistantTextRow('a1',
            markdown: 'رمز التحديث لا يتم حفظه أبدا.', hideActions: true),
        TimelineMarkerRow('m1',
            type: MarkerType.modelChange, label: modelChangedLabel),
        ToolCallRow('c2', toolName: 'Bash', running: true),
        // The English fixture carries this row and the Arabic one did not, so
        // the en frames covered a kind the ar frames never showed: a scene cut
        // for Arabic drew a transcript with no unrecognised row in it at all.
        // The line is the shipped table's own Arabic
        // (reev_timeline_rows strings.dart:203), so the frame reads correctly in
        // RTL without a fixture string of its own.
        UnknownRow('x1', 'futureKind'),
      ],
    );

/// Permission prompt as in the original (5 numbered options, last is free text).
const fixturePermission = PermissionPrompt(
  'p1',
  subject: 'app.py',
  detail: '/tmp/ws/demo/  +1 -1',
  options: [
    PermissionOption('once', 'Allow', description: 'Allow only this time'),
    PermissionOption('project', 'Always allow in this project',
        description: 'Do not ask again for the same file operation'),
    PermissionOption('full', 'Full access',
        elevated: true,
        description:
            'Grant the agent full access without further confirmation.'),
    PermissionOption('deny', 'Deny',
        description: 'Reject it for now', destructive: true),
    PermissionOption('tell', 'Tell the model what to do instead...',
        freeText: true),
  ],
);

/// Same prompt as it arrives on the wire in an Arabic session: option names
/// and descriptions are the engine's Arabic strings (chatPermission* keys in
/// app_ar.arb); subject and detail are file data and stay as sent.
const fixturePermissionWireAr = PermissionPrompt(
  'p1',
  subject: 'app.py',
  detail: '/tmp/ws/demo/  +1 -1',
  options: [
    PermissionOption('once', 'سماح', description: 'السماح هذه المرة فقط'),
    PermissionOption('project', 'السماح دائمًا في هذا المشروع',
        description: 'عدم السؤال مجددًا عن عملية الملف نفسها'),
    PermissionOption('full', 'وصول كامل',
        elevated: true,
        description: 'منح الوكيل وصولًا كاملًا دون تأكيد إضافي.'),
    PermissionOption('deny', 'رفض',
        description: 'رفضه الآن', destructive: true),
    PermissionOption('tell', 'أخبر النموذج بما يفعله بدلًا من ذلك...',
        freeText: true),
  ],
);

/// Transcript from the original reference capture (part 4 RECIPE.md).
const _mdEn = '''## Summary

Here is the **analysis**. Inline `code` and a [link](https://example.com).

```python
def fib(n: int) -> int:
    return n if n < 2 else fib(n - 1) + fib(n - 2)
```

| Module | Status | Tests |
|---|---|---|
| core | done | 42 |
| ui | in progress | 17 |

Inline math \$E=mc^2\$ and block:

\$\$\\int_0^1 x^2\\,dx = \\tfrac{1}{3}\$\$

- item one
- item two

> A blockquote.

See README.md for details.''';

const _mdAr = '''## الملخص

هذا هو **التحليل**. شيفرة `code` ورابط [link](https://example.com).

```python
def fib(n: int) -> int:
    return n if n < 2 else fib(n - 1) + fib(n - 2)
```

- العنصر الأول
- العنصر الثاني

> اقتباس.

معادلة داخل السطر \$E=mc^2\$ وكتلة:

\$\$\\int_0^1 x^2\\,dx = \\tfrac{1}{3}\$\$

انظر README.md لمزيد من التفاصيل.

المصدر: https://example.com/docs/auth?id=42 هنا.''';

SessionPaneState transcriptFixture({bool rtl = false}) => SessionPaneState(
      title: rtl ? 'أرني استدعاء أداة فاشل' : 'Please show an error tool call',
      modelLabel: 'fake-model',
      contextUsage: 0.2,
      rows: [
        const TurnHeaderRow('h1', turnIndex: 1),
        UserInputRow('u1',
            text: rtl
                ? 'أرني استدعاء أداة فاشل من فضلك'
                : 'Please show an error tool call'),
        const WorkedForRow('w1', seconds: 2, items: [
          ToolCallRow('c1',
              toolName: 'Bash',
              payload: {'command': 'ls -la && cat README.md'}),
          ToolCallRow('c2',
              toolName: 'Read', payload: {'path': '/tmp/ws/demo/app.py'}),
        ]),
        AssistantTextRow('a0',
            markdown: rtl
                ? 'سأفحص المشروع أولاً.'
                : "I'll inspect the project first.",
            hideActions: true),
        const ToolCallRow('c3',
            toolName: 'Bash', payload: {'command': 'ls -la && cat README.md'}),
        const ToolCallRow('c4',
            toolName: 'Read', payload: {'path': '/tmp/ws/demo/app.py'}),
        AssistantTextRow('a1',
            markdown: rtl ? _mdAr : _mdEn),
      ],
    );

/// Golden markdown: the pane's built-in renderer (real markdown + math).
Widget fixtureMarkdown(BuildContext context, String md, bool streaming) =>
    PaneMarkdown(md);

/// Tool-heavy turn. Finished: everything (intro text + tools) is inside the
/// collapsed "Worked for N s" group, then the answer. Running: group is open
/// ("Working for N s") with tool rows visible and no answer yet.
SessionPaneState toolsFixture(
    {bool rtl = false, bool running = false, bool beforeStyle = false}) {
  const tools = [
    ToolCallRow('t1', toolName: 'Bash', payload: {'command': 'ls -la'}),
    ToolCallRow('t2', toolName: 'Read', payload: {'path': 'app.py'}),
    ToolCallRow('t3', toolName: 'Read', payload: {'path': 'README.md'}),
    ToolCallRow('t4', toolName: 'Edit', payload: {'path': 'app.py'}),
    ToolCallRow('t5', toolName: 'Bash', payload: {'command': 'python app.py'}),
  ];
  final intro = AssistantTextRow('a0',
      markdown:
          rtl ? 'سأفحص المشروع أولاً.' : "I'll inspect the project first.",
      hideActions: true);
  return SessionPaneState(
    title: rtl
        ? 'حلل المشروع وأرني الأدوات'
        : 'Analyze the project and show tools',
    modelLabel: 'fake-model',
    contextUsage: 0.2,
    rows: [
      const TurnHeaderRow('h1', turnIndex: 1),
      UserInputRow('u1',
          text: rtl
              ? 'حلل المشروع وأرني الأدوات'
              : 'Analyze the project and show tools please'),
      if (beforeStyle) ...[intro, ...tools] else
        WorkedForRow('w1',
            seconds: running ? 4 : 9,
            running: running,
            items: [intro, ...tools]),
      if (!running)
        AssistantTextRow('a1',
            markdown: rtl
                ? 'انتهيت. أصلحت app.py وشغلته بنجاح.'
                : 'Done. I fixed app.py and it runs cleanly.'),
    ],
  );
}

/// Ask-user questionnaire: a single-select and a multi-select question.
const fixtureQuestionEn = QuestionPrompt('q1', items: [
  QuestionItem('auth', 'Which sign-in method should the app use?',
      header: 'Auth method',
      options: [
        QuestionOption('oauth', 'OAuth with refresh tokens',
            description: 'Tokens stay in secure storage.', recommended: true),
        QuestionOption('magic', 'Magic link by email',
            description: 'No password to remember.'),
        QuestionOption('pass', 'Email and password'),
      ]),
  QuestionItem('platforms', 'Which platforms need this change?',
      header: 'Platforms',
      multiSelect: true,
      options: [
        QuestionOption('android', 'Android'),
        QuestionOption('ios', 'iOS'),
        QuestionOption('web', 'Web', description: 'Runs in the browser shell.'),
      ]),
]);

const fixtureQuestionAr = QuestionPrompt('q1', items: [
  QuestionItem('auth', 'ما طريقة تسجيل الدخول التي يجب أن يستخدمها التطبيق؟',
      header: 'طريقة المصادقة',
      options: [
        QuestionOption('oauth', 'OAuth مع رموز التحديث',
            description: 'تبقى الرموز في التخزين الآمن.', recommended: true),
        QuestionOption('magic', 'رابط سحري عبر البريد',
            description: 'لا حاجة لتذكر كلمة مرور.'),
        QuestionOption('pass', 'البريد وكلمة المرور'),
      ]),
  QuestionItem('platforms', 'ما المنصات التي تحتاج هذا التغيير؟',
      header: 'المنصات',
      multiSelect: true,
      options: [
        QuestionOption('android', 'أندرويد'),
        QuestionOption('ios', 'iOS'),
        QuestionOption('web', 'الويب', description: 'يعمل داخل غلاف المتصفح.'),
      ]),
]);

/// Simple approval (allow / always / deny) rendered by the design-system dock.
const fixturePermissionSimple = PermissionPrompt(
  'p2',
  subject: 'Run shell command',
  detail: '/tmp/ws/demo',
  command: 'flutter test --update-goldens',
  options: [
    PermissionOption('once', 'Allow',
        description: 'The agent wants to run a command in the workspace.'),
    PermissionOption('project', 'Always allow in this project'),
    PermissionOption('deny', 'Deny', destructive: true),
  ],
);

/// Simple approval with Arabic wire option names.
const fixturePermissionSimpleWireAr = PermissionPrompt(
  'p2',
  subject: 'Run shell command',
  detail: '/tmp/ws/demo',
  command: 'flutter test --update-goldens',
  options: [
    PermissionOption('once', 'سماح',
        description: 'يريد الوكيل تشغيل أمر في مساحة العمل.'),
    PermissionOption('project', 'السماح دائمًا في هذا المشروع'),
    PermissionOption('deny', 'رفض', destructive: true),
  ],
);

/// Assistant text in each lifecycle state, for goldens.
SessionPaneState statesFixture({bool rtl = false}) => SessionPaneState(
      title: rtl ? 'حالات الرد' : 'Reply states',
      modelLabel: 'fake-model',
      rows: rtl
          ? const [
              UserInputRow('u1', text: 'اشرح المشكلة'),
              AssistantTextRow('a1',
                  markdown:
                      'رمز التحديث لا يتم حفظه، لذلك يخرج المستخدم عند كل تشغيل بارد.'),
              UserInputRow('u2', text: 'وماذا بعد؟'),
              AssistantTextRow('a2',
                  markdown: 'سأبدأ بحفظ الرمز في التخزين الآمن ثم',
                  state: AssistantTextState.interrupted),
              UserInputRow('u3', text: 'تابع'),
              AssistantTextRow('a3',
                  markdown: 'حسنا، أعمل على',
                  state: AssistantTextState.streaming),
            ]
          : const [
              UserInputRow('u1', text: 'Explain the problem'),
              AssistantTextRow('a1',
                  markdown:
                      'The refresh token is never saved, so every cold start logs the user out.'),
              UserInputRow('u2', text: 'And then?'),
              AssistantTextRow('a2',
                  markdown:
                      'I will start by saving the token to secure storage and then',
                  state: AssistantTextState.interrupted),
              UserInputRow('u3', text: 'Go on'),
              AssistantTextRow('a3',
                  markdown: 'Okay, working on',
                  state: AssistantTextState.streaming),
            ],
    );
