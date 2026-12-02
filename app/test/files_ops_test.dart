import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/files_ops.dart';

void main() {
  test('files channel wire shapes', () async {
    final calls = <String, Map<String, dynamic>>{};
    Future<Object?> rpc(String m, Map<String, dynamic> p) async {
      calls[m] = p;
      return m.endsWith('read') ? {'encoding': 'utf8', 'content': 'hi'} : {};
    }

    final o = FilesOps(rpc);
    expect(await o.readText('/w/a.txt'), 'hi');
    await o.write('/w/a.txt', 'x');
    expect(calls['host/files/write'], {'path': '/w/a.txt', 'content': 'x', 'overwrite': true});
    await o.create('/w/d', dir: true);
    expect(calls['host/file/createDirectory'], {'path': '/w/d'});
    await o.create('/w/f.txt', dir: false);
    expect(calls['host/file/createFile'], {'path': '/w/f.txt'});
    await o.rename('/w/a', '/w/b');
    expect(calls['host/file/rename'], {'path': '/w/a', 'newPath': '/w/b'});
    await o.delete('/w/b');
    expect(calls['host/file/deletePath'], {'path': '/w/b', 'recursive': true});
  });

  test('paths and outside-root detection', () {
    expect(parentOf('/w/a/b.txt'), '/w/a');
    expect(parentOf('/a'), '/');
    expect(joinPath('/w/', 'x'), '/w/x');
    expect(isOutsideRootError('path is outside allowed roots'), isTrue);
    expect(isOutsideRootError('boom'), isFalse);
  });
}
