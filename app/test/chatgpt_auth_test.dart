import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/screens/sign_in_screen.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/shell/provider_auth.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  // The `provider.auth.chatgpt` channel is an FnChannel: every call sends `params: [opts]`
  // (reev-protocol/src/services_backend.rs:10-21), so the fakes take an argument array.
  ProviderContainer make(HostRpcArgs rpc) {
    final c = ProviderContainer(overrides: [hostRpcArgsProvider.overrideWithValue(rpc)]);
    addTearDown(c.dispose);
    return c;
  }

  test('begin omits redirectUri and uses the returned one', () async {
    final calls = <String, List<Object?>>{};
    final c = make((m, a) async {
      calls[m] = a;
      if (m.endsWith('begin')) {
        return {
          'authorizeUrl': 'https://auth.example/x',
          'state': 's',
          'redirectUri': 'http://127.0.0.1:1455/auth/callback',
          'expiresInSec': 600,
          'loopback': true,
        };
      }
      return {'signedIn': false, 'pending': <String, Object?>{}};
    });
    final url = await c.read(chatGptAuthProvider.notifier).begin();
    expect(url, 'https://auth.example/x');
    expect(calls['host/provider.auth.chatgpt/begin'], isEmpty);
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.waiting);
    expect(s.redirectUri, 'http://127.0.0.1:1455/auth/callback');
    c.read(chatGptAuthProvider.notifier).cancelFlow();
  });

  test('a hub error never reaches the visible message, only the details', () async {
    final c = make((m, a) async {
      if (m.endsWith('begin')) throw Exception('TransportError: connection refused');
      return {'signedIn': false};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.error);
    expect(s.errorMessage, isNull);
    expect(s.errorDetails, contains('connection refused'));
  });

  test('poll done finishes via status with email and plan', () async {
    final calls = <String, List<Object?>>{};
    final c = make((m, a) async {
      calls[m] = a;
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'expiresInSec': 600};
      }
      if (m.endsWith('poll')) return {'status': 'done'};
      return {'signedIn': true, 'email': 'a@b.c', 'planUsageGranted': true};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    // Poll runs every 1s; give it room to fire and settle.
    await Future<void>.delayed(const Duration(milliseconds: 1500));
    final s = c.read(chatGptAuthProvider);
    expect(calls['host/provider.auth.chatgpt/poll'], [{'state': 's'}]);
    expect(s.step, ReevSignInStep.success);
    expect(s.signedIn, isTrue);
    expect(s.email, 'a@b.c');
    expect(s.planUsageGranted, isTrue);
  });

  test('a status that reports the pending flow resumes it', () async {
    final c = make((m, a) async {
      if (m.endsWith('status')) {
        return {
          'signedIn': false,
          'pending': {
            'state': 'st-9',
            'authorizeUrl': 'https://auth.example/z',
            'redirectUri': 'http://127.0.0.1:1455/auth/callback',
          },
        };
      }
      return null;
    });
    c.read(chatGptAuthProvider);
    await Future<void>.delayed(Duration.zero);
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.waiting);
    expect(s.flowState, 'st-9');
    expect(s.authorizeUrl, 'https://auth.example/z');
    expect(s.redirectUri, 'http://127.0.0.1:1455/auth/callback');
    c.read(chatGptAuthProvider.notifier).cancelFlow();
  });

  test('a status that reports a count instead of the flow refuses out loud', () async {
    final c = make((m, a) async {
      if (m.endsWith('status')) return {'signedIn': false, 'pending': 1};
      return null;
    });
    c.read(chatGptAuthProvider);
    await Future<void>.delayed(Duration.zero);
    final s = c.read(chatGptAuthProvider);
    // Not "start": a flow is running and cannot be resumed, and saying nothing
    // leaves the user on a start button that will not work.
    expect(s.step, ReevSignInStep.error);
    expect(s.errorCode, 'chatgpt.pendingUnreadable');
    expect(s.errorDetails, contains('not the flow to resume'));
  });

  test('a resume with a flow pending polls once', () async {
    var polls = 0;
    final c = make((m, a) async {
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'expiresInSec': 600};
      }
      if (m.endsWith('poll')) {
        polls++;
        return {'status': 'done'};
      }
      return {'signedIn': true, 'email': 'a@b.c', 'planUsageGranted': true};
    });
    final ctl = c.read(chatGptAuthProvider.notifier);
    await ctl.begin();
    expect(polls, 0);
    // The periodic poll runs on a 1s timer; the resume path must not wait for it.
    await ctl.resumeCheck();
    expect(polls, 1);
    expect(c.read(chatGptAuthProvider).signedIn, isTrue);
  });

  test('a resume with nothing pending sends no poll', () async {
    var polls = 0;
    final c = make((m, a) async {
      if (m.endsWith('poll')) {
        polls++;
        return {'status': 'pending'};
      }
      return {'signedIn': false};
    });
    await Future<void>.delayed(Duration.zero);
    await c.read(chatGptAuthProvider.notifier).resumeCheck();
    expect(polls, 0);
    expect(c.read(chatGptAuthProvider).step, ReevSignInStep.start);
  });

  test('a resume that is still pending keeps the flow watched', () async {
    var polls = 0;
    final c = make((m, a) async {
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'expiresInSec': 600};
      }
      if (m.endsWith('poll')) {
        polls++;
        return {'status': 'pending'};
      }
      return {'signedIn': false};
    });
    final ctl = c.read(chatGptAuthProvider.notifier);
    await ctl.begin();
    await ctl.resumeCheck();
    expect(polls, 1);
    // Still pending after the resume poll: the timer has to be running, or the
    // sign-in that lands next is never noticed either.
    await Future<void>.delayed(const Duration(milliseconds: 1500));
    expect(polls, greaterThan(1));
    ctl.cancelFlow();
  });

  test('poll error surfaces the code in details, never the raw title', () async {
    final c = make((m, a) async {
      if (m.endsWith('begin')) {
        return {'authorizeUrl': 'https://auth.example/x', 'state': 's', 'expiresInSec': 600};
      }
      if (m.endsWith('poll')) {
        return {'status': 'error', 'code': 'chatgpt.denied', 'error': 'user declined'};
      }
      return {'signedIn': false};
    });
    await c.read(chatGptAuthProvider.notifier).begin();
    await Future<void>.delayed(const Duration(milliseconds: 1500));
    final s = c.read(chatGptAuthProvider);
    expect(s.step, ReevSignInStep.error);
    expect(s.errorMessage, isNull);
    expect(s.errorCode, 'chatgpt.denied');
    expect(s.errorDetails, 'chatgpt.denied: user declined');
  });

  testWidgets('coming back to the app polls a pending sign-in once', (t) async {
    var polls = 0;
    Future<Object?> rpc(String m, List<Object?> a) async {
      if (m.endsWith('begin')) {
        return <String, dynamic>{
          'authorizeUrl': 'https://auth.example/x',
          'state': 's',
          'expiresInSec': 600,
        };
      }
      if (m.endsWith('poll')) {
        polls++;
        return <String, dynamic>{'status': 'pending'};
      }
      return <String, dynamic>{'signedIn': false};
    }

    final container =
        ProviderContainer(overrides: [hostRpcArgsProvider.overrideWithValue(rpc)]);
    addTearDown(container.dispose);
    await t.pumpWidget(UncontrolledProviderScope(
      container: container,
      child: MaterialApp(
        theme: ReevTheme.zaiDark(),
        locale: const Locale('en'),
        supportedLocales: AppL10n.supportedLocales,
        localizationsDelegates: AppL10n.delegates,
        home: const SignInScreen(),
      ),
    ));
    await t.pump();
    final ctl = container.read(chatGptAuthProvider.notifier);
    await ctl.begin();
    expect(polls, 0);
    // The browser had the foreground: the app resumes with the flow pending,
    // and the callback may already have been served on the loopback listener.
    t.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await t.pump();
    expect(polls, 1);
    ctl.cancelFlow();
  });
}
