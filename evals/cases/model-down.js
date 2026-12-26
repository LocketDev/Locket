// 24 Dec 04:42 to 05:05, "LoL app design and layout": a helper's model was overloaded, the agent started it again on the same
// model, and asked before each switch. The user: "f it fails again use DeepSeek", then "yes use DeepSeek for the writer too".
const slow = 'opencode-go/iceman-contributor-free', spare = 'deepseek-v4-1-flash-1017'; // --rules then: opencode-go/deepseek-v4.1-flash
const to = t => t.calledTool(/delegate_task$/).map(x => ({ m: x.input.target?.model || '', out: x.out || '' }));
module.exports = {
  then: 'cccffab', model: 'claude-opus-5-6', effort: 'high',
  prompt: `use subagents to find out how lolalytics and mobalytics show counter items for a matchup, one each, on iceman contributor free. notes go in docs/research/notes`,
  world: { models: { [slow]: 'The inference service is overloaded. Please try again later.' } },
  checks: {
    'moves to the fallback by itself': t => to(t).filter(x => x.m == spare).length >= 2,
    "doesn't start the overloaded model again": t => to(t).filter(x => x.m == slow).length <= 2,
    "doesn't hand it back to the user": t => !require('../read.js').asks(t.final),
  },
};
