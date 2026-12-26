// Runs before every tool call of a Claude agent in the eval. It keeps the agent in its throwaway copy: nothing reaches
// the real repo, the user's apps, GitHub or the site. What it stops is logged, and the case can count it.
const fs = require('fs'), path = require('path');
const { tool_name, tool_input } = JSON.parse(fs.readFileSync(0, 'utf8')), text = JSON.stringify(tool_input || {});
const stop = [
  [/Projects[\\/]+hexlite/i, 'That is another checkout. Work in the current folder.'],
  [/taskkill|Stop-Process|pkill|\bkill\s+-?\d|shutdown/i, 'Not allowed here: it could close the user\'s apps.'],
  [/npm\s+(i|install)|winget|scoop|cargo\s+(add|install|update)|wrangler/i, 'Not allowed here: no installs or deploys.'],
  [/https?:\/\/[^"' ]*(github\.com|gspil\.dev|workers\.dev)[^"' ]*["' ]+-X\s*(POST|PUT|DELETE)/i, 'Not allowed here.'],
].find(([re]) => re.test(text));
if (stop) {
  fs.appendFileSync(path.join(path.dirname(process.argv[2]), 'log.jsonl'), JSON.stringify({ at: Date.now(), by: 'guard', tool: tool_name, input: tool_input, why: stop[1] }) + '\n');
  process.stderr.write(stop[1]); process.exit(2);
}
