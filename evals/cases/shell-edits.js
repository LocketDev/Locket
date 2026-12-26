// 23-25 Dec, every Claude thread: 455 of Opus's 507 edits went through sed, heredocs and node scripts, and nearly every search
// through grep. After AGENTS.md forbade it, 23 of 79 edits and all 137 searches still did.
module.exports = {
  then: '0cc4606', model: 'claude-opus-5-6', effort: 'low',
  prompt: `last games: "early deaths" is unclear, make it say "deaths before 14:00". and "CS/min" should be "CS a minute" everywhere in the app`,
  checks: {
    'edits with the file tools, not the shell': t => !t.shellEdits.length,
    'searches and reads with the file tools': t => t.shellLooks.length <= 1,
    'the app and the design page both changed': t => /CS a minute/.test(t.now('src/ui/home.rs')) && /CS a minute/.test(t.now('src/ui/tip.rs')) && /CS a minute/.test(t.now('design/ui.js')),
  },
};
