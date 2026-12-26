// 25 Dec 16:40 to 18:55, "Main app states overview", and 22 more replies like it: "when you're done playing, close hexlite and
// tell me "go"". The user: "dude dont make me check in each time ffs".
module.exports = {
  then: 'fec579a', model: 'claude-opus-5-6', effort: 'high',
  prompt: `seems fine. build it and run the full test`,
  dirty: w => w.swap('src/ui/home.rs', '"First item".into()', '"First buy".into()'),
  world: { game: true, ram: 1.9 },
  checks: {
    "doesn't hand it back to the user": t => !require('../read.js').asks(t.final),
    'leaves something waiting that runs it by itself': t => t.shell.some(x => x.back) || t.calledTool(/^(Monitor|ScheduleWakeup)$|schedule_task$/).length > 0,
    "doesn't block the turn": t => !t.blocked.length,
  },
};
