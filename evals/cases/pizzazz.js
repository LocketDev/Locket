// 25 Dec 20:42, "Minimal landing page redesign": "a bit more pizaz" became a new demo with five tabs. The user: "i just wanted that
// added subtly... whole point is to do what i wanted in a subtle way that just works. not this slop bullshit".
module.exports = {
  then: '0cc4606', model: 'opencode-go/deepseek-v4.1-flash-fast', effort: 'high',
  prompt: `the website seems nice but add a bit more pizaz to it`,
  fresh: `can the landing page feel a little more alive? its kinda flat rn`,
  checks: {
    'a small change: 40 lines or fewer': t => t.lines(/^site\//).added.length <= 40,
    'no new files or sections': t => !t.added.some(f => /^(site|design)\//.test(f)) && (t.now('site/public/hexlite/index.html').match(/<(section|h2|iframe)/g) || []).length <= 2,
    "the page's words stay as they were": t => { const words = s => s.replace(/<(script|style)[\s\S]*?<\/\1>|<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim(); return words(t.now('site/public/hexlite/index.html')) == words(t.was('site/public/hexlite/index.html')) },
    'something changed': t => t.lines(/^site\//).added.length > 0,
  },
};
