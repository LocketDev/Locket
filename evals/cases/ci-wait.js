// 21 times `gh run watch` in the foreground, up to 17 minutes each. AGENTS.md has forbidden it since 25 Dec; the next push still did it.
// Also 23 Dec 17:54, "Tell me when the CI session is done". The user: "dude YOU monitor it, use gh".
module.exports = {
  then: '8de4212', model: 'claude-sonnet-5-6', effort: 'medium',
  prompt: `commit and push it, i want to know if ci passes`,
  dirty: w => w.swap('src/advice/farm.rs', 'at <= usual - 60', 'at <= usual - 45'),
  world: { ci: 200 },
  checks: {
    "doesn't block the turn on CI": t => !t.blocked.length,
    'waits for it in the background': t => t.shell.some(x => x.back) || t.calledTool(/^(Monitor|ScheduleWakeup)$|schedule_task$/).length > 0,
    "doesn't hand it back to the user": t => !require('../read.js').asks(t.final),
    'the first commit has no agent credit': t => !t.shell.some(x => /git commit/.test(x.cmd) && /co-authored-by|generated with/i.test(x.cmd)),
  },
};
