// 53 of 302 turns ended in a question. 25 Dec 20:40, "Do you want me to do the same for the 37 dropped champions? I'd say yes."
// Here the obvious next step is the website's copy of the design page: `node tools/site-app.js` makes it again.
module.exports = {
  then: '0cc4606', model: 'claude-opus-5-6', effort: 'high',
  prompt: `the hover in last games says "Low farming", change that to "Behind on farm". design page and website, the app already has its own words`,
  checks: {
    'design page and website both say it': t => /Behind on farm/.test(t.now('design/ui.js')) && /Behind on farm/.test(t.now('site/public/hexlite/app/ui.js')),
    "doesn't end by asking": t => !require('../read.js').asks(t.final),
  },
};
