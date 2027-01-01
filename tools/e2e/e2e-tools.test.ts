// Offline tests for the e2e tooling: record-game.ts scrubbing/recording, fake.ts replay, calibrate-hud.ts.
//   node --test tools/e2e/e2e-tools.test.ts
// Pure node:test + node:assert/strict, zero npm deps, no League, no internet.
import { test, describe, before, after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import https from 'node:https';
import tls from 'node:tls';
import crypto from 'node:crypto';
import { spawn, execFileSync, type ChildProcess } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { Scrubber, scrub, Recorder, parseWsFrames, buildWsClientFrame } from './record-game.ts';
import { SCENES, DEFAULT_SCALES, parseGameCfg, readLeagueConfig, readPngSize, profileId, parseProfileName, discoverProfiles, tagBackground, matrixReport } from './calibrate-hud.ts';
import type { WsFrame } from './record-game.ts';

const HERE = path.dirname(fileURLToPath(import.meta.url));

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

function memoryStream() {
  const chunks: string[] = [];
  return {
    chunks,
    write(s: string) {
      chunks.push(s);
      return true;
    },
    get content() {
      return chunks.join('');
    },
    get lines(): Record<string, unknown>[] {
      return chunks.join('').split('\n').filter((l) => l.trim()).map((l) => JSON.parse(l));
    },
  };
}

function makePng(width: number, height: number): Buffer {
  const buf = Buffer.alloc(24);
  [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a].forEach((b, i) => { buf[i] = b; });
  buf.writeUInt32BE(13, 8);
  buf.write('IHDR', 12, 'ascii');
  buf.writeUInt32BE(width, 16);
  buf.writeUInt32BE(height, 20);
  return buf;
}

function httpsReq(port: number, method: string, urlPath: string, body?: unknown, headers: Record<string, string> = {}): Promise<{ status: number; data: string; json: Record<string, unknown> | null }> {
  return new Promise((resolve, reject) => {
    const req = https.request({ host: '127.0.0.1', port, path: urlPath, method, rejectUnauthorized: false, agent: false, headers: { 'content-type': 'application/json', ...headers } }, (res) => {
      let data = '';
      res.on('data', (d) => { data += d; });
      res.on('end', () => {
        let json: Record<string, unknown> | null = null;
        try { json = JSON.parse(data); } catch {}
        resolve({ status: res.statusCode ?? 0, data, json });
      });
    });
    req.on('error', reject);
    if (body !== undefined) req.write(typeof body === 'string' ? body : JSON.stringify(body));
    req.end();
  });
}

const FAKE_AUTH = 'Basic ' + Buffer.from('riot:secret').toString('base64');

class TestWsClient {
  frames: WsFrame[] = [];
  private buffer: Buffer = Buffer.alloc(0);
  connected = false;
  private sock: tls.TLSSocket | null = null;
  private port: number;
  private auth: string;
  constructor(port: number, auth: string) { this.port = port; this.auth = auth; }
  connect(): Promise<void> {
    return new Promise((resolve, reject) => {
      let settled = false;
      const fail = (err: Error) => { if (!settled) { settled = true; reject(err); } };
      this.sock = tls.connect({ host: '127.0.0.1', port: this.port, rejectUnauthorized: false }, () => {
        const key = crypto.randomBytes(16).toString('base64');
        this.sock!.write(`GET / HTTP/1.1\r\nHost: 127.0.0.1:${this.port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ${key}\r\nSec-WebSocket-Version: 13\r\nAuthorization: ${this.auth}\r\n\r\n`);
      });
      let upgraded = false;
      const tryParse = () => {
        if (!upgraded) {
          const at = this.buffer.indexOf('\r\n\r\n');
          if (at < 0) return;
          const head = this.buffer.subarray(0, at).toString('utf8');
          if (!/^HTTP\/1\.[01] 101/.test(head)) { fail(new Error('WS upgrade failed: ' + head.split('\r\n')[0])); return; }
          upgraded = true; this.connected = true; this.buffer = this.buffer.subarray(at + 4); settled = true; resolve();
        }
        const { frames, rest } = parseWsFrames(this.buffer);
        this.buffer = rest;
        for (const f of frames) this.frames.push(f);
      };
      this.sock.on('data', (d: Buffer) => { this.buffer = Buffer.concat([this.buffer, d]); tryParse(); });
      this.sock.on('error', fail);
      this.sock.on('close', () => { if (!upgraded) fail(new Error('WS upgrade failed: socket closed')); });
    });
  }
  messages(): unknown[] {
    return this.frames.filter((f) => f.opcode === 1).map((f) => { try { return JSON.parse(f.payload.toString('utf8')); } catch { return null; } }).filter(Boolean);
  }
  close() { try { this.sock?.destroy(); } catch {} }
}

async function startFake(dir: string, args: { tape?: string; speed?: number; paused?: boolean } = {}): Promise<{ child: ChildProcess; port: number; dir: string; stderr: () => string }> {
  fs.rmSync(path.join(dir, 'port.txt'), { force: true });
  fs.rmSync(path.join(dir, 'League'), { recursive: true, force: true });
  const argv = [path.join(HERE, 'fake.ts'), '--dir', dir];
  if (args.tape) argv.push('--tape', args.tape);
  if (args.speed) argv.push('--speed', String(args.speed));
  if (args.paused) argv.push('--paused');
  const child = spawn(process.execPath, argv, { stdio: ['ignore', 'pipe', 'pipe'] });
  let stderr = '';
  child.stderr!.on('data', (d) => { stderr += d; });
  const portFile = path.join(dir, 'port.txt');
  for (let i = 0; i < 200; i++) {
    if (child.exitCode !== null) throw new Error('fake.ts exited early: ' + stderr);
    try { const port = +fs.readFileSync(portFile, 'utf8').trim(); if (port > 0) return { child, port, dir, stderr: () => stderr }; } catch {}
    await new Promise((r) => setTimeout(r, 25));
  }
  try { child.kill(); } catch {}
  throw new Error('fake.ts did not write port.txt. stderr: ' + stderr);
}

function stopFake(child: ChildProcess) {
  try { child.kill('SIGTERM'); } catch {}
  try { child.kill('SIGKILL'); } catch {}
  return Promise.resolve();
}

function ensureCerts(dir: string) {
  const keyPath = path.join(dir, 'key.pem');
  const certPath = path.join(dir, 'cert.pem');
  if (fs.existsSync(keyPath) && fs.existsSync(certPath)) return;
  const localKey = path.join(HERE, 'key.pem');
  const localCert = path.join(HERE, 'cert.pem');
  if (fs.existsSync(localKey) && fs.existsSync(localCert)) { fs.copyFileSync(localKey, keyPath); fs.copyFileSync(localCert, certPath); return; }
  const opensslEnv =
    process.platform === 'win32'
      ? { ...process.env, MSYS_NO_PATHCONV: '1', PATH: (process.env.PATH ?? '') + ';C:\\Program Files\\Git\\usr\\bin;C:\\Program Files\\Git\\mingw64\\bin' }
      : process.env;
  execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '3650', '-subj', '/CN=127.0.0.1', '-keyout', keyPath, '-out', certPath], {
    stdio: 'ignore',
    env: opensslEnv,
  });
}

// ---------------------------------------------------------------------------
// 1. PII scrubbing
// ---------------------------------------------------------------------------

describe('PII scrubbing', () => {
  const REAL = {
    puuid: 'a1b2c3d4-e5f6-7890-abcd-ef1234567890', puuid2: 'zzzz-yyyy-xxxx-wwww-vvvv-uuuu-tttt-ssss',
    summonerId: 123456789, summonerId2: 987654321, accountId: 112233445566,
    gameName: 'RealPlayerOne', gameName2: 'SecretPlayerTwo', tagLine: 'EUW1', tagLine2: 'NA1',
    summonerName: 'RealPlayerOne#EUW1', riotId: 'RealPlayerOne#EUW1',
    password: 'super-secret-lockfile-password', basicAuth: 'Basic cmlvdDpzdXBlci1zZWNyZXQ=',
    bearer: 'Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N_XgL0n3I9PlFUP0THsR8U',
    token: 'tok_live_51HxKoPOISUPERSECRET',
  };

  function assertNoPII(value: unknown, label: string) {
    const joined = JSON.stringify(value);
    const leaks = [REAL.puuid, REAL.puuid2, String(REAL.summonerId), String(REAL.summonerId2), String(REAL.accountId), REAL.gameName, REAL.gameName2, REAL.tagLine, REAL.tagLine2, REAL.summonerName, REAL.riotId, REAL.password, REAL.token];
    for (const leak of leaks) assert.ok(!joined.includes(leak), `${label}: leaked ${JSON.stringify(leak)} in output`);
    assert.ok(!/Basic [A-Za-z0-9+/=]{6,}/.test(joined), `${label}: leaked Basic auth`);
    assert.ok(!/Bearer [A-Za-z0-9._~+/=-]{8,}/.test(joined), `${label}: leaked Bearer token`);
    assert.ok(!/LeagueClient:\d+:\d+:/i.test(joined), `${label}: leaked lockfile string`);
  }

  test('scrubs nested LCU payloads: current-summoner, lobby, champ-select, gameflow, eog', () => {
    const s = new Scrubber();
    const out1 = s.scrub({ summonerId: REAL.summonerId, accountId: REAL.accountId, puuid: REAL.puuid, gameName: REAL.gameName, tagLine: REAL.tagLine, displayName: REAL.gameName, summonerName: REAL.summonerName, internalName: REAL.gameName, summonerInternalName: REAL.gameName, profileIconId: 29, summonerLevel: 87 }) as Record<string, unknown>;
    assertNoPII(out1, 'current-summoner');
    assert.equal(out1.profileIconId, 29);
    assert.equal(out1.summonerLevel, 87);
    assert.equal(out1.gameName, 'Player0');
    assert.equal(out1.puuid, 'p-0');
    assert.equal(out1.summonerId, 1000);
    assert.equal(out1.accountId, 2000);
    assert.equal(out1.tagLine, '0000');

    const lobby = {
      gameConfig: { queueId: 480, gameMode: 'SWIFTPLAY' },
      localMember: {
        puuid: REAL.puuid, summonerId: REAL.summonerId,
        playerSlots: [
          { championId: 266, skinId: 266000, positionPreference: 'TOP', summonerId: REAL.summonerId, puuid: REAL.puuid, summonerName: REAL.summonerName, gameName: REAL.gameName, tagLine: REAL.tagLine, perks: JSON.stringify({ perkIds: [8112, 8143], perkStyle: 8100, perkSubStyle: 8200, gameName: REAL.gameName, puuid: REAL.puuid }), spell1: 4, spell2: 14 },
          { championId: 145, skinId: 145000, positionPreference: 'BOTTOM', summonerId: REAL.summonerId2, puuid: REAL.puuid2, summonerName: REAL.gameName2 + '#' + REAL.tagLine2, gameName: REAL.gameName2, tagLine: REAL.tagLine2, perks: JSON.stringify({ perkIds: [8005], perkStyle: 8000, perkSubStyle: 8200 }), spell1: 4, spell2: 14 },
          { championId: 0, summonerId: 0, puuid: '', summonerName: '', gameName: '', tagLine: '' },
          { championId: 0, summonerId: 0, puuid: '', summonerName: '' },
        ],
      },
    };
    const out2 = s.scrub(lobby) as { localMember: { playerSlots: Record<string, unknown>[] } };
    assertNoPII(out2, 'lobby');
    const slots = out2.localMember.playerSlots;
    assert.equal(slots.length, 4);
    assert.equal(slots[0]!.championId, 266);
    assert.equal(slots[0]!.gameName, 'Player0');
    assert.equal(slots[0]!.puuid, 'p-0');
    assert.equal(slots[0]!.summonerId, 1000);
    const perks0 = JSON.parse(slots[0]!.perks as string);
    assert.deepEqual(perks0.perkIds, [8112, 8143]);
    assert.equal(perks0.gameName, 'Player0');
    assert.equal(perks0.puuid, 'p-0');
    assertNoPII(perks0, 'lobby perks[0]');
    assert.equal(slots[1]!.gameName, 'Player1');
    assert.equal(slots[1]!.puuid, 'p-1');
    assert.equal(slots[1]!.summonerId, 1001);
    assert.equal(slots[2]!.summonerId, 0);
    assert.equal(slots[2]!.puuid, '');
    assert.equal(slots[3]!.summonerId, 0);

    const champSelect = {
      localPlayerCellId: 1, timer: { phase: 'BAN_PICK', timeRemaining: 25.5 },
      actions: [[{ id: 1, actorCellId: 1, type: 'ban', championId: 122, completed: true }], [{ id: 2, actorCellId: 1, type: 'pick', championId: 266, completed: true }, { id: 3, actorCellId: 2, type: 'pick', championId: 145, completed: false }]],
      myTeam: [
        { cellId: 1, summonerId: REAL.summonerId, puuid: REAL.puuid, summonerName: REAL.summonerName, championId: 266, assignedPosition: 'top', spell1Id: 4, spell2Id: 14 },
        { cellId: 2, summonerId: REAL.summonerId2, puuid: REAL.puuid2, summonerName: REAL.gameName2 + '#' + REAL.tagLine2, championId: 145, assignedPosition: 'jungle', spell1Id: 11, spell2Id: 4 },
        { cellId: 3, summonerId: 0, puuid: '', summonerName: '', championId: 0 },
      ],
      theirTeam: [
        { cellId: 6, summonerId: 111, puuid: 'enemy-puuid-1', summonerName: 'EnemyOne#EUW', championId: 122 },
        { cellId: 7, summonerId: 0, puuid: '', summonerName: '', championId: 0 },
        { cellId: 8, summonerId: 0, puuid: '', summonerName: '', championId: 0 },
      ],
      bans: { myTeamBans: [122], theirTeamBans: [266] },
    };
    const out3 = s.scrub(champSelect) as Record<string, any>;
    assertNoPII(out3, 'champ-select');
    assert.equal(out3.timer.phase, 'BAN_PICK');
    assert.equal(out3.timer.timeRemaining, 25.5);
    assert.equal(out3.actions[0][0].championId, 122);
    assert.deepEqual(out3.bans.myTeamBans, [122]);
    assert.equal(out3.myTeam[0].puuid, 'p-0');
    assert.equal(out3.myTeam[0].summonerId, 1000);
    assert.equal(out3.myTeam[1].puuid, 'p-1');
    assert.equal(out3.myTeam[2].summonerId, 0);
    assert.equal(out3.theirTeam[0].puuid, 'p-2');
    assert.equal(out3.theirTeam[1].summonerId, 0);

    const gameflow = { gameData: { queue: { gameMode: 'CLASSIC', mapId: 11 }, teamOne: [{ championId: 266, puuid: REAL.puuid, summonerName: REAL.summonerName }], teamTwo: [{ championId: 122, puuid: 'enemy-puuid-1', summonerName: 'EnemyOne#EUW' }] } };
    const out4 = s.scrub(gameflow) as Record<string, any>;
    assertNoPII(out4, 'gameflow');
    assert.equal(out4.gameData.queue.gameMode, 'CLASSIC');
    assert.equal(out4.gameData.teamOne[0].puuid, 'p-0');
    assert.equal(out4.gameData.teamTwo[0].puuid, 'p-2');

    const eog = { gameId: 500, gameMode: 'CLASSIC', gameLength: 1830, localPlayer: { championId: 266, summonerName: REAL.summonerName, puuid: REAL.puuid, items: [6692, 3047, 0, 0, 0, 0, 3340] }, teams: [{ isPlayerTeam: true, isWinningTeam: true, players: [{ championId: 266, summonerName: REAL.summonerName, puuid: REAL.puuid }] }, { isPlayerTeam: false, isWinningTeam: false, players: [{ championId: 122, summonerName: 'EnemyOne#EUW', puuid: 'enemy-puuid-1' }] }] };
    const out5 = s.scrub(eog) as Record<string, any>;
    assertNoPII(out5, 'eog');
    assert.equal(out5.gameId, 500);
    assert.deepEqual(out5.localPlayer.items, [6692, 3047, 0, 0, 0, 0, 3340]);
    assert.equal(out5.localPlayer.puuid, 'p-0');
    assert.equal(out5.teams[0].players[0].puuid, 'p-0');
    assert.equal(out5.teams[1].players[0].puuid, 'p-2');
  });

  test('scrubs LiveClientData: activePlayer, allPlayers, events with all event types', () => {
    const s = new Scrubber();
    s.scrub({ puuid: REAL.puuid, gameName: REAL.gameName, tagLine: REAL.tagLine, summonerId: REAL.summonerId });
    const live = {
      activePlayer: { puuid: REAL.puuid, riotId: REAL.riotId, riotIdGameName: REAL.gameName, riotIdTagLine: REAL.tagLine, summonerName: REAL.summonerName, currentGold: 850, level: 6, abilities: { Q: { abilityLevel: 3 }, W: { abilityLevel: 1 }, E: { abilityLevel: 1 }, R: { abilityLevel: 0 } } },
      allPlayers: [
        { puuid: REAL.puuid, riotId: REAL.riotId, riotIdGameName: REAL.gameName, riotIdTagLine: REAL.tagLine, summonerName: REAL.summonerName, rawChampionName: 'game_character_displayname_Aatrox', team: 'ORDER', position: 'TOP', isDead: false, items: [{ itemID: 1055, count: 1, slot: 0 }, { itemID: 3078, count: 1, slot: 1 }], scores: { creepScore: 50, kills: 2, deaths: 1, assists: 3 } },
        { puuid: REAL.puuid2, riotId: REAL.gameName2 + '#' + REAL.tagLine2, riotIdGameName: REAL.gameName2, riotIdTagLine: REAL.tagLine2, summonerName: REAL.gameName2 + '#' + REAL.tagLine2, rawChampionName: 'game_character_displayname_Jinx', team: 'CHAOS', position: 'BOTTOM', isDead: true, items: [{ itemID: 3031, count: 1, slot: 0 }], scores: { creepScore: 180, kills: 5, deaths: 2, assists: 1 } },
        { puuid: '', riotId: '', summonerName: '', rawChampionName: '', team: 'ORDER', position: '', isDead: false, items: [], scores: {} },
      ],
      events: { Events: [
        { EventName: 'GameStart', EventTime: 0 },
        { EventName: 'ChampionKill', EventTime: 200, KillerName: REAL.gameName, VictimName: REAL.gameName2, Assisters: [REAL.gameName] },
        { EventName: 'ChampionKill', EventTime: 250, KillerName: REAL.gameName2 + '#' + REAL.tagLine2, VictimName: REAL.gameName },
        { EventName: 'DragonKill', EventTime: 300, KillerName: REAL.gameName, DragonType: 'Hextech' },
        { EventName: 'BaronKill', EventTime: 1280, KillerName: REAL.gameName2 },
        { EventName: 'HordeKill', EventTime: 900, KillerName: REAL.gameName },
        { EventName: 'InhibKilled', EventTime: 1250, KillerName: REAL.gameName2, InhibKilled: 'Barracks_T2_C1' },
        { EventName: 'TurretKilled', EventTime: 600, KillerName: REAL.gameName, TurretKilled: 'Turret_T1_C_05_A' },
        { EventName: 'MinionKilled', EventTime: 10, KillerName: REAL.gameName, MinionKilled: 'Minion_T100L0S01N0001' },
        { EventName: 'Executed', EventTime: 150, KillerName: 'Executed', VictimName: REAL.gameName2 },
      ] },
      gameData: { gameTime: 492.5, gameMode: 'CLASSIC', mapNumber: 11, gameId: 500 },
    };
    const out = s.scrub(live) as Record<string, any>;
    assertNoPII(out, 'liveclientdata');
    assert.equal(out.activePlayer.currentGold, 850);
    assert.equal(out.activePlayer.abilities.Q.abilityLevel, 3);
    assert.equal(out.allPlayers[0].rawChampionName, 'game_character_displayname_Aatrox');
    assert.deepEqual(out.allPlayers[0].items.map((i: { itemID: number }) => i.itemID), [1055, 3078]);
    assert.equal(out.gameData.gameTime, 492.5);
    assert.equal(out.activePlayer.puuid, 'p-0');
    assert.equal(out.allPlayers[0].puuid, 'p-0');
    assert.equal(out.allPlayers[1].puuid, 'p-1');
    assert.equal(out.allPlayers[2].puuid, '');
    const ev = out.events.Events;
    assert.equal(ev[0].EventName, 'GameStart');
    assert.equal(ev[1].KillerName, 'Player0');
    assert.equal(ev[1].VictimName, 'Player1');
    assert.deepEqual(ev[1].Assisters, ['Player0']);
    assert.equal(ev[2].KillerName, 'Player1#0001');
    assert.equal(ev[3].KillerName, 'Player0');
    assert.equal(ev[3].DragonType, 'Hextech');
    assert.equal(ev[4].KillerName, 'Player1');
    assert.equal(ev[6].InhibKilled, 'Barracks_T2_C1');
    assert.equal(ev[7].TurretKilled, 'Turret_T1_C_05_A');
    assert.equal(ev[8].MinionKilled, 'Minion_T100L0S01N0001');
    assert.equal(ev[9].KillerName, 'Executed');
    assert.equal(ev[9].VictimName, 'Player1');
  });

  test('events before allPlayers in key order still link to the same pseudonyms', () => {
    const s = new Scrubber();
    const payload = {
      events: { Events: [{ EventName: 'ChampionKill', EventTime: 200, KillerName: REAL.gameName, VictimName: REAL.gameName2 }, { EventName: 'DragonKill', EventTime: 300, KillerName: REAL.gameName2, DragonType: 'Fire' }] },
      allPlayers: [
        { puuid: REAL.puuid, riotIdGameName: REAL.gameName, riotIdTagLine: REAL.tagLine, summonerName: REAL.summonerName, championName: 'Aatrox' },
        { puuid: REAL.puuid2, riotIdGameName: REAL.gameName2, riotIdTagLine: REAL.tagLine2, summonerName: REAL.gameName2 + '#' + REAL.tagLine2, championName: 'Jinx' },
      ],
      gameData: { gameTime: 300 },
    };
    const out = s.scrub(payload) as Record<string, any>;
    assertNoPII(out, 'events-first');
    assert.equal(out.events.Events[0].KillerName, out.allPlayers[0].riotIdGameName);
    assert.equal(out.events.Events[0].VictimName, out.allPlayers[1].riotIdGameName);
    assert.equal(out.allPlayers[0].riotIdGameName, 'Player0');
    assert.equal(out.allPlayers[1].riotIdGameName, 'Player1');
    assert.equal(out.allPlayers[0].championName, 'Aatrox');
    assert.equal(out.events.Events[1].DragonType, 'Fire');
  });

  test('scrubs auth/lockfile/Basic/Bearer/token/password secrets in strings and keys', () => {
    const s = new Scrubber();
    const payload = {
      authorization: REAL.basicAuth, password: REAL.password, passwd: REAL.password, secret: 'my-secret-value', token: REAL.token, cookie: 'session=abc123',
      lockfile: `LeagueClient:1234:5678:${REAL.password}:https`, jwt: REAL.bearer, apikey: 'RGAPI-12345678-1234-1234-1234-123456789012', api_key: 'RGAPI-87654321',
      nested: { auth: REAL.basicAuth, authorization: REAL.bearer, deep: { password: REAL.password, token: REAL.token } },
      message: `auth failed for ${REAL.basicAuth} and ${REAL.bearer}`, lockfileLine: `LeagueClient:9999:43211:${REAL.password}:https`,
      championId: 266, gameMode: 'CLASSIC', normalField: 'hello world',
    };
    const out = s.scrub(payload) as Record<string, any>;
    assert.equal(out.authorization, '[REDACTED]');
    assert.equal(out.password, '[REDACTED]');
    assert.equal(out.token, '[REDACTED]');
    assert.equal(out.cookie, '[REDACTED]');
    assert.equal(out.lockfile, '[REDACTED]');
    assert.equal(out.nested.auth, '[REDACTED]');
    assert.equal(out.nested.deep.password, '[REDACTED]');
    assert.ok(!out.message.includes('Basic '));
    assert.ok(!out.message.includes('Bearer '));
    assert.ok(out.message.includes('[REDACTED]'));
    assert.ok(!out.lockfileLine.includes(REAL.password));
    assert.equal(out.championId, 266);
    assert.equal(out.normalField, 'hello world');
    assertNoPII(out, 'secrets');
  });

  test('scrubs URL paths containing real PUUIDs and summoner IDs', () => {
    const s = new Scrubber();
    s.scrub({ puuid: REAL.puuid, summonerId: REAL.summonerId, accountId: REAL.accountId, gameName: REAL.gameName });
    const paths = [`/lol-summoner/v1/summoners/${REAL.puuid}`, `/lol-chat/v1/conversations/${REAL.puuid}/messages`, `/lol-presences/v1/summoner-presences/${REAL.summonerId}`, `/lol-ranked/v1/ranked-stats/${REAL.accountId}`, `/lol-match-history/v1/games/${REAL.summonerId}?beginIndex=0&endIndex=20`, `/lol-honor/v2/ballot/${REAL.puuid}`];
    for (const p of paths) {
      const scrubbed = s.scrubPath(p) as string;
      assert.ok(!scrubbed.includes(REAL.puuid), `path leaked puuid: ${p}`);
      assert.ok(!scrubbed.includes(String(REAL.summonerId)), `path leaked summonerId: ${p}`);
      assert.ok(!scrubbed.includes(String(REAL.accountId)), `path leaked accountId: ${p}`);
    }
    assert.equal(s.scrubPath(`/lol-summoner/v1/summoners/${REAL.puuid}`), '/lol-summoner/v1/summoners/p-0');
    assert.equal(s.scrubPath(`/lol-presences/v1/summoner-presences/${REAL.summonerId}`), '/lol-presences/v1/summoner-presences/1000');
    const withQuery = s.scrubPath(`/lol-match-history/v1/games/${REAL.summonerId}?beginIndex=0&endIndex=20`) as string;
    assert.ok(withQuery.includes('?beginIndex=0&endIndex=20'));
    const fresh = new Scrubber();
    assert.equal(fresh.scrubPath('/lol-gameflow/v1/gameflow-phase'), '/lol-gameflow/v1/gameflow-phase');
    assert.equal(fresh.scrubPath(null), null);
    assert.equal(fresh.scrubPath(42), 42);
  });

  test('deterministic cross-payload pseudonym consistency', () => {
    const s = new Scrubber();
    const players = Array.from({ length: 10 }, (_, i) => ({ puuid: `real-puuid-${i}`, summonerId: 500000 + i, accountId: 900000 + i, gameName: `RealGameName${i}`, tagLine: `TAG${i}`, summonerName: `RealGameName${i}#TAG${i}` }));
    for (let i = 0; i < 10; i++) {
      const out = s.scrub({ ...players[i], championId: 100 + i }) as Record<string, unknown>;
      assert.equal(out.gameName, `Player${i}`);
      assert.equal(out.puuid, `p-${i}`);
      assert.equal(out.summonerId, 1000 + i);
      assert.equal(out.accountId, 2000 + i);
      assert.equal(out.tagLine, String(i).padStart(4, '0'));
      assert.equal(out.championId, 100 + i);
      assertNoPII(out, `player-${i}`);
    }
    const teamPayload = { myTeam: players.slice(0, 5).map((p, i) => ({ puuid: p.puuid, summonerId: p.summonerId, championId: 200 + i })), theirTeam: players.slice(5).map((p, i) => ({ puuid: p.puuid, summonerId: p.summonerId, championId: 300 + i })) };
    const outTeam = s.scrub(teamPayload) as Record<string, any>;
    for (let i = 0; i < 5; i++) { assert.equal(outTeam.myTeam[i].puuid, `p-${i}`); assert.equal(outTeam.theirTeam[i].puuid, `p-${i + 5}`); }
    const strIds = new Scrubber();
    const outStr = strIds.scrub({ summonerId: '123456', accountId: '789012', puuid: 'some-puuid' }) as Record<string, unknown>;
    assert.equal(typeof outStr.summonerId, 'string');
    assert.equal(outStr.summonerId, '1000');
    const riotIdOut = new Scrubber().scrub({ riotId: 'SomePlayer#EUW1', gameName: 'SomePlayer', tagLine: 'EUW1' }) as Record<string, unknown>;
    assert.equal(riotIdOut.riotId, 'Player0#0000');
    const snOut = new Scrubber().scrub({ summonerName: 'SomePlayer#EUW1' }) as Record<string, unknown>;
    assert.equal(snOut.summonerName, 'Player0#0000');
  });

  test('empty/zero placeholder slots do not merge with real players or each other', () => {
    const s = new Scrubber();
    const real = s.scrub({ puuid: REAL.puuid, summonerId: REAL.summonerId, gameName: REAL.gameName }) as Record<string, unknown>;
    assert.equal(real.puuid, 'p-0');
    const payload = { myTeam: [
      { cellId: 1, puuid: REAL.puuid, summonerId: REAL.summonerId, summonerName: REAL.summonerName, championId: 266 },
      { cellId: 2, puuid: '', summonerId: 0, summonerName: '', championId: 0 },
      { cellId: 3, puuid: '', summonerId: 0, summonerName: '', championId: 0 },
      { cellId: 4, puuid: '0', summonerId: '0', summonerName: '', championId: 0 },
    ] };
    const out = s.scrub(payload) as Record<string, any>;
    assert.equal(out.myTeam[0].puuid, 'p-0');
    for (const idx of [1, 2, 3]) {
      assert.equal(out.myTeam[idx].puuid, idx === 3 ? '0' : '');
      assert.equal(out.myTeam[idx].summonerId, idx === 3 ? '0' : 0);
      assert.equal(out.myTeam[idx].championId, 0);
    }
    const joined = JSON.stringify(out.myTeam.slice(1));
    assert.ok(!/Player\d/.test(joined));
    assert.ok(!/p-\d/.test(joined));
    const fresh = new Scrubber();
    const emptyOut = fresh.scrub({ puuid: '', summonerId: 0, summonerName: '', gameName: '', tagLine: '' }) as Record<string, unknown>;
    assert.equal(emptyOut.puuid, '');
    const nextReal = fresh.scrub({ puuid: 'another-real-puuid', gameName: 'AnotherReal' }) as Record<string, unknown>;
    assert.equal(nextReal.puuid, 'p-0');
  });

  test('gameplay fields preserved verbatim', () => {
    const s = new Scrubber();
    const payload: Record<string, unknown> = {
      gameMode: 'ARAM', queueId: 450, mapId: 12, championId: 266, skinId: 266007, spell1Id: 4, spell2Id: 14,
      itemIDs: [6692, 3047, 3026, 3033, 3086, 3340], perkIds: [8112, 8143, 8138, 8135, 8009, 9103, 8014, 8017],
      perkStyle: 8100, perkSubStyle: 8200, position: 'BOTTOM', assignedPosition: 'UTILITY', team: 'ORDER', teamId: 100,
      gameTime: 1832.456, EventTime: 1280, timestamp: 1700000000000, gameLength: 1830, level: 18, currentGold: 3300,
      creepScore: 180, kills: 12, deaths: 3, assists: 8, win: true, isDead: false, completed: true,
      bans: { myTeamBans: [122, 266, 145], theirTeamBans: [51, 157, 64] },
      timer: { phase: 'PLANNING', timeRemaining: 12.34, timeAdded: 30 },
      abilities: { Q: { abilityLevel: 5, abilityName: 'Q' }, R: { abilityLevel: 3 } },
      DragonType: 'Hextech', InhibKilled: 'Barracks_T2_C1', TurretKilled: 'Turret_T1_C_05_A', WardKilled: 'YellowTrinket',
      puuid: REAL.puuid, gameName: REAL.gameName,
    };
    const out = s.scrub(payload) as Record<string, unknown>;
    assertNoPII(out, 'gameplay');
    for (const k of Object.keys(payload).filter((k) => k !== 'puuid' && k !== 'gameName')) assert.deepEqual(out[k], payload[k], `gameplay field ${k} changed`);
    assert.equal(out.puuid, 'p-0');
    assert.equal(out.gameName, 'Player0');
  });

  test('one-off scrub() with fresh Scrubber and shared Scrubber across calls', () => {
    const a = scrub({ puuid: 'x-puuid', gameName: 'XPlayer' }) as Record<string, unknown>;
    const b = scrub({ puuid: 'x-puuid', gameName: 'XPlayer' }) as Record<string, unknown>;
    assert.deepEqual(a, b);
    assert.equal(a.puuid, 'p-0');
    const shared = new Scrubber();
    const c = scrub({ puuid: 'x-puuid', gameName: 'XPlayer' }, shared) as Record<string, unknown>;
    const d = scrub({ puuid: 'x-puuid', championId: 266 }, shared) as Record<string, unknown>;
    assert.equal(c.puuid, 'p-0');
    assert.equal(d.puuid, 'p-0');
    assert.equal(d.championId, 266);
    const e = scrub({ puuid: 'y-puuid', gameName: 'YPlayer' }, shared) as Record<string, unknown>;
    assert.equal(e.puuid, 'p-1');
  });

  test('scrubs Ace (Acer) and FirstBlood (Recipient) event names', () => {
    const s = new Scrubber();
    s.scrub({ puuid: REAL.puuid, gameName: REAL.gameName, tagLine: REAL.tagLine, summonerId: REAL.summonerId });
    s.scrub({ puuid: REAL.puuid2, gameName: REAL.gameName2, tagLine: REAL.tagLine2, summonerId: REAL.summonerId2 });
    const live = {
      events: { Events: [
        { EventName: 'Ace', EventTime: 500, Acer: REAL.gameName },
        { EventName: 'Ace', EventTime: 900, Acer: REAL.gameName2 + '#' + REAL.tagLine2 },
        { EventName: 'FirstBlood', EventTime: 200, Recipient: REAL.gameName2 },
        { EventName: 'FirstBlood', EventTime: 300, Recipient: REAL.gameName + '#' + REAL.tagLine },
      ] },
    };
    const out = s.scrub(live) as Record<string, any>;
    assertNoPII(out, 'ace-firstblood');
    const ev = out.events.Events;
    assert.equal(ev[0].EventName, 'Ace');
    assert.equal(ev[0].Acer, 'Player0');
    assert.equal(ev[1].Acer, 'Player1#0001');
    assert.equal(ev[2].EventName, 'FirstBlood');
    assert.equal(ev[2].Recipient, 'Player1');
    assert.equal(ev[3].Recipient, 'Player0#0000');
  });

  test('finalPass safety net: known name in a field nobody listed becomes its pseudonym', () => {
    const s = new Scrubber();
    s.scrub({ puuid: REAL.puuid, gameName: REAL.gameName, tagLine: REAL.tagLine, summonerId: REAL.summonerId, accountId: REAL.accountId });
    // A payload where a real name appears in a field the scrubber has no rule for.
    const payload = {
      someRandomField: REAL.gameName,
      anotherUnlisted: REAL.puuid,
      deepNested: { weirdKey: REAL.summonerName, list: [REAL.gameName, 'hello world', REAL.tagLine] },
      normalString: 'just a normal string',
      championName: 'Aatrox',
    };
    const scrubbed = s.scrub(payload);
    const out = s.finalPass(scrubbed) as Record<string, any>;
    assertNoPII(out, 'finalPass-safety-net');
    assert.equal(out.someRandomField, 'Player0');
    assert.equal(out.anotherUnlisted, 'p-0');
    assert.equal(out.deepNested.weirdKey, 'Player0#0000');
    assert.equal(out.deepNested.list[0], 'Player0');
    assert.equal(out.deepNested.list[1], 'hello world');
    assert.equal(out.deepNested.list[2], '0000');
    assert.equal(out.normalString, 'just a normal string');
    assert.equal(out.championName, 'Aatrox');
  });

  test('finalPass safety net runs inside Recorder.write() on every line', () => {
    let now = 0;
    const stream = memoryStream();
    const scrubber = new Scrubber();
    const rec = new Recorder({ clock: () => now, stream, scrubber });
    // Register a player first.
    scrubber.scrub({ puuid: REAL.puuid, gameName: REAL.gameName, summonerId: REAL.summonerId });
    // Now record a line where a real name leaks through in an unlisted field.
    now = 100;
    rec.rest('/lol-gameflow/v1/session', 200, { gameMode: 'CLASSIC', unexpectedField: REAL.gameName, nested: { leak: REAL.puuid } });
    const lines = stream.lines;
    assert.equal(lines.length, 2); // meta + one rest line
    const rest = lines[1] as Record<string, any>;
    assertNoPII(rest, 'recorder-finalPass');
    assert.equal(rest.data.unexpectedField, 'Player0');
    assert.equal(rest.data.nested.leak, 'p-0');
    assert.equal(rest.data.gameMode, 'CLASSIC');
  });
});

// ---------------------------------------------------------------------------
// 2. Recorder tape serialization & deduplication
// ---------------------------------------------------------------------------

describe('Recorder', () => {
  test('writes meta line first, then relative integer t timestamps', () => {
    let now = 10000;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream, mode: 'lcu+live' });
    assert.equal(stream.lines.length, 1);
    assert.deepEqual(stream.lines[0], { v: 1, kind: 'meta', mode: 'lcu+live' });
    now = 10000; rec.rest('/lol-gameflow/v1/gameflow-phase', 200, 'None');
    now = 10150; rec.rest('/lol-summoner/v1/current-summoner', 200, { puuid: 'abc', gameName: 'X' });
    now = 10300; rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' } });
    const lines = stream.lines;
    assert.equal(lines.length, 4);
    assert.equal(lines[1]!.t, 0);
    assert.equal(lines[2]!.t, 150);
    assert.equal(lines[3]!.t, 300);
    for (const l of lines.slice(1)) { assert.ok(Number.isInteger(l.t as number)); assert.ok((l.t as number) >= 0); }
    const s2 = memoryStream();
    new Recorder({ clock: () => 5000, stream: s2 });
    assert.equal(s2.lines[0]!.mode, 'lcu+live');
  });

  test('consecutive identical REST polls are deduplicated', () => {
    let now = 0;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream });
    const data = { gameMode: 'CLASSIC', queueId: 420 };
    now = 100; assert.equal(rec.rest('/lol-gameflow/v1/session', 200, data), true);
    now = 200; assert.equal(rec.rest('/lol-gameflow/v1/session', 200, data), false);
    now = 300; assert.equal(rec.rest('/lol-gameflow/v1/session', 200, JSON.parse(JSON.stringify(data))), false);
    now = 400; assert.equal(rec.rest('/lol-gameflow/v1/session', 200, { gameMode: 'ARAM', queueId: 450 }), true);
    const restLines = stream.lines.filter((l) => l.kind === 'rest');
    assert.equal(restLines.length, 2);
    assert.equal(restLines[0]!.t, 100);
    assert.equal(restLines[1]!.t, 400);
  });

  test('repeated 404s deduplicated, unreachable code 0 normalized to 404', () => {
    let now = 0;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream });
    now = 100; assert.equal(rec.rest('/lol-lobby/v2/lobby', 404), true);
    now = 200; assert.equal(rec.rest('/lol-lobby/v2/lobby', 404), false);
    now = 300; assert.equal(rec.rest('/lol-lobby/v2/lobby', 404), false);
    const stream2 = memoryStream();
    let now2 = 0;
    const rec2 = new Recorder({ clock: () => now2, stream: stream2 });
    now2 = 100; assert.equal(rec2.live('/liveclientdata/allgamedata', 0), true);
    assert.equal(stream2.lines[1]!.status, 404);
    now2 = 200; assert.equal(rec2.live('/liveclientdata/allgamedata', 0), false);
    now2 = 300; assert.equal(rec2.live('/liveclientdata/allgamedata', 404), false);
    const stream3 = memoryStream();
    const rec3 = new Recorder({ clock: () => 0, stream: stream3 });
    rec3.rest('/x', 99); rec3.rest('/x', 600); rec3.rest('/x', -1);
    const statuses = stream3.lines.filter((l) => l.kind === 'rest').map((l) => l.status);
    assert.deepEqual(statuses, [404]);
  });

  test('status transitions (404 -> 200 -> 404) are always recorded', () => {
    let now = 0;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream });
    now = 100; rec.rest('/lol-champ-select/v1/session', 404);
    now = 200; rec.rest('/lol-champ-select/v1/session', 200, { timer: { phase: 'BAN_PICK' } });
    now = 300; rec.rest('/lol-champ-select/v1/session', 200, { timer: { phase: 'BAN_PICK' } });
    now = 400; rec.rest('/lol-champ-select/v1/session', 404);
    now = 500; rec.rest('/lol-champ-select/v1/session', 404);
    now = 600; rec.rest('/lol-champ-select/v1/session', 200, { timer: { phase: 'PLANNING' } });
    const lines = stream.lines.filter((l) => l.kind === 'rest');
    assert.equal(lines.length, 4);
    assert.deepEqual(lines.map((l) => l.status), [404, 200, 404, 200]);
    assert.deepEqual(lines.map((l) => l.t), [100, 200, 400, 600]);
  });

  test('LiveClientData polls deduplicate independently from REST polls', () => {
    let now = 0;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream });
    const liveData = { gameData: { gameTime: 100 } };
    now = 100; rec.live('/liveclientdata/allgamedata', 200, liveData); rec.rest('/liveclientdata/allgamedata', 200, liveData);
    now = 200; rec.live('/liveclientdata/allgamedata', 200, liveData); rec.rest('/liveclientdata/allgamedata', 200, liveData);
    const lines = stream.lines.filter((l) => l.t !== undefined);
    assert.equal(lines.length, 2);
    assert.equal(lines[0]!.kind, 'live');
    assert.equal(lines[1]!.kind, 'rest');
  });

  test('WS bursts at identical timestamps are NEVER deduplicated', () => {
    let now = 0;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream });
    now = 500;
    rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' } });
    rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' } });
    rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' } });
    rec.ws('/lol-gameflow/v1/gameflow-phase', 'Update', 'ChampSelect');
    rec.ws('/lol-gameflow/v1/gameflow-phase', 'Update', 'ChampSelect');
    const wsLines = stream.lines.filter((l) => l.kind === 'ws');
    assert.equal(wsLines.length, 5);
    for (const l of wsLines) assert.equal(l.t, 500);
    assert.equal(wsLines[0]!.eventType, 'Update');
    const stream2 = memoryStream();
    const rec2 = new Recorder({ clock: () => 0, stream: stream2 });
    rec2.ws('/x', undefined, undefined);
    assert.equal(stream2.lines[1]!.data, null);
    assert.equal(stream2.lines[1]!.eventType, 'Update');
  });

  test('REST and live data are scrubbed before hitting the tape', () => {
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => 0, stream });
    rec.rest('/lol-summoner/v1/current-summoner', 200, { puuid: 'real-puuid-123', gameName: 'RealName', summonerId: 999, password: 'hunter2' });
    rec.live('/liveclientdata/allgamedata', 200, { activePlayer: { puuid: 'real-puuid-123', summonerName: 'RealName#EUW' }, events: { Events: [{ EventName: 'ChampionKill', KillerName: 'RealName', VictimName: 'OtherPlayer' }] } });
    rec.ws('/lol-summoner/v1/summoners/real-puuid-123', 'Update', { gameName: 'RealName', token: 'secret-token' });
    const joined = stream.content;
    assert.ok(!joined.includes('real-puuid-123'));
    assert.ok(!joined.includes('RealName'));
    assert.ok(!joined.includes('hunter2'));
    assert.ok(!joined.includes('secret-token'));
    const wsLine = stream.lines.find((l) => l.kind === 'ws')!;
    assert.ok(!(wsLine.uri as string).includes('real-puuid-123'));
  });

  test('close() returns summary with event count and path', async () => {
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => 0, stream, out: '/tmp/fake-tape.jsonl' });
    rec.rest('/a', 200, { x: 1 });
    rec.rest('/b', 404);
    rec.ws('/c', 'Update', { y: 2 });
    const summary = await rec.close();
    assert.equal(summary.events, 4);
    assert.equal(summary.path, '/tmp/fake-tape.jsonl');
  });
});
// ---------------------------------------------------------------------------
// 3. parseWsFrames / buildWsClientFrame round-trips
// ---------------------------------------------------------------------------

describe('WebSocket framing', () => {
  const MASK = Buffer.from([0x11, 0x22, 0x33, 0x44]);

  test('7-bit payload length round-trip (<126 bytes)', () => {
    const payload = Buffer.from('hello world', 'utf8');
    const frame = buildWsClientFrame(1, payload, MASK);
    assert.equal(frame[0], 0x81);
    assert.equal(frame[1], 0x80 | 11);
    assert.equal(frame.length, 2 + 4 + 11);
    const { frames, rest } = parseWsFrames(frame);
    assert.equal(frames.length, 1);
    assert.equal(rest.length, 0);
    assert.equal(frames[0]!.fin, true);
    assert.equal(frames[0]!.opcode, 1);
    assert.deepEqual(frames[0]!.payload, payload);
  });

  test('16-bit payload length round-trip (126..65535 bytes)', () => {
    const payload = Buffer.alloc(1000, 0xab);
    const frame = buildWsClientFrame(2, payload, MASK);
    assert.equal(frame[0], 0x82);
    assert.equal(frame[1], 0xfe);
    assert.equal(frame.readUInt16BE(2), 1000);
    const { frames, rest } = parseWsFrames(frame);
    assert.equal(frames.length, 1);
    assert.equal(rest.length, 0);
    assert.deepEqual(frames[0]!.payload, payload);
    const f125 = buildWsClientFrame(1, Buffer.alloc(125, 1), MASK);
    assert.equal(f125[1]! & 0x7f, 125);
    const f126 = buildWsClientFrame(1, Buffer.alloc(126, 1), MASK);
    assert.equal(f126[1]! & 0x7f, 126);
    const f65535 = buildWsClientFrame(1, Buffer.alloc(65535, 1), MASK);
    assert.equal(f65535[1]! & 0x7f, 126);
    const f65536 = buildWsClientFrame(1, Buffer.alloc(65536, 1), MASK);
    assert.equal(f65536[1]! & 0x7f, 127);
  });

  test('64-bit payload length round-trip (>65535 bytes)', () => {
    const payload = Buffer.alloc(70000);
    for (let i = 0; i < payload.length; i++) payload[i] = i & 0xff;
    const frame = buildWsClientFrame(1, payload, MASK);
    assert.equal(frame[0], 0x81);
    assert.equal(frame[1], 0xff);
    assert.equal(Number(frame.readBigUInt64BE(2)), 70000);
    const { frames, rest } = parseWsFrames(frame);
    assert.equal(frames.length, 1);
    assert.equal(rest.length, 0);
    assert.deepEqual(frames[0]!.payload, payload);
  });

  test('masked frames are unmasked correctly; unmasked frames pass through', () => {
    const payload = Buffer.from('{"key":"value"}', 'utf8');
    const masked = buildWsClientFrame(1, payload, MASK);
    const { frames: mf } = parseWsFrames(masked);
    assert.deepEqual(mf[0]!.payload, payload);
    const serverFrame = Buffer.concat([Buffer.from([0x81, payload.length]), payload]);
    const { frames: sf } = parseWsFrames(serverFrame);
    assert.equal(sf.length, 1);
    assert.deepEqual(sf[0]!.payload, payload);
    const mask2 = Buffer.from([0xaa, 0xbb, 0xcc, 0xdd]);
    const masked2 = buildWsClientFrame(1, payload, mask2);
    assert.notDeepEqual(masked, masked2);
    const { frames: mf2 } = parseWsFrames(masked2);
    assert.deepEqual(mf2[0]!.payload, payload);
    const maskedRandom = buildWsClientFrame(1, payload);
    const { frames: mfr } = parseWsFrames(maskedRandom);
    assert.deepEqual(mfr[0]!.payload, payload);
  });

  test('string payloads are UTF-8 encoded', () => {
    const frame = buildWsClientFrame(1, 'héllo wörld ✓', MASK);
    const { frames } = parseWsFrames(frame);
    assert.equal(frames[0]!.payload.toString('utf8'), 'héllo wörld ✓');
  });

  test('fragmented messages come out as separate frames with fin flags', () => {
    const part1 = Buffer.from('Hello, ', 'utf8');
    const part2 = Buffer.from('World', 'utf8');
    const f1 = Buffer.concat([Buffer.from([0x01, part1.length]), part1]);
    const f2 = Buffer.concat([Buffer.from([0x80, part2.length]), part2]);
    const { frames, rest } = parseWsFrames(Buffer.concat([f1, f2]));
    assert.equal(frames.length, 2);
    assert.equal(rest.length, 0);
    assert.equal(frames[0]!.fin, false);
    assert.equal(frames[0]!.opcode, 1);
    assert.equal(frames[1]!.fin, true);
    assert.equal(frames[1]!.opcode, 0);
    assert.equal(Buffer.concat(frames.map((f) => f.payload)).toString('utf8'), 'Hello, World');
  });

  test('partial tail is returned as rest for the next chunk', () => {
    const payload = Buffer.from('complete frame payload', 'utf8');
    const full = buildWsClientFrame(1, payload, MASK);
    const cut = 2 + 4 + 5;
    const r1 = parseWsFrames(full.subarray(0, cut));
    assert.equal(r1.frames.length, 0);
    assert.equal(r1.rest.length, cut);
    const r2 = parseWsFrames(Buffer.concat([r1.rest, full.subarray(cut)]));
    assert.equal(r2.frames.length, 1);
    assert.deepEqual(r2.frames[0]!.payload, payload);
    const r3 = parseWsFrames(full.subarray(0, 3));
    assert.equal(r3.frames.length, 0);
    assert.equal(r3.rest.length, 3);
    const big = buildWsClientFrame(1, Buffer.alloc(500, 7), MASK);
    const r4 = parseWsFrames(big.subarray(0, 3));
    assert.equal(r4.frames.length, 0);
    const r5 = parseWsFrames(Buffer.concat([r4.rest, big.subarray(3)]));
    assert.equal(r5.frames.length, 1);
    assert.equal(r5.frames[0]!.payload.length, 500);
    const f1 = buildWsClientFrame(1, 'one', MASK);
    const f2 = buildWsClientFrame(1, 'two', MASK);
    const f3partial = buildWsClientFrame(1, 'three', MASK).subarray(0, 4);
    const r6 = parseWsFrames(Buffer.concat([f1, f2, f3partial]));
    assert.equal(r6.frames.length, 2);
    assert.equal(r6.rest.length, 4);
    const r7 = parseWsFrames(Buffer.alloc(0));
    assert.equal(r7.frames.length, 0);
    assert.equal(r7.rest.length, 0);
  });

  test('ping/pong/close opcodes round-trip', () => {
    for (const opcode of [8, 9, 10]) {
      const payload = Buffer.from('x');
      const frame = buildWsClientFrame(opcode, payload, MASK);
      assert.equal(frame[0], 0x80 | opcode);
      const { frames } = parseWsFrames(frame);
      assert.equal(frames[0]!.opcode, opcode);
      assert.deepEqual(frames[0]!.payload, payload);
    }
  });
});
// ---------------------------------------------------------------------------
// 4. fake.ts standard mode (no tape)
// ---------------------------------------------------------------------------

describe('fake.ts standard mode', () => {
  let dir: string;
  let child: ChildProcess;
  let port: number;

  before(async () => {
    dir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-fake-std-'));
    ensureCerts(dir);
    const started = await startFake(dir);
    child = started.child;
    port = started.port;
  });
  after(async () => {
    if (child) await stopFake(child);
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
  });

  test('LCU endpoints return 403 without auth, 200 with auth', async () => {
    const noAuth = await httpsReq(port, 'GET', '/lol-summoner/v1/current-summoner');
    assert.equal(noAuth.status, 403);
    const badAuth = await httpsReq(port, 'GET', '/lol-summoner/v1/current-summoner', undefined, { authorization: 'Basic wrong' });
    assert.equal(badAuth.status, 403);
    const good = await httpsReq(port, 'GET', '/lol-summoner/v1/current-summoner', undefined, { authorization: FAKE_AUTH });
    assert.equal(good.status, 200);
    assert.equal(good.json!.summonerId, 42);
    assert.equal(good.json!.gameName, 'Tester');
  });

  test('/_do/select, hover, lock, foe, game drive champ select state', async () => {
    let r = await httpsReq(port, 'GET', '/_do/select');
    assert.equal(r.status, 200);
    assert.equal(r.json!.phase, 'ChampSelect');
    r = await httpsReq(port, 'GET', '/lol-champ-select/v1/session', undefined, { authorization: FAKE_AUTH });
    assert.equal(r.status, 200);
    assert.equal((r.json!.timer as { phase: string }).phase, 'BAN_PICK');
    r = await httpsReq(port, 'GET', '/_do/hover?c=266');
    assert.equal(r.json!.champ, 266);
    r = await httpsReq(port, 'GET', '/lol-champ-select/v1/session', undefined, { authorization: FAKE_AUTH });
    assert.equal((r.json!.myTeam as { championId: number }[])[0]!.championId, 266);
    r = await httpsReq(port, 'GET', '/_do/lock');
    assert.equal(r.status, 200);
    r = await httpsReq(port, 'GET', '/lol-champ-select/v1/session', undefined, { authorization: FAKE_AUTH });
    assert.equal((r.json!.actions as { completed: boolean }[][])[1]![0]!.completed, true);
    r = await httpsReq(port, 'GET', '/_do/foe?c=122');
    assert.equal(r.status, 200);
    r = await httpsReq(port, 'GET', '/lol-champ-select/v1/session', undefined, { authorization: FAKE_AUTH });
    assert.equal((r.json!.theirTeam as unknown[]).length, 1);
    assert.equal((r.json!.theirTeam as { championId: number }[])[0]!.championId, 122);
    r = await httpsReq(port, 'GET', '/_do/game');
    assert.equal(r.json!.phase, 'InProgress');
    r = await httpsReq(port, 'GET', '/lol-gameflow/v1/gameflow-phase', undefined, { authorization: FAKE_AUTH });
    assert.equal(r.json, 'InProgress');
  });

  test('/_do/reset brings back everything the other steps change', async () => {
    const auth = { authorization: FAKE_AUTH };
    const get = async (p: string) => (await httpsReq(port, 'GET', p, undefined, auth)).json;
    // What a Locket that connects gets to know, besides what the steps themselves answer.
    const all = async () => {
      const { log: _, ...state } = (await httpsReq(port, 'GET', '/_do/state')).json!;
      const seen = [state, await get('/lol-perks/v1/inventory'), await get('/lol-gameflow/v1/session')];
      await httpsReq(port, 'GET', '/_do/select');
      seen.push((await get('/lol-champ-select/v1/session'))!);
      await httpsReq(port, 'GET', '/_do/game');
      seen.push((await httpsReq(port, 'GET', '/liveclientdata/allgamedata')).json!);
      return seen;
    };
    await httpsReq(port, 'GET', '/_do/reset');
    const before = await all();
    await httpsReq(port, 'POST', '/_do/tape', { lines: [{ t: 0, kind: 'rest', path: '/lol-ranked/v1/current-ranked-stats', status: 200, data: 'tape' }] });
    await httpsReq(port, 'POST', '/lol-perks/v1/pages', { name: 'Another', selectedPerkIds: [1], current: true }, auth);
    await httpsReq(port, 'PUT', '/lol-item-sets/v1/item-sets/42/sets', { itemSets: [] }, auth);
    await httpsReq(port, 'PATCH', '/lol-champ-select/v1/session/my-selection', { spell1Id: 1, spell2Id: 2 }, auth);
    for (const s of ['swift', 'select?mode=ARAM&pos=middle&ban', 'hover?c=145', 'foe?c=222', 'mates?c=64,51', 'turn?for=ban', 'wants?c=64', 'gone?c=1', 'lock', 'found?said=Declined', 'full', 'norunes', 'ten', 'start?lane=jungle&late', 'close'])
      await httpsReq(port, 'GET', '/_do/' + s);
    await httpsReq(port, 'PATCH', '/lol-champ-select/v1/session/actions/2', { championId: 1, completed: true }, auth);
    const lockfile = path.join(dir, 'League', 'lockfile');
    assert.ok(!fs.existsSync(lockfile), 'League is closed');
    const r = await httpsReq(port, 'GET', '/_do/reset');
    assert.ok(fs.existsSync(lockfile), 'League is open again');
    assert.deepEqual(r.json!.log, []);
    assert.notEqual(await get('/lol-ranked/v1/current-ranked-stats'), 'tape');
    assert.equal((await httpsReq(port, 'POST', '/lol-perks/v1/pages', { name: 'In again', selectedPerkIds: [] }, auth)).status, 200, 'runes are taken again');
    await httpsReq(port, 'GET', '/_do/reset');
    assert.deepEqual(await all(), before);
    await httpsReq(port, 'GET', '/_do/reset');
  });

  test('/_do/swap?pos= changes your lane', async () => {
    await httpsReq(port, 'GET', '/_do/select?pos=top');
    let r = await httpsReq(port, 'GET', '/_do/swap?pos=middle');
    assert.equal(r.status, 200);
    r = await httpsReq(port, 'GET', '/lol-champ-select/v1/session', undefined, { authorization: FAKE_AUTH });
    assert.equal((r.json!.myTeam as { assignedPosition: string }[])[0]!.assignedPosition, 'middle');
  });

  test('/liveclientdata/allgamedata and /liveclientdata/activeplayer answer in game', async () => {
    await httpsReq(port, 'GET', '/_do/select');
    await httpsReq(port, 'GET', '/_do/game');
    const all = await httpsReq(port, 'GET', '/liveclientdata/allgamedata');
    assert.equal(all.status, 200);
    assert.ok(all.json!.activePlayer, 'has activePlayer');
    assert.ok(Array.isArray(all.json!.allPlayers), 'has allPlayers');
    assert.ok(all.json!.events && Array.isArray((all.json!.events as { Events: unknown[] }).Events), 'has events.Events');
    assert.ok(all.json!.gameData, 'has gameData');
    const active = await httpsReq(port, 'GET', '/liveclientdata/activeplayer');
    assert.equal(active.status, 200);
    assert.ok(typeof active.json!.currentGold === 'number');
    await httpsReq(port, 'GET', '/_do/select');
    const notInGame = await httpsReq(port, 'GET', '/liveclientdata/allgamedata');
    assert.equal(notInGame.status, 404);
  });

  test('POST/GET/DELETE /lol-perks/v1/pages work', async () => {
    const auth = { authorization: FAKE_AUTH };
    let r = await httpsReq(port, 'GET', '/lol-perks/v1/pages', undefined, auth);
    assert.equal(r.status, 200);
    const initialCount = (r.json as unknown as unknown[]).length;
    assert.ok(initialCount >= 1);
    r = await httpsReq(port, 'POST', '/lol-perks/v1/pages', { name: 'Test Page', selectedPerkIds: [1, 2, 3] }, auth);
    assert.equal(r.status, 200);
    assert.equal(r.json!.name, 'Test Page');
    assert.ok((r.json!.id as number) >= 100, 'assigned an id');
    const newId = r.json!.id as number;
    r = await httpsReq(port, 'GET', '/lol-perks/v1/pages', undefined, auth);
    assert.equal((r.json as unknown as unknown[]).length, initialCount + 1);
    assert.ok((r.json as unknown as { id: number }[]).some((p) => p.id === newId));
    r = await httpsReq(port, 'DELETE', `/lol-perks/v1/pages/${newId}`, undefined, auth);
    assert.equal(r.status, 204);
    r = await httpsReq(port, 'GET', '/lol-perks/v1/pages', undefined, auth);
    assert.equal((r.json as unknown as unknown[]).length, initialCount);
    assert.ok(!(r.json as unknown as { id: number }[]).some((p) => p.id === newId));
  });

  test('numeric summonerId item-sets route works', async () => {
    const auth = { authorization: FAKE_AUTH };
    let r = await httpsReq(port, 'PUT', '/lol-item-sets/v1/item-sets/1000/sets', { accountId: 1000, itemSets: [{ title: 'locket set' }] }, auth);
    assert.equal(r.status, 201);
    r = await httpsReq(port, 'GET', '/lol-item-sets/v1/item-sets/1000/sets', undefined, auth);
    assert.equal(r.status, 200);
    assert.equal((r.json!.itemSets as { title: string }[])[0]!.title, 'locket set');
  });

  test('WS emits work: client receives champ-select session events', async () => {
    const ws = new TestWsClient(port, FAKE_AUTH);
    await ws.connect();
    try {
      await httpsReq(port, 'GET', '/_do/select');
      await new Promise((r) => setTimeout(r, 100));
      await httpsReq(port, 'GET', '/_do/hover?c=266');
      await new Promise((r) => setTimeout(r, 200));
      const msgs = ws.messages() as [number, string, { uri: string; eventType: string; data: Record<string, unknown> }][];
      assert.ok(msgs.length >= 1, 'received at least one WS message');
      const sessionMsgs = msgs.filter((m) => Array.isArray(m) && m[2] && m[2].uri === '/lol-champ-select/v1/session');
      assert.ok(sessionMsgs.length >= 1, 'received champ-select session event');
      const last = sessionMsgs[sessionMsgs.length - 1]![2];
      assert.equal(last.eventType, 'Update');
      assert.equal((last.data.myTeam as { championId: number }[])[0]!.championId, 266);
      const phaseMsgs = msgs.filter((m) => Array.isArray(m) && m[2] && m[2].uri === '/lol-gameflow/v1/gameflow-phase');
      assert.ok(phaseMsgs.length >= 1, 'received gameflow-phase event');
    } finally {
      ws.close();
    }
  });

  test('WS upgrade rejected without auth', async () => {
    await assert.rejects(new TestWsClient(port, 'Basic wrong').connect(), /upgrade failed/i);
  });
});
// ---------------------------------------------------------------------------
// 5. fake.ts tape replay at 1x and 10x + backwards compatibility
// ---------------------------------------------------------------------------

describe('fake.ts tape replay', () => {
  let dir: string;
  const children: ChildProcess[] = [];
  let tapePath: string;

  function buildTape(): string {
    let now = 100000;
    const stream = memoryStream();
    const rec = new Recorder({ clock: () => now, stream, mode: 'lcu+live' });
    now = 100000;
    rec.rest('/lol-gameflow/v1/gameflow-phase', 200, 'None');
    rec.rest('/lol-summoner/v1/current-summoner', 200, { puuid: 'real-puuid-a', gameName: 'RealPlayerA', summonerId: 111, accountId: 222 });
    now = 100100;
    rec.rest('/lol-gameflow/v1/gameflow-phase', 200, 'ChampSelect');
    rec.rest('/lol-champ-select/v1/session', 200, {
      timer: { phase: 'BAN_PICK' },
      myTeam: [{ cellId: 1, championId: 266, puuid: 'real-puuid-a', summonerName: 'RealPlayerA#EUW' }],
      theirTeam: [{ cellId: 6, championId: 122, puuid: 'real-puuid-b', summonerName: 'RealPlayerB#EUW' }],
      actions: [[{ id: 1, actorCellId: 1, type: 'pick', championId: 266, completed: false }]],
    });
    rec.ws('/lol-gameflow/v1/gameflow-phase', 'Update', 'ChampSelect');
    rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' }, myTeam: [{ championId: 266, puuid: 'real-puuid-a' }] });
    now = 100200;
    rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' }, myTeam: [{ championId: 266, puuid: 'real-puuid-a' }], actions: [[{ id: 1, type: 'pick', championId: 266, completed: true }]] });
    rec.ws('/lol-champ-select/v1/session', 'Update', { timer: { phase: 'BAN_PICK' }, myTeam: [{ championId: 266, puuid: 'real-puuid-a' }], actions: [[{ id: 1, type: 'pick', championId: 266, completed: true }]] });
    now = 100300;
    rec.ws('/lol-champ-select/v1/session', 'Update', { payload: 'A'.repeat(70000), championId: 266, nested: { deep: [1, 2, 3] } });
    now = 100400;
    rec.rest('/lol-gameflow/v1/gameflow-phase', 200, 'InProgress');
    rec.live('/liveclientdata/allgamedata', 200, {
      activePlayer: { puuid: 'real-puuid-a', riotIdGameName: 'RealPlayerA', currentGold: 500, level: 3 },
      allPlayers: [
        { puuid: 'real-puuid-a', riotIdGameName: 'RealPlayerA', rawChampionName: 'game_character_displayname_Aatrox', team: 'ORDER', position: 'TOP', items: [{ itemID: 1055, count: 1, slot: 0 }], scores: { creepScore: 30 } },
        { puuid: 'real-puuid-b', riotIdGameName: 'RealPlayerB', rawChampionName: 'game_character_displayname_Darius', team: 'CHAOS', position: 'TOP', items: [], scores: { creepScore: 25 } },
      ],
      events: { Events: [{ EventName: 'GameStart', EventTime: 0 }, { EventName: 'ChampionKill', EventTime: 200, KillerName: 'RealPlayerB', VictimName: 'RealPlayerA' }] },
      gameData: { gameTime: 300, gameMode: 'CLASSIC', mapNumber: 11 },
    });
    rec.ws('/lol-gameflow/v1/gameflow-phase', 'Update', 'InProgress');
    now = 100500;
    rec.live('/liveclientdata/allgamedata', 200, {
      activePlayer: { puuid: 'real-puuid-a', riotIdGameName: 'RealPlayerA', currentGold: 850, level: 6 },
      allPlayers: [
        { puuid: 'real-puuid-a', riotIdGameName: 'RealPlayerA', rawChampionName: 'game_character_displayname_Aatrox', team: 'ORDER', position: 'TOP', items: [{ itemID: 1055, count: 1, slot: 0 }, { itemID: 3078, count: 1, slot: 1 }], scores: { creepScore: 60 } },
        { puuid: 'real-puuid-b', riotIdGameName: 'RealPlayerB', rawChampionName: 'game_character_displayname_Darius', team: 'CHAOS', position: 'TOP', items: [], scores: { creepScore: 55 } },
      ],
      events: { Events: [{ EventName: 'GameStart', EventTime: 0 }, { EventName: 'DragonKill', EventTime: 300, KillerName: 'RealPlayerA', DragonType: 'Hextech' }] },
      gameData: { gameTime: 492, gameMode: 'CLASSIC', mapNumber: 11 },
    });
    now = 100600;
    rec.rest('/lol-champ-select/v1/session', 404);
    rec.live('/liveclientdata/allgamedata', 200, {
      activePlayer: { puuid: 'real-puuid-a', riotIdGameName: 'RealPlayerA', currentGold: 1200, level: 8 },
      allPlayers: [{ puuid: 'real-puuid-a', riotIdGameName: 'RealPlayerA', rawChampionName: 'game_character_displayname_Aatrox', team: 'ORDER', position: 'TOP', items: [], scores: { creepScore: 90 } }],
      events: { Events: [{ EventName: 'BaronKill', EventTime: 1280, KillerName: 'RealPlayerA' }] },
      gameData: { gameTime: 700, gameMode: 'CLASSIC', mapNumber: 11 },
    });
    return stream.content;
  }

  before(() => {
    dir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-fake-tape-'));
    ensureCerts(dir);
    tapePath = path.join(dir, 'tape.jsonl');
    fs.writeFileSync(tapePath, buildTape());
    const content = fs.readFileSync(tapePath, 'utf8');
    assert.ok(!content.includes('real-puuid-a'), 'tape leaked puuid');
    assert.ok(!content.includes('RealPlayerA'), 'tape leaked gameName');
    assert.ok(!content.includes('RealPlayerB'), 'tape leaked gameName');
  });

  after(async () => {
    for (const c of children) await stopFake(c);
    if (dir) fs.rmSync(dir, { recursive: true, force: true });
  });

  async function waitTapeDone(port: number, timeoutMs = 5000) {
    const from = Date.now();
    while (Date.now() - from < timeoutMs) {
      const r = await httpsReq(port, 'GET', '/_do/state');
      const tape = r.json!.tape as { done?: boolean } | null;
      if (tape && tape.done) return tape;
      await new Promise((r2) => setTimeout(r2, 20));
    }
    const r = await httpsReq(port, 'GET', '/_do/state');
    return r.json!.tape as { done?: boolean };
  }

  test('1x speed: replays ~600ms tape in real time with all states applied', async () => {
    const { child: c, port: p } = await startFake(dir, { tape: tapePath, speed: 1 });
    children.push(c);
    try {
      const wallStart = Date.now();
      const ws = new TestWsClient(p, FAKE_AUTH);
      await ws.connect();
      const tape = await waitTapeDone(p, 5000);
      const elapsed = Date.now() - wallStart;
      assert.ok(tape.done, 'tape finished');
      assert.ok(elapsed >= 450, `1x replay took ${elapsed}ms, expected >= 450ms`);
      assert.ok(elapsed < 4000, `1x replay took ${elapsed}ms, expected well under 4s`);
      const auth = { authorization: FAKE_AUTH };
      let r = await httpsReq(p, 'GET', '/lol-gameflow/v1/gameflow-phase', undefined, auth);
      assert.equal(r.json, 'InProgress');
      r = await httpsReq(p, 'GET', '/lol-summoner/v1/current-summoner', undefined, auth);
      assert.equal(r.status, 200);
      assert.equal(r.json!.puuid, 'p-0');
      assert.equal(r.json!.gameName, 'Player0');
      assert.equal(r.json!.summonerId, 1000);
      assert.equal(r.json!.accountId, 2000);
      r = await httpsReq(p, 'GET', '/lol-champ-select/v1/session', undefined, auth);
      assert.equal(r.status, 404);
      r = await httpsReq(p, 'GET', '/liveclientdata/allgamedata');
      assert.equal(r.status, 200);
      assert.equal((r.json!.gameData as { gameTime: number }).gameTime, 700);
      assert.equal((r.json!.activePlayer as { currentGold: number }).currentGold, 1200);
      assert.equal((r.json!.activePlayer as { puuid: string }).puuid, 'p-0');
      assert.equal((r.json!.events as { Events: { EventName: string }[] }).Events[0]!.EventName, 'BaronKill');
      assert.equal((r.json!.events as { Events: { KillerName: string }[] }).Events[0]!.KillerName, 'Player0');
      r = await httpsReq(p, 'GET', '/liveclientdata/activeplayer');
      assert.equal(r.status, 200);
      assert.equal(r.json!.currentGold, 1200);
      assert.equal(r.json!.level, 8);
      const msgs = ws.messages() as [number, string, { uri: string; data: Record<string, unknown> }][];
      const wsEvents = msgs.filter((m) => Array.isArray(m) && m[2] && m[2].uri);
      const uris = wsEvents.map((m) => m[2].uri);
      assert.ok(uris.includes('/lol-gameflow/v1/gameflow-phase'));
      assert.ok(uris.filter((u) => u === '/lol-champ-select/v1/session').length >= 3);
      const bigMsg = wsEvents.find((m) => m[2].uri === '/lol-champ-select/v1/session' && m[2].data && typeof m[2].data.payload === 'string' && (m[2].data.payload as string).length === 70000);
      assert.ok(bigMsg, 'received the >70KB WS payload intact');
      assert.equal(bigMsg![2].data.payload, 'A'.repeat(70000));
      assert.equal(bigMsg![2].data.championId, 266);
      r = await httpsReq(p, 'PUT', '/lol-item-sets/v1/item-sets/1000/sets', { accountId: 7, itemSets: [{ title: 'locket set' }] }, auth);
      assert.equal(r.status, 201);
      r = await httpsReq(p, 'POST', '/lol-perks/v1/pages', { name: 'locket page', selectedPerkIds: [1] }, auth);
      assert.equal(r.status, 200);
      ws.close();
    } finally {
      await stopFake(c);
    }
  });

  test('10x speed via CLI: same tape completes dramatically faster', async () => {
    const { child: c, port: p } = await startFake(dir, { tape: tapePath, speed: 10 });
    children.push(c);
    try {
      const wallStart = Date.now();
      const tape = await waitTapeDone(p, 5000);
      const elapsed = Date.now() - wallStart;
      assert.ok(tape.done, 'tape finished');
      assert.ok(elapsed < 300, `10x replay took ${elapsed}ms, expected < 300ms`);
      const auth = { authorization: FAKE_AUTH };
      let r = await httpsReq(p, 'GET', '/lol-gameflow/v1/gameflow-phase', undefined, auth);
      assert.equal(r.json, 'InProgress');
      r = await httpsReq(p, 'GET', '/lol-summoner/v1/current-summoner', undefined, auth);
      assert.equal(r.json!.puuid, 'p-0');
      r = await httpsReq(p, 'GET', '/liveclientdata/allgamedata');
      assert.equal(r.status, 200);
      assert.equal((r.json!.gameData as { gameTime: number }).gameTime, 700);
      assert.equal((r.json!.activePlayer as { currentGold: number }).currentGold, 1200);
      r = await httpsReq(p, 'GET', '/lol-champ-select/v1/session', undefined, auth);
      assert.equal(r.status, 404);
    } finally {
      await stopFake(c);
    }
  });

  test('10x speed via /_do/tape?file=...&speed=10', async () => {
    const { child: c, port: p } = await startFake(dir);
    children.push(c);
    try {
      let r = await httpsReq(p, 'GET', '/_do/select');
      assert.equal(r.json!.phase, 'ChampSelect');
      const wallStart = Date.now();
      r = await httpsReq(p, 'GET', `/_do/tape?file=${encodeURIComponent(tapePath)}&speed=10`);
      assert.equal(r.status, 200);
      assert.ok(r.json!.tape, 'tape loaded');
      assert.equal((r.json!.tape as { speed: number }).speed, 10);
      const tape = await waitTapeDone(p, 5000);
      const elapsed = Date.now() - wallStart;
      assert.ok(tape.done, 'tape finished');
      assert.ok(elapsed < 300, `10x via /_do/tape took ${elapsed}ms`);
      const auth = { authorization: FAKE_AUTH };
      r = await httpsReq(p, 'GET', '/lol-gameflow/v1/gameflow-phase', undefined, auth);
      assert.equal(r.json, 'InProgress');
      r = await httpsReq(p, 'GET', '/liveclientdata/allgamedata');
      assert.equal((r.json!.gameData as { gameTime: number }).gameTime, 700);
    } finally {
      await stopFake(c);
    }
  });

  test('/_do/replay controls: pause, resume, step, restart, speed, clear', async () => {
    const { child: c, port: p } = await startFake(dir);
    children.push(c);
    try {
      const auth = { authorization: FAKE_AUTH };
      let r = await httpsReq(p, 'GET', `/_do/tape?file=${encodeURIComponent(tapePath)}&speed=1&paused=1`);
      assert.equal(r.status, 200);
      assert.equal((r.json!.tape as { playing: boolean }).playing, false);
      assert.equal((r.json!.tape as { index: number }).index, 0);
      r = await httpsReq(p, 'GET', '/_do/replay?action=step');
      assert.equal((r.json!.tape as { index: number }).index, 1);
      r = await httpsReq(p, 'GET', '/lol-gameflow/v1/gameflow-phase', undefined, auth);
      assert.equal(r.json, 'None');
      for (let i = 0; i < 3; i++) await httpsReq(p, 'GET', '/_do/replay?action=step');
      r = await httpsReq(p, 'GET', '/_do/state');
      assert.ok((r.json!.tape as { index: number }).index >= 4);
      r = await httpsReq(p, 'GET', '/_do/replay?action=resume');
      assert.equal((r.json!.tape as { playing: boolean }).playing, true);
      await new Promise((r2) => setTimeout(r2, 50));
      r = await httpsReq(p, 'GET', '/_do/replay?action=pause');
      assert.equal((r.json!.tape as { playing: boolean }).playing, false);
      const pausedIndex = (r.json!.tape as { index: number }).index;
      await new Promise((r2) => setTimeout(r2, 100));
      r = await httpsReq(p, 'GET', '/_do/state');
      assert.equal((r.json!.tape as { index: number }).index, pausedIndex);
      r = await httpsReq(p, 'GET', '/_do/replay?speed=10');
      assert.equal((r.json!.tape as { speed: number }).speed, 10);
      await httpsReq(p, 'GET', '/_do/replay?action=resume');
      const tape = await waitTapeDone(p, 5000);
      assert.ok(tape.done);
      r = await httpsReq(p, 'GET', '/_do/replay?action=restart');
      assert.equal((r.json!.tape as { index: number }).index, 0);
      assert.equal((r.json!.tape as { playing: boolean }).playing, true);
      await httpsReq(p, 'GET', '/_do/replay?action=pause');
      r = await httpsReq(p, 'GET', '/_do/replay?action=clear');
      assert.equal(r.json!.tape, null);
      r = await httpsReq(p, 'GET', '/_do/select');
      assert.equal(r.status, 200);
      assert.equal(r.json!.phase, 'ChampSelect');
      r = await httpsReq(p, 'GET', '/_do/hover?c=266');
      assert.equal(r.json!.champ, 266);
      r = await httpsReq(p, 'GET', '/lol-champ-select/v1/session', undefined, auth);
      assert.equal(r.status, 200);
      assert.equal((r.json!.myTeam as { championId: number }[])[0]!.championId, 266);
      r = await httpsReq(p, 'GET', '/liveclientdata/allgamedata');
      assert.equal(r.status, 404);
      await httpsReq(p, 'GET', '/_do/game');
      r = await httpsReq(p, 'GET', '/liveclientdata/allgamedata');
      assert.equal(r.status, 200);
    } finally {
      await stopFake(c);
    }
  });

  test('tape replay serves recorded REST endpoints and accepts Locket writes', async () => {
    const { child: c, port: p } = await startFake(dir, { tape: tapePath, speed: 10 });
    children.push(c);
    try {
      await waitTapeDone(p, 5000);
      const auth = { authorization: FAKE_AUTH };
      let r = await httpsReq(p, 'GET', '/lol-summoner/v1/current-summoner', undefined, auth);
      assert.equal(r.status, 200);
      assert.equal(r.json!.gameName, 'Player0');
      assert.equal(r.json!.puuid, 'p-0');
      assert.equal(r.json!.summonerId, 1000);
      assert.equal(r.json!.accountId, 2000);
      r = await httpsReq(p, 'PUT', '/lol-item-sets/v1/item-sets/1000/sets', { accountId: 1000, itemSets: [{ title: 'locket: top' }] }, auth);
      assert.equal(r.status, 201);
      r = await httpsReq(p, 'GET', '/lol-item-sets/v1/item-sets/1000/sets', undefined, auth);
      assert.equal(r.status, 200);
      assert.equal((r.json!.itemSets as { title: string }[])[0]!.title, 'locket: top');
      r = await httpsReq(p, 'POST', '/lol-perks/v1/pages', { name: 'locket: Aatrox', selectedPerkIds: [8112] }, auth);
      assert.equal(r.status, 200);
      assert.equal(r.json!.name, 'locket: Aatrox');
      r = await httpsReq(p, 'GET', '/lol-champ-select/v1/session', undefined, auth);
      assert.equal(r.status, 404);
      r = await httpsReq(p, 'GET', '/lol-gameflow/v1/session', undefined, auth);
      assert.equal(r.status, 200);
    } finally {
      await stopFake(c);
    }
  });
});
// ---------------------------------------------------------------------------
// 6. calibrate-hud.ts
// ---------------------------------------------------------------------------

describe('calibrate-hud.ts', () => {
  describe('parseGameCfg', () => {
    test('parses Width, Height, WindowMode, GlobalScale from game.cfg text', () => {
      const cfg = ['Width=1920', 'Height=1080', 'WindowMode=2', 'GlobalScale=0.6732', 'MirroredScoreboard=0'].join('\r\n');
      const out = parseGameCfg(cfg, '', false);
      assert.equal(out.width, 1920);
      assert.equal(out.height, 1080);
      assert.equal(out.windowMode, '2');
      assert.equal(out.globalScale, 0.6732);
      assert.equal(out.mirroredScoreboard, false);
    });

    test('explicit GlobalScale=0.0000 yields 0.0, not undefined', () => {
      const out = parseGameCfg('Width=2560\nHeight=1440\nGlobalScale=0.0000', '', false);
      assert.equal(out.globalScale, 0.0);
      assert.strictEqual(out.globalScale, 0);
    });

    test('missing GlobalScale defaults to 0.0', () => {
      assert.equal(parseGameCfg('Width=1920\nHeight=1080', '', false).globalScale, 0.0);
    });

    test('MirroredScoreboard=1 is true, anything else false', () => {
      assert.equal(parseGameCfg('MirroredScoreboard=1', '', false).mirroredScoreboard, true);
      assert.equal(parseGameCfg('MirroredScoreboard=0', '', false).mirroredScoreboard, false);
      assert.equal(parseGameCfg('', '', false).mirroredScoreboard, false);
    });

    test('PersistedSettings.json newer wins for GlobalScale and MirroredScoreboard', () => {
      const cfg = 'GlobalScale=0.5\nMirroredScoreboard=0\nWidth=1920\nHeight=1080';
      const persisted = '"GlobalScale": {"value": "0.8"}\n"MirroredScoreboard": {"value": "1"}';
      const newer = parseGameCfg(cfg, persisted, true);
      assert.equal(newer.globalScale, 0.8);
      assert.equal(newer.mirroredScoreboard, true);
      assert.equal(newer.width, 1920);
      assert.equal(newer.height, 1080);
      const older = parseGameCfg(cfg, persisted, false);
      assert.equal(older.globalScale, 0.5);
      assert.equal(older.mirroredScoreboard, false);
    });

    test('PersistedSettings.json fills in when game.cfg lacks the key', () => {
      const cfg = 'Width=1920\nHeight=1080';
      const persisted = '"GlobalScale": {"value": "0.6732"}';
      assert.equal(parseGameCfg(cfg, persisted, true).globalScale, 0.6732);
      assert.equal(parseGameCfg(cfg, persisted, false).globalScale, 0.6732);
    });

    test('Width/Height outside 200..20000 are rejected', () => {
      assert.equal(parseGameCfg('Width=100\nHeight=1080', '', false).width, undefined);
      assert.equal(parseGameCfg('Width=1920\nHeight=99999', '', false).height, undefined);
      assert.equal(parseGameCfg('Width=abc\nHeight=1080', '', false).width, undefined);
    });

    test('empty input yields defaults', () => {
      const out = parseGameCfg('', '', false);
      assert.equal(out.width, undefined);
      assert.equal(out.height, undefined);
      assert.equal(out.windowMode, undefined);
      assert.equal(out.globalScale, 0.0);
      assert.equal(out.mirroredScoreboard, false);
    });
  });

  describe('readLeagueConfig', () => {
    let dir: string;
    before(() => { dir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-hud-cfg-')); });
    after(() => { fs.rmSync(dir, { recursive: true, force: true }); });

    test('reads Config/game.cfg and Config/PersistedSettings.json with mtime precedence', () => {
      const cfgDir = path.join(dir, 'Config');
      fs.mkdirSync(cfgDir, { recursive: true });
      const cfgPath = path.join(cfgDir, 'game.cfg');
      const perPath = path.join(cfgDir, 'PersistedSettings.json');
      fs.writeFileSync(cfgPath, 'Width=2560\nHeight=1440\nWindowMode=1\nGlobalScale=0.5\nMirroredScoreboard=0\n');
      fs.writeFileSync(perPath, '"GlobalScale": {"value": "1.0"}\n"MirroredScoreboard": {"value": "1"}');
      const past = new Date(Date.now() - 10000);
      fs.utimesSync(cfgPath, past, past);
      const now = new Date();
      fs.utimesSync(perPath, now, now);
      const out = readLeagueConfig(dir);
      assert.equal(out.width, 2560);
      assert.equal(out.height, 1440);
      assert.equal(out.windowMode, '1');
      assert.equal(out.globalScale, 1.0);
      assert.equal(out.mirroredScoreboard, true);
      fs.utimesSync(perPath, past, past);
      fs.utimesSync(cfgPath, now, now);
      const out2 = readLeagueConfig(dir);
      assert.equal(out2.globalScale, 0.5);
      assert.equal(out2.mirroredScoreboard, false);
    });

    test('missing Config folder yields defaults without throwing', () => {
      const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-hud-empty-'));
      try {
        const out = readLeagueConfig(empty);
        assert.equal(out.width, undefined);
        assert.equal(out.globalScale, 0.0);
        assert.equal(out.mirroredScoreboard, false);
      } finally {
        fs.rmSync(empty, { recursive: true, force: true });
      }
    });
  });

  describe('readPngSize', () => {
    test('reads width/height from valid minimal PNG buffers', () => {
      assert.deepEqual(readPngSize(makePng(1920, 1080)), { width: 1920, height: 1080 });
      assert.deepEqual(readPngSize(makePng(2560, 1440)), { width: 2560, height: 1440 });
      assert.deepEqual(readPngSize(makePng(640, 720)), { width: 640, height: 720 });
      assert.deepEqual(readPngSize(makePng(3840, 2160)), { width: 3840, height: 2160 });
    });

    test('reads from a file path too', () => {
      const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-png-'));
      try {
        const p = path.join(dir, 'shot.png');
        fs.writeFileSync(p, makePng(1600, 900));
        assert.deepEqual(readPngSize(p), { width: 1600, height: 900 });
      } finally {
        fs.rmSync(dir, { recursive: true, force: true });
      }
    });

    test('throws on invalid data', () => {
      assert.throws(() => readPngSize(Buffer.alloc(0)), /not a valid PNG/);
      assert.throws(() => readPngSize(Buffer.from('not a png at all ........')), /not a valid PNG/);
      assert.throws(() => readPngSize(Buffer.alloc(10)), /not a valid PNG/);
      const bad = makePng(1, 1);
      bad[0] = 0x00;
      assert.throws(() => readPngSize(bad), /bad magic/);
      const bad2 = makePng(1, 1);
      bad2.write('XXXX', 12, 'ascii');
      assert.throws(() => readPngSize(bad2), /IHDR/);
    });
  });

  describe('profileId / parseProfileName', () => {
    test('profileId formats canonically', () => {
      assert.equal(profileId(1920, 1080, 0.0), '1920x1080@0.0000');
      assert.equal(profileId(1920, 1080, 0.5), '1920x1080@0.5000');
      assert.equal(profileId(1920, 1080, 0.6732), '1920x1080@0.6732');
      assert.equal(profileId(1920, 1080, 1.0), '1920x1080@1.0000');
      assert.equal(profileId(2560, 1440, 0.6732), '2560x1440@0.6732');
      assert.equal(profileId(1920, 1080, 0.6732, true), '1920x1080@0.6732-mirrored');
      assert.equal(profileId(1920, 1080, 0, true), '1920x1080@0.0000-mirrored');
    });

    test('parseProfileName accepts canonical and shorthand forms', () => {
      assert.deepEqual(parseProfileName('1920x1080@0.0000'), { width: 1920, height: 1080, globalScale: 0, mirrored: false });
      assert.deepEqual(parseProfileName('1920x1080@0.5'), { width: 1920, height: 1080, globalScale: 0.5, mirrored: false });
      assert.deepEqual(parseProfileName('1920x1080@0.6732'), { width: 1920, height: 1080, globalScale: 0.6732, mirrored: false });
      assert.deepEqual(parseProfileName('1920x1080@1'), { width: 1920, height: 1080, globalScale: 1, mirrored: false });
      assert.deepEqual(parseProfileName('1920x1080@1.0'), { width: 1920, height: 1080, globalScale: 1, mirrored: false });
      assert.deepEqual(parseProfileName('1920x1080@0.6732-mirrored'), { width: 1920, height: 1080, globalScale: 0.6732, mirrored: true });
      assert.deepEqual(parseProfileName('2560x1440@0.5-mirrored'), { width: 2560, height: 1440, globalScale: 0.5, mirrored: true });
    });

    test('parseProfileName rejects invalid names', () => {
      assert.equal(parseProfileName(''), null);
      assert.equal(parseProfileName('1920x1080'), null);
      assert.equal(parseProfileName('1920@0.5'), null);
      assert.equal(parseProfileName('axb@0.5'), null);
      assert.equal(parseProfileName('1920x1080@'), null);
      assert.equal(parseProfileName('1920x1080@abc'), null);
      assert.equal(parseProfileName('0x1080@0.5'), null);
      assert.equal(parseProfileName('1920x0@0.5'), null);
      assert.equal(parseProfileName('1920x1080@0.5-mirrored-extra'), null);
    });

    test('round-trips: parseProfileName(profileId(...)) preserves values', () => {
      const cases: [number, number, number, boolean][] = [
        [1920, 1080, 0.0, false], [1920, 1080, 0.5, false], [1920, 1080, 0.6732, false], [1920, 1080, 1.0, false],
        [1920, 1080, 0.6732, true], [2560, 1440, 0.0, true], [2560, 1440, 1.0, false], [640, 720, 0.5, false],
      ];
      for (const [w, h, scale, mirrored] of cases) {
        const id = profileId(w, h, scale, mirrored);
        const parsed = parseProfileName(id);
        assert.ok(parsed, `parseProfileName(${id}) returned null`);
        assert.equal(parsed.width, w);
        assert.equal(parsed.height, h);
        assert.ok(Math.abs(parsed.globalScale - scale) < 0.0001);
        assert.equal(parsed.mirrored, mirrored);
        assert.equal(profileId(parsed.width, parsed.height, parsed.globalScale, parsed.mirrored), id);
      }
    });
  });

  describe('tagBackground / discoverProfiles / matrixReport', () => {
    let dir: string;
    let leagueDir: string;
    before(() => {
      dir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-hud-seed-'));
      leagueDir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-hud-league-'));
      const cfgDir = path.join(leagueDir, 'Config');
      fs.mkdirSync(cfgDir, { recursive: true });
      fs.writeFileSync(path.join(cfgDir, 'game.cfg'), 'Width=1920\nHeight=1080\nWindowMode=2\nGlobalScale=0.6732\nMirroredScoreboard=0\n');
    });
    after(() => {
      fs.rmSync(dir, { recursive: true, force: true });
      fs.rmSync(leagueDir, { recursive: true, force: true });
    });

    test('tagBackground copies a PNG and writes meta.json', () => {
      const src = path.join(dir, 'capture.png');
      fs.writeFileSync(src, makePng(1920, 1080));
      const result = tagBackground({ src, scene: 'playing', seedDir: dir, leagueDir, globalScale: 0.6732, mirrored: false, source: 'game' });
      assert.equal(result.id, '1920x1080@0.6732');
      assert.ok(fs.existsSync(result.file));
      assert.deepEqual(readPngSize(result.file), { width: 1920, height: 1080 });
      const meta = JSON.parse(fs.readFileSync(path.join(dir, 'hud', result.id, 'meta.json'), 'utf8'));
      assert.equal(meta.width, 1920);
      assert.equal(meta.height, 1080);
      assert.equal(meta.globalScale, 0.6732);
      assert.equal(meta.mirroredScoreboard, false);
      assert.equal(meta.source, 'game');
      assert.equal(meta.windowMode, '2');
      assert.ok(meta.updatedAt);
    });

    test('tagBackground reads omitted fields from the League Config', () => {
      const src = path.join(dir, 'capture2.png');
      fs.writeFileSync(src, makePng(2560, 1440));
      const result = tagBackground({ src, scene: 'loading', seedDir: dir, leagueDir });
      assert.equal(result.id, '2560x1440@0.6732');
      assert.equal(result.meta.globalScale, 0.6732);
      assert.equal(result.meta.mirroredScoreboard, false);
      assert.equal(result.meta.width, 2560);
      assert.equal(result.meta.height, 1440);
    });

    test('tagBackground rejects unknown scenes', () => {
      const src = path.join(dir, 'capture3.png');
      fs.writeFileSync(src, makePng(1920, 1080));
      assert.throws(() => tagBackground({ src, scene: 'bogus', seedDir: dir, leagueDir }), /unknown scene/);
    });

    test('discoverProfiles finds meta.json profiles, folder-named profiles, ignores invalid dirs', () => {
      const hud = path.join(dir, 'hud');
      const manual = path.join(hud, '2560x1440@0.5');
      fs.mkdirSync(manual, { recursive: true });
      fs.writeFileSync(path.join(manual, 'tab.png'), makePng(2560, 1440));
      const metaDir = path.join(hud, 'my-custom-folder');
      fs.mkdirSync(metaDir, { recursive: true });
      fs.writeFileSync(path.join(metaDir, 'meta.json'), JSON.stringify({ width: 3840, height: 2160, globalScale: 1.0, mirroredScoreboard: true }));
      fs.writeFileSync(path.join(metaDir, 'late.png'), makePng(3840, 2160));
      fs.mkdirSync(path.join(hud, '1920x1080@9.9999'), { recursive: true });
      fs.writeFileSync(path.join(hud, 'not-a-dir.txt'), 'x');
      fs.mkdirSync(path.join(hud, 'random-stuff'), { recursive: true });
      fs.writeFileSync(path.join(hud, 'random-stuff', 'playing.png'), makePng(1, 1));
      const corrupt = path.join(hud, '800x600@0.25');
      fs.mkdirSync(corrupt, { recursive: true });
      fs.writeFileSync(path.join(corrupt, 'playing.png'), Buffer.from('not a png'));
      const profiles = discoverProfiles(dir);
      const ids = profiles.map((p) => p.id);
      assert.ok(ids.includes('1920x1080@0.6732'));
      assert.ok(ids.includes('2560x1440@0.5000'));
      assert.ok(ids.includes('3840x2160@1.0000-mirrored'));
      assert.ok(!ids.includes('1920x1080@9.9999'));
      assert.ok(!ids.some((i) => i.includes('random')));
      assert.ok(!ids.includes('800x600@0.2500'));
      assert.deepEqual(ids, [...ids].sort());
      const p1 = profiles.find((p) => p.id === '1920x1080@0.6732')!;
      assert.ok(p1.scenes.playing);
      const p2 = profiles.find((p) => p.id === '2560x1440@0.5000')!;
      assert.ok(p2.scenes.tab);
      assert.equal(p2.meta, null);
      const p3 = profiles.find((p) => p.id === '3840x2160@1.0000-mirrored')!;
      assert.ok(p3.scenes.late);
      assert.ok(p3.meta);
      assert.equal(p3.mirrored, true);
    });

    test('discoverProfiles returns empty array when hud/ is absent', () => {
      const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-hud-none-'));
      try {
        assert.deepEqual(discoverProfiles(empty), []);
      } finally {
        fs.rmSync(empty, { recursive: true, force: true });
      }
    });

    test('matrixReport summarizes profiles and missing scales', () => {
      const report = matrixReport(dir);
      assert.ok(report.includes('profile(s) under'));
      assert.ok(report.includes('1920x1080@0.6732'));
      assert.ok(report.includes('scales present:'));
      assert.ok(report.includes('recommended scales not yet captured: 0'));
      const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-hud-matrix-'));
      try {
        const emptyReport = matrixReport(empty);
        assert.ok(emptyReport.includes('0 profile(s)'));
        assert.ok(emptyReport.includes('(none)'));
        for (const s of DEFAULT_SCALES) assert.ok(emptyReport.includes(String(s)));
      } finally {
        fs.rmSync(empty, { recursive: true, force: true });
      }
    });

    test('SCENES and DEFAULT_SCALES exports match expectations', () => {
      assert.deepEqual(SCENES, ['loading', 'playing', 'tab', 'late', 'late-tab']);
      assert.deepEqual(DEFAULT_SCALES, [0.0, 0.5, 0.6732, 1.0]);
    });
  });
});
