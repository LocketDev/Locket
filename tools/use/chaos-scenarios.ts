// The bad moments chaos-sweep.ts plays: each is one a player really gets into, and says what they'd care about then.
import type { ChaosScenario, ChaosStep, FakeState, RunePage } from '../e2e/types.ts';

const AATROX = 'Locket: Aatrox Top';
const ours = (s: FakeState): RunePage[] => s.pages.filter((p) => p.name.startsWith('Locket'));
const theirs = (s: FakeState) => s.pages.some((p) => p.id === 1 && p.name === 'My own page');
const items = (s: FakeState, title: string) => s.sets.itemSets.some((x) => x.title === title);
/** The player's own page is still there, and this one is whole, selected and Locket's only one. */
const only = (s: FakeState, name: string) => {
  const [p, ...more] = ours(s);
  return theirs(s) && !more.length && p?.name === name && p.selectedPerkIds.length === 9 && !!p.current;
};

const top = (champion: number): ChaosStep[] => [{ lcu: 'select?pos=top' }, { lcu: `hover?c=${champion}` }];
const aatrox: ChaosStep[] = [...top(266), { lcu: 'lock' }];
const importedAatrox: ChaosStep = { league: (s) => only(s, AATROX) && items(s, AATROX), why: 'Aatrox runes and items are in League' };

// Long enough for asking again: after 4 seconds, 8 and then every 16.
const AGAIN = 25000;

export const CHAOS_SCENARIOS: ChaosScenario[] = [
  {
    name: 'opgg-down-new-pick',
    moment: 'You lock a champion you never played while the builds are down: you want your runes the moment they are back.',
    saved: 'none',
    steps: [
      { opgg: 'fail=503' },
      ...aatrox,
      { see: 'The build server is busy' },
      { look: 'busy' },
      { opgg: 'off' },
      { gone: 'The build server is busy', within: AGAIN },
      { see: 'Eclipse' },
      { see: 'Imported' },
      importedAatrox,
      { look: 'recovered' },
    ],
  },
  {
    name: 'opgg-down-saved',
    moment: 'The builds are down, but you played this champion three days ago: last time will do, and you want to know it is that.',
    saved: 'old',
    steps: [{ opgg: 'fail=503' }, ...aatrox, { see: '3 days old' }, { see: 'Eclipse' }, { see: 'Imported' }, { gone: 'The build server' }, importedAatrox, { look: 'saved' }],
  },
  {
    name: 'opgg-slow',
    moment: 'A slow line while the pick timer runs: you want to see that it is working on it, then that it did not work, then the build.',
    saved: 'none',
    steps: [
      { opgg: 'delay=8000' },
      ...aatrox,
      { see: 'Aatrox' },
      { loadingCards: true },
      { see: "Couldn't reach the build server", within: 12000 },
      { look: 'timeout' },
      { opgg: 'off' },
      { gone: "Couldn't reach the build server", within: AGAIN },
      { see: 'Eclipse' },
      { see: 'Imported' },
      importedAatrox,
      { look: 'recovered' },
    ],
  },
  {
    name: 'last-second-pick',
    moment: 'You pick in the last second and the build comes when the game is loading: too late for the runes, in time for what to buy.',
    saved: 'none',
    steps: [
      { opgg: 'delay=2000' },
      { lcu: 'select?pos=top', waitMs: 50 },
      { lcu: 'hover?c=266', waitMs: 50 },
      { lcu: 'lock', waitMs: 50 },
      { lcu: 'game', waitMs: 50 },
      { see: 'Eclipse', within: 10000 },
      { gone: 'Imported' },
      { league: (s) => !ours(s).length && theirs(s), why: 'the runes you went in with are left alone' },
      { look: 'in-game' },
    ],
  },
  {
    name: 'swap-before-lock',
    moment: 'You swap lanes with a teammate while hovering: the build has to be the new lane, and nothing goes in yet.',
    saved: 'none',
    steps: [
      ...top(145),
      { see: 'Muramana' },
      { lcu: 'swap?pos=bottom' },
      { see: 'Kraken Slayer' },
      { gone: 'Muramana' },
      { see: 'Bot' },
      { league: (s) => !ours(s).length, why: 'nothing is imported before you lock in' },
      { look: 'swapped' },
    ],
  },
  {
    name: 'swap-after-lock',
    moment: 'You swap lanes after locking in: the runes of the old lane must not go into the game.',
    saved: 'none',
    steps: [
      ...top(145),
      { lcu: 'lock' },
      { see: 'Muramana' },
      { league: (s) => only(s, "Locket: Kai'Sa Top"), why: "Kai'Sa's top runes are in League" },
      { lcu: 'swap?pos=bottom' },
      { see: 'Kraken Slayer' },
      { gone: 'Muramana' },
      { see: 'Bot' },
      { league: (s) => only(s, "Locket: Kai'Sa Bot") && items(s, "Locket: Kai'Sa Bot"), why: "only Kai'Sa's bot runes are in League, and her bot items" },
      { see: 'Imported' },
      { look: 'swapped' },
    ],
  },
  {
    name: 'runes-refused',
    moment: 'League will not take rune pages for a while: you want to hear it while you can still set them yourself, and get them if it recovers.',
    saved: 'none',
    steps: [
      { lcu: 'norunes' },
      ...aatrox,
      { see: "Couldn't import runes" },
      { league: (s) => items(s, AATROX) && !ours(s).length && theirs(s), why: 'the items are in, and no runes' },
      { look: 'refused' },
      { lcu: 'runes' },
      { gone: "Couldn't import runes", within: AGAIN },
      { see: 'Imported' },
      importedAatrox,
    ],
  },
  {
    name: 'pages-full',
    moment: 'All your rune pages are your own: none may be lost, and once you delete one the runes go in by themselves.',
    saved: 'none',
    steps: [
      { lcu: 'full' },
      ...aatrox,
      { see: 'all your rune pages are in use' },
      { league: (s) => s.pages.length === 1 && theirs(s) && items(s, AATROX), why: 'your own page is all there is, and the items are in' },
      { look: 'full' },
      { lcu: 'room' },
      { gone: 'all your rune pages are in use', within: AGAIN },
      { see: 'Imported' },
      importedAatrox,
    ],
  },
  {
    name: 'league-hangs-up',
    moment: 'The League client drops the connection in the middle of champ select: your next pick still has to get through.',
    saved: 'none',
    steps: [
      ...top(266),
      { see: 'Eclipse' },
      { lcu: 'cut' },
      { league: (s) => s.clients === 1, why: 'Locket is connected again' },
      { see: 'Aatrox' },
      { gone: 'League is closed' },
      { lcu: 'hover?c=145' },
      { see: "Kai'Sa" },
      { see: 'Muramana' },
      { look: 'after' },
    ],
  },
  {
    name: 'league-restarts',
    moment: 'League crashes in champ select and you start it again: you want to be back at your pick without touching Locket.',
    saved: 'none',
    steps: [
      ...top(266),
      { see: 'Eclipse' },
      { lcu: 'close' },
      { see: 'League is closed' },
      { look: 'closed' },
      { lcu: 'launch' },
      { gone: 'League is closed', within: 12000 },
      { see: 'Aatrox' },
      { see: 'Eclipse' },
      { look: 'back' },
    ],
  },
];
