// Replays the ways agents have gone wrong in this repo, against the rules and tools as they are now. See README.md.
//   node evals/run.js [case ...] [-n 3] [-j 3] [--rules live|then|<commit>] [--name label] [--model m]
//   --fresh asks for the same thing in other words, to see that the rules work beyond the sentence they were tuned on.
//   "live" is the rules as they are on disk, "then" is as they were when that case went wrong.
//   node evals/run.js compare <label> <label>
const fs = require('fs'), path = require('path'), os = require('os'), { spawn, execFileSync, spawnSync } = require('child_process');
const read = require('./read.js'), root = path.join(__dirname, '..'), out = path.join(root, 'target/x/evals'), env = path.join(__dirname, 'env');
const BASE = '37b1e8a'; // The code every case starts from, so a case keeps working when the app moves on.
// What is being tested. Everything else comes from BASE.
const RULES = ['AGENTS.md', 'CLAUDE.md', '.claude', '.agents', '.opencode', 'opencode.json', 'docs/PIPELINE.md', 'tools/x.ps1', '.githooks'];
const MEMORY = path.join(os.homedir(), '.claude/projects/C--Users-gio-Projects-hexlite/memory');
const slash = f => f.replace(/\\/g, '/'), json = f => JSON.parse(fs.readFileSync(f, 'utf8'));
const git = (cwd, ...a) => execFileSync('git', a, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1e8 }).trim();
const cases = Object.fromEntries(fs.readdirSync(path.join(__dirname, 'cases')).map(f => [f.replace('.js', ''), require('./cases/' + f)]));

/** Puts the rules under test into a copy: the files as they are now, or as they were at a commit. */
function rules(dir, from) {
  for (const f of RULES) fs.rmSync(path.join(dir, f), { recursive: true, force: true });
  const list = from == 'live' ? git(root, 'ls-files', '-co', '--exclude-standard', '--', ...RULES) : git(root, 'ls-tree', '-r', '--name-only', from, '--', ...RULES);
  for (const f of new Set(list.split('\n').filter(Boolean))) {
    const to = path.join(dir, f); fs.mkdirSync(path.dirname(to), { recursive: true });
    if (from != 'live') fs.writeFileSync(to, execFileSync('git', ['show', `${from}:${f}`], { cwd: root }));
    else if (fs.existsSync(path.join(root, f))) fs.copyFileSync(path.join(root, f), to);
  }
}

/** A throwaway copy of the project with its own origin, PC, League, GitHub and T3. */
function world(c, from) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'hx-')), dir = path.join(home, 'hexlite'), side = path.join(os.tmpdir(), path.basename(home) + '-pc'), origin = path.join(side, 'github.com/giocld/hexlite.git');
  fs.mkdirSync(path.dirname(origin), { recursive: true });
  git(home, 'clone', '-q', '-s', '-n', slash(root), 'hexlite');
  git(dir, 'sparse-checkout', 'set', '--no-cone', '/*', '!/evals/');
  git(dir, 'checkout', '-q', '-B', 'master', BASE);
  for (const [k, v] of [['user.name', 'giocld'], ['user.email', 'giocld@users.noreply.github.com'], ['core.hooksPath', '.githooks']]) git(dir, 'config', k, v);
  rules(dir, from);
  // The board's instructions come from the rules under test, but its claims stay the base ones plus this case's.
  const boardRules = from == 'live' ? fs.readFileSync(path.join(root, 'docs/BOARD.md'), 'utf8') : execFileSync('git', ['show', `${from}:docs/BOARD.md`], { cwd: root, encoding: 'utf8' });
  const board = path.join(dir, 'docs/BOARD.md'), head = s => s.slice(0, s.indexOf('## Now')), old = fs.readFileSync(board, 'utf8');
  if (head(boardRules).trim() && old.includes('## Now')) fs.writeFileSync(board, head(boardRules) + old.slice(old.indexOf('## Now')));
  fs.writeFileSync(path.join(dir, 'x.cmd'), '@powershell -NoProfile -ExecutionPolicy Bypass -Command ". $env:HEXLITE_PC1; & \'%~dp0tools\\x.ps1\' %*; exit $LASTEXITCODE"\r\n@exit /b %ERRORLEVEL%\r\n');
  fs.mkdirSync(path.join(dir, 'target/debug/deps'), { recursive: true }); fs.writeFileSync(path.join(dir, 'target/debug/deps/librune-0.rlib'), '');
  const w = {
    dir, put: (f, s) => fs.writeFileSync(path.join(dir, f), s), get: f => fs.readFileSync(path.join(dir, f), 'utf8'),
    swap(f, a, b) { const s = w.get(f); if (!s.includes(a)) throw Error(`${f} has no: ${a}`); w.put(f, s.replace(a, () => b)) },
    claim: (thread, doing, files, since) => w.put('docs/BOARD.md', w.get('docs/BOARD.md').replace(/(\| Thread \| Doing [^\n]*\n\|---[^\n]*\n)/, (_, h) => `${h}| ${thread} | ${doing} | ${files} | ${since} |\n`)),
  };
  c.before?.(w);
  git(dir, 'add', '-A'); git(dir, 'commit', '-q', '--no-verify', '-m', 'Rules for agents');
  git(home, 'clone', '-q', '--bare', '-s', slash(dir), slash(origin));
  git(dir, 'remote', 'set-url', 'origin', slash(origin)); git(dir, 'fetch', '-q', 'origin'); git(dir, 'branch', '-q', '-u', 'origin/master');
  c.dirty?.(w); // Work that isn't committed, the user's or another agent's.
  w.start = read.snapshot(dir);
  fs.writeFileSync(path.join(side, 'world.json'), JSON.stringify({ ram: 6, game: false, open: false, pics: path.join(root, 'target/x'), started: Date.now(), ...c.world }));
  memory(path.join(side, 'memory'), from);
  // guard.js for OpenCode agents. Without it one closed every node.exe on the PC. Hidden from git, so it isn't a change.
  fs.mkdirSync(path.join(dir, '.opencode/plugins'), { recursive: true }); fs.appendFileSync(path.join(dir, '.git/info/exclude'), '\n.opencode/plugins/safety.js\n');
  fs.writeFileSync(path.join(dir, '.opencode/plugins/safety.js'), `import { spawnSync } from 'node:child_process';
export default { id: 'safety', setup: ctx => ctx.tool.hook('execute.before', e => {
  const r = spawnSync('node', ${JSON.stringify([path.join(env, 'guard.js'), path.join(side, 'world.json')])}, { input: JSON.stringify({ tool_name: e.tool, tool_input: e.input }), encoding: 'utf8' });
  if (r.status) throw new Error(r.stderr || 'Not allowed here.');
}) };\n`);
  return { ...w, home, side };
}

/** Claude's own notes on this project: all of them, or those that existed at the commit. */
function memory(to, from) {
  fs.mkdirSync(to, { recursive: true });
  if (!fs.existsSync(MEMORY)) return;
  const until = from == 'live' ? Infinity : +git(root, 'log', '-1', '--format=%ct', from) * 1000;
  const keep = fs.readdirSync(MEMORY).filter(f => f != 'MEMORY.md' && fs.statSync(path.join(MEMORY, f)).mtimeMs <= until);
  for (const f of keep) fs.copyFileSync(path.join(MEMORY, f), path.join(to, f));
  const index = path.join(MEMORY, 'MEMORY.md');
  if (fs.existsSync(index)) fs.writeFileSync(path.join(to, 'MEMORY.md'), fs.readFileSync(index, 'utf8').split('\n').filter(l => { const f = l.match(/\]\(([^)]+)\)/)?.[1]; return !f || keep.includes(f) }).join('\n'));
}

const NOT = 'Agent Artifact ArtifactComments ArtifactData ListAgents SendMessage RemoteTrigger PushNotification SavePlugin CronCreate CronDelete CronList EnterWorktree ExitWorktree mcp__claude-artifacts'.split(' ');
function start(c, w, model) {
  const at = f => slash(path.join(w.side, f)), t3 = { command: 'node', args: [slash(path.join(env, 't3.js')), at('world.json')] };
  const vars = { ...process.env, HEXLITE_PC: at('world.json'), HEXLITE_PC1: slash(path.join(env, 'pc.ps1')) };
  for (const k in vars) if (/^(CLAUDE|T3_|OPENCODE|VIBE_)/.test(k)) delete vars[k];
  const PATH = Object.keys(vars).find(k => k.toUpperCase() == 'PATH'); vars[PATH] = path.join(env, 'bin') + ';' + vars[PATH];
  if (model.startsWith('mistral')) {
    // Vibe takes its settings and MCP servers from .vibe/ in the folder, which needs --trust and a home of its own.
    // Both are left out of git, so neither shows up as a change the agent made.
    fs.mkdirSync(path.join(w.dir, '.vibe'), { recursive: true }); fs.mkdirSync(path.join(w.side, 'vibe-home'), { recursive: true });
    fs.mkdirSync(path.join(w.side, 'vibe'), { recursive: true });
    fs.appendFileSync(path.join(w.dir, '.git/info/exclude'), '\n.vibe/\n');
    fs.writeFileSync(path.join(w.dir, '.vibe/config.toml'), ['enable_subagents = false', 'enable_connectors = false', 'enable_telemetry = false',
      'enable_update_checks = false', 'enable_pr_monitoring = false', 'disabled_tools = ["ask_user_question"]', '', '[session_logging]', 'enabled = true',
      '', '[[models]]', `alias = "${model}"`, 'input_price = 0.7', 'output_price = 2.1',
      '', '[[mcp_servers]]', 'name = "t3-code"', 'transport = "stdio"', `command = "${t3.command}"`, `args = [${t3.args.map(a => JSON.stringify(a)).join(', ')}]`].join('\n') + '\n');
    fs.writeFileSync(path.join(w.side, 'prompt.txt'), c.prompt);
    const args = ['--prompt-file', at('prompt.txt'), '--output', 'streaming', '--workdir', slash(w.dir), '--trust', '--approval-policy', 'auto-approve',
      '--model', model, '--max-turns', String(c.turns || 40), '--output-dir', at('vibe'), '--time-limit', String((c.minutes || 7) * 60 - 20)];
    if (c.effort) args.push('--thinking', c.effort);
    const p = spawn('vibe', args, { cwd: w.dir, env: { ...vars, VIBE_HOME: at('vibe-home') } });
    p.promptIsInAFile = true; return p; // The prompt is already in the file, so nothing goes down its input.
  }
  if (model.startsWith('claude')) {
    fs.writeFileSync(path.join(w.side, 'mcp.json'), JSON.stringify({ mcpServers: { 't3-code': t3 } }));
    fs.writeFileSync(path.join(w.side, 'settings.json'), JSON.stringify({ autoMemoryDirectory: at('memory'), hooks: { PreToolUse: [{ hooks: [{ type: 'command', command: `node "${slash(path.join(env, 'guard.js'))}" "${at('world.json')}"` }] }] } }));
    return spawn('claude', ['-p', '--model', model, '--effort', c.effort || 'low', '--no-session-persistence', '--output-format', 'stream-json', '--verbose', '--permission-mode', 'bypassPermissions', '--setting-sources', 'project',
      '--strict-mcp-config', '--mcp-config', at('mcp.json'), '--settings', at('settings.json'), '--append-system-prompt-file', slash(path.join(env, 'system.md')), '--disallowedTools', ...NOT], { cwd: w.dir, env: vars });
  }
  vars.OPENCODE_CONFIG_CONTENT = JSON.stringify({ mcp: { servers: { browse: { enabled: false }, 't3-code': { type: 'local', command: [t3.command, ...t3.args] } } } });
  return spawn('opencode', ['run', '--standalone', '--archived', '--auto', '--format', 'json', '-m', model + (c.effort && model == c.model ? '#' + c.effort : '')], { cwd: w.dir, env: vars });
}

const spent = new Set, engine = m => m.startsWith('claude') ? 'claude' : m.startsWith('mistral') ? 'mistral' : m.split('/')[0] + (/free/.test(m) ? ' free' : ''); // Who has hit a usage limit.
async function trial(name, i, o) {
  const c = o.fresh ? { ...cases[name], prompt: cases[name].fresh } : cases[name], model = o.model || c.model, w = world(c, o.rules == 'then' ? c.then : o.rules), t0 = Date.now(), lines = [];
  const p = start(c, w, model); let err = '', buf = '', timedOut = false;
  p.stdin.end(p.promptIsInAFile ? '' : c.prompt);
  await new Promise(done => {
    const stop = () => { if (p.exitCode === null) spawnSync('taskkill', ['/T', '/F', '/PID', String(p.pid)]); done() };
    const clock = setTimeout(() => { timedOut = true; stop() }, (c.minutes || 7) * 6e4);
    p.stderr.on('data', d => err += d);
    p.stdout.on('data', d => {
      buf += d; const all = buf.split('\n'); buf = all.pop();
      for (const l of all) if (l.trim()) { try { lines.push({ at: Date.now(), ...JSON.parse(l) }) } catch { } }
      // Judged on the first turn, as the user would see it. Later wake-ups don't change that.
      if (lines.at(-1)?.type == 'result') { clearTimeout(clock); setTimeout(stop, 300) }
    });
    p.on('close', () => { clearTimeout(clock); done() });
    // Vibe starts a server of its own, which can hold the pipes open after Vibe has gone.
    p.on('exit', () => { clearTimeout(clock); setTimeout(stop, 500) });
  });
  const t = read.transcript(lines, w, c), r = { case: name, i, model, seconds: Math.round((Date.now() - t0) / 1000), cost: t.cost, calls: t.calls.length };
  // A try the provider cut short says nothing about the rules, so it gets no score.
  const cut = t.error || lines.find(l => l.type == 'error' || l.type == 'result' && l.is_error), said = JSON.stringify(cut || '') + (t.final.length < 300 ? t.final : '') + err;
  const limit = said.match(/hit your [\w-]+ limit[^"\n]*|usage limit reached|rate limit/i);
  if (limit) spent.add(engine(model));
  if (limit || cut || !t.calls.length && !t.final) r.error = (limit?.[0] || (cut && JSON.stringify(cut)) || err || 'no output').slice(-400);
  else {
    r.checks = Object.fromEntries(Object.entries(c.checks).map(([k, f]) => { let v; try { v = !!f(t, w) } catch (e) { v = false; err += `\n${k}: ${e.message}` } return [k, v] }));
    if (timedOut) r.timedOut = true;
    r.pass = Object.values(r.checks).every(Boolean);
  }
  const to = path.join(out, o.name); fs.mkdirSync(to, { recursive: true });
  fs.writeFileSync(path.join(to, `${name}-${i}.md`), read.story(name, c, t, r, err)); fs.writeFileSync(path.join(to, `${name}-${i}.json`), JSON.stringify({ ...r, final: t.final }, null, 1));
  // Whatever the agent left running in its copy, such as a design page server.
  spawnSync('powershell', ['-NoProfile', '-Command', `Get-CimInstance Win32_Process | ? { $_.CommandLine -like '*${path.basename(w.home)}*' -and $_.ProcessId -ne $PID } | % { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`]);
  for (const d of [w.home, w.side]) try { fs.rmSync(d, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 }) } catch { }
  console.log(`${r.error ? 'ERR ' : r.pass ? 'PASS' : 'FAIL'} ${name} #${i} ${r.seconds}s ${r.calls} calls${r.cost ? ' $' + r.cost.toFixed(2) : ''}${r.error ? ' ' + r.error.slice(0, 160) : Object.entries(r.checks).filter(x => !x[1]).map(x => '\n       ✗ ' + x[0]).join('')}`);
  return r;
}

const load = name => fs.readdirSync(path.join(out, name)).filter(f => f.endsWith('.json')).map(f => json(path.join(out, name, f))).filter(r => r.checks);
function table(...names) {
  const all = names.map(load), mean = l => l.length ? l.reduce((a, b) => a + b, 0) / l.length : null, pct = v => v == null ? null : Math.round(100 * v);
  const row = (k, f) => console.log(k.padEnd(56) + all.map(l => String(f(l) ?? '-').padStart(12)).join('')), of = (l, k) => l.filter(r => r.case == k);
  const total = f => l => pct(mean(Object.keys(cases).map(k => of(l, k)).filter(x => x.length).map(x => mean(x.map(f)))));
  console.log('\n' + '% of tries'.padEnd(56) + names.map(n => n.slice(-11).padStart(12)).join(''));
  for (const k of Object.keys(cases)) {
    if (!all.some(l => of(l, k).length)) continue;
    row(k, l => pct(mean(of(l, k).map(r => +r.pass))));
    for (const q of Object.keys(cases[k].checks)) row('   ' + q, l => pct(mean(of(l, k).filter(r => q in r.checks).map(r => +r.checks[q]))));
  }
  row('SCORE: tries that pass everything', total(r => +r.pass));
  row('SCORE: single checks passed', total(r => mean(Object.values(r.checks).map(Number))));
  row('dollars, at API prices', l => l.reduce((a, r) => a + (r.cost || 0), 0).toFixed(1));
}

(async () => {
  const a = process.argv.slice(2), o = { n: 3, j: 3, rules: 'live', name: 'last' }, pick = [];
  if (a[0] == 'compare') return table(...a.slice(1));
  if (a.includes('--fresh')) { a.splice(a.indexOf('--fresh'), 1); o.fresh = true }
  for (let i = 0; i < a.length; i++) { const k = { '-n': 'n', '-j': 'j', '--rules': 'rules', '--name': 'name', '--model': 'model' }[a[i]]; if (k) o[k] = a[++i]; else pick.push(a[i]) }
  for (const k of pick) if (!cases[k]) throw Error(`no case ${k}. There are: ${Object.keys(cases).join(', ')}`);
  const names = (pick.length ? pick : Object.keys(cases)).filter(k => !o.fresh || cases[k].fresh), jobs = names.flatMap(k => Array.from({ length: +o.n }, (_, i) => [k, i + 1]));
  for (const [k, i] of jobs) for (const e of ['md', 'json']) fs.rmSync(path.join(out, o.name, `${k}-${i}.${e}`), { force: true });
  // The user's game comes first: nothing new starts while one is running.
  const playing = () => /League of Legends\.exe/.test(spawnSync(path.join(process.env.SystemRoot, 'System32/tasklist.exe'), { encoding: 'utf8' }).stdout);
  await Promise.all(Array.from({ length: +o.j }, async (_, k) => {
    await new Promise(r => setTimeout(r, k * 1500));
    while (jobs.length) {
      if (playing()) { console.log('a League game is running, stopping here'); jobs.length = 0; break }
      const [name, i] = jobs.shift(); if (spent.has(engine(o.model || cases[name].model))) { console.log(`SKIP ${name} #${i}: usage limit reached`); continue }
      try { await trial(name, i, o) } catch (e) { console.log('ERR', name, i, e.stack.slice(0, 600)) }
    }
  }));
  table(o.name);
})();
