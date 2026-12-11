// Spec 138b §2.5 H3 item 2, AC-18: needs-you and the Work view never move a row while the pointer is over the list or within 1 s
// of a click there; new rows wait behind "N new: show". The owed list (P1) is to use the same `useSteadyRows`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { HOLD_MS, SteadyRows, waitingWords } from '../src/rows.ts';
import { Activity } from '../src/screens/Activity.tsx';
import { Work } from '../src/screens/Work.tsx';
import type { OState } from '../src/types.ts';

type Row = { id: string; n: number };
const r = (id: string, n = 0): Row => ({ id, n });
const ids = (rows: Row[]) => rows.map((x) => x.id);
const clock = () => { let t = 10_000; return { now: () => t, go: (ms: number) => { t += ms; } }; };

test('spec 138b AC-18 no row moves under the pointer, and new rows wait behind N new: show', () => {
  const c = clock();
  const s = new SteadyRows<Row>((x) => x.id, c.now);
  assert.deepEqual(ids(s.rows([r('a'), r('b'), r('c')]).rows), ['a', 'b', 'c']);
  s.pointer(true);
  // The list re-sorts, one row goes, three come, one changes: the rows drawn keep their places, refreshed, and the gone one stays.
  const held = s.rows([r('x'), r('c', 7), r('y'), r('a'), r('z')]);
  assert.deepEqual(ids(held.rows), ['a', 'b', 'c']);
  assert.equal(held.rows[2]!.n, 7, 'a row kept in place still shows what the latest read says of it');
  assert.deepEqual([...held.gone], ['b']);
  assert.equal(held.waiting, 3);
  assert.equal(waitingWords(held.waiting), '3 new: show');
  c.go(60_000);
  assert.deepEqual(ids(s.rows([r('x'), r('c'), r('y'), r('a'), r('z')]).rows), ['a', 'b', 'c'], 'the pointer still over the list: however long');
  // "N new: show" lets them in at once, the pointer notwithstanding.
  s.show();
  assert.deepEqual(ids(s.rows([r('x'), r('c'), r('y'), r('a'), r('z')]).rows), ['x', 'c', 'y', 'a', 'z']);
  // The pointer leaves: the latest read is drawn as it is.
  s.pointer(false);
  const free = s.rows([r('z'), r('a')]);
  assert.deepEqual([ids(free.rows), free.waiting, free.gone.size], [['z', 'a'], 0, 0]);
  assert.equal(waitingWords(0), '');
});

test('spec 138b AC-18 no row moves within 1 s of a click in the list', () => {
  const c = clock();
  const s = new SteadyRows<Row>((x) => x.id, c.now);
  s.rows([r('a'), r('b')]);
  s.click();
  c.go(HOLD_MS - 1);
  assert.deepEqual(ids(s.rows([r('b'), r('a'), r('c')]).rows), ['a', 'b'], 'under a second after the click');
  assert.equal(s.wait(), 1, 'the view is drawn again when the hold runs out');
  c.go(1);
  assert.equal(s.wait(), 0);
  assert.deepEqual(ids(s.rows([r('b'), r('a'), r('c')]).rows), ['b', 'a', 'c'], 'a second after the click, the list is the latest read');
});

test('spec 138b AC-18 needs-you and the Work view draw from the steady rows and offer N new: show', () => {
  const state: OState = {
    agents: {}, nodes: {}, councils: [], mission_id: 'm-1',
    tasks: { t_1: { id: 't_1', flow: 'builder', prompt: 'x', status: 'running', started_ms: 1, ended_ms: null } },
    approvals: { ap_1: { role: 'builder', summary: 'run the tests', since_ms: 1, task_id: 't_1' } },
  };
  const work = renderToStaticMarkup(<Work bridge={null} state={state} cards={[]} conn={{ connected: true, detail: '' }} now={60_000} />);
  const act = renderToStaticMarkup(<Activity bridge={null} info={null} state={state} events={[]} light={false} openCard={() => {}} />);
  for (const html of [work, act]) assert.ok(!/new: show/.test(html), 'nothing waits on a first draw');
  // The lists are held by their own pointer and clicks, and "N new: show" is a button that lets the new rows in.
  for (const file of ['../src/screens/Work.tsx', '../src/screens/Decisions.tsx']) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8');
    assert.match(src, /useSteadyRows\(/, file);
    assert.match(src, /\{\.\.\.steady\.listProps\}/, `${file}: the list element carries the pointer and click props`);
    assert.match(src, /onClick=\{steady\.show\}>\{(waitingWords\(steady\.waiting\)|newWords\(steady\.waiting, redNew\))\}/, file);
    assert.match(src, /steady\.rows/, file);
  }
  // A row that went while the list was held keeps its place, marked (spec 151 §9.2 item 2: the waiting cards' list is Decisions now).
  const act2 = readFileSync(new URL('../src/screens/Decisions.tsx', import.meta.url), 'utf8');
  assert.match(act2, /steady\.gone\.has\(r\.key\) && <span className="time">No longer waiting: answered or expired\.<\/span>/);
  const work2 = readFileSync(new URL('../src/screens/Work.tsx', import.meta.url), 'utf8');
  assert.match(work2, /LIVE\.includes\(r\.state\) && !steady\.gone\.has\(r\.id\) && <button/);
});
