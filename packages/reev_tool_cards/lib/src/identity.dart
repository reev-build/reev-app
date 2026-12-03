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
  'cua': ToolFamily.cua,
  'js': ToolFamily.nodeRepl,
  'enterplanmode': ToolFamily.planGuidance,
  'exitplanmode': ToolFamily.switchMode,
  'croncreate': ToolFamily.automation,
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
