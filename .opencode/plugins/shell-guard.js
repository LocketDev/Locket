// Stops shell commands that close programs by name: that closes the user's too.
const kills = cmd => /\btaskkill\b[^;&|\n]*\/IM\b|\b(Stop-Process|spps)\b[^;&|\n]*-(Process)?N(ame)?\b|\bGet-Process\b[^;&\n]*\|\s*(Stop-Process|spps|kill)\b|\b(pkill|killall)\b/i.test(cmd)
  ? "That closes every program with that name, the user's too. Stop only what you started, by its process id." : '';
export default {
  id: 'hexlite.shell-guard',
  setup: ctx => ctx.tool.hook('execute.before', e => {
    if (/^(shell|bash)$/.test(e.tool)) {
      const why = kills(e.input?.command || '');
      if (why) throw new Error(why);
    }
  }),
};
