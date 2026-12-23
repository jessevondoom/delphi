// The page of `dev/chat-check.mjs`: the app's own Chat, with its own styles, over a bridge that answers as a daemon would. The check
// moves the pointer, adds messages and lets a restart's banner come and go by the functions on `window.t`.
import React from 'react';
import { createRoot } from 'react-dom/client';
import { flushSync } from 'react-dom';
import { fixtureBridge, type Bridge } from '../../src/bridge.ts';
import { Activity } from '../../src/screens/Activity.tsx';
import type { Conn, OState } from '../../src/types.ts';
import '../../src/theme.css';

const H = '0123456789abcdef'.repeat(4);
const base = await fixtureBridge();
const info = await base.info();
let tasks: unknown[] = [];
let failed = '';
let answer: (() => void) | null = null;
let hold = true;
const bridge = {
  ...base, kind: 'app',
  session: async () => {
    if (hold) await new Promise<void>((r) => { answer = r; });
    if (failed) throw new Error(failed);
    return { mission_id: 'm', recovery: { recovery_blake3: H, paused: false, tasks } };
  },
  nonce: async () => 'n', guardRearm: async () => 'n', workAct: async () => ({ ok: true }),
} as unknown as Bridge;
let conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'control'], methods: ['recovery.resume', 'recovery.pause', 'session.snapshot'], epoch: 1 } as Conn;
let n = 0;
const lines: unknown[] = [];
const say = () => { n += 1; lines.push({ n }); };
for (let i = 0; i < 14; i++) say();
const root = createRoot(document.getElementById('root')!);
const state = (): OState => ({
  mission_id: 'm', agents: {}, nodes: {}, approvals: {}, councils: [], lines: [],
  tasks: Object.fromEntries(lines.map((_, i) => [`t_${String(i + 1).padStart(4, '0')}`, { id: `t_${String(i + 1).padStart(4, '0')}`, flow: 'orchestrator', prompt: `question ${i + 1}`, status: 'done', started_ms: 1000 * (2 * i + 1), ended_ms: 1000 * (2 * i + 2), output: `answer ${i + 1}, long enough to be read as a reply of a line or two in the window.` }])),
}) as unknown as OState;
const events = () => lines.flatMap((_, i) => {
  const id = `t_${String(i + 1).padStart(4, '0')}`;
  const at = (s: number) => new Date(1766500000000 + s * 1000).toISOString();
  return [
    { type: 'task.created', seq: 2 * i + 1, timestamp: at(2 * i), task_id: id, agent: 'operator', payload: { prompt: `question ${i + 1}`, flow: 'orchestrator' } },
    { type: 'task.output', seq: 2 * i + 2, timestamp: at(2 * i + 1), task_id: id, agent: 'orchestrator', payload: { status: 'done', text: `answer ${i + 1}, long enough to be read as a reply of a line or two in the window.` } },
  ];
});
const draw = () => flushSync(() => root.render(
  <div style={{ height: '100vh', display: 'flex' }}><Activity bridge={bridge} info={info} state={state()} events={events() as never} light conn={conn} composer={<div style={{ height: 120 }} />} /></div>,
));
(window as unknown as { t: unknown }).t = {
  draw,
  say: () => { say(); draw(); },
  release: () => { hold = false; answer?.(); },
  restart: (count: number) => { tasks = Array.from({ length: count }, (_, i) => ({ task_id: `t_${String(i + 1).padStart(4, '0')}`, role: 'builder', action: 'continues from its last step' })); conn = { ...conn, epoch: (conn.epoch ?? 0) + 1 }; draw(); },
  fail: (why: string) => { failed = why; conn = { ...conn, epoch: (conn.epoch ?? 0) + 1 }; draw(); },
};
draw();
(window as unknown as { __ready: boolean }).__ready = true;
