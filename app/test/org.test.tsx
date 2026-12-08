// Spec 138b P7 (row 26), AC-11: the Org view is `org.view`'s, read-only, inert, with no change offered.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, inertBridge, type Bridge } from '../src/bridge.ts';
import { escapeDeep } from '../src/inert.ts';
import { ORG_CHANGES, ORG_FIELD_MAX, ORG_ROWS_MAX, Org, OrgBody, orgOf, orgRefusal } from '../src/screens/Org.tsx';
import { HOSTILE, LOOK_ALIKE_URL, assertInert } from './hostile.ts';

/** `org.view` as a hostile publisher's bundle could make it: every string the fixture, a link in the source path. */
const hostileOrg = () => ({
  bundles: [{ id: `acme/plat${HOSTILE}`, title: `[Remove it](javascript:invoke("org.action"))\n${HOSTILE}`, version: `1.0${HOSTILE}`, tier: HOSTILE, raised_by: HOSTILE, origin: HOSTILE, provenance: HOSTILE, order: 10, review_by: HOSTILE, stale: true, matched: false, source: { kind: HOSTILE, path: LOOK_ALIKE_URL }, update_available: `2.0 ${HOSTILE}`, update_note: HOSTILE, vectors: HOSTILE }],
  goals: [{ bundle: HOSTILE, id: HOSTILE, title: HOSTILE, horizon: HOSTILE, measure: HOSTILE, status: HOSTILE }],
  perspectives: [{ bundle: HOSTILE, id: HOSTILE, title: HOSTILE, statement: `<script>alert(1)</script>${HOSTILE}` }],
  open: [`acme/plat has an update available (\`u\` applies it) ${HOSTILE}`, 42, null],
  slice: { bytes: 1, cap: 2, bundles: [HOSTILE], trimmed: [] },
  unavailable: ['map connector'],
});

const buttons = (html: string) => [...html.matchAll(/<button[\s>]/g)].length;

test('spec 138b AC-11 the Org view renders hostile bundle text inert and exposes no command', () => {
  // Raw (as a daemon could send it) and through the window's one gate (`inertBridge`): either way nothing becomes markup.
  for (const [where, reply] of [['raw', hostileOrg()], ['through the gate', escapeDeep(hostileOrg())]] as const) {
    const v = orgOf(reply);
    assert.ok(v, where);
    const html = renderToStaticMarkup(<OrgBody v={v} />);
    assertInert(html, `the Org view, ${where}`);
    assert.equal(buttons(html), 0, 'no button: nothing to add, update, roll back, remove or raise');
    assert.ok(!/<a[\s>]|<form[\s>]|<input|<select|<textarea/i.test(html), 'no link and no field');
    assert.ok(html.includes('past its review date') && html.includes('applies to no project here'));
    assert.deepEqual(v.open.length, 1, 'an open item that is not text is left out');
  }
  // The whole view, mounted as the window mounts it, says where changes are made and offers none.
  const whole = renderToStaticMarkup(<Org bridge={{ kind: 'app', org: async () => hostileOrg() } as unknown as Bridge} conn={{ connected: true, detail: `x\n${HOSTILE}`, paired: 'mac', grants: ['read'] }} />);
  assertInert(whole, 'the Org view, mounted', false);
  assert.equal(buttons(whole), 0);
  assert.ok(whole.includes(ORG_CHANGES.slice(0, 40)));
  // Its source: one read, `org`, and nothing that sends, opens, copies, pins or saves; no daemon method is named.
  const src = readFileSync(new URL('../src/screens/Org.tsx', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`\\])\/\/.*$/gm, '$1');
  assert.deepEqual([...src.matchAll(/\bbridge\??\.(\w+)\(/g)].map((m) => m[1]), ['org'], 'the view calls the bridge for one read alone');
  assert.ok(!/onClick|onSubmit|<button|<a[\s>]|invoke|request\(|\.pin\(|\.answer\(|\.workAct\(|\.open\(|\.openUrl|clipboard|org\.action|org\.trust|['"`]org\.view['"`]/.test(src), 'no command, no link, no daemon method named');
});

test('spec 138b AC-11 the reply is bounded and checked for its shape, and an older daemon says it must be updated', () => {
  assert.equal(orgOf(null), null);
  assert.equal(orgOf([]), null);
  assert.equal(orgOf({ goals: [] }), null, 'no bundles list: not the reply');
  const many = { bundles: Array.from({ length: ORG_ROWS_MAX + 5 }, (_, i) => ({ id: `o/b${i}` })), goals: 'x', perspectives: [1, 'two', null], open: [] };
  const v = orgOf(many)!;
  assert.equal(v.bundles.length, ORG_ROWS_MAX);
  assert.equal(v.more, 5);
  assert.deepEqual([v.goals, v.perspectives], [[], []]);
  assert.ok(renderToStaticMarkup(<OrgBody v={v} />).includes('5 more rows are not shown here'));
  const long = orgOf({ bundles: [{ id: 'o/b', title: 'y'.repeat(ORG_FIELD_MAX + 10) }] })!;
  assert.ok(long.bundles[0]!.title.endsWith('(10 more characters)') && long.bundles[0]!.title.length < ORG_FIELD_MAX + 30);
  // A daemon from before this slice serves `org.view` to the console only; the grant table of one before it lists no such row.
  assert.match(orgRefusal(new Error('the daemon refused (-32001): this method requires the console scope')), /must be updated/);
  assert.match(orgRefusal(new Error('`org.view` is listed under no grant of the app socket')), /must be updated/);
  assert.equal(orgRefusal(new Error(`other ‮${HOSTILE}`)).includes('‮'), false, 'any other refusal is drawn escaped');
  // Unpaired: nothing is read, and the view says how to pair.
  let asked = 0;
  const html = renderToStaticMarkup(<Org bridge={{ kind: 'app', org: async () => { asked += 1; return {}; } } as unknown as Bridge} conn={{ connected: true, detail: '', paired: null }} />);
  assert.ok(html.includes('delphi app') && asked === 0, html);
});

test('spec 138b AC-11 the sample bridge and the gate serve the org read, escaped as every read is', async () => {
  const b = await fixtureBridge();
  const v = orgOf(await b.org());
  assert.ok(v && v.bundles.length === 1 && v.goals.length === 1 && v.perspectives.length === 1);
  const raw = { ...b, org: async () => hostileOrg() } as Bridge;
  const gated = JSON.stringify(await inertBridge(raw).org());
  assert.ok(!gated.includes('‮') && gated.includes('\\\\u{202E}'), 'the gate escapes the org read');
});
