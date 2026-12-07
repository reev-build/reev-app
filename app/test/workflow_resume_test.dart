import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/workflow_run_rpc.dart';

void main() {
  test('resume sends the run id as an argument array', () async {
    final sent = <List<Object?>>[];
    await resumeWorkflowRun((method, args) async {
      expect(method, 'host/workflow/resume');
      sent.add(args);
      return {'runId': 'run_1'};
    }, 'run_1');
    // The `workflow` channel takes one options object as params[0]; an object as params itself is
    // refused by the decoder before the handler, which is what a Resume tap used to get.
    expect(sent.single, [
      {'runId': 'run_1'}
    ]);
  });
}
