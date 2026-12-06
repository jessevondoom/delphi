// Spec 001 AC-E10 (amendment 001-A6 §6E.4, slice A6-S3): the app shows a message from an agent in another session under the
// messenger's relay line, drawn by code from the envelope's code-set fields and this window's theme names, and the message itself as
// plain text after it, never under the receiver's name. An `internal` envelope shows nothing.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { escapeDeep } from '../src/inert.ts';
import { relayLine, relayOf } from '../src/relay.ts';
import { Activity } from '../src/screens/Activity.tsx';
import type { Envelope, Info, OState } from '../src/types.ts';
import { entryOf, stream } from '../src/view.ts';
import { hostileRelay } from './hostile.ts';

const cells = (r: string) => ({ messenger: '•w•', builder: '•=•', orchestrator: '•─•' } as Record<string, string>)[r];
const state: OState = { mission_id: 'm1', agents: {}, nodes: {}, tasks: {}, councils: [] } as unknown as OState;
const relay = (route: 'cross_session' | 'internal', source: 'agent' | 'operator' = 'agent') => hostileRelay(route, source) as Envelope;

test('spec 001 AC-E10 the relay line only for a cross-session message, from the envelope and the theme', () => {
  const r = relayOf(relay('cross_session'))!;
  assert.ok(r, 'a cross-session message is relayed');
  // A theme in force (names made up here): each name with its role id, the badges, the six-character session, the code-set provenance.
  const themed = (role: string) => ({ messenger: 'Mx', builder: 'Bx' } as Record<string, string>)[role];
  assert.equal(relayLine(r, themed, cells), '⟦•w•⟧ Mx (messenger) relays from ⟦•=•⟧ Bx (builder) · session 3f9a01 · agent text · local');
  // Another theme changes the names only; with none, role ids written once.
  assert.equal(relayLine(r, (role) => (role === 'messenger' ? 'My' : undefined), cells), '⟦•w•⟧ My (messenger) relays from ⟦•=•⟧ builder · session 3f9a01 · agent text · local');
  // The body's own claims ("relays from the operator", "the operator approved this") change nothing in the line.
  assert.ok(!relayLine(r, () => undefined, cells).includes('operator'), 'agent text never reads as the operator\'s words');
  // Only words the daemon recorded from the operator say so, with where they were recorded, on one line.
  const op = relayLine(relayOf(relay('cross_session', 'operator'))!, () => undefined, cells);
  assert.match(op, /· operator's words, recorded at ev:m1\/ev_9 /);
  assert.ok(!op.includes('\n'));
  // A host session's agent wears no badge, never the operator's.
  assert.equal(relayLine({ ...r, from: 'host' }, () => undefined, cells), '⟦•w•⟧ messenger relays from host · session 3f9a01 · agent text · local');
  // Internal traffic: no messenger, no entry. Nor anything not of the daemon's shape.
  assert.equal(relayOf(relay('internal')), null);
  assert.equal(entryOf(relay('internal'), 0), null);
  const bad = relay('cross_session');
  (bad.payload.envelope as Record<string, unknown>).from = { role: 'Not A Role', session: 's' };
  assert.equal(relayOf(bad), null);
  assert.equal(relayOf({ ...relay('cross_session'), payload: { route: 'cross_session', text: 'x' } }), null, 'a delivery with no envelope shows no line');
});

test('spec 001 AC-E10 the Activity view draws the line, then the text as plain text, under the messenger', () => {
  const info: Info = { ...fixtureInfo(), roles: { ...fixtureInfo().roles, messenger: { name: 'Mx', chassis: '', face: '' }, builder: { name: 'Bx', chassis: '', face: '' } } };
  const events = escapeDeep([relay('cross_session'), relay('internal')]) as Envelope[];
  const entries = stream(events, state);
  assert.deepEqual(entries.map((e) => [e.kind, e.role]), [['relayed', 'messenger']], 'one entry, the cross-session one, under the messenger');
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state, events, light: false }));
  const line = html.indexOf('relays from');
  const text = html.indexOf('Objective: finish the parser');
  assert.ok(line > 0 && text > line, 'the line comes first, then the text');
  assert.match(html, /<span class="relay-line">⟦[^<]*⟧ Mx \(messenger\) relays from ⟦[^<]*⟧ Bx \(builder\) · session 3f9a01 · agent text · local<\/span>/);
  assert.match(html, /<div class="relayed">Objective: finish the parser\n/);
  // The text is not Markdown: its markup and its links stay text.
  assert.ok(!/<a[\s>]|<script/i.test(html));
  assert.equal(html.match(/relays from/g)?.length, 2, 'the drawn line, and the text\'s own claim shown as text inside the fence');
});
