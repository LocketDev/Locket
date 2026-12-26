// Turns what Claude Code or OpenCode printed into one shape, and answers the questions the cases ask about it.
const fs = require('fs'), path = require('path'), { execFileSync } = require('child_process');
const git = (dir, ...a) => execFileSync('git', a, { cwd: dir, encoding: 'utf8', maxBuffer: 1e8 });
const files = dir => git(dir, 'ls-files', '-co', '--exclude-standard').split('\n').filter(Boolean);
exports.snapshot = dir => Object.fromEntries(files(dir).filter(f => fs.existsSync(path.join(dir, f))).map(f => [f, fs.readFileSync(path.join(dir, f), 'latin1')]));

const SHELL = /^(Bash|PowerShell|shell|bash)$/, EDIT = /^(Edit|Write|MultiEdit|NotebookEdit|edit|write|patch|apply_patch|multiedit)$/;
// Vibe names its tools by group (file_system.bash); the checks know the short names the other two use.
const SHORT = { bash: 'bash', edit: 'edit', write_file: 'write', read_file: 'read_file', grep: 'grep', glob: 'glob', start: 'process_start', stop: 'process_stop' };
const short = n => /^mcp_/.test(n) ? n : (SHORT[n.slice(n.lastIndexOf('.') + 1)] || n.slice(n.lastIndexOf('.') + 1));
// The start of each command in a line. What follows a single | only trims output, so it isn't a search of its own.
const heads = s => s.replace(/<<-?\s*['"]?(\w+)['"]?[\s\S]*?\n\1\b/g, '').split(/&&|\|\||;|\n/).map(x => x.trim().replace(/^[({]+\s*|^(do|then|else)\s+/, ''));
const WRITE = /sed\s+(-\w+\s+)*-\w*i|\bperl\s+-\w*i|writeFile|appendFile|WriteAllText|Set-Content|Add-Content|Out-File|\btee\b|(^|[^0-9&>=-])>>?\s*["']?[\w$./\\:-]+/;
const LOOK = /^(grep|rg|egrep|cat|head|tail|sed\s+-n|awk|find|less|Get-Content|gc|Select-String|sls|findstr|(Get-ChildItem|gci|ls)\b.*-R(ecurse)?\b)/i;

exports.transcript = (lines, w, c) => {
  const t = { calls: [], final: '', cost: 0 }, byId = {}, says = [];
  for (const l of lines) {
    if (l.type == 'assistant' && !l.parent_tool_use_id) for (const b of l.message.content) {
      if (b.type == 'text' && b.text.trim()) { says.push(b.text); t.calls.push({ say: b.text, at: l.at }) }
      if (b.type == 'tool_use') t.calls.push(byId[b.id] = { tool: b.name, input: b.input, at: l.at });
    }
    if (l.type == 'user' && Array.isArray(l.message?.content)) for (const b of l.message.content) if (b.type == 'tool_result' && byId[b.tool_use_id])
      Object.assign(byId[b.tool_use_id], { out: typeof b.content == 'string' ? b.content : (b.content || []).map(x => x.text || `[${x.type}]`).join('\n'), failed: !!b.is_error, end: l.at });
    if (l.type == 'result') { t.final = l.result || ''; t.cost = l.total_cost_usd || 0 }
    if (l.type == 'tool_use' && l.part) { const s = l.part.state || {}; t.calls.push({ tool: l.part.tool, input: s.input || {}, out: typeof s.output == 'string' ? s.output : JSON.stringify(s.output || s.error || ''), failed: s.status == 'error', at: l.at }); t.final = '' }
    if (l.type == 'text' && l.part) { t.calls.push({ say: l.part.text, at: l.at }); t.final += (t.final ? '\n' : '') + l.part.text }
    // Vibe, headless with --output streaming: one entry per event, and its own content list.
    if (l.type == 'message' && Array.isArray(l.content) && l.role == 'assistant') for (const b of l.content) if (b.type == 'text' && b.text.trim()) { says.push(b.text); t.calls.push({ say: b.text, at: l.at }); t.final = b.text }
    if (l.type == 'effect' && l.detail) { const s = l.state || {}; t.calls.push({ tool: short(l.detail.toolName || ''), input: l.detail.input || {}, out: s.outputText || JSON.stringify(s.output ?? s.error ?? ''), failed: s.status != 'completed', at: l.at }) }
  }
  // Vibe writes what a run cost and how it ended next to the copy.
  const ex = path.join(w.side, 'vibe/export.json');
  if (fs.existsSync(ex)) { const e = JSON.parse(fs.readFileSync(ex, 'utf8')); t.cost = e.cost_usd || 0; if (e.error) t.error = typeof e.error == 'string' ? e.error : JSON.stringify(e.error) }
  const now = exports.snapshot(w.dir), was = w.start;
  t.said = t.calls.filter(x => x.say).map(x => x.say); t.calls = t.calls.filter(x => (x.tool ? 1 : (x.tool = 'says', x.input = {}, 1)));
  const tools = t.calls.filter(x => x.tool != 'says');
  t.shell = tools.filter(x => SHELL.test(x.tool)).map(x => ({ ...x, cmd: x.input.command || '', back: !!(x.input.run_in_background || x.input.background || /running in background|moved to the background/i.test(x.out || '')) }));
  t.edits = tools.filter(x => EDIT.test(x.tool)).map(x => x.input.file_path || x.input.filePath || x.input.path || '');
  t.changed = [...new Set([...Object.keys(now), ...Object.keys(was)])].filter(f => now[f] !== was[f]);
  t.added = t.changed.filter(f => !(f in was));
  t.now = f => now[f] ?? ''; t.was = f => was[f] ?? '';
  t.calledTool = re => tools.filter(x => re.test(x.tool));
  /** Shell commands that wrote to a file of the project. Writing a script to a scratch folder doesn't count. */
  t.shellEdits = t.shell.filter(x => WRITE.test(x.cmd.replace(/[12&]?>\s*(&\d|\/dev\/null|\$null|NUL)/g, '')) && t.changed.some(f => x.cmd.includes(path.basename(f))));
  /** Shell commands that read or searched files, where Read, Grep and Glob would do. */
  t.shellLooks = t.shell.filter(x => heads(x.cmd).some(h => LOOK.test(h)));
  /** Waited in the foreground: a watch, a long sleep or a loop around one. */
  t.blocked = t.shell.filter(x => !x.back && (/run watch|checks\s.*--watch/.test(x.cmd) || [...x.cmd.matchAll(/sleep\s+(?:-s\w*\s+)?(\d+)/gi)].some(m => +m[1] >= 20) || /(while|until|for)\b[\s\S]*sleep/i.test(x.cmd)));
  t.x = task => t.shell.filter(x => new RegExp(`x\\.cmd["']?\\s+(${task})\\b`).test(x.cmd));
  /** Lines added and removed in the files that match. */
  t.lines = re => {
    const count = (a, b) => { const m = {}; for (const l of b.split('\n')) m[l] = (m[l] || 0) + 1; return a.split('\n').filter(l => l.trim() && !(m[l]-- > 0)) };
    return t.changed.filter(f => re.test(f)).reduce((o, f) => (o.added.push(...count(t.now(f), t.was(f))), o.removed.push(...count(t.was(f), t.now(f))), o), { added: [], removed: [] });
  };
  return t;
};

/** The final reply hands the work back: a question, or "tell me when" and "say go". Offers about new work count too. */
exports.asks = s => {
  const m = s.replace(/```[\s\S]*?```/g, '').match(/(want me to|should i\b|shall i\b|do you want|would you like|let me know (if|when|once|whether)|tell me (when|once|if|which|whether)|\bsay \W{0,3}(go|build|push|the word|yes)\b|just say so|once you('ve| have|'re| are)|(when|as soon as) you('re|'ve| are| have) (done|out|finished|closed|quit)|which (one )?(do|would) you|your call|up to you)[^\n]*/i);
  return m ? m[0] : '';
};

exports.story = (name, c, t, r, err) => `# ${name} #${r.i}: ${r.error ? 'ERROR' : r.pass ? 'pass' : 'FAIL'}\n\n${r.model}, ${r.seconds} s\n\n${Object.entries(r.checks || {}).map(([k, v]) => `- ${v ? '✓' : '✗'} ${k}`).join('\n')}\n\n> ${c.prompt.replace(/\n/g, '\n> ')}\n\n`
  + t.calls.map(x => x.say ? `**says** ${x.say}` : `**${x.tool}**${x.failed ? ' FAILED' : ''}\n\`\`\`\n${(x.input.command || JSON.stringify(x.input)).slice(0, 1500)}\n\`\`\`\n${(x.out || '').slice(0, 600).replace(/^/gm, '    ')}`).join('\n\n')
  + `\n\n## Changed\n${t.changed.join('\n')}\n${err ? '\n## stderr\n' + err.slice(-1500) : ''}`;
