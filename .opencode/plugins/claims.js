// The claim check of .claude/hooks/claims.js, for OpenCode agents.
import { createRequire } from 'node:module';
const { check, kills } = createRequire(import.meta.url)('../../.claude/hooks/claims.js');
export default {
  id: 'hexlite.claims',
  setup: ctx => ctx.tool.hook('execute.before', e => {
    const why = /^(shell|bash)$/.test(e.tool) ? kills(e.input?.command || '')
      : /^(edit|write|patch|apply_patch|multiedit)$/.test(e.tool) ? check(e.sessionID, e.input || {}) : '';
    if (why) throw new Error(why);
  }),
};
