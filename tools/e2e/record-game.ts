// Record a real League session as a scrubbed .jsonl tape the e2e replayer can play back.
//   node tools/e2e/record-game.ts [--out file.jsonl] [--league-dir dir] [--game-url url]
//        [--poll-ms ms] [--live-ms ms] [--duration sec]
// It only ever reads: GETs on the LCU and on LiveClientData, plus a read-only LCU WebSocket
// subscription. No POST/PUT/PATCH/DELETE, and nothing is written inside League's folder.
// Every player name and id becomes a stable pseudonym (Player0, p-0, 1000, 2000, 0000) before
// a byte reaches the disk; gameplay data is kept verbatim. A tape has not yet been verified
// against a real game — treat it as sensitive until one has been checked.
// Scope: Practice Tool, Custom games, and real matches.
import fs from 'node:fs';
import path from 'node:path';
import https from 'node:https';
import tls from 'node:tls';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { leagueDir, readLockfile, httpsJson, liveTarget } from './league.ts';
import type { HttpAnswer, LcuTarget, Lockfile, TapeLine } from './types.ts';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const CURRENT_SUMMONER = '/lol-summoner/v1/current-summoner';
const PLAYER_SLOTS = '/lol-lobby/v1/lobby/members/localMember/player-slots';
const GAMEFLOW_PHASE = '/lol-gameflow/v1/gameflow-phase';
const LIVE_PATH = '/liveclientdata/allgamedata';

// Read-only LCU endpoints, polled every --poll-ms. player-slots only answers in Lobby/Swiftplay.
export const REST_ENDPOINTS = [
  GAMEFLOW_PHASE,
  '/lol-gameflow/v1/session',
  '/lol-champ-select/v1/session',
  '/lol-champ-select/v1/pickable-champion-ids',
  '/lol-lobby/v2/lobby',
  PLAYER_SLOTS,
  '/lol-perks/v1/pages',
  '/lol-perks/v1/inventory',
  '/lol-end-of-game/v1/eog-stats-block',
  CURRENT_SUMMONER,
];

// LCU WebSocket topics worth taping, subscribed with [5, topic]; the socket is never written to otherwise.
export const WS_TOPICS = [
  'OnJsonApiEvent_lol-champ-select_v1_session',
  'OnJsonApiEvent_lol-gameflow_v1_gameflow-phase',
  'OnJsonApiEvent_lol-gameflow_v1_session',
  'OnJsonApiEvent_lol-lobby_v2_lobby',
  'OnJsonApiEvent_lol-perks_v1_pages',
  'OnJsonApiEvent_lol-perks_v1_currentpage',
  'OnJsonApiEvent_lol-end-of-game_v1_eog-stats-block',
];

// RFC 6455 framing. parseWsFrames returns every complete frame in `buf` plus the incomplete
// tail (`rest`) to prepend to the next chunk; a fragmented message comes out as several frames
// (fin flag, opcode 0 continuations) for the caller to reassemble.
export interface WsFrame {
  fin: boolean;
  opcode: number;
  payload: Buffer;
}

export function parseWsFrames(buf: Buffer): { frames: WsFrame[]; rest: Buffer } {
  const frames: WsFrame[] = [];
  let off = 0;
  while (off + 2 <= buf.length) {
    const fin = !!(buf[off]! & 0x80);
    const opcode = buf[off]! & 0x0f;
    const masked = !!(buf[off + 1]! & 0x80);
    let len = buf[off + 1]! & 0x7f;
    let head = 2;
    if (len === 126) {
      if (off + 4 > buf.length) break;
      len = buf.readUInt16BE(off + 2);
      head = 4;
    } else if (len === 127) {
      if (off + 10 > buf.length) break;
      len = Number(buf.readBigUInt64BE(off + 2));
      head = 10;
    }
    let mask: Buffer | null = null;
    if (masked) {
      if (off + head + 4 > buf.length) break;
      mask = buf.subarray(off + head, off + head + 4);
      head += 4;
    }
    if (off + head + len > buf.length) break;
    let payload = buf.subarray(off + head, off + head + len);
    if (mask) {
      const un = Buffer.allocUnsafe(len);
      for (let i = 0; i < len; i++) un[i] = payload[i]! ^ mask[i & 3]!;
      payload = un;
    }
    frames.push({ fin, opcode, payload });
    off += head + len;
  }
  return { frames, rest: buf.subarray(off) };
}

// Clients must mask their frames. `maskKey` is injectable so tests stay deterministic.
export function buildWsClientFrame(opcode: number, payload: Buffer | string, maskKey?: Buffer): Buffer {
  const data = Buffer.isBuffer(payload) ? payload : Buffer.from(String(payload), 'utf8');
  const mask = maskKey || crypto.randomBytes(4);
  let head: Buffer;
  if (data.length < 126) head = Buffer.from([0x80 | opcode, 0x80 | data.length]);
  else if (data.length < 65536) {
    head = Buffer.alloc(4);
    head[0] = 0x80 | opcode;
    head[1] = 0xfe;
    head.writeUInt16BE(data.length, 2);
  } else {
    head = Buffer.alloc(10);
    head[0] = 0x80 | opcode;
    head[1] = 0xff;
    head.writeBigUInt64BE(BigInt(data.length), 2);
  }
  const masked = Buffer.allocUnsafe(data.length);
  for (let i = 0; i < data.length; i++) masked[i] = data[i]! ^ mask[i & 3]!;
  return Buffer.concat([head, mask, masked]);
}

const SECRET_KEY = /(auth|authorization|password|passwd|secret|token|cookie|lockfile|jwt|apikey|api_key)/i;
const SECRET_VALUE = [/\bBasic [A-Za-z0-9+/=]{6,}\b/g, /\bBearer [A-Za-z0-9._~+/=-]{8,}\b/g, /\bLeagueClient:\d+:\d+:[^:\s]+:https?\b/g];
// Riot's own entities in events (turrets, minions, barracks...) are not players and keep their names.
const ENTITY = /^(?:Turret|Minion|SRU|HA|Barracks|Nexus)_|^Executed$/;
// Identifier fields. Strong ones are unique per player and link payloads together; weak ones
// (gameName, tagLine, pid, cid) are not unique alone and only link through the object they sit on.
const STRONG = new Set(['puuid', 'obfuscatedPuuid', 'summonerName', 'displayName', 'internalName', 'summonerInternalName', 'riotId', 'summonerId', 'obfuscatedSummonerId', 'accountId']);
const WEAK: Record<string, string> = { gameName: 'gameName', riotIdGameName: 'gameName', tagLine: 'tagLine', riotIdTagLine: 'tagLine', pid: 'pid', cid: 'cid' };
const PLAYER_CONTAINERS = ['activePlayer', 'localPlayer', 'allPlayers', 'myTeam', 'theirTeam', 'teamOne', 'teamTwo', 'players', 'members', 'localMember', 'gameData'];

function isEmptyId(v: unknown): boolean {
  return v === '' || v === 0 || v === '0';
}

// The pseudonym for one field of player `idx`: PlayerN names, p-N puuids, 1000+N summonerIds,
// 2000+N accountIds, 000N tagLines, PlayerN#000N riotIds. Numbers keep the original's type.
function fakeFor(field: string, idx: number, orig: unknown): unknown {
  if (isEmptyId(orig)) return orig;
  const tag = String(idx).padStart(4, '0');
  if (field === 'riotId' || (field === 'summonerName' && typeof orig === 'string' && orig.includes('#'))) return `Player${idx}#${tag}`;
  if (field === 'puuid' || field === 'obfuscatedPuuid') return `p-${idx}`;
  if (field === 'summonerId' || field === 'obfuscatedSummonerId') return typeof orig === 'string' ? String(1000 + idx) : 1000 + idx;
  if (field === 'accountId') return typeof orig === 'string' ? String(2000 + idx) : 2000 + idx;
  if (field === 'pid' || field === 'cid') return typeof orig === 'string' ? String(idx) : idx;
  if (field === 'tagLine' || field === 'riotIdTagLine') return tag;
  return `Player${idx}`;
}

function scrubSecretsInString(s: string): string {
  let out = s;
  for (const re of SECRET_VALUE) out = out.replace(re, '[REDACTED]');
  return out;
}

type JsonObject = Record<string, unknown>;

export class Scrubber {
  private next = 0; // next player index
  private byKey = new Map<string, number>(); // identifier key -> player index
  private pathMap = new Map<string, string>(); // real identifier -> pseudonym, for whole URL path segments
  private valueMap = new Map<string, string>(); // real string value -> pseudonym, for the finalPass safety net
  private orphanNames = new Set<string>(); // gameNames first seen only in events (before player objects)

  private key(field: string, v: unknown): string {
    return STRONG.has(field) ? (typeof v === 'number' ? 'n:' : 's:') + String(v) : 'k:' + WEAK[field] + ':' + String(v);
  }

  // The player index for one object carrying identifiers, registering all of them so the same
  // player keeps the same index in every later payload. -1 when the object names nobody.
  identify(obj: JsonObject): number {
    const seen: [string, unknown][] = [];
    for (const [k, v] of Object.entries(obj)) {
      if (v === null || typeof v === 'object' || isEmptyId(v)) continue;
      if (STRONG.has(k) || WEAK[k]) seen.push([k, v]);
    }
    if (!seen.length) return -1;
    const lookup = (want: (k: string) => boolean): number => {
      for (const [k, v] of seen) {
        if (!want(k)) continue;
        const key = this.key(k, v);
        if (this.byKey.has(key)) return this.byKey.get(key)!;
      }
      return -1;
    };
    const text = (v: unknown): string | null => (typeof v === 'string' && v ? v : null);
    const g = text(obj.gameName) || text(obj.riotIdGameName);
    const t = text(obj.tagLine) || text(obj.riotIdTagLine);
    const splitHash = (s: unknown): string | null => {
      const at = typeof s === 'string' ? s.lastIndexOf('#') : -1;
      return at > 0 ? (s as string).slice(0, at) : null;
    };
    const bareName = g || splitHash(obj.riotId) || splitHash(obj.summonerName);
    let idx = lookup((k) => STRONG.has(k));
    // A gameName + tagLine pair is the same player as the riotId "gameName#tagLine".
    if (idx < 0 && g && t) {
      const key = 's:' + g + '#' + t;
      if (this.byKey.has(key)) idx = this.byKey.get(key)!;
    }
    // Link to a player first encountered only by bare KillerName/VictimName in an event.
    if (idx < 0 && bareName && this.orphanNames.has(bareName)) {
      const k = 'k:gameName:' + bareName;
      if (this.byKey.has(k)) {
        idx = this.byKey.get(k)!;
        this.orphanNames.delete(bareName);
      }
    }
    // Weak fields only identify an object that carries no strong field of its own: a shared
    // tagLine must never merge two players, so it is registered but never looked up.
    if (idx < 0 && !seen.some(([k]) => STRONG.has(k))) idx = lookup((k) => !!WEAK[k] && WEAK[k] !== 'tagLine');
    if (idx < 0) idx = this.next++;
    for (const [k, v] of seen) {
      const key = this.key(k, v);
      if (!this.byKey.has(key)) this.byKey.set(key, idx);
      const fake = fakeFor(k, idx, v);
      if (STRONG.has(k) && !this.pathMap.has(String(v))) this.pathMap.set(String(v), String(fake));
      if (!this.valueMap.has(String(v))) this.valueMap.set(String(v), String(fake));
    }
    if (g && t) {
      const key = 's:' + g + '#' + t;
      if (!this.byKey.has(key)) this.byKey.set(key, idx);
      const composite = g + '#' + t;
      if (!this.valueMap.has(composite)) this.valueMap.set(composite, `Player${idx}#${String(idx).padStart(4, '0')}`);
    }
    if (bareName) {
      const key = 'k:gameName:' + bareName;
      if (!this.byKey.has(key)) this.byKey.set(key, idx);
      if (!this.valueMap.has(bareName)) this.valueMap.set(bareName, 'Player' + idx);
    }
    return idx;
  }

  // Pre-register player objects in a payload so events appearing earlier in key order link to them.
  preRegister(v: unknown): void {
    if (!v || typeof v !== 'object') return;
    if (Array.isArray(v)) {
      for (const x of v) this.preRegister(x);
      return;
    }
    const obj = v as JsonObject;
    this.identify(obj);
    for (const k of PLAYER_CONTAINERS) if (obj[k]) this.preRegister(obj[k]);
    if (Array.isArray(obj.teams)) for (const team of obj.teams) this.preRegister(team);
  }

  // A name inside an event (KillerName, VictimName, Assisters, Acer, Recipient): the player's
  // pseudonym, or the entity itself when Riot named a turret or a minion, not a player.
  eventName(v: unknown): unknown {
    if (typeof v !== 'string') return this.scrub(v);
    if (!v || ENTITY.test(v)) return v;
    const at = v.lastIndexOf('#');
    let idx = this.byKey.get('s:' + v);
    if (idx === undefined) idx = this.byKey.get('k:gameName:' + (at > 0 ? v.slice(0, at) : v));
    if (idx === undefined) {
      idx = this.next++;
      this.byKey.set('s:' + v, idx);
      const bare = at > 0 ? v.slice(0, at) : v;
      if (!this.byKey.has('k:gameName:' + bare)) {
        this.byKey.set('k:gameName:' + bare, idx);
        this.orphanNames.add(bare);
      }
      if (!this.pathMap.has(v)) this.pathMap.set(v, 'Player' + idx);
    }
    const pseudo = at > 0 ? `Player${idx}#${String(idx).padStart(4, '0')}` : 'Player' + idx;
    if (!this.valueMap.has(v)) this.valueMap.set(v, pseudo);
    const bare = at > 0 ? v.slice(0, at) : v;
    if (!this.valueMap.has(bare)) this.valueMap.set(bare, 'Player' + idx);
    return pseudo;
  }

  scrub(v: unknown, preRegistered = false): unknown {
    if (typeof v === 'string') {
      // Swiftplay slots carry their perks as JSON inside a JSON string; scrub inside it too.
      if ((v[0] === '{' || v[0] === '[') && v.length > 1) {
        try {
          return JSON.stringify(this.scrub(JSON.parse(v), true));
        } catch {}
      }
      return scrubSecretsInString(v);
    }
    if (v === null || typeof v !== 'object') return v;
    if (!preRegistered) this.preRegister(v);
    if (Array.isArray(v)) return v.map((x) => this.scrub(x, true));
    const obj = v as JsonObject;
    const idx = this.identify(obj);
    const out: JsonObject = {};
    for (const [k, val] of Object.entries(obj)) {
      if (SECRET_KEY.test(k)) out[k] = '[REDACTED]';
      else if (idx >= 0 && val !== null && typeof val !== 'object' && (STRONG.has(k) || WEAK[k])) out[k] = fakeFor(k, idx, val);
      else if (k === 'KillerName' || k === 'VictimName' || k === 'Acer' || k === 'Recipient') out[k] = this.eventName(val);
      else if (k === 'Assisters') out[k] = Array.isArray(val) ? val.map((x) => this.eventName(x)) : this.scrub(val, true);
      else out[k] = this.scrub(val, true);
    }
    return out;
  }

  // URL paths can carry a real puuid or summoner id as a segment; whole segments only, so a
  // short name can never eat a longer word.
  scrubPath(p: unknown): unknown {
    if (typeof p !== 'string' || !this.pathMap.size) return p;
    return p
      .split('/')
      .map((seg) => {
        const q = seg.indexOf('?');
        const base = q < 0 ? seg : seg.slice(0, q);
        const fake = this.pathMap.get(base);
        return fake === undefined ? seg : fake + (q < 0 ? '' : seg.slice(q));
      })
      .join('/');
  }

  // Safety net: after field-aware scrubbing, walk the result and replace any string value that
  // exactly equals a known real name or id with its pseudonym, in any field nobody listed.
  // Exact matches only — a short name can never eat a longer word.
  finalPass(v: unknown): unknown {
    if (typeof v === 'string') {
      const fake = this.valueMap.get(v);
      return fake !== undefined ? fake : scrubSecretsInString(v);
    }
    if (v === null || typeof v !== 'object') return v;
    if (Array.isArray(v)) return v.map((x) => this.finalPass(x));
    const out: JsonObject = {};
    for (const [k, val] of Object.entries(v as JsonObject)) out[k] = this.finalPass(val);
    return out;
  }
}

// One-off scrubbing with a fresh Scrubber; pass a shared one to link players across calls.
export const scrub = (v: unknown, s = new Scrubber()): unknown => s.scrub(v);

export interface RecorderOptions {
  clock?: () => number;
  scrubber?: Scrubber;
  out?: string | null;
  stream?: { write(s: string): unknown; end?(cb: () => void): unknown };
  mode?: string;
}

export class Recorder {
  private clock: () => number;
  private scrubber: Scrubber;
  private out: string | null;
  private stream: { write(s: string): unknown; end?(cb: () => void): unknown };
  private ownsStream: boolean;
  private start: number;
  private count = 0;
  private last = new Map<string, string>(); // endpoint key -> signature of the last line recorded for it

  constructor(opts: RecorderOptions = {}) {
    this.clock = opts.clock || (() => Date.now());
    this.scrubber = opts.scrubber || new Scrubber();
    this.out = opts.out ?? null;
    this.stream = opts.stream || fs.createWriteStream(opts.out!, { encoding: 'utf8' });
    this.ownsStream = !opts.stream;
    this.start = this.clock();
    this.write({ v: 1, kind: 'meta', mode: opts.mode || 'lcu+live' });
  }

  private t(): number {
    return Math.max(0, Math.round(this.clock() - this.start));
  }

  private write(line: TapeLine | Record<string, unknown>): void {
    this.stream.write(JSON.stringify(this.scrubber.finalPass(line)) + '\n');
    this.count++;
  }

  // One poll, recorded only when it differs from the last line for this endpoint key: an
  // unchanged answer (including an unchanged 404) is written once, status changes always are.
  poll(key: string, line: Record<string, unknown>): boolean {
    const sig = JSON.stringify(line);
    if (this.last.get(key) === sig) return false;
    this.last.set(key, sig);
    this.write({ t: this.t(), ...line });
    return true;
  }

  rest(p: string, status: number, data?: unknown): boolean {
    const code = status >= 100 && status <= 599 ? status : 404;
    const line: Record<string, unknown> = { kind: 'rest', path: this.scrubber.scrubPath(p), status: code };
    if (code === 200 && data !== undefined) line.data = this.scrubber.scrub(data);
    return this.poll('rest:' + p, line);
  }

  live(p: string, status: number, data?: unknown): boolean {
    const code = status >= 100 && status <= 599 ? status : 404;
    const line: Record<string, unknown> = { kind: 'live', path: this.scrubber.scrubPath(p), status: code };
    if (code === 200 && data !== undefined) line.data = this.scrubber.scrub(data);
    return this.poll('live:' + p, line);
  }

  // WebSocket events are never deduplicated: the bursts are the point of the tape.
  ws(uri: string, eventType: string | undefined, data: unknown): void {
    this.write({
      t: this.t(),
      kind: 'ws',
      uri: this.scrubber.scrubPath(uri) as string,
      eventType: eventType || 'Update',
      data: this.scrubber.scrub(data === undefined ? null : data),
    });
  }

  close(): Promise<{ events: number; path: string | null }> {
    const summary = { events: this.count, path: this.out };
    return this.ownsStream
      ? new Promise((ok) => this.stream.end!(() => ok(summary)))
      : Promise.resolve(summary);
  }
}

const sleep = (ms: number, stop: () => boolean) =>
  new Promise<void>((ok) => {
    const end = Date.now() + ms;
    const tick = () => (stop() || Date.now() >= end ? ok() : setTimeout(tick, Math.min(100, Math.max(1, end - Date.now()))));
    tick();
  });

const controller = () => {
  let stopped = false;
  return { stop: () => stopped, halt: () => (stopped = true) };
};

interface WsState {
  phase: string | null;
}

// One LCU WebSocket session: TLS, the RFC 6455 upgrade, [5, topic] subscribes, then events until
// the socket closes. Resolves on close or failure; the caller reconnects with backoff.
function wsSession(rec: Recorder, lock: Lockfile, state: WsState, stop: () => boolean): Promise<void> {
  return new Promise((ok) => {
    const sock = tls.connect({ host: '127.0.0.1', port: lock.port, rejectUnauthorized: false });
    let buf: Buffer = Buffer.alloc(0);
    let up = false;
    let timer: ReturnType<typeof setInterval> | null = null;
    const frags: Buffer[] = [];
    const done = () => {
      if (timer) clearInterval(timer);
      try {
        sock.destroy();
      } catch {}
      ok();
    };
    timer = setInterval(() => {
      if (stop()) done();
    }, 250);
    sock.on('secureConnect', () => {
      const key = crypto.randomBytes(16).toString('base64');
      sock.write(
        `GET / HTTP/1.1\r\nHost: 127.0.0.1:${lock.port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ${key}\r\nSec-WebSocket-Version: 13\r\nAuthorization: ${lock.auth}\r\n\r\n`,
      );
    });
    sock.on('data', (d: Buffer) => {
      if (stop()) return done();
      buf = Buffer.concat([buf, d]);
      if (!up) {
        const at = buf.indexOf('\r\n\r\n');
        if (at < 0) return;
        if (!/^HTTP\/1\.[01] 101/.test(buf.subarray(0, at).toString('utf8'))) return done();
        up = true;
        buf = buf.subarray(at + 4);
        for (const topic of WS_TOPICS) sock.write(buildWsClientFrame(1, JSON.stringify([5, topic])));
      }
      const { frames, rest } = parseWsFrames(buf);
      buf = rest;
      for (const f of frames) {
        if (f.opcode === 9) {
          sock.write(buildWsClientFrame(10, f.payload));
          continue;
        } // ping -> pong
        if (f.opcode === 8) return done(); // close
        if (f.opcode > 2) continue; // pong and anything else
        frags.push(f.payload);
        if (!f.fin) continue;
        const msg = Buffer.concat(frags).toString('utf8');
        frags.length = 0;
        let v: unknown;
        try {
          v = JSON.parse(msg);
        } catch {
          continue;
        }
        // LCU events arrive as [8, topic, {uri, eventType, data}].
        const p = Array.isArray(v) ? v[2] : undefined;
        if (!p || typeof p !== 'object' || typeof (p as JsonObject).uri !== 'string') continue;
        const payload = p as { uri: string; eventType?: string; data?: unknown };
        if (payload.uri === GAMEFLOW_PHASE) state.phase = payload.data as string;
        rec.ws(payload.uri, payload.eventType, payload.data);
      }
    });
    sock.on('error', done);
    sock.on('close', done);
  });
}

// Polls the LCU endpoints, re-reading the lockfile every cycle so a client restart (new port)
// is picked up. current-summoner goes first so the local player is seen first and becomes Player0.
async function lcuLoop(rec: Recorder, dir: string, pollMs: number, ctl: ReturnType<typeof controller>, state: WsState): Promise<void> {
  const order = [CURRENT_SUMMONER, ...REST_ENDPOINTS.filter((p) => p !== CURRENT_SUMMONER)];
  while (!ctl.stop()) {
    const lock = readLockfile(dir);
    if (lock) {
      const target: LcuTarget = { host: '127.0.0.1', port: lock.port, auth: lock.auth };
      for (const p of order) {
        if (ctl.stop()) break;
        if (p === PLAYER_SLOTS && state.phase !== 'Lobby' && state.phase !== 'Swiftplay') continue;
        const r = await httpsJson(target, p);
        if (p === GAMEFLOW_PHASE && typeof r.v === 'string') state.phase = r.v;
        rec.rest(p, r.code, r.v);
      }
    }
    await sleep(pollMs, ctl.stop);
  }
}

// Reconnects the event socket with backoff, re-reading the lockfile on every attempt.
async function wsLoop(rec: Recorder, dir: string, ctl: ReturnType<typeof controller>, state: WsState): Promise<void> {
  let wait = 1000;
  while (!ctl.stop()) {
    const lock = readLockfile(dir);
    if (lock) {
      const at = Date.now();
      try {
        await wsSession(rec, lock, state, ctl.stop);
      } catch {}
      if (Date.now() - at > 5000) wait = 1000;
    }
    await sleep(wait, ctl.stop);
    wait = Math.min(wait * 2, 10000);
  }
}

// Polls LiveClientData; outside a game nothing answers and code 0 is recorded once.
async function liveLoop(rec: Recorder, gameUrl: string, liveMs: number, ctl: ReturnType<typeof controller>): Promise<void> {
  const target = liveTarget(gameUrl);
  while (!ctl.stop()) {
    const r = await httpsJson(target, LIVE_PATH);
    rec.live(LIVE_PATH, r.code, r.v);
    await sleep(liveMs, ctl.stop);
  }
}

interface RecordArgs {
  out?: string;
  leagueDir?: string;
  gameUrl?: string;
  pollMs?: number;
  liveMs?: number;
  duration?: number;
}

function parseArgs(argv: string[]): RecordArgs {
  const o: RecordArgs = {};
  for (let i = 0; i < argv.length; i++) {
    const next = argv[i + 1];
    switch (argv[i]) {
      case '--out':
        o.out = next;
        i++;
        break;
      case '--league-dir':
        o.leagueDir = next;
        i++;
        break;
      case '--game-url':
        o.gameUrl = next;
        i++;
        break;
      case '--poll-ms':
        o.pollMs = +next!;
        i++;
        break;
      case '--live-ms':
        o.liveMs = +next!;
        i++;
        break;
      case '--duration':
        o.duration = +next!;
        i++;
        break;
    }
  }
  return o;
}

async function main(argv: string[]): Promise<void> {
  const args = parseArgs(argv);
  const ctl = controller();
  for (const sig of ['SIGINT', 'SIGTERM'] as const) process.on(sig, () => ctl.halt());
  const out = args.out || path.join(ROOT, 'target', 'x', `tape-${new Date().toISOString().replace(/[:.]/g, '-')}.jsonl`);
  fs.mkdirSync(path.dirname(out), { recursive: true });
  const dir = args.leagueDir || leagueDir();
  const gameUrl = args.gameUrl || process.env.LOCKET_GAME_URL || 'https://127.0.0.1:2999';
  const pollMs = args.pollMs || 1000;
  const liveMs = args.liveMs || 1000;
  const lock = readLockfile(dir);
  const liveUp = (await httpsJson(liveTarget(gameUrl), LIVE_PATH)).code !== 0;
  if (ctl.stop()) return;
  const mode = lock ? (liveUp ? 'lcu+live' : 'lcu') : liveUp ? 'live' : 'lcu+live';
  if (!lock && !liveUp) console.error('note: no lockfile and no LiveClientData answer yet; the loops keep retrying');
  const rec = new Recorder({ out, mode });
  const state: WsState = { phase: null };
  const jobs: Promise<void>[] = [];
  jobs.push(lcuLoop(rec, dir, pollMs, ctl, state), wsLoop(rec, dir, ctl, state));
  jobs.push(liveLoop(rec, gameUrl, liveMs, ctl));
  if (args.duration) setTimeout(() => ctl.halt(), args.duration * 1000).unref();
  console.log(`recording ${mode} to ${out} (poll ${pollMs}ms, live ${liveMs}ms)`);
  await Promise.allSettled(jobs);
  const s = await rec.close();
  console.log(`recorded ${s.events} events to ${s.path}`);
  process.exit(0);
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) main(process.argv.slice(2)).catch((e) => {
  console.error(e);
  process.exit(1);
});
