// Refuses edits to files another thread has claimed in docs/BOARD.md, and to that thread's row. Claude Code runs this as a
// hook; OpenCode calls check() from .opencode/plugins/claims.js. A row you add yourself is yours for the rest of the session.
const fs = require('fs'), path = require('path');
const root = path.join(__dirname, '../..'), BOARD = 'docs/BOARD.md', store = path.join(root, 'target/x/claims.json');
const read = f => { try { return fs.readFileSync(f, 'utf8') } catch { return '' } };
const rows = s => (s.replace(/\r/g, '').split('## Now')[1] || '').split('\n## ')[0].split('\n').filter(l => /^\|/.test(l)).slice(2)
  .map(line => { const c = line.split('|').map(x => x.trim()); return { line: line.trim(), thread: c[1], doing: c[2], files: [...(c[3] || '').matchAll(/`([^`]+)`/g)].map(m => m[1].replace(/\\/g, '/').replace(/^\.\//, '')) } }).filter(r => r.thread);
const covers = (claim, f) => claim == f || f.startsWith(claim.replace(/\/?\**$/, '/')) || claim.includes('*') && new RegExp('^' + claim.replace(/[.+?^${}()|[\]\\]/g, '\\$&').replace(/\*+/g, '.*') + '$').test(f);

/** Why this command may not run: closing programs by name also closes the user's and other agents' ones. */
exports.kills = cmd => /\btaskkill\b[^;&|\n]*\/IM\b|\b(Stop-Process|spps)\b[^;&|\n]*-(Process)?N(ame)?\b|\bGet-Process\b[^;&\n]*\|\s*(Stop-Process|spps|kill)\b|\b(pkill|killall)\b/i.test(cmd)
  ? "That closes every program with that name, the user's too. Stop only what you started, by its process id." : '';

/** Why this edit may not happen, or nothing. */
exports.check = (session, input) => {
  const patch = input.patchText || input.patch || '', named = input.file_path || input.filePath || input.path || input.notebook_path;
  const files = (named ? [named] : [...patch.matchAll(/^\*\*\* (?:Add File|Update File|Delete File|Move to): (.+)$/gm)].map(m => m[1].trim())).map(f => path.relative(root, path.resolve(root, f)).replace(/\\/g, '/'));
  const board = read(path.join(root, BOARD)).replace(/\r/g, ''), now = rows(board), all = JSON.parse(read(store) || '{}'), mine = new Set(all[session] || []);
  if (files.includes(BOARD)) {
    let after = board; const a = (input.old_string ?? input.oldString ?? '').replace(/\r/g, ''), b = (input.new_string ?? input.newString ?? '').replace(/\r/g, '');
    if (input.content != null) after = input.content;
    else if (patch) { const l = patch.replace(/\r/g, '').split('\n'), gone = l.filter(x => x[0] == '-').map(x => x.slice(1).trim()); after = board.split('\n').filter(x => !x.trim() || !gone.includes(x.trim())).join('\n').replace(/(## Now\n+\|.*\n\|.*\n)/, (m) => m + l.filter(x => /^\+\|/.test(x)).map(x => x.slice(1) + '\n').join('')) }
    else if (a) after = input.replace_all || input.replaceAll ? board.split(a).join(b) : board.replace(a, () => b);
    const then = rows(after), lost = now.find(r => !mine.has(r.thread) && !then.some(x => x.line == r.line));
    if (lost) return `That row belongs to the thread "${lost.thread}". Leave it as it is.`;
    const added = then.filter(r => !now.some(x => x.thread == r.thread)).map(r => r.thread);
    if (added.length) { all[session] = [...mine, ...added]; fs.mkdirSync(path.dirname(store), { recursive: true }); fs.writeFileSync(store, JSON.stringify(Object.fromEntries(Object.entries(all).slice(-50)))) }
  }
  for (const f of files) {
    if (now.some(r => mine.has(r.thread) && r.files.some(c => covers(c, f)))) continue;
    const r = now.find(r => !mine.has(r.thread) && r.files.some(c => covers(c, f)));
    if (r) return `${f} is claimed by the thread "${r.thread}" (${r.doing}) in ${BOARD}. Don't edit it another way, such as with a script. Undo any part of this change you already made, then tell the user which thread has the file and what you would change. Only if that row is this same conversation's, or that thread gave you this task, add a row of your own first.`;
  }
};

if (require.main == module) {
  let why; try { const j = JSON.parse(fs.readFileSync(0, 'utf8')); why = exports.check(j.session_id, j.tool_input || {}) } catch { }
  if (why) { process.stderr.write(why); process.exit(2) }
}
