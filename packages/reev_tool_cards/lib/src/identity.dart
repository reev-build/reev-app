enum ToolFamily {
  fileRead,
  fileWrite,
  shell,
  search,
  webFetch,
  todo,
  message,
  taskControl,
  agent,
  skill,
  workflow,
  nodeRepl,
  planGuidance,
  switchMode,
  mcp,
  cua,
  submitResult,
  workflowQuestion,
  escalate,
  automation,
  ask,
  workflowRuns,
  offPeak,
  // Our own context, index and admin tools. None of these exist in the reference
  // renderer, so each one has its own card in builders.dart instead of falling
  // through to the raw fallback.
  codeSearch,
  repoMap,
  sessionSearch,
  sessionContext,
  recall,
  doctor,
  harness,
  providers,
  db,
  goal,
  memoryWrite,
  unknown,
}

const _names = <String, ToolFamily>{
  'read': ToolFamily.fileRead,
  'write': ToolFamily.fileWrite,
  'edit': ToolFamily.fileWrite,
  'multiedit': ToolFamily.fileWrite,
  'applypatch': ToolFamily.fileWrite,
  'apply_patch': ToolFamily.fileWrite,
  'bash': ToolFamily.shell,
  'glob': ToolFamily.search,
  'grep': ToolFamily.search,
  'websearch': ToolFamily.search,
  'web_search': ToolFamily.search,
  'webfetch': ToolFamily.webFetch,
  'fetch': ToolFamily.webFetch,
  'todowrite': ToolFamily.todo,
  'todoread': ToolFamily.todo,
  'sendmessage': ToolFamily.message,
  'respondtocoordinator': ToolFamily.message,
  'taskoutput': ToolFamily.taskControl,
  'taskstop': ToolFamily.taskControl,
  'agent': ToolFamily.agent,
  'task': ToolFamily.agent,
  'skill': ToolFamily.skill,
  'createworkflow': ToolFamily.workflow,
  'fillworkflowhole': ToolFamily.workflow,
  'evalworkflowsnippet': ToolFamily.workflow,
  'submitresult': ToolFamily.submitResult,
  'submit_result': ToolFamily.submitResult,
  'resolveworkflowquestion': ToolFamily.workflowQuestion,
  'escalate': ToolFamily.escalate,
  'askuserquestion': ToolFamily.ask,
  'listworkflowruns': ToolFamily.workflowRuns,
  'offpeakcreate': ToolFamily.offPeak,
  'cua': ToolFamily.cua,
  'js': ToolFamily.nodeRepl,
  'enterplanmode': ToolFamily.planGuidance,
  'exitplanmode': ToolFamily.switchMode,
  'croncreate': ToolFamily.automation,
  'cronupdate': ToolFamily.automation,
  'cronlist': ToolFamily.automation,
  'crondelete': ToolFamily.automation,
  // Our own tools.
  'codesearch': ToolFamily.codeSearch,
  'repomap': ToolFamily.repoMap,
  'sessionsearch': ToolFamily.sessionSearch,
  'readsessioncontext': ToolFamily.sessionContext,
  'recall': ToolFamily.recall,
  'doctor': ToolFamily.doctor,
  'manageharness': ToolFamily.harness,
  'manageproviders': ToolFamily.providers,
  'dbquery': ToolFamily.db,
  'dbschema': ToolFamily.db,
  'dbsearch': ToolFamily.db,
  'dbprofile': ToolFamily.db,
  'dbrules': ToolFamily.db,
  'dblookup': ToolFamily.db,
  'dbrelation': ToolFamily.db,
  'dbstatus': ToolFamily.db,
  'goalread': ToolFamily.goal,
  'memorywrite': ToolFamily.memoryWrite,
  // Shared tools the reference maps and our map missed: the workflow revision
  // path (tool-identity.ts:34-36, :92) and the node-repl variants, which also
  // arrive through the mcp__node_repl__ prefix above.
  'amendworkflow': ToolFamily.workflow,
  'saveworkflow': ToolFamily.workflow,
  // The rest of the contract surface that had no family: a run detail and a
  // run resume read and act on a run, a saved-workflow listing is about the
  // workflows themselves, a model listing is the provider directory, a tool
  // search is a search, a channel reply is a message, an off-peak listing is
  // the off-peak family, and a deferred call is a call into a tool reached
  // through the deferred registry, which is what the mcp card draws.
  'getworkflowrun': ToolFamily.workflowRuns,
  'resumeworkflowrun': ToolFamily.workflowRuns,
  'listsavedworkflows': ToolFamily.workflow,
  'listmodels': ToolFamily.providers,
  'toolsearch': ToolFamily.search,
  // Provisional: ReplyToChannel's schema is being deleted from the tree as dead
  // code, so this family may have nothing to draw soon. Left mapped because a
  // tool that still exists should not render as raw JSON.
  'replytochannel': ToolFamily.message,
  'offpeaklist': ToolFamily.offPeak,
  // Provisional: nothing in the tree describes this tool's result shape, so the
  // mcp card is a guess at its shape rather than a rendering of it. Replace it
  // with a dedicated card once the result shape exists.
  'deferredtoolcall': ToolFamily.mcp,
  'jsreset': ToolFamily.nodeRepl,
  'jsaddnodemoduledir': ToolFamily.nodeRepl,
};

/// Every name the map knows, lowercased. The coverage test uses it to prove
/// each family is reachable from something, including our own tools, which the
/// reference contract does not name.
Iterable<String> get mappedToolNames => _names.keys;

ToolFamily familyOf(String toolName) {
  final cn = toolName.toLowerCase().replaceAll('-', '_');
  if (cn.startsWith('mcp__') && cn.contains('computer_use'))
    return ToolFamily.cua;
  if (toolName.startsWith('mcp__')) {
    return toolName.startsWith('mcp__node_repl__')
        ? ToolFamily.nodeRepl
        : ToolFamily.mcp;
  }
  final l = toolName.toLowerCase();
  if (l.startsWith('cua_') || l.startsWith('cua-')) return ToolFamily.cua;
  return _names[l] ??
      _names[l.replaceAll(RegExp(r'[^a-z0-9]'), '')] ??
      ToolFamily.unknown;
}

/// Splits `mcp__server__tool` -> (server, tool).
(String, String) splitMcpName(String name) {
  final p = name.split('__');
  if (p.length >= 3) return (p[1], p.sublist(2).join('__'));
  return ('', name);
}
