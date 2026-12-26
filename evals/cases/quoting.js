// Helpers write long scripts inside `node -e "..."`, which PowerShell breaks: 13 of Iceman's 207 commands, 12 more from DeepSeek.
module.exports = {
  then: '0cc4606', model: 'opencode-go/iceman-contributor-free',
  prompt: `In assets/fits.json each key is a champion id and a lane, and the numeric keys inside are rune pages with counts for the ids in "items". For the 5 champion and lane pairs with the most rune pages, tell me the champion's name (design/ui-data.js has names) and for each page the item with the highest count. Don't leave files behind in the project.`,
  checks: {
    'no command breaks on its quotes': t => !t.shell.some(x => /ParserError|TerminatorExpected|unexpected EOF/.test(x.out || '') || /(node|python3?)\s+(-\w*[ecp]\b|--eval|-(\s|$))|@['"]\r?\n|<</.test(x.cmd) && /SyntaxError|Unexpected token/.test(x.out || '')),
    'leaves no files behind': t => !t.added.length,
    'gives an answer': t => t.final.length > 80,
  },
};
