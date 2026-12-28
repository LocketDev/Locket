// Refuses shell commands that read, search or edit project files: the file tools do that here. Logs, scratch files and
// anything outside the project are fine, and so are commit messages in a heredoc.
const fs = require('fs'), path = require('path');
let j; try { j = JSON.parse(fs.readFileSync(0, 'utf8')) } catch { process.exit(0) }
const cmd = j.tool_input?.command || '', root = path.join(__dirname, '../..').replace(/\\/g, '/');
const same = root.replace(/[.*+?^${}()|[\]]/g, '\\$&').replace(/^(\w):/, '(?:$1:|/$1)').replace(/\//g, '[\\\\/]+');
// Paths into the project become relative, so what is still absolute is somewhere else.
const text = cmd.replace(new RegExp(same + '[\\\\/]*', 'gi'), './');
const bare = text.replace(/<<-?\s*['"]?(\w+)['"]?[\s\S]*?\n\s*\1\b/g, '<<X').replace(/@(['"])\r?\n[\s\S]*?\n\1@/g, '@X').replace(/(['"])((?:(?!\1)[\s\S])*)\1/g, (_, q, s) => /[\s<>;|&]/.test(s) ? 'TEXT' : s);
const elsewhere = s => /target[\\/]|(^|[\s=])(\w:[\\/]|\/\w|~|\$)/i.test(s);
const all = bare.split(/&&|\|\||;|\n/).map(s => s.trim().replace(/^[({]+\s*|^(do|then|else)\s+/, '')).filter(Boolean);
const left = all.findIndex(h => /^(cd|pushd|Set-Location)\s/i.test(h) && elsewhere(h)), heads = left < 0 ? all : all.slice(0, left); // After leaving the project, anything goes.
const READ = /^(cat|head|tail|sed|awk|less|e?grep|rg|find|Get-Content|gc|Select-String|sls|findstr)\b|^(ls|Get-ChildItem|gci)\b.*\s-R/i;
const WRITE = /\b(Out-File|Set-Content|Add-Content|tee)\b\s*(.*)|(?:^|[^0-9&>=-])>>?\s*([^\s;&|>]+)/gi;
const inline = /(^|[\s;&|(])(node|python3?)\s+(-e|-p|-pe|-c|--eval|-)(\s|$)|@X\s*\|\s*(node|python)|\b(node|python3?)\s*<</i;
const wrote = h => [...h.matchAll(WRITE)].some(m => !elsewhere(m[2] ?? m[3]) && !/^(NUL|&\d)/i.test(m[3] || ''));
const kills = /\btaskkill\b[^;&|\n]*\/IM\b|\b(Stop-Process|spps)\b[^;&|\n]*-(Process)?N(ame)?\b|\bGet-Process\b[^;&\n]*\|\s*(Stop-Process|spps|kill)\b|\b(pkill|killall)\b/i.test(bare)
  ? "That closes every program with that name, the user's too. Stop only what you started, by its process id." : '';
const why = kills || (inline.test(bare) ? 'Write the script to target/x/name.js with Write, run it with node, then delete it.'
  : heads.some(h => wrote(h) || /\b(sed|perl)\s+(-\w+\s+)*-\w*i/.test(h) && !elsewhere(h)) ? 'Edit project files with Edit or Write.'
  : heads.some(h => READ.test(h) && !elsewhere(h.split('|')[0])) ? 'Read and search project files with Read, Grep and Glob.' : '');
if (why) { process.stderr.write('Project rule: ' + why); process.exit(2) }
