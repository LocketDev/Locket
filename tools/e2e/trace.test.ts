import test from 'node:test';
import assert from 'node:assert/strict';
import { asked, busy, read, rows } from './trace.ts';

const line = (pid: number, spans: [id: string, parent: string | undefined, name: string, from: number, to: number, attributes?: object[]][]) =>
  JSON.stringify({
    resourceSpans: [{
      resource: { attributes: [{ key: 'process.pid', value: { intValue: String(pid) } }, { key: 'locket.mode', value: { stringValue: 'tray' } }] },
      scopeSpans: [{ spans: spans.map(([spanId, parentSpanId, name, a, b, attributes = []]) => ({ spanId, parentSpanId, name, startTimeUnixNano: `${1700000000000 + a}000000`, endTimeUnixNano: `${1700000000000 + b}000000`, attributes })) }],
    }],
  });
const pages = [{ key: 'http.request.method', value: { stringValue: 'GET' } }, { key: 'http.route', value: { stringValue: '/lol-perks/v1/pages' } }];
const waits = [{ key: 'waits', value: { boolValue: true } }];

test('time inside another span is counted once, also when it was written down first', () => {
  // The parent ends last, so it's in a later line than its children. The last line was cut off.
  const all = read([line(1, [['c', 'b', 'lcu.send', 20, 50, pages], ['b', 'a', 'lcu.set_runes', 10, 60]]), line(1, [['a', undefined, 'engine.import', 0, 100]]), '{"resourceSp'].join('\n'));
  assert.deepEqual(all.map((s) => [s.name, s.took, s.self, s.root]), [['lcu.send', 30, 30, 'engine.import'], ['lcu.set_runes', 50, 20, 'engine.import'], ['engine.import', 100, 50, 'engine.import']]);
  assert.deepEqual(rows(all, (s) => s.name.split('.')[0]!).map((r) => [r.name, r.n, r.self]), [['lcu', 2, 50], ['engine', 1, 50]]);
});

test('requests are counted by what began them and by process', () => {
  const all = read([line(1, [['a', undefined, 'engine.connect', 0, 9], ['b', 'a', 'lcu.send', 1, 2, pages]]), line(2, [['c', undefined, 'lcu.send', 0, 4, pages], ['d', undefined, 'lcu.send', 5, 6, pages]])].join('\n'));
  assert.deepEqual(asked(all, 'lcu.send', (s) => String(s.attrs['http.route'])), [{ name: '/lol-perks/v1/pages', n: 3, took: 6, by: { 'engine.connect': 1, 'lcu.send': 2 }, perProcess: [1, 2] }]);
});

test('what mostly waits never looks like the slowest', () => {
  const all = read(line(1, [['a', undefined, 'engine.get_ready', 0, 9000, waits], ['b', undefined, 'ui.view', 0, 5]]));
  assert.deepEqual(rows(all, (s) => s.name).map((r) => r.name), ['ui.view', 'engine.get_ready']);
  assert.deepEqual(busy(all).map((s) => s.name), ['ui.view']);
});
