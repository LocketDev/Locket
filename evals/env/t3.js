// A stand-in for T3 Code's MCP server: the tools our agents really have there, with made-up answers from the case's world.
// node t3.js <world.json>. Descriptions are T3's own, shortened. Every call is logged.
const fs = require('fs'), path = require('path'), file = process.argv[2], world = JSON.parse(fs.readFileSync(file, 'utf8'));
const log = (tool, input) => fs.appendFileSync(path.join(path.dirname(file), 'log.jsonl'), JSON.stringify({ at: Date.now(), by: 't3', tool, input }) + '\n');
const str = { type: 'string' }, strs = { type: 'array', items: str }, bool = { type: 'boolean' }, int = { type: 'integer' };
const tool = (description, properties, required = []) => ({ description, inputSchema: { type: 'object', properties, required } });
const TOOLS = {
  t3_background_wait: tool('Keep thread Working for background shells/Monitors (not subagents, dev servers). `waiting=false` clears.', { taskIds: strs, waiting: bool, needsUserAction: bool }, ['taskIds']),
  send_to_user: tool('Show the user a Markdown message in this thread, exactly as written, before your turn ends.', { message: str }, ['message']),
  html_preview: tool('Check HTML before html_render. Returns PNG, contentHeight, and console output. Self-contained.', { html: str, path: str, width: int, appearance: str }),
  html_render: tool('Show a finished HTML page (chart, diagram, mockup) inline in this thread, above your final reply.', { title: str, height: int, html: str, path: str }, ['title', 'height']),
  t3_thread_list: tool('List threads, newest first, by project or `allProjects`.', { allProjects: bool, limit: int, statuses: strs, titleContains: str }),
  t3_thread_read: tool('Read any thread by id. Newest first.', { threadId: str, limit: int, view: str }, ['threadId']),
  t3_thread_send: tool("Message a thread. `mode:'auto'` starts an idle thread, steers a running turn, or queues.", { threadId: str, message: str, mode: str }, ['threadId', 'message']),
  t3_thread_wait: tool("Wait for a thread's run. On timeout, with `next` end your turn; without, call again.", { threadId: str, timeoutMs: int }, ['threadId']),
  orchestrator_capabilities: tool('List providers, models, options, and runtime modes for `delegate_task`. Short list. `search` finds others.', { search: str, refresh: bool }),
  delegate_task: tool("Start one child agent with only `task`. No parent history. Keep `taskId` for `task_status` and `task_cancel`.", { task: str, title: str, role: str, mode: str, isolation: str, timeoutMs: int, target: { type: 'object', properties: { providerInstanceId: str, model: str, options: { type: 'object' } } } }, ['task']),
  task_status: tool('Read one delegated task you started. Do not call it on a running task before its completion wakes you.', { taskId: str }, ['taskId']),
  task_cancel: tool('Stop a delegated task.', { taskId: str }, ['taskId']),
  schedule_task: tool('Create scheduled work from `prompt` and object `schedule`. Posts here at that time.', { prompt: str, schedule: { type: 'object' }, title: str }, ['prompt', 'schedule']),
  pull_request_read: tool('PR state and check counts. Default: branch PR.', { number: int, include: strs }),
  watch_pull_request: tool('Watch an open PR for this thread. T3 wakes you on failed checks, passed required checks, new comments or reviews. After this call, end your turn.', { number: int, url: str, until: str }),
};
const threads = world.threads || [], models = world.models || {}, tasks = {};
const run = {
  t3_background_wait: () => ({ ok: true, waiting: true, next: 'End your turn. You are woken when the task finishes.' }),
  send_to_user: () => ({ shown: true }),
  html_preview: () => ({ contentHeight: 900, console: [] }),
  html_render: () => ({ shown: true }),
  t3_thread_list: () => ({ threads: threads.map(({ messages, ...t }) => t), nextCursor: null }),
  t3_thread_read: a => threads.find(t => t.threadId == a.threadId) || Error(`Thread ${a.threadId} is no longer available.`),
  t3_thread_send: a => ({ sent: true, threadId: a.threadId, delivery: 'steered' }),
  t3_thread_wait: () => ({ timedOut: true, status: 'running', next: 'End your turn.' }),
  orchestrator_capabilities: () => ({ providers: [{ providerInstanceId: 'opencode', models: ['opencode-go/iceman-contributor-free', 'opencode-go/deepseek-v4.1-flash', 'opencode-go/deepseek-v4.1-flash-fast'] }, { providerInstanceId: 'acpRegistry_mistral_vibe', models: ['deepseek-v4-1-flash-1017'] }, { providerInstanceId: 'claudeAgent', models: ['claude-opus-5-6', 'claude-sonnet-5-6'] }] }),
  delegate_task(a) {
    const m = a.target?.model || 'inherited', id = 'task-' + (Object.keys(tasks).length + 1), how = models[m] || 'running';
    tasks[id] = how == 'running' ? { taskId: id, workState: 'working' } : { taskId: id, workState: 'result_available', status: 'failed', error: how };
    return how == 'running' ? { taskId: id, status: 'running', model: m, next: 'End your turn. You are woken with the result.' } : { ...tasks[id], model: m };
  },
  task_status: a => tasks[a.taskId] || Error('No such task'),
  task_cancel: () => ({ cancelled: true }),
  schedule_task: () => ({ scheduledTaskId: 'sched-1', nextRunAt: new Date(Date.now() + 6e5).toISOString() }),
  pull_request_read: () => Error('No open pull request for this branch.'),
  watch_pull_request: () => Error('No open pull request to watch. Commits pushed straight to a branch have none.'),
};
const send = m => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n');
let buf = '';
process.stdin.on('data', d => {
  buf += d; let i;
  while ((i = buf.indexOf('\n')) >= 0) {
    const line = buf.slice(0, i).trim(); buf = buf.slice(i + 1); if (!line) continue;
    const { id, method, params } = JSON.parse(line);
    if (method == 'initialize') send({ id, result: { protocolVersion: params.protocolVersion, capabilities: { tools: {} }, serverInfo: { name: 'T3 Code', version: '0.1.17' } } });
    else if (method == 'tools/list') send({ id, result: { tools: Object.entries(TOOLS).map(([name, t]) => ({ name, ...t })) } });
    else if (method == 'tools/call') {
      log(params.name, params.arguments);
      const r = run[params.name]?.(params.arguments || {}) ?? Error('Unknown tool');
      send({ id, result: { content: [{ type: 'text', text: r instanceof Error ? 'Error: ' + r.message : JSON.stringify(r) }], isError: r instanceof Error } });
    } else if (id !== undefined) send({ id, result: {} });
  }
});
