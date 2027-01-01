// Where the time goes, from the file LOCKET_OTEL_FILE names (src/otel.rs): `node tools/e2e/trace.ts target/x/trace.jsonl`.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

type Word = string | number | boolean;
interface Attr { key: string; value: { stringValue?: string; intValue?: string; boolValue?: boolean } }
interface Raw { spanId: string; parentSpanId?: string; name: string; startTimeUnixNano: string; endTimeUnixNano: string; attributes: Attr[]; status?: { message: string } }
interface Batch { resourceSpans: { resource: { attributes: Attr[] }; scopeSpans: { spans: Raw[] }[] }[] }

/** One span. Times are in milliseconds, and `self` is without what ran inside it. */
export interface Span { id: string; parent?: string; name: string; took: number; self: number; attrs: Record<string, Word>; failed?: string; pid: number; mode: string; root: string }
export interface Row { name: string; n: number; self: number; p50: number; p95: number; max: number; failed: number; waits: boolean }
export interface Asked { name: string; n: number; took: number; by: Record<string, number>; perProcess: number[] }

const attrs = (l: Attr[]): Record<string, Word> => Object.fromEntries(l.map(({ key, value: v }) => [key, v.stringValue ?? v.boolValue ?? Number(v.intValue)]));

export function read(text: string): Span[] {
  const all: Span[] = [];
  for (const line of text.split('\n')) {
    if (!line.trim()) continue;
    let batch: Batch;
    // A process that's ended in the middle of a line leaves half of it.
    try { batch = JSON.parse(line) as Batch; } catch { continue; }
    for (const r of batch.resourceSpans) {
      const of = attrs(r.resource.attributes);
      for (const s of r.scopeSpans.flatMap((x) => x.spans)) {
        const took = Number(BigInt(s.endTimeUnixNano) - BigInt(s.startTimeUnixNano)) / 1e6;
        all.push({ id: s.spanId, parent: s.parentSpanId, name: s.name, took, self: took, attrs: attrs(s.attributes), failed: s.status?.message, pid: Number(of['process.pid']), mode: String(of['locket.mode']), root: s.name });
      }
    }
  }
  const by = new Map(all.map((s) => [s.id, s]));
  for (const s of all) {
    const up = s.parent ? by.get(s.parent) : undefined;
    if (up) up.self = Math.max(0, up.self - s.took);
    for (let p = up; p; p = p.parent ? by.get(p.parent) : undefined) s.root = p.name;
  }
  return all;
}

const group = (all: Span[], key: (s: Span) => string): [string, Span[]][] => {
  const m = new Map<string, Span[]>();
  for (const s of all) { const k = key(s); const l = m.get(k); if (l) l.push(s); else m.set(k, [s]); }
  return [...m];
};
const sum = (l: number[]): number => l.reduce((a, b) => a + b, 0);
const at = (sorted: number[], q: number): number => sorted[Math.max(0, Math.ceil(sorted.length * q) - 1)] ?? 0;

/** The slowest first. Those that mostly wait come last, as they keep nobody busy. */
export function rows(all: Span[], key: (s: Span) => string): Row[] {
  return group(all, key)
    .map(([name, l]) => {
      const t = l.map((s) => s.took).sort((a, b) => a - b);
      return { name, n: l.length, self: sum(l.map((s) => s.self)), p50: at(t, 0.5), p95: at(t, 0.95), max: at(t, 1), failed: l.filter((s) => s.failed).length, waits: l.some((s) => s.attrs.waits === true) };
    })
    .sort((a, b) => Number(a.waits) - Number(b.waits) || b.self - a.self);
}

/** How often each thing was asked for, by what began it (`engine.import`, `engine.connect`…) and how often in each process. */
export function asked(all: Span[], name: string, key: (s: Span) => string): Asked[] {
  return group(all.filter((s) => s.name === name), key)
    .map(([name, l]) => ({ name, n: l.length, took: sum(l.map((s) => s.took)), by: Object.fromEntries(group(l, (s) => s.root).map(([k, v]) => [k, v.length])), perProcess: group(l, (s) => String(s.pid)).map((p) => p[1].length) }))
    .sort((a, b) => b.n - a.n);
}

export const busy = (all: Span[]): Span[] => all.filter((s) => s.attrs.waits !== true);

function print(all: Span[]): void {
  const ms = (n: number) => n.toFixed(1).padStart(9);
  const show = (title: string, l: Row[]) => {
    console.log(`\n${title.padEnd(34)}${'times'.padStart(6)}${'self ms'.padStart(10)}${'p50'.padStart(10)}${'p95'.padStart(10)}${'max'.padStart(10)}  failed`);
    for (const r of l) console.log(`${r.name.padEnd(34)}${String(r.n).padStart(6)} ${ms(r.self)} ${ms(r.p50)} ${ms(r.p95)} ${ms(r.max)}  ${r.failed || ''}${r.waits ? ' mostly waiting' : ''}`);
  };
  const processes = group(all, (s) => String(s.pid)).map(([, l]) => l[0]!.mode);
  console.log(`${all.length} spans, ${processes.length} processes (${group(all, (s) => s.mode).map(([m]) => `${processes.filter((p) => p === m).length} ${m}`).join(', ')})`);
  show('component', rows(busy(all), (s) => s.name.split('.')[0]!));
  show('part', rows(all, (s) => s.name));
  show('screen', rows(all.filter((s) => s.name === 'ui.view'), (s) => String(s.attrs.screen)));
  const list = (title: string, l: Asked[]) => {
    console.log(`\n${title}`);
    for (const a of l) console.log(`${String(a.n).padStart(5)} ${ms(a.took)} ms  ${a.name}  [${Object.entries(a.by).sort((x, y) => y[1] - x[1]).map(([k, n]) => `${k} ${n}`).join(', ')}]  most in one process ${Math.max(...a.perProcess)}`);
  };
  list('League was asked', asked(all, 'lcu.send', (s) => `${s.attrs['http.request.method']} ${s.attrs['http.route']}`));
  list('OP.GG was asked', asked(all, 'opgg.call', (s) => String(s.attrs.tool)));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const file = process.argv[2];
  if (!file) { console.error('Which file? node tools/e2e/trace.ts target/x/trace.jsonl'); process.exit(2); }
  print(read(fs.readFileSync(file, 'utf8')));
}
