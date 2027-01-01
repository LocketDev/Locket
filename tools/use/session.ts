// Starting and talking to the one `daemon.ts` session of this worktree, for cli.ts and chaos-sweep.ts.
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { spawn, execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
export const ROOT = path.resolve(HERE, '../..');
export const USE_DIR = path.join(ROOT, 'target', 'x', 'use');
export const SESSION = path.join(USE_DIR, 'session.json');
export const DAEMON_LOG = path.join(USE_DIR, 'daemon.log');

export interface Session {
  port: number;
  daemonPid: number;
  appPid: number;
  mode: string;
  size: string;
  lcuPort: number | null;
  opggPort: number;
  startedAt: number;
}

export interface Answer {
  status: number;
  json: Record<string, unknown>;
}

export function readSession(): Session | null {
  try {
    return JSON.parse(fs.readFileSync(SESSION, 'utf8'));
  } catch {
    return null;
  }
}

export function post(port: number, endpoint: string, payload: Record<string, unknown> = {}, timeoutMs = 25000): Promise<Answer> {
  return new Promise((resolve, reject) => {
    const data = JSON.stringify(payload);
    const req = http.request(
      {
        host: '127.0.0.1',
        port,
        path: endpoint,
        method: endpoint === '/status' ? 'GET' : 'POST',
        headers: endpoint === '/status' ? {} : { 'content-type': 'application/json', 'content-length': Buffer.byteLength(data) },
      },
      (res) => {
        let body = '';
        res.on('data', (d) => (body += d));
        res.on('end', () => {
          let json: Record<string, unknown>;
          try {
            json = JSON.parse(body || '{}');
          } catch {
            json = { raw: body };
          }
          resolve({ status: res.statusCode ?? 0, json });
        });
      },
    );
    req.on('error', reject);
    req.setTimeout(timeoutMs, () => req.destroy(new Error('session request timed out')));
    if (endpoint !== '/status') req.write(data);
    req.end();
  });
}

/** The status of the session that's up, if one is. What a dead one left behind is removed. */
export async function running(): Promise<Record<string, unknown> | null> {
  const s = readSession();
  if (!s) return null;
  try {
    const st = await post(s.port, '/status', {}, 1500);
    if (st.status === 200) return st.json;
  } catch (e) {
    // One that's only slow to answer keeps its file.
    if ((e as NodeJS.ErrnoException).code === 'ECONNREFUSED') fs.rmSync(SESSION, { force: true });
  }
  return null;
}

/** Starts a session, on the hidden desktop unless told otherwise, and waits until it answers. It ends by itself after `ms`. */
export async function startSession(o: { exe: string; args: string[]; ms: number; hidden?: boolean }): Promise<Record<string, unknown>> {
  fs.mkdirSync(USE_DIR, { recursive: true });
  fs.writeFileSync(DAEMON_LOG, '');
  const args = [path.join(HERE, 'daemon.ts'), '--exe', o.exe, '--session', SESSION, ...o.args];
  if (o.hidden === false) {
    const log = fs.openSync(DAEMON_LOG, 'a');
    spawn('node', args, { cwd: ROOT, stdio: ['ignore', log, log], detached: true }).unref();
    fs.closeSync(log);
  } else
    execFileSync('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(HERE, 'launch.ps1'), 'node', ...args], {
      cwd: ROOT,
      stdio: 'ignore',
      env: { ...process.env, LOCKET_HIDDEN_MS: String(o.ms) },
    });

  const deadline = Date.now() + 25000;
  while (true) {
    const st = await running();
    if (st) return st;
    const log = fs.readFileSync(DAEMON_LOG, 'utf8').slice(-800);
    if (log.includes('daemon fatal')) throw new Error(`could not start a session. ${log}`);
    if (Date.now() > deadline) throw new Error(`timed out starting session. See ${DAEMON_LOG}\n${log}`);
    await new Promise((r) => setTimeout(r, 200));
  }
}
