// Spec 138b §20.5 and AC-45 (amendment 138b-A9, slice A9-W0), red-team #1297 P1-5: an apply the daemon answers `ratify_indeterminate`
// is not settled, and the view never says "Applied" for it. "Applied" is said for an explicit `applied` answer alone; any other answer
// is shown as the daemon's words, or as unknown. Mounted with `react-dom/client` in the small DOM of test/mount-dom.ts.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act } from 'react';
import type { Bridge, RatifyApplyArg, RatifyPreviewArg } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { DEFAULTS } from '../src/prefs.ts';
import type { Conn } from '../src/types.ts';
import { all, click, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
(doc as unknown as { oninput: null }).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const H = 'c'.repeat(64);
const ID = 'rp_0123456789abcdef01234567';
const T = 'routing.max_cost_class';
const ratifier: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'ratify'], methods: ['settings.get', 'ratify.preview', 'ratify.apply'], epoch: 1 };
const preview = { preview_id: ID, hash: H, kind: 'setting', target: T, red: false, apply: true, diff: '- max_cost_class = "1x"\n+ max_cost_class = "3x"\n', what_changes: ['`routing.max_cost_class` changes from "1x" to "3x".'], expires_in: 600 };

function bridgeAnswering(answer: unknown): { bridge: Bridge; applies: RatifyApplyArg[] } {
  const applies: RatifyApplyArg[] = [];
  const raw = {
    kind: 'app', session: async () => ({}), usage: async () => ({ rows: [] }), settings: async () => ({}),
    ratifyPreview: async (_a: RatifyPreviewArg) => preview,
    ratifyApply: async (a: RatifyApplyArg) => { applies.push(a); return answer; },
    nonce: async () => 'n'.repeat(32), guardRearm: async () => 'm'.repeat(32),
  } as unknown as Bridge;
  return { bridge: inertBridge(raw), applies };
}

/** Types a value, previews it, waits out the 500 ms guard and presses Apply once; returns the section's text afterwards. */
async function applyOnce(bridge: Bridge): Promise<string> {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  try {
    await act(async () => { root.render(<Settings bridge={bridge} info={fixtureInfo()} conn={ratifier} prefs={DEFAULTS} update={() => {}} tab="routing" />); await sleep(0); });
    const section = () => find(host as never, (e) => e.getAttribute('aria-label') === 'Edit and ratify in place')!;
    const btn = (text: string) => all(section() as never, (e) => e.tagName === 'button' && e.textContent === text)[0]!;
    const press = async (el: unknown) => { await act(async () => { click(el as never); await sleep(0); }); };
    await press(btn('Edit'));
    const box = find(section() as never, (e) => e.getAttribute('aria-label') === `New value for ${T}`)!;
    await act(async () => { Object.assign(box, { value: '"3x"' }); dispatch(box, 'input'); await sleep(0); });
    await press(btn('Preview'));
    await act(async () => { await sleep(650); });
    await press(btn('Apply'));
    await act(async () => { await sleep(0); });
    return html(section());
  } finally {
    await act(async () => { root.unmount(); });
    doc.body.removeChild(host);
  }
}

test('specs/138b AC-45 (red-team #1297 P1-5): an indeterminate apply is shown unsettled, in the daemon\'s words, never "Applied"', async () => {
  const message = `the change to ${T} may or may not be in effect; Delphi is settling it`;
  const f = bridgeAnswering({ indeterminate: true, reply: 'ratify_indeterminate', keys: [T], red: false, message, request: 'rq_1' });
  const page = await applyOnce(f.bridge);
  assert.equal(f.applies.length, 1, 'the one Apply was sent');
  assert.ok(!page.includes('Applied'), `never "Applied" for an unsettled change: ${page}`);
  assert.ok(page.includes(message), `the daemon's message is shown: ${page}`);
  assert.ok(/not settled|settling/i.test(page), `it is said to be unsettled: ${page}`);
});

test('specs/138b AC-45 (red-team #1297 P1-5): "Applied" is said for an explicit applied answer alone', async () => {
  const ok = await applyOnce(bridgeAnswering({ applied: 'ws:config.toml#routing', blake3: H, red: false, warnings: [], request: 'rq_2' }).bridge);
  assert.ok(ok.includes(`Applied: ${T}.`), ok);
  for (const answer of [{}, { request: 'rq_3' }, { applied: false }, { applied: '' }, null, 'ok']) {
    const page = await applyOnce(bridgeAnswering(answer).bridge);
    assert.ok(!page.includes('Applied'), `${JSON.stringify(answer)} is not an applied answer: ${page}`);
  }
});
