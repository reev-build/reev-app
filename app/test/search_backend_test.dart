import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';
import 'package:reev_app/sidebar/search_backend.dart';
import 'package:reev_app/sidebar/search_results.dart';

/// Records the method and params of every hub call and answers with [reply].
class _Recorder {
  final List<(String, Map<String, dynamic>)> calls = <(String, Map<String, dynamic>)>[];
  Object? Function(String method)? reply;

  HostRpc get rpc => (String method, Map<String, dynamic> params) async {
        calls.add((method, params));
        final r = reply;
        if (r == null) return null;
        return r(method);
      };
}

void main() {
  test('pages with offset, and leaves offset off the first page', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{'hits': <dynamic>[]};
    final backend = HubSearchBackend(() => rec.rpc);

    await backend.messages('payment');
    await backend.messages('payment', offset: 20);

    expect(rec.calls.length, 2);
    expect(rec.calls.first.$2.containsKey('offset'), isFalse);
    expect(rec.calls.last.$2['offset'], 20);
    expect(rec.calls.last.$2['limit'], SearchBackend.pageSize);
    expect(rec.calls.last.$2['query'], 'payment');
  });

  test('maps the ranking mode and the per-term evidence', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{
            'degraded': false,
            'ranking': <String, dynamic>{'mode': 'relevance', 'scanCap': null},
            'hits': <dynamic>[
              <String, dynamic>{
                'messageId': 'm1',
                'sessionId': 's1',
                'sessionTitle': 'Payment retry plan',
                'seq': 0,
                'role': 'user',
                'ts': 1,
                'score': 2.5,
                'snippet': 'the payment sheet hangs',
                'highlights': <dynamic>[
                  <dynamic>[4, 11]
                ],
                'explain': <String, dynamic>{
                  'inTitle': true,
                  'terms': <dynamic>[
                    <String, dynamic>{
                      'term': 'payment',
                      'count': 2,
                      'prefix': false,
                      'inTitle': 1
                    },
                    <String, dynamic>{
                      'term': 'paym',
                      'count': 0,
                      'prefix': true,
                      'inTitle': 0
                    },
                  ],
                },
              },
            ],
          };
    final res = await HubSearchBackend(() => rec.rpc).messages('payment');
    expect(res.ranking, RankingMode.relevance);
    expect(res.hits.single.explain.inTitle, isTrue);
    final terms = res.hits.single.explain.terms;
    expect(terms.map((t) => t.term), <String>['payment', 'paym']);
    expect(terms.first.count, 2);
    expect(terms.first.inTitle, 1);
    expect(terms.last.prefix, isTrue);
    expect(evidenceParts(res.hits.single.explain), <String>['payment ×2']);
  });

  test('an older backend without explain or ranking still yields hits', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{
            'hits': <dynamic>[
              <String, dynamic>{
                'messageId': 'm1',
                'sessionId': 's1',
                'sessionTitle': 't',
                'seq': 0,
                'role': 'user',
                'ts': 1,
                'score': 1.0,
                'snippet': 'hello',
                'highlights': <dynamic>[],
              },
            ],
          };
    final res = await HubSearchBackend(() => rec.rpc).messages('hello');
    expect(res.ranking, RankingMode.relevance);
    expect(res.hits.single.explain.terms, isEmpty);
    expect(res.hits.single.explain.inTitle, isFalse);
  });

  test('messages calls host/search/messages and maps the documented hits', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{
            'degraded': true,
            'hits': <dynamic>[
              <String, dynamic>{
                'messageId': 'm1',
                'sessionId': 's1',
                'sessionTitle': 'Fix the login redirect',
                'seq': 3,
                'role': 'assistant',
                'ts': 1700000000,
                'score': 1.5,
                'snippet': 'the login redirect fails on mobile',
                'highlights': <dynamic>[
                  <dynamic>[4, 9],
                  <dynamic>[4, 9],
                ],
              },
              // No session and no snippet: not a row, so it is dropped.
              <String, dynamic>{'messageId': 'm2'},
            ],
          };
    final backend = HubSearchBackend(() => rec.rpc);

    final result = await backend.messages('login');

    expect(rec.calls.single.$1, 'host/search/messages');
    expect(rec.calls.single.$2, <String, dynamic>{'query': 'login', 'limit': 20});
    expect(result.degraded, isTrue);
    expect(result.hits, hasLength(1));
    final hit = result.hits.single;
    expect(hit.messageId, 'm1');
    expect(hit.sessionId, 's1');
    expect(hit.sessionTitle, 'Fix the login redirect');
    expect(hit.seq, 3);
    expect(hit.ts, 1700000000);
    expect(hit.snippet, 'the login redirect fails on mobile');
    expect(hit.highlights, <(int, int)>[(4, 9), (4, 9)]);
  });

  test('sessions calls host/search/sessions and keeps id-bearing hits', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{
            'sessions': <dynamic>[
              <String, dynamic>{
                'sessionId': 's1',
                'title': 'Login work',
                'projectId': 'p1',
                'updatedAt': 1700000000000,
                'score': 2.0,
              },
              <String, dynamic>{'title': 'no id'},
            ],
          };
    final backend = HubSearchBackend(() => rec.rpc);

    final hits = await backend.sessions('login');

    expect(rec.calls.single.$1, 'host/search/sessions');
    expect(rec.calls.single.$2, <String, dynamic>{'query': 'login', 'limit': 20});
    expect(hits, hasLength(1));
    expect(hits.single.sessionId, 's1');
    expect(hits.single.title, 'Login work');
    expect(hits.single.projectId, 'p1');
  });

  test('status reports an empty index honestly', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{
            'sessions': 0,
            'messages': 0,
            'schemaVersion': 3,
            'cliStoreConfigured': false,
          };
    final backend = HubSearchBackend(() => rec.rpc);

    final status = await backend.status();

    expect(rec.calls.single.$1, 'host/search/status');
    expect(status.sessions, 0);
    expect(status.messages, 0);
    expect(status.cliStoreConfigured, isFalse);
    expect(status.isEmpty, isTrue);
    expect(status.feedBehind, isFalse, reason: 'a status that does not say is not "behind"');
    expect(status.feedLastError, isNull);
  });

  test('status carries the feeder being behind', () async {
    final rec = _Recorder()
      ..reply = (_) => <String, dynamic>{
            'sessions': 32,
            'messages': 1,
            'cliStoreConfigured': false,
            'feedBehind': true,
            'feedLastAt': 1765000000,
            'feedLastError': 'io: permission denied',
          };
    final backend = HubSearchBackend(() => rec.rpc);

    final status = await backend.status();

    expect(status.feedBehind, isTrue);
    expect(status.feedLastAt, 1765000000);
    expect(status.feedLastError, 'io: permission denied');
    expect(status.isEmpty, isFalse, reason: 'an index that is behind is not an empty index');
  });

  test('a missing transport is its own reason, not an empty result', () async {
    final backend = HubSearchBackend(() => null);
    await expectLater(
      backend.messages('x'),
      throwsA(isA<SearchUnavailableException>()
          .having((e) => e.reason, 'reason', SearchUnavailableReason.noTransport)),
    );
  });

  test('wire errors map onto the reason the UI explains', () {
    expect(
      classifySearchError(StateError(
              'TransportError(TransportErrorKind.other, fault.service.unknownCommand: host/search/messages)'))
          .reason,
      SearchUnavailableReason.noChannel,
    );
    expect(
      classifySearchError(StateError('search.no_cli_store: {"code":"no_cli_store"}')).reason,
      SearchUnavailableReason.emptyIndex,
    );
    expect(
      classifySearchError(StateError('websocket closed')).reason,
      SearchUnavailableReason.failed,
    );
  });
}
