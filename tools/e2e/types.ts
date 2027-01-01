// Shared types for the e2e and use tooling. Everything the tape recorder, the fake client,
// the HUD calibrator and the UI checker pass between them is named here.

// ---------------------------------------------------------------------------
// Tape lines: what record-game.ts writes and fake.ts replays.
// ---------------------------------------------------------------------------

export interface MetaLine {
  v: 1;
  kind: 'meta';
  mode: string;
}

export interface RestLine {
  t: number;
  kind: 'rest';
  path: string;
  status: number;
  data?: unknown;
}

export interface WsLine {
  t: number;
  kind: 'ws';
  uri: string;
  eventType: string;
  data: unknown;
}

export interface LiveLine {
  t: number;
  kind: 'live';
  path: string;
  status: number;
  data?: unknown;
}

export type TapeLine = MetaLine | RestLine | WsLine | LiveLine;

// A tape entry as fake.ts keeps it in memory: any line but meta, with t resolved.
export type TapeEntry = (RestLine | WsLine | LiveLine) & { t: number };

export interface TapeStatus {
  file: string | null;
  mode: string | null;
  speed: number;
  playing: boolean;
  index: number;
  total: number;
  elapsedMs: number;
  done: boolean;
}

export interface Tape {
  file: string | null;
  mode: string | null;
  entries: TapeEntry[];
  speed: number;
  playing: boolean;
  index: number;
  startWall: number;
  startT: number;
  pos: number;
  timer: ReturnType<typeof setTimeout> | null;
}

// ---------------------------------------------------------------------------
// League client / LCU
// ---------------------------------------------------------------------------

export interface Lockfile {
  pid: number;
  port: number;
  password: string;
  protocol: string;
  auth: string;
}

export interface LcuTarget {
  host: string;
  port: number;
  auth: string | null;
}

export interface HttpAnswer {
  code: number;
  v: unknown;
}

// ---------------------------------------------------------------------------
// Fake client state (fake.ts)
// ---------------------------------------------------------------------------

export interface RunePage {
  id: number;
  name: string;
  isDeletable: boolean;
  isValid?: boolean;
  current?: boolean;
  selectedPerkIds: number[];
  [key: string]: unknown;
}

export interface ItemSet {
  title: string;
  uid?: string;
  [key: string]: unknown;
}

export interface ItemSets {
  accountId: number;
  timestamp: number;
  itemSets: ItemSet[];
}

export interface PlayerSlot {
  championId: number;
  skinId: number;
  positionPreference: string;
  perks: string;
  spell1: number;
  spell2: number;
}

export interface Lobby {
  gameConfig: { queueId: number; gameMode: string };
  localMember: { playerSlots: PlayerSlot[] };
}

export interface ChampSelectPlayer {
  cellId: number;
  championId: number;
  summonerName?: string;
  assignedPosition?: string;
  spell1Id?: number;
  spell2Id?: number;
  selectedSkinId?: number;
  championPickIntent?: number;
}

export interface ChampSelectAction {
  id?: number;
  actorCellId: number;
  type: string;
  completed: boolean;
  isInProgress?: boolean;
  championId: number;
}

export interface ChampSelectSession {
  localPlayerCellId: number;
  timer: { phase: string };
  bans: { myTeamBans: number[]; theirTeamBans: number[] };
  theirTeam: ChampSelectPlayer[];
  myTeam: ChampSelectPlayer[];
  actions: ChampSelectAction[][];
}

export interface FakeState {
  phase: string;
  champ: number;
  pages: RunePage[];
  sets: ItemSets;
  spells: number[];
  two: PlayerSlot[] | null;
  acts: [string, number, boolean][];
  clients: number;
  log: string[];
  tape: TapeStatus | null;
}

// ---------------------------------------------------------------------------
// LiveClientData (the in-game API on port 2999)
// ---------------------------------------------------------------------------

export interface LivePlayer {
  puuid?: string;
  riotId?: string;
  riotIdGameName?: string;
  riotIdTagLine?: string;
  summonerName?: string;
  rawChampionName?: string;
  team?: string;
  position?: string;
  isDead?: boolean;
  items?: { itemID: number; count: number; slot: number }[];
  scores?: { creepScore?: number; [key: string]: unknown };
  currentGold?: number;
  level?: number;
  abilities?: Record<string, { abilityLevel: number }>;
  [key: string]: unknown;
}

export interface LiveEvent {
  EventName: string;
  EventTime: number;
  KillerName?: string;
  VictimName?: string;
  Assisters?: string[];
  [key: string]: unknown;
}

export interface LiveAllGameData {
  activePlayer: LivePlayer;
  allPlayers: LivePlayer[];
  events: { Events: LiveEvent[] };
  gameData: { gameTime: number; gameMode: string; mapNumber: number; gameId?: number };
}

// ---------------------------------------------------------------------------
// HUD calibration (calibrate-hud.ts)
// ---------------------------------------------------------------------------

export interface GameConfig {
  width: number | undefined;
  height: number | undefined;
  windowMode: string | undefined;
  globalScale: number;
  mirroredScoreboard: boolean;
}

export interface HudProfile {
  id: string;
  dir: string;
  width: number;
  height: number;
  globalScale: number;
  mirrored: boolean;
  scenes: Record<string, string>;
  meta: HudMeta | null;
}

export interface HudMeta {
  width: number;
  height: number;
  globalScale: number;
  windowMode?: string;
  mirroredScoreboard: boolean;
  source?: string;
  updatedAt?: string;
}

export interface PngSize {
  width: number;
  height: number;
}

// ---------------------------------------------------------------------------
// Stage window (stage.ps1 shot answer)
// ---------------------------------------------------------------------------

export interface StageWindow {
  what: string;
  x: number;
  y: number;
  w: number;
  h: number;
  lit: number;
}

// ---------------------------------------------------------------------------
// OP.GG chaos (opgg.ts)
// ---------------------------------------------------------------------------

export interface ChaosConfig {
  delay: number;
  fail: number;
}

/** The builds Locket has from before: none, of a minute ago, or three days old. */
export type SavedMode = 'none' | 'fresh' | 'old';

export type ChaosStep =
  | { lcu: string; waitMs?: number }
  | { opgg: string }
  | { see: string; within?: number }
  | { gone: string; within?: number }
  | { loadingCards: true; within?: number }
  | { league: (s: FakeState) => boolean; why: string; within?: number }
  | { look: string; sizes?: string[] };

export interface ChaosScenario {
  name: string;
  /** When a player would be in it, and what they'd care about then. */
  moment: string;
  saved: SavedMode;
  steps: ChaosStep[];
}

export interface ChaosStepFailure {
  scenario: string;
  step: number;
  what: string;
  found: string;
  picture: string | null;
}

export interface ChaosScenarioResult {
  name: string;
  secs: number;
  failure: ChaosStepFailure | null;
}

// ---------------------------------------------------------------------------
// UI tree audit (tools/use/check.ts)
// ---------------------------------------------------------------------------

export interface TreeElement {
  path: string;
  key?: string;
  testId?: string;
  role?: string;
  label?: string;
  text?: string;
  textCut?: boolean;
  focusable?: boolean;
  inert?: boolean;
  exiting?: boolean;
  clips?: boolean;
  opacity?: number;
  layerOpacity?: number;
  rect?: number[];
  fill?: string;
  itemSelected?: boolean;
  focused?: boolean;
}

export interface TreePayload {
  viewport?: number[];
  scale?: number;
  elements?: TreeElement[];
  warnings?: string[];
  tooltip?: { text?: string; rect?: number[] };
  animating?: boolean;
  pointer?: { cursor?: string };
}

export interface A11yIssue {
  rule: string;
  key?: string;
  role?: string;
  detail?: string;
}

export interface A11yAudit {
  issues?: A11yIssue[];
}

export interface AuditFinding {
  kind: string;
  key?: string;
  detail: string;
}

export interface AuditResult {
  errors: AuditFinding[];
  warnings: AuditFinding[];
  stats: {
    elements: number;
    interactive: number;
    words: number;
    clipped: number;
    offscreen: number;
    placeholders: number;
    a11y: number;
  };
}

export interface MotionFinding {
  kind: string;
  path: string;
  frame: number;
  detail: string;
  raw: string;
}

export interface MotionAllowEntry {
  kind?: string;
  pathIncludes?: string;
  scene?: string;
  reason?: string;
}

export interface DiffSummary {
  changed: boolean;
  added?: number;
  updated?: number;
  removed?: number;
  full?: boolean;
  revision?: number;
  text: string;
}
