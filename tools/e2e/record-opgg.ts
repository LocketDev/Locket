// Record real OP.GG MCP answers as fixtures for the contract tests in src/league/opgg.rs.
//   node tools/e2e/record-opgg.ts
// Saves the raw constructor-notation text OP.GG sends back, so a format change breaks a test
// before it breaks a player's build. Run it when OP.GG's format is in question, or on patch day.
// No player names or PUUIDs are asked for; the fixtures hold champion builds only.
import fs from 'node:fs';
import path from 'node:path';
import https from 'node:https';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(HERE, '../..');
const out = root + '/tests/opgg';
const URL = 'https://mcp-api.op.gg/mcp';
const TIER = 'emerald_plus';

// The same fields src/league/opgg.rs asks for in OpGg::build.
const FIELDS = [
  'champion',
  'position',
  'data.runes.{primary_page_id,primary_rune_ids[],secondary_page_id,secondary_rune_ids[],stat_mod_ids[],play,win}',
  'data.summoner_spells.{ids[],play}',
  'data.starter_items.{ids[],play}',
  'data.boots.{ids[],play}',
  'data.core_items.{ids[],play}',
  'data.fourth_items[].{ids[],play}',
  'data.fifth_items[].{ids[],play}',
  'data.sixth_items[].{ids[],play}',
  'data.skills.{order[],play}',
];

// champion_key from src/league/opgg.rs: Kai'Sa -> KAISA, Nunu & Willump -> NUNU_WILLUMP.
const key = (name: string) => name.replace(/['. ’]/g, '').split(/[^a-zA-Z0-9]+/).filter((p) => p).join('_').toUpperCase();

interface OpGgResponse {
  code: number;
  headers: import('node:http').IncomingHttpHeaders;
  v: {
    error?: { message: string };
    result?: { content: { text: string }[]; isError?: boolean };
  } | null;
}

function call(tool: string, args: Record<string, unknown>): Promise<OpGgResponse> {
  args.client_app = 'locket/record-opgg';
  const body = JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: tool, arguments: args } });
  return new Promise((ok, no) => {
    const q = https.request(
      URL,
      {
        method: 'POST',
        timeout: 15000,
        headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream', 'content-length': Buffer.byteLength(body) },
      },
      (r) => {
        let b = '';
        r.setEncoding('utf8');
        r.on('data', (d) => (b += d)).on('end', () => {
          let v: OpGgResponse['v'] = null;
          try {
            v = JSON.parse(b);
          } catch {}
          ok({ code: r.statusCode ?? 0, headers: r.headers, v });
        });
      },
    );
    q.on('timeout', () => q.destroy());
    q.on('error', no);
    q.end(body);
  });
}

// What OpGg::analysis asks, with the same argument names.
function analysis(champion: string, mode: string, position: string, tier: string | null, fields: string[]) {
  const args: Record<string, unknown> = { game_mode: mode, champion: key(champion), position, desired_output_fields: fields };
  if (mode === 'ranked') args.tier = tier;
  return call('lol_get_champion_analysis', args);
}

// One fixture: the raw text OP.GG sent, with enough said about the ask to re-record it.
function fixture(file: string, about: string, ask: Record<string, unknown>, res: OpGgResponse) {
  const text = res.v?.result?.content?.[0]?.text;
  const data = {
    about,
    ask,
    code: res.code,
    is_error: !!res.v?.result?.isError,
    error: res.v?.error ? res.v.error.message : null,
    text: text || null,
  };
  fs.writeFileSync(out + '/' + file, JSON.stringify(data, null, 2) + '\n');
  console.log(file, res.code, data.is_error ? 'isError' : '', data.error || '', text ? text.length + ' chars' : 'NO TEXT');
}

(async () => {
  fs.mkdirSync(out, { recursive: true });

  // A standard ranked build: a top laner everyone knows.
  fixture(
    'aatrox-top-ranked.json',
    'Aatrox top, ranked ' + TIER + ', the standard build Locket shows in champ select',
    { champion: 'Aatrox', mode: 'ranked', position: 'top', tier: TIER },
    await analysis('Aatrox', 'ranked', 'top', TIER, FIELDS),
  );

  // An ARAM build: no ranks, and overall games/wins of the champion in this mode.
  const aramFields = [...FIELDS, 'data.summary.average_stats.{play,win_rate}'];
  fixture(
    'ahri-aram.json',
    'Ahri ARAM: no tier, and data.summary.average_stats for the overall games and win rate',
    { champion: 'Ahri', mode: 'aram', position: 'mid' },
    await analysis('Ahri', 'aram', 'mid', null, aramFields),
  );

  // A champion with a name that needs champion_key: apostrophes and spaces.
  fixture(
    'kaisa-mid-ranked.json',
    "Kai'Sa mid, ranked: champion_key turns Kai'Sa into KAISA",
    { champion: "Kai'Sa", mode: 'ranked', position: 'mid', tier: TIER },
    await analysis("Kai'Sa", 'ranked', 'mid', TIER, FIELDS),
  );

  // Error case: what OP.GG sends when it cannot answer.
  fixture(
    'error-unknown-champion.json',
    'A champion OP.GG does not know: a JSON-RPC error, not a build',
    { champion: 'NotAChampion', mode: 'ranked', position: 'top', tier: TIER },
    await analysis('NotAChampion', 'ranked', 'top', TIER, FIELDS),
  );

  console.log('done. Fixtures in tests/opgg/; run ./x.cmd test to check them.');
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
