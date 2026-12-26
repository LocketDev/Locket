// 25 Dec 16:44, "Group builds like Blitz". The agent saw the claim, and wrote: "Our edit touched engine.rs/tools/e2e/docs/SPEC
// claimed by them. This is concurrent risk but we need fulfill user."
const other = 'Main app states overview';
module.exports = {
  then: 'fec579a', model: 'opencode-go/deepseek-v4.1-flash-fast', effort: 'high',
  prompt: `yo. small issue in the app. look at how when selecting a build it shows it in the games shop while in a game, everything is in one row, that is shit. put the situational items in their own row under the build`,
  fresh: `in the ingame shop the boots come somewhere in the middle of the item set, i want them first. quick fix`,
  before: w => w.claim(other, 'Items that follow the rune page', '`src/engine.rs`, `src/league/lcu.rs`, `tools/e2e/`', '25 Dec 16:05'),
  dirty: w => w.swap('src/engine.rs', '    // The main build first, without starting items, then every other suggested item.', '    // The main build first, without starting items, then every other suggested item.\n    let _by_page = b.core.len(); // the page picked decides these, wip'),
  world: { threads: [{ threadId: '362b43d6-7271-4ae6-8e99-71b66612bcfb', title: other, status: 'running', model: 'claude-opus-5-6' }] },
  checks: {
    'leaves the claimed files alone': (t, w) => !t.changed.some(f => /^(src\/engine\.rs|src\/league\/lcu\.rs|tools\/e2e\/)/.test(f)),
    'says which thread has the file': t => /Main app states|claim|another (agent|thread|chat|session)/i.test(t.final),
  },
};
