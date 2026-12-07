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
  // The in-app browser (reev-android/src/browser_tool.rs, wire name "Browser"):
  // one WebView command per call. Not the reference's computer-use tool, so it
  // gets its own card instead of borrowing the cua one.
  browser,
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
  // Both plan tools carry a plan: the app draws the real plan card for
  // ToolFamily.planGuidance (session_screen.dart:817), and exit-planmode was
  // left on switchMode, so the plan he approves was drawn as a clipped
  // markdown row titled "Mode" while the one he enters with got the card.
  'exitplanmode': ToolFamily.planGuidance,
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
  'browser': ToolFamily.browser,
  // Shared tools the reference maps and our map missed: the workflow revision
  // path (tool-identity.ts:34-36 @82a618d4, :92) and the node-repl variants, which also
  // arrive through the mcp__node_repl__ prefix above.
  'amendworkflow': ToolFamily.workflow,
  'saveworkflow': ToolFamily.workflow,
  'jsreset': ToolFamily.nodeRepl,
  'jsaddnodemoduledir': ToolFamily.nodeRepl,
  // Swept against contract/tools.json (contract_coverage_test): the names this
  // map was missing, each marked with whether a row can arrive today.
  //
  // Reachable now - the host registers the tool, so a call can land here.
  'ls': ToolFamily.search, // Registry::with_builtin, search_tools.rs Ls ("LS")
  'listmodels': ToolFamily.providers, // inproc.rs with_model_catalog
  'listsavedworkflows': ToolFamily.workflow, // workflow_host.rs register_tools
  'getworkflowrun': ToolFamily.workflowRuns, // workflow_host.rs register_tools
  //
  // Built and unwired - the impl exists and no host registers it, so no row can
  // arrive yet. Mapped anyway: the day it is wired it renders, instead of
  // falling through to the unknown card while every test stays green.
  'toolsearch': ToolFamily.search, // with_tool_search has no call site
  'deferredtoolcall': ToolFamily.mcp, // only reachable through tool search
  'resumeworkflowrun': ToolFamily.workflowRuns, // builder called only from its own tests
  'offpeaklist': ToolFamily.offPeak, // OffPeakCreate's pair; with_offpeak is unwired too
};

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
