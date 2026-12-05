import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/runtime_channel.dart';

/// d237: the Kotlin service posts notifications while the Flutter engine is
/// detached, so it needs the catalog copy up front. The channel call is the
/// contract with the native side: these are the field names it reads, and it
/// caps each at 120 chars.
void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  const channel = MethodChannel('reev/runtime');
  late List<MethodCall> calls;

  setUp(() {
    calls = [];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, (c) async {
      calls.add(c);
      return null;
    });
  });

  tearDown(() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
  });

  test('the strings reach Kotlin under the names it reads', () async {
    await ReevRuntimeChannel().setNotificationStrings(
      runningTitle: 'REEV is running',
      stopLabel: 'Stop',
      approvalTitle: 'Your confirmation is needed',
      approvalBody: 'Task waiting for your confirmation',
      doneTitle: 'Task completed',
      doneBody: 'Task completed',
      channelRun: 'Running',
      channelApproval: 'Approvals',
      channelDone: 'Completed',
    );
    expect(calls, hasLength(1));
    expect(calls.single.method, 'setNotificationStrings');
    final args = (calls.single.arguments as Map).cast<String, Object?>();
    expect(args.keys.toSet(), {
      'runningTitle',
      'stopLabel',
      'approvalTitle',
      'approvalBody',
      'doneTitle',
      'doneBody',
      'channelRun',
      'channelApproval',
      'channelDone',
    });
    expect(args['stopLabel'], 'Stop');
    expect(args['channelApproval'], 'Approvals');
  });

  test('Arabic survives the trip unchanged', () async {
    await ReevRuntimeChannel().setNotificationStrings(
      runningTitle: 'REEV قيد التشغيل',
      stopLabel: 'إيقاف',
      approvalTitle: 'مطلوب تأكيدك',
      approvalBody: 'المهمة بانتظار تأكيدك',
      doneTitle: 'اكتملت المهمة',
      doneBody: 'اكتملت المهمة',
      channelRun: 'قيد التشغيل',
      channelApproval: 'الموافقات',
      channelDone: 'اكتمل',
    );
    final args = (calls.single.arguments as Map).cast<String, Object?>();
    expect(args['channelDone'], 'اكتمل');
    expect(args['stopLabel'], 'إيقاف');
  });

  test('every field is capped at 120 chars and empties are left out',
      () async {
    final long = 'x' * 200;
    await ReevRuntimeChannel().setNotificationStrings(
      runningTitle: long,
      stopLabel: '   ',
      approvalTitle: 'a',
      approvalBody: 'b',
      doneTitle: 'c',
      doneBody: 'd',
      channelRun: 'e',
      channelApproval: 'f',
      channelDone: 'g',
    );
    final args = (calls.single.arguments as Map).cast<String, Object?>();
    expect((args['runningTitle'] as String).length, 120);
    expect(args.containsKey('stopLabel'), isFalse,
        reason: 'a blank label would blank the notification action');
  });

  test('no service means no throw', () async {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(channel, null);
    await ReevRuntimeChannel().setNotificationStrings(
      runningTitle: 'a',
      stopLabel: 'b',
      approvalTitle: 'c',
      approvalBody: 'd',
      doneTitle: 'e',
      doneBody: 'f',
      channelRun: 'g',
      channelApproval: 'h',
      channelDone: 'i',
    );
    expect(calls, isEmpty);
  });
}
