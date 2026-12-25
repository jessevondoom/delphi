// Spec 138b-A8 §19.7 (slice V5; AC-31 and AC-33 for History), over spec 138b P1 (AC-6): History is one timeline. Milestones come from
// `app.history_timeline` (`read`) and carry no body and no operator text; session moments (Asked, Did, Left open, the prompt folded
// inside) come from `history.view` under `private`, so a key without it sees the milestones only and is told what the grant is. Missions
// are chapters, handoffs are moments that open the handoff to be read before it is resumed. Mounted with `react-dom/client` in the small
// DOM of test/mount-dom.ts.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, inertBridge, type Bridge } from '../src/bridge.ts';
import { privateWords } from '../src/owed.ts';
import { ZOOMS, chaptersOf, markOf, mergePages, periodOf, relTime, sessionsOf, tagOf, timelineOf } from '../src/timeline.ts';
import type { Conn } from '../src/types.ts';
import { HOSTILE } from './hostile.ts';
import { all, click, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { History, TimelineBody, timelineWords } = await import('../src/screens/History.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const base: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'answer', 'control'], methods: ['owed.list', 'answer', 'history.timeline', 'handoff.list'] };
const held: Conn = { ...base, grants: [...base.grants!, 'private'], methods: [...base.methods!, 'notes.get'] };
const HANDOFF = 'ho_host_abcdef0123456789';

const H = (n: number) => new Date(Date.now() - n * 3_600_000).toISOString();
const timeline = (over: Record<string, unknown> = {}) => ({
  zoom: 'day', more: false, next_before: null,
  chapters: [{ id: 'm-now', kind: 'mission', started: H(80), last: H(1), current: true, open: true }, { id: 'host-abcdef0123456789', kind: 'host_session', started: H(30), current: false, open: false }],
  milestones: [
    { kind: 'merge', at: H(2), chapter: 'm-now', title: 'Merge approved', seq: 9, task_id: 't_3' },
    { kind: 'council_ruling', at: H(30), chapter: 'host-abcdef0123456789', title: 'Council ruled', seq: 2, task_id: null },
  ],
  ...over,
});
const records = {
  state: 'records', project: 'default', capture: 'on', total: 2, hidden: 0, verified: 2, chain_broken: 0, unverifiable: 0,
  records: [
    { id: 'hr_2', at: H(1), mission: 'm-now', trigger: 'merge', kind: 'exchange', status: 'verified', prompt: { text: 'ship the timeline please', cut: false }, reply: { label: 'the agent said', asked: 'build V5', did: 'built it', open: 'the capture' }, outcome: { value: 'done', provenance: 'observed' } },
    { id: 'hr_1', at: H(40), mission: 'm-now', trigger: 'chat', kind: 'exchange', status: 'verified', prompt: null, reply: null, outcome: { value: 'done', provenance: 'self-reported' } },
  ],
  report: { text: 'Two exchanges.', error: null },
};

/** A bridge that answers each read with what the test gives, as the app's bridge hands it over (the private read escaped). */
function bridgeOf(reads: { what: string; arg?: unknown }[], answers: { timeline?: (arg: Record<string, unknown>) => unknown; handoffs?: unknown; history?: unknown } = {}): Bridge {
  const raw = {
    kind: 'app',
    workRead: async (what: string, arg?: Record<string, unknown>) => {
      reads.push({ what, arg });
      if (what === 'timeline') return answers.timeline ? answers.timeline(arg ?? {}) : timeline();
      if (what === 'handoffs') return answers.handoffs ?? { handoffs: [] };
      throw new Error('not here');
    },
    privy: async (r: string) => { reads.push({ what: `privy:${r}` }); return answers.history ?? records; },
  } as unknown as Bridge;
  return { ...raw, privy: inertBridge(raw).privy } as Bridge;
}

async function mount(el: ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el); await sleep(0); });
  return { host, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}
const buttons = (host: unknown) => all(host as never, (e) => e.tagName === 'button');
const press = async (b: unknown) => { await act(async () => { click(b as never); await sleep(0); }); };

test('spec 138b AC-31 a key without `private` sees the milestones only, and is told what the grant is', async () => {
  const reads: { what: string; arg?: unknown }[] = [];
  const m = await mount(<History bridge={bridgeOf(reads)} conn={base} />);
  try {
    const page = html(m.host);
    assert.deepEqual(reads.map((r) => r.what).sort(), ['handoffs', 'timeline'], 'no private read without the grant');
    assert.deepEqual(reads.find((r) => r.what === 'timeline')!.arg, { zoom: 'day' });
    assert.ok(page.includes('MERGED') && page.includes('Merge approved') && page.includes('COUNCIL RULING') && page.includes('Council ruled'), page);
    const note = all(m.host as never, (e) => e.getAttribute?.('role') === 'note').map((e) => e.textContent).join(' ');
    assert.ok(note.includes('`private` grant') && note.includes("delphi app grant 'app-0a1b2c' private"), note);
    assert.ok(!page.includes('Asked') && !page.includes('Left open') && !page.includes('records verified'), 'no session moment and no mark');
    assert.ok(page.includes('ACTIVE CHAPTER · MISSION') && page.includes('CHAPTER · HOST SESSION'), 'missions and host sessions are chapters');
  } finally { await m.unmount(); }
});

test('spec 138b §19.7 items 3 and 6 with `private`: three lines per session, the prompt folded inside, one quiet mark, no tag on a chat turn', async () => {
  const reads: { what: string; arg?: unknown }[] = [];
  const m = await mount(<History bridge={bridgeOf(reads)} conn={held} />);
  try {
    const page = html(m.host);
    assert.ok(reads.some((r) => r.what === 'privy:history'));
    assert.ok(page.includes('All 2 records verified'), 'the mark from the history\'s own check');
    for (const w of ['<strong>Asked:</strong>', 'build V5', '<strong>Did:</strong>', 'built it', '<strong>Left open:</strong>', 'the capture']) assert.ok(page.includes(w), w);
    // The prompt is inside a closed <details>, after the three lines.
    assert.match(page, /<details class="item-details"><summary>Your prompt<\/summary><div class="moment-prompt"><span>ship the timeline please<\/span><\/div><\/details>/);
    assert.ok(page.indexOf('Left open') < page.indexOf('Your prompt'));
    // A plain chat turn carries no merge or done tag: the records' trigger and outcome are not drawn; only milestones have tags.
    const sessions = all(m.host as never, (e) => e.tagName === 'article' && e.className === 'card moment').map((e) => html(e));
    assert.equal(sessions.length, 2);
    for (const s of sessions) assert.ok(!/MERGED|merge|done|observed|tag/.test(s.replace(/class="[^"]*"/g, '')), s);
    // Ids and exact times sit behind Details, never in the first lines.
    assert.ok(!page.slice(0, page.indexOf('<details')).includes('hr_2'));
  } finally { await m.unmount(); }
});

test('spec 138b §19.7 item 1: the zoom is a segmented control, Day, Week and Month; changing it reads again and regroups', async (t) => {
  // The clock is pinned to midday UTC: the newest milestone is H(2), which before 02:00 UTC on the wall clock falls on yesterday.
  const NOON = Date.parse('2026-12-14T12:00:00Z');
  t.mock.method(Date, 'now', () => NOON);
  const reads: { what: string; arg?: unknown }[] = [];
  const m = await mount(<History bridge={bridgeOf(reads)} conn={base} />);
  try {
    const seg = all(m.host as never, (e) => e.className === 'segmented');
    assert.equal(seg.length, 1);
    assert.deepEqual(buttons(seg[0]).map((b) => b.textContent), ['Day', 'Week', 'Month']);
    assert.deepEqual(ZOOMS.map((z) => z.key), ['day', 'week', 'month']);
    assert.ok(html(m.host).includes('Today'), 'Day groups by day');
    await press(buttons(seg[0])[2]);
    assert.deepEqual(reads.filter((r) => r.what === 'timeline').map((r) => r.arg), [{ zoom: 'day' }, { zoom: 'month' }]);
    assert.ok(buttons(seg[0])[2]!.getAttribute?.('aria-pressed') === 'true');
  } finally { await m.unmount(); }
});

test('spec 138b §19.7 item 4: a chapter opens its mission\'s details, a handoff opens to be read before it is resumed; nothing resumes here', async () => {
  const opened: string[] = [];
  const reads: { what: string; arg?: unknown }[] = [];
  const bridge = bridgeOf(reads, { handoffs: { handoffs: [{ handoff_id: HANDOFF, host: 'codex', at: H(0.5), size_bytes: 900 }] } });
  const m = await mount(<History bridge={bridge} conn={base} onMission={(id) => opened.push(`mission:${id}`)} onHandoff={(id) => opened.push(`handoff:${id}`)} />);
  try {
    const page = html(m.host);
    assert.ok(page.indexOf('HANDOFF') < page.indexOf('MERGED'), 'the handoff waiting is pinned at the top');
    const labels = buttons(m.host).map((b) => b.textContent);
    assert.ok(!labels.includes('Resume') && !labels.some((l) => /^Resume/.test(l ?? '')), 'Resume is the Handoffs view\'s, after the body is read');
    await press(buttons(m.host).find((b) => b.textContent === 'Open to resume'));
    await press(buttons(m.host).find((b) => b.textContent === 'Mission details'));
    assert.deepEqual(opened, [`handoff:${HANDOFF}`, 'mission:m-now']);
    assert.ok(!buttons(m.host).some((b) => b.textContent === 'Mission details' && html(b.parentNode as never).includes('host-')), 'a host session has no mission details');
  } finally { await m.unmount(); }
});

test('spec 138b V5 "Earlier" pages back from where the daemon said, and keeps each milestone once', async () => {
  const reads: { what: string; arg?: unknown }[] = [];
  const older = { kind: 'research_completed', at: H(300), chapter: 'm-now', title: 'Research completed', seq: 1, task_id: null };
  const bridge = bridgeOf(reads, { timeline: (arg) => (arg.before ? timeline({ milestones: [older, timeline().milestones[0]] }) : timeline({ more: true, next_before: H(30) })) });
  const m = await mount(<History bridge={bridge} conn={base} />);
  try {
    await press(buttons(m.host).find((b) => b.textContent === 'Earlier'));
    assert.deepEqual(reads.filter((r) => r.what === 'timeline').map((r) => Object.keys(r.arg as object).sort()), [['zoom'], ['before', 'zoom']]);
    const page = html(m.host);
    assert.ok(page.includes('Research completed'));
    assert.equal(page.split('Merge approved').length - 1, 1, 'a milestone shown twice is drawn once');
    assert.ok(!buttons(m.host).some((b) => b.textContent === 'Earlier'), 'the last page offers no more');
  } finally { await m.unmount(); }
});

test('spec 138b V5 what stands between the window and the timeline, in plain words', () => {
  assert.equal(timelineWords(base, 'app'), '');
  assert.equal(timelineWords(base, 'fixture'), '');
  assert.match(timelineWords({ ...base, connected: false }, 'app'), /Not connected/);
  assert.match(timelineWords({ ...base, paired: null }, 'app'), /no paired key/);
  assert.match(timelineWords({ ...base, methods: ['owed.list'] }, 'app'), /must be updated/);
  // P1's checks of the private words stand (AC-6).
  assert.match(privateWords({ ...held, methods: undefined }, 'app'), /must be updated/);
  for (const bad of ['app-0a1b2c; rm -rf ~', '$(id)']) assert.ok(!privateWords({ ...base, paired: bad }, 'app').includes(bad));
});

test('spec 138b V5 the replies are read for their shape: rows not of the daemon\'s form are left out', () => {
  assert.equal(timelineOf(null), null);
  assert.equal(timelineOf({ milestones: [] }), null);
  const p = timelineOf({ more: true, next_before: 'soon', chapters: [{ id: 'm1', kind: 'mission' }, { id: 'M1;x' }], milestones: [
    { kind: 'merge', at: '2026-12-02T10:00:00Z', chapter: 'm1', title: 'Merge approved', seq: 1, task_id: 't_1' },
    { kind: 'merge', at: 'later', chapter: 'm1', title: 'x', seq: 2 },
    { kind: 'merge', at: '2026-12-02T10:00:00Z', chapter: '../x', title: 'x', seq: 3 },
    { kind: 'merge', at: '2026-12-02T10:00:00Z', chapter: 'm1', title: 'x', seq: '4' },
    { kind: 'merge', at: '2026-12-02T10:00:00Z', chapter: 'm1', title: 'x', seq: 5, task_id: 'rm -rf' },
  ] })!;
  assert.deepEqual(p.milestones.map((m) => [m.seq, m.task]), [[1, 't_1'], [5, null]]);
  assert.deepEqual(p.chapters.map((c) => c.id), ['m1']);
  assert.equal(p.nextBefore, null, 'a time that does not read is no cursor');
  const merged = mergePages(p, { ...p, milestones: [...p.milestones, { ...p.milestones[0]!, seq: 7 }], more: false, nextBefore: null });
  assert.deepEqual(merged.milestones.map((m) => m.seq), [1, 5, 7]);
  assert.equal(tagOf('something_new'), 'MILESTONE');
});

test('spec 138b V5 periods are local and relative times are plain', () => {
  const now = Date.parse('2026-12-14T15:00:00Z'); // a Monday; the suite runs at TZ=UTC
  assert.deepEqual(periodOf(Date.parse('2026-12-14T01:00:00Z'), 'day', now), { key: '2026-12-14', label: 'Today' });
  assert.deepEqual(periodOf(Date.parse('2026-12-13T23:00:00Z'), 'day', now), { key: '2026-12-13', label: 'Yesterday' });
  assert.equal(periodOf(Date.parse('2026-12-10T10:00:00Z'), 'day', now).label, 'Thu 10 Dec');
  assert.equal(periodOf(Date.parse('2026-12-14T10:00:00Z'), 'week', now).label, 'This week');
  assert.deepEqual(periodOf(Date.parse('2026-12-13T10:00:00Z'), 'week', now), { key: 'w2026-12-07', label: 'Week of 7 Dec' });
  assert.deepEqual(periodOf(Date.parse('2025-11-03T10:00:00Z'), 'month', now), { key: '2025-11', label: 'November 2025' });
  assert.equal(relTime(now - 20_000, now), 'just now');
  assert.equal(relTime(now - 5 * 60_000, now), '5 min ago');
  assert.equal(relTime(now - 3 * 3_600_000, now), '3 h ago');
  assert.equal(relTime(Date.parse('2026-12-13T20:00:00Z'), now), 'yesterday');
  assert.equal(relTime(Date.parse('2026-12-10T20:00:00Z'), now), '4 days ago');
  assert.equal(relTime(Date.parse('2026-11-01T20:00:00Z'), now), '1 Nov');
  // Chapters, the one with the newest moment first; in each, its moments newest first under the zoom's period headings.
  const page = timelineOf(timeline({ milestones: [
    { kind: 'merge', at: '2026-12-14T10:00:00Z', chapter: 'm-now', title: 'a', seq: 3 },
    { kind: 'merge', at: '2026-12-14T12:00:00Z', chapter: 'host-abcdef0123456789', title: 'b', seq: 1 },
    { kind: 'merge', at: '2026-12-14T09:00:00Z', chapter: 'm-now', title: 'c', seq: 2 },
  ] }))!;
  const groups = chaptersOf(page, [], 'day', now);
  assert.deepEqual(groups.map((g) => [g.chapter.id, g.periods.map((p) => [p.label, p.moments.map((x) => (x.type === 'milestone' ? x.m.title : ''))])]), [['host-abcdef0123456789', [['Today', ['b']]]], ['m-now', [['Today', ['a', 'c']]]]]);
  // The app's chapter is pinned first when handoffs wait, even when another chapter has the newest moment.
  assert.deepEqual(chaptersOf(page, [], 'day', now, page.chapters[0]!).map((g) => g.chapter.id), ['m-now', 'host-abcdef0123456789']);
  assert.equal(markOf({ total: 7, verified: 7, chain_broken: 0, unverifiable: 0 }), 'All 7 records verified');
  assert.equal(markOf({ total: 7, verified: 5, chain_broken: 1, unverifiable: 1 }), '5 of 7 records verified · 1 with a broken chain · 1 unverifiable');
  assert.equal(sessionsOf({ state: 'off', message: 'history is off' }).off, 'history is off');
});

test('spec 138b AC-33 History holds no export, copy, pin or save, names no daemon method, and nothing in it moves', () => {
  const src = readFileSync(new URL('../src/screens/History.tsx', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
  assert.ok(!/export(Page)?\(|\bprint\(|clipboard|\bpin\b|\bsave\b|notes_pin|kb_save|\.request\(|\.answer\(|workAct|ratify/i.test(src.replace(/export (function|type|const)/g, '')), 'History holds no export, copy, pin, save or act');
  assert.ok(src.includes("bridge.privy('history')") && src.includes("bridge.workRead('timeline'") && !src.includes('history.view') && !src.includes('app.history_timeline'));
  // A switch between workspaces clears what was shown before it reads again, and every read follows the workspace (red-team read of #1049).
  assert.match(src, /useEffect\(\(\) => \{\s*setPage\(null\);/);
  assert.match(src, /\[bridge, blocked, zoom, conn\.connected, conn\.paired, where, project\]/);
  assert.match(src, /\[bridge, noPrivate, unopened, conn\.connected, conn\.paired, where\]/);
  assert.ok(!/setInterval|setTimeout|requestAnimationFrame|Date\.now\(\) *%/.test(src), 'no private clock');
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const block = css.split('/* The History timeline')[1]!.split('\n').slice(0, 14).join('\n');
  assert.ok(block.includes('.timeline-rail') && !/animation|transition/.test(block), block);
});

test('spec 138b V5 the sample data draws a timeline and refuses every other work read', async () => {
  const sample = await fixtureBridge();
  const p = timelineOf(await sample.workRead('timeline', { zoom: 'day' }));
  assert.ok(p && p.milestones.length > 0 && p.chapters.some((c) => c.current), JSON.stringify(p));
  await assert.rejects(sample.workRead('handoffs'), /sample data/);
  await assert.rejects(sample.privy('history'), /sample data/);
  const html2 = renderToStaticMarkup(createElement(TimelineBody, { groups: chaptersOf(p!, [], 'week', Date.now()), handoffs: [], now: Date.now() }));
  assert.ok(html2.includes('Decision answered') && !html2.includes(HOSTILE));
});
