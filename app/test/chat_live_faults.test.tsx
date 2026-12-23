// Faults the operator met in 0.7.5 on 2026-12-23: Stop said nothing until the daemon answered. (Chat's scrolling and the reply menu's
// overflow need a layout engine: `dev/visual-check.mjs` checks them in a browser.)
import assert from 'node:assert/strict';
import { test } from 'node:test';
import React, { act } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { atEnd, NEAR_END } from '../src/stick.ts';
import type { Conn, OState } from '../src/types.ts';
import { byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Work } = await import('../src/screens/Work.tsx');

test('a task\'s Stop says "Stopping…" at once, sends once, and comes back when the daemon answers or refuses', async () => {
  const state = { mission_id: 'm', tasks: { t_0007: { id: 't_0007', flow: 'scout', prompt: 'look', status: 'running', started_ms: 1, ended_ms: null } }, agents: {}, nodes: {}, approvals: {}, councils: [], lines: [] } as unknown as OState;
  const conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'control'] } as Conn;
  const sent: unknown[] = [];
  let refuse: (e: Error) => void = () => {};
  const send = (r: unknown) => { sent.push(r); return new Promise<never>((_, no) => { refuse = no; }); };
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  await act(async () => { root.render(<Work embedded bridge={{ kind: 'app' } as Bridge} state={state} cards={[]} conn={conn} now={60_000} send={send as never} />); });
  await act(async () => { click(byText(host, 'button', 'Stop')!); });
  assert.ok(byText(host, 'button', 'Stopping…'), html(host));
  await act(async () => { click(byText(host, 'button', 'Stopping…')!); });
  assert.equal(sent.length, 1, 'a second press sends nothing');
  await act(async () => { refuse(new Error('no such task')); });
  assert.ok(byText(host, 'button', 'Stop'), 'the button comes back');
  assert.match(html(host), /no such task/);
  await act(async () => { root.unmount(); });
});

test('a thread within a few pixels of its end is followed; one scrolled up is not', () => {
  assert.equal(atEnd({ scrollHeight: 1000, clientHeight: 400, scrollTop: 600 }), true);
  assert.equal(atEnd({ scrollHeight: 1000, clientHeight: 400, scrollTop: 600 - NEAR_END }), true);
  assert.equal(atEnd({ scrollHeight: 1000, clientHeight: 400, scrollTop: 599 - NEAR_END }), false);
});
