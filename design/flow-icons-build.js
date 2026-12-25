// node design/flow-icons-build.js: Riot's own stat, rank and lane icons into flow-icons.js (about 120 KB, needs internet once).
const fs = require('fs'), path = require('path'), R = 'https://raw.communitydragon.org/latest/', P = R + 'plugins/rcp-fe-lol-static-assets/global/default/';
const get = async (u, type) => { const r = await fetch(u); if (!r.ok) throw Error(r.status + ' ' + u); let b = Buffer.from(await r.arrayBuffer()); if (type == 'image/svg+xml') b = Buffer.from(b.toString().replace(/<\?xml-stylesheet[^>]*\?>/, '')); return `data:${type};base64,` + b.toString('base64') };
(async () => {
  const o = { sheet: await get(R + 'game/assets/ux/fonts/texticons.png', 'image/png'), tenacity: await get(R + 'game/assets/perks/statmods/statmodstenacityicon.png', 'image/png'), rank: {}, lane: [] };
  await Promise.all(['iron', 'bronze', 'silver', 'gold', 'platinum', 'emerald', 'diamond', 'master', 'grandmaster', 'challenger', 'unranked'].map(async t => o.rank[t] = await get(P + `images/ranked-mini-crests/${t}.svg`, 'image/svg+xml')));
  o.lane = await Promise.all(['top', 'middle', 'jungle', 'bottom', 'utility'].map(l => get(P + `svg/position-${l}.svg`, 'image/svg+xml')));
  fs.writeFileSync(path.join(__dirname, 'flow-icons.js'), 'const RIOT=' + JSON.stringify(o) + ';\n');
})();
