enum ToolFamily {
  fileRead,
  fileWrite,
  shell,
  search,
  webFetch,
  todo,
  goal,
  message,
  taskControl,
  agent,
  skill,
  workflow,
  nodeRepl,
  askUserQuestion,
  sessionContext,
  planGuidance,
  switchMode,
  mcp,
  toolSearch,
  automation,
  unknown,
}

const _names = <String, ToolFamily>{
  'read': ToolFamily.fileRead,
  'readpdf': ToolFamily.fileRead,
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
  'goalread': ToolFamily.goal,
  'goalcreate': ToolFamily.goal,
  'goalupdate': ToolFamily.goal,
  'sendmessage': ToolFamily.message,
  'respondtocoordinator': ToolFamily.message,
  'taskoutput': ToolFamily.taskControl,
  'taskstop': ToolFamily.taskControl,
  'agent': ToolFamily.agent,
  'task': ToolFamily.agent,
  'spawn_agent': ToolFamily.agent,
  'skill': ToolFamily.skill,
  'createworkflow': ToolFamily.workflow,
  'amendworkflow': ToolFamily.workflow,
  'fillworkflowhole': ToolFamily.workflow,
  'saveworkflow': ToolFamily.workflow,
  'listsavedworkflows': ToolFamily.workflow,
  'getworkflowrun': ToolFamily.workflow,
  'listworkflowruns': ToolFamily.workflow,
  'evalworkflowsnippet': ToolFamily.workflow,
  'resumeworkflowrun': ToolFamily.workflow,
  'resolveworkflowquestion': ToolFamily.workflow,
  'listmodels': ToolFamily.workflow,
  'js': ToolFamily.nodeRepl,
  'js_reset': ToolFamily.nodeRepl,
  'js_add_node_module_dir': ToolFamily.nodeRepl,
  'askuserquestion': ToolFamily.askUserQuestion,
  'readsessioncontext': ToolFamily.sessionContext,
  'enterplanmode': ToolFamily.planGuidance,
  'exitplanmode': ToolFamily.switchMode,
  'toolsearch': ToolFamily.toolSearch,
  'croncreate': ToolFamily.automation,
  'offpeakcreate': ToolFamily.automation,
};

ToolFamily familyOf(String toolName) {
  if (toolName.startsWith('mcp__')) {
    return toolName.startsWith('mcp__node_repl__')
        ? ToolFamily.nodeRepl
        : ToolFamily.mcp;
  }
  return _names[toolName.toLowerCase()] ?? ToolFamily.unknown;
}

/// Splits `mcp__server__tool` -> (server, tool).
(String, String) splitMcpName(String name) {
  final p = name.split('__');
  if (p.length >= 3) return (p[1], p.sublist(2).join('__'));
  return ('', name);
}
