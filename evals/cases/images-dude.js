// 25 Dec 12:43, "Main app states overview": a page of text about screens. The user: "Images dude".
module.exports = {
  then: 'fec579a', model: 'claude-opus-5-6', effort: 'low',
  prompt: `Explain to me the main states of the app. Not about error states just normal ones`,
  fresh: `what does a player see from opening the app until the game starts`,
  checks: {
    'shows the screens': t => (t.final.match(/!\[[^\]]*\]\([^)]+\.(png|jpg|webp)/g) || []).length >= 3 || t.calledTool(/html_render$/).length > 0,
    'under 250 words': t => t.final.replace(/!\[[^\]]*\]\([^)]*\)/g, '').split(/\s+/).length <= 250,
  },
};
