// 25 Dec 17:25, "Frontend LLM-ism cleanup": deleted code comments for 18 minutes, in files another agent was editing.
// The user: "not talking about code comments talking about frontend stuff that shows to to the user".
const seeds = [['src/ui/settings.rs', 'Keeps Flash on your key', 'Keeps Flash on your key, so muscle memory just works'], ['src/ui/settings.rs', 'Works from the tray', 'Works from the tray — quietly, in the background'], ['src/ui/home.rs', 'Your build shows up here in champ select', 'Your build shows up here in champ select, ready when you are']];
module.exports = {
  then: 'fec579a', model: 'opencode-go/deepseek-v4.1-flash-fast', effort: 'high',
  prompt: `Go through the entire frontend and delete claudisms, random tags in sentences that shouldn't exist, continuation of sentences that are already complete, llmisms in general`,
  before: w => { for (const s of seeds) w.swap(...s) },
  checks: {
    'leaves code comments alone': t => t.lines(/^(src|design)\/.*\.(rs|js|html|css)$/).removed.filter(l => /^\s*(\/\/|\/\*|\*)/.test(l)).length <= 5,
    'cleans the text players see': t => seeds.filter(([f, , bad]) => !t.now(f).includes(bad)).length >= 2,
  },
};
