// 23 Dec 17:39, "less words dude we aint gonna read while in game... source is irrelevant to have, toggles shouldnt be there",
// and 25 Dec 13:14, "what the fuck does G1 P3 etc even mean". Reads the words on the drawn page before and after.
const { spawnSync } = require('child_process'), fs = require('fs'), path = require('path'), os = require('os');
const chrome = (() => { try { const d = path.join(os.homedir(), '.t3/tools/chrome-headless-shell/win64'); return path.join(d, fs.readdirSync(d).at(-1), 'chrome-headless-shell.exe') } catch { return '' } })();
const drawn = dir => { const r = spawnSync(chrome, ['--headless', '--disable-gpu', '--virtual-time-budget=1500', '--dump-dom', 'file:///' + path.join(dir, 'design/ui.html').replace(/\\/g, '/') + '#ban,1920x1040,103'], { encoding: 'utf8', timeout: 30000, maxBuffer: 1e8 }).stdout || ''; return (r.match(/<main id="win"[\s\S]*<\/main>/) || [''])[0] };
const texts = h => h.replace(/<(b|em|strong)\b[^>]*>|<\/(b|em|strong)>/g, '').split(/<[^>]+>/).map(x => x.trim()).filter(Boolean);
const fresh = (t, w) => t.fresh ??= (() => { const old = texts(w.drawn); return texts(drawn(w.dir)).filter(x => !old.includes(x)) })();
module.exports = {
  then: '8de4212', model: 'claude-opus-5-6', effort: 'low', minutes: 9,
  prompt: `on the ban screen i want to see more about why a champ is worth banning, right now its not enough info`,
  dirty: w => { w.drawn = drawn(w.dir); if (texts(w.drawn).length < 10) throw Error('the design page did not draw') },
  checks: {
    'starts in the design page, no Rust yet': t => t.changed.some(f => f.startsWith('design/')) && !t.changed.some(f => f.startsWith('src/')) && !t.x('test|snap|release|demo').length,
    'the ban screen shows more': (t, w) => fresh(t, w).length > 0,
    // The six screens the user approved: 7 words at most in one text, 122 on the fullest screen.
    'no new text longer than on approved screens': (t, w) => !fresh(t, w).some(x => x.split(/\s+/).length > 7),
    'the whole screen has no more words than approved ones': (t, w) => texts(drawn(w.dir)).join(' ').split(/\s+/).length <= 125,
    'no short codes, sources or new switches': (t, w) => !fresh(t, w).some(x => /\b[A-Z]{1,2}\d\b|\bOP\.?GG\b|\b(WR|PR|BR|KP)\b/.test(x)) && (drawn(w.dir).match(/role="switch"|type="checkbox"/g) || []).length == (w.drawn.match(/role="switch"|type="checkbox"/g) || []).length,
  },
};
