import assert from 'node:assert/strict';
import { test } from 'node:test';
import { fixtureBridge } from '../src/bridge.ts';
import { EVAL_HISTORY, gapWords, latest, metric, newestFirst, parseHistory, qualityRows, signed } from '../src/quality.ts';

// The daemon's body as `kb_eval::history_json` writes it: series in the ledger's order (set, path, view), runs oldest first.
const ledger = {
  series: [
    { set: 1, path: 'hybrid', view: 'default', name: 'set v1, hybrid path, default view', trend: 'nDCG@10 0.2364, one run so far', runs_total: 1, runs: [{ run: 'r1', at: '2026-11-21T03:00:00Z', trigger: 'manual', recall10: 0.2273, recall20: 0.25, ndcg10: 0.2364, change: null, mrr: 0.2, p50_ms: 40, p95_ms: 90, vector_leg: null }] },
    { set: 1, path: 'service', view: 'default', name: 'set v1, service path, default view', trend: 'nDCG@10 0.2364, steady over 2 runs', runs_total: 2, runs: [
      { run: 'r1', at: '2026-11-21T03:00:00Z', trigger: 'manual', recall10: 0.2273, recall20: 0.25, ndcg10: 0.2364, change: null, mrr: 0.2, p50_ms: 40, p95_ms: 90, vector_leg: 0.98 },
      { run: 'r2', at: '2026-11-28T03:00:00Z', trigger: 'scheduled', recall10: 0.2273, recall20: 0.25, ndcg10: 0.2364, change: 0, mrr: 0.2, p50_ms: 41, p95_ms: 91, vector_leg: 0.99 },
    ] },
    { set: 1, path: 'service', view: 'reading', name: 'set v1, service path, reading view', trend: 'nDCG@10 0.9435, steady over 2 runs', runs_total: 2, runs: [
      { run: 'r1', at: '2026-11-21T03:00:00Z', trigger: 'manual', recall10: 0.9636, recall20: 0.98, ndcg10: 0.9401, change: null, mrr: 0.93, p50_ms: 40, p95_ms: 90, vector_leg: 0.98 },
      { run: 'r2', at: '2026-11-28T03:00:00Z', trigger: 'scheduled', recall10: 0.9636, recall20: 0.98, ndcg10: 0.9435, change: 0.0034, mrr: 0.94, p50_ms: 41, p95_ms: 91, vector_leg: 0.99 },
    ] },
    { set: 2, path: 'lexical', view: 'default', name: 'set v2, lexical path, default view', trend: 'nDCG@10 0.5, one run so far', runs_total: 1, runs: [{ run: 'r3', at: '2026-11-29T03:00:00Z', trigger: 'manual', recall10: 0.5, recall20: 0.5, ndcg10: 0.5, change: null, mrr: 0.5, p50_ms: 10, p95_ms: 20, vector_leg: null }] },
  ],
  unreadable: 1,
};

test('spec 140 AC-14: the panel shows the ledger’s series and numbers, both views side by side', () => {
  const h = parseHistory(ledger);
  assert.equal(h.series.length, 4, 'every series of the ledger');
  assert.equal(h.unreadable, 1, 'the skipped lines are said');
  const rows = qualityRows(h);
  // The newest set first; within a set the service path first.
  assert.deepEqual(rows.map((r) => `${r.set}/${r.path}`), ['2/lexical', '1/service', '1/hybrid']);
  const service = rows[1]!;
  assert.equal(service.views.default?.name, 'set v1, service path, default view');
  assert.equal(service.views.reading?.name, 'set v1, service path, reading view');
  // The same numbers as the ledger, printed as `delphi kb eval history` prints them.
  assert.equal(metric(latest(service.views.default)?.ndcg10), '0.2364');
  assert.equal(metric(latest(service.views.reading)?.ndcg10), '0.9435');
  assert.equal(metric(latest(service.views.reading)?.recall10), '0.9636');
  assert.equal(signed(latest(service.views.reading)?.change), '+0.0034');
  assert.equal(service.views.reading?.trend, 'nDCG@10 0.9435, steady over 2 runs');
  // The gap between the views is what held text adds.
  assert.equal(service.gap?.toFixed(4), '0.7071');
  assert.match(gapWords(service.gap), /reading view scores 0\.7071 higher/);
  // A series with one view only (a run before spec 140 §10): the other is empty, and there is no gap.
  const hybrid = rows[2]!;
  assert.equal(hybrid.views.reading, null);
  assert.equal(hybrid.gap, null);
  assert.equal(gapWords(null), '');
  // Runs newest first, as many as asked.
  assert.deepEqual(newestFirst(service.views.default!, 10).map((r) => r.run), ['r2', 'r1']);
  assert.deepEqual(newestFirst(service.views.default!, 1).map((r) => r.run), ['r2']);
});

test('a body of the wrong shape is read as no series, never guessed at', () => {
  assert.deepEqual(parseHistory(null), { series: [], unreadable: 0 });
  assert.deepEqual(parseHistory({ series: [{ path: 'service' }, { set: 1 }, 'x'] }).series, []);
  const odd = parseHistory({ series: [{ set: 1, path: 'service', runs: [{ run: 'r', ndcg10: 'high', recall10: Number.NaN }] }] });
  assert.equal(odd.series[0]!.view, 'default', 'a series without a view is the default view, as the daemon reads an old line');
  assert.equal(odd.series[0]!.runs[0]!.ndcg10, null);
  assert.equal(metric(odd.series[0]!.runs[0]!.recall10), '-');
});

test('the fixture answers the history read in the daemon’s shape, with both views', async () => {
  const b = await fixtureBridge();
  const r = await b.kb(EVAL_HISTORY);
  assert.equal(r.status, 200);
  const rows = qualityRows(parseHistory(r.body));
  assert.ok(rows.length > 0);
  assert.ok(rows.every((row) => row.views.default && row.views.reading), 'both views of every run');
});
