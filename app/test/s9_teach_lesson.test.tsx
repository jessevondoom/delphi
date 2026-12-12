// Spec 151 amendment 151-A3 §11.4, slice S9: Teach Lesson as in the prototype. The box, its two unchecked siblings, the exact
// code-written header and delimiter before the operator's text, the prompt shown before Send, sent to the orchestrator through
// `app.task_submit` with the control grant and the driver seat; the tag green only on a returned task id. Rendered and mounted.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo } from '../src/bridge.ts';
import type { Asked, Request } from '../src/requests.ts';
import { namedRoles, roleRows, TEACH_DELIMITER, teachArg, teachCannot, teachChoices, teachOutcome, teachPrompt, teachRoom, teachSiblings, type TeachOutcome } from '../src/team.ts';
import type { Conn } from '../src/types.ts';
import { PROMPT_MAX } from '../src/work.ts';
import { byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { AgentPage, TeachBox } = await import('../src/screens/Team.tsx');

const info = fixtureInfo();
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const driving: Conn = { connected: true, detail: '', paired: 'app-k', grants: ['read', 'control'], seat: { state: 'driving', holder: 'app:app-k', since: '' } };
const NAMED = namedRoles(Object.keys(info.roles), ['orchestrator']);
const HEADER = "Teach request for roles: builder, architect. Check the lesson below against the Rule of 25 and the roles' current lessons for contradictions; do not write any lesson yourself.";

test('specs/151 §11.4 (S9): the prompt is the exact code-written header, the delimiter line, then the operator\'s text verbatim', () => {
  const typed = "  Never 'force-push'\n  a shared branch.  ";
  assert.equal(teachPrompt(['builder', 'architect'], typed, NAMED), `${HEADER}\n----- lesson as typed by the operator -----\n${typed}`);
  assert.equal(TEACH_DELIMITER, '----- lesson as typed by the operator -----');
  assert.deepEqual(teachArg(['builder'], 'x', NAMED), { target: 'orchestrator', prompt: `Teach request for roles: builder. Check the lesson below against the Rule of 25 and the roles' current lessons for contradictions; do not write any lesson yourself.\n${TEACH_DELIMITER}\nx` });
  for (const [roles, typed] of [[[], 'x'], [['builder'], '   \n'], [['Builder'], 'x'], [['../x'], 'x'], [['builder'], 'x'.repeat(PROMPT_MAX)]] as const) {
    assert.equal(teachPrompt([...roles], typed, NAMED), null, JSON.stringify([roles, typed.length]));
  }
});

test('specs/151 §11.4 (S9): two sibling checkboxes, the first two other interactive roles in the daemon\'s order', () => {
  assert.deepEqual(teachSiblings('builder', ['architect', 'builder', 'investigator', 'orchestrator']), ['architect', 'investigator']);
  assert.deepEqual(teachSiblings('scout', ['orchestrator']), ['orchestrator']);
  assert.deepEqual(teachSiblings('orchestrator', ['orchestrator']), []);
});

test('specs/151 §11.4 (S9): Send needs the control grant, the orchestrator interactive and the driver seat, and says why not', () => {
  const who = 'Athena';
  assert.equal(teachCannot(driving, 'app', ['orchestrator'], who), '');
  assert.match(teachCannot(driving, 'fixture', ['orchestrator'], who), /Sample data/);
  assert.match(teachCannot({ connected: true, detail: '', paired: 'app-k', grants: ['read'] }, 'app', ['orchestrator'], who), /does not hold `control`/);
  assert.match(teachCannot(driving, 'app', ['architect'], who), /Athena is not an interactive role/);
  assert.match(teachCannot({ ...driving, seat: undefined }, 'app', ['orchestrator'], who), /needs the driver seat: press Drive here in Chat's composer/);
  assert.match(teachCannot({ ...driving, seat: { state: 'held', holder: 'ttys001', since: '' } }, 'app', ['orchestrator'], who), /is driving this workspace/);
});

test('specs/151 §11.4 (S9): the tag is green only when a task id returns; anything else is a refusal shown in blue', () => {
  assert.deepEqual(teachOutcome({ task_id: 't_1765400000123' }), { kind: 'sent', task: 't_1765400000123' });
  for (const r of [{}, { task_id: 7 }, { task_id: 'learned' }, null, { request: 'aq-1' }]) assert.equal(teachOutcome(r).kind, 'refused', JSON.stringify(r));
  const v = (outcome: TeachOutcome | null, extra = {}) => renderToStaticMarkup(<TeachBox info={info} light={false} v={{ role: 'builder', choices: ['builder', 'architect', 'investigator'], named: NAMED, ticked: ['builder'], typed: 'Keep diffs small.', cannot: '', busy: false, outcome, ...extra }} onTick={() => {}} onTyped={() => {}} onSend={() => {}} onChat={() => {}} />);
  const who = info.roles.orchestrator?.name ?? 'orchestrator';
  const open = v(null);
  assert.match(open, new RegExp(`class="tag blue push" role="status">Routes via ${who}<`));
  assert.ok(open.includes('orchestrator · lesson promotion'));
  assert.ok(open.includes(`Teaching prompts go to <strong>${who}</strong> first, who applies the Rule of 25, checks for contradictions, and offers to expand the lesson to sibling agents.`));
  assert.ok(open.includes('placeholder="Write the lesson or guardrail to teach…"') && open.includes(`Also prompt ${who} to apply to:`));
  // This agent checked; the two siblings unchecked.
  const boxes = [...open.matchAll(/<input type="checkbox"( checked="")?\/?>/g)].map((m) => !!m[1]);
  assert.deepEqual(boxes, [true, false, false]);
  assert.ok(open.includes(`(builder)`) && open.includes('(architect)') && open.includes('(investigator)'));
  // The assembled prompt is shown before Send, exactly as it will be sent.
  assert.ok(open.includes(`----- lesson as typed by the operator -----\nKeep diffs small.`) && open.includes('Teach request for roles: builder.'));
  assert.match(open, new RegExp(`<button type="button" class="btn primary push">Send to ${who}</button>`));
  const sent = v({ kind: 'sent', task: 't_42' });
  assert.match(sent, new RegExp(`class="tag green push" role="status">Sent to ${who} for review<`));
  assert.match(sent, new RegExp(`<button type="button" class="btn primary push" disabled="">Sent to ${who} ✓</button>`));
  assert.ok(sent.includes('<span class="mono">t_42</span>') && sent.includes('>Open in Chat</button>'));
  const refused = v({ kind: 'refused', why: 'driver_seat_required: the driver seat is held' });
  assert.match(refused, /class="tag blue push" role="status">Routes via /);
  assert.ok(refused.includes('Not sent: driver_seat_required: the driver seat is held') && !refused.includes('Open in Chat'));
  for (const h of [open, sent, refused]) assert.ok(!/learned|lesson (was|is) (added|saved|applied)/i.test(h.replace(/Rule of 25/g, '')), 'never says the lesson was learned');
  const cannot = v(null, { cannot: 'This app\'s key does not hold `control`.' });
  assert.match(cannot, /<button type="button" class="btn primary push" disabled="">Send to /);
  assert.ok(cannot.includes('role="note">This app&#x27;s key does not hold `control`.'));
});

async function mount(el: ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el); await sleep(0); });
  return { host, render: async (e: ReactElement) => { await act(async () => { root.render(e); await sleep(0); }); }, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

test('specs/151 §11.4 (S9) mounted: Teach Lesson opens the box; nothing is sent until Send; Send is disabled without the seat', async () => {
  const rows = roleRows(Object.keys(info.roles), [], {}, null);
  const a = rows.find((r) => r.role === 'builder')!;
  const sent: Request[] = [];
  const send = async (r: Request): Promise<Asked> => { sent.push(r); return { task_id: 't_7' } as Asked; };
  const page = (conn: Conn) => <AgentPage key="builder" bridge={{ kind: 'app', ency: () => Promise.reject(new Error('not read here')), kb: () => Promise.reject(new Error('not read here')) } as unknown as Bridge} info={info} light={false} a={a} home={{ label: 'Agents & Skills', go: () => {} }} fresh="x" conn={conn} send={send} interactive={['architect', 'builder', 'orchestrator']} />;
  const m = await mount(page({ ...driving, seat: undefined }));
  assert.ok(!html(m.host).includes('Routes via'), 'the box is closed at first');
  await act(async () => { click(byText(m.host, 'button', 'Teach Lesson')!); await sleep(0); });
  const box = html(m.host);
  assert.ok(box.includes('Routes via') && box.includes('needs the driver seat'), 'opened, and says why Send is disabled');
  const sendBtn = find(m.host, (e) => e.tagName === 'button' && (e.textContent ?? '').startsWith('Send to '))!;
  assert.equal(sendBtn.getAttribute('disabled'), '');
  // The siblings are the first two other interactive roles: architect and orchestrator.
  assert.ok(box.includes('(architect)') && box.includes('(orchestrator)'));
  await act(async () => { click(sendBtn); await sleep(0); });
  assert.equal(sent.length, 0, 'a disabled Send sends nothing');
  await m.unmount();
});

test('specs/151 §11.4 (S9): Send sends one app.task_submit to the orchestrator with the assembled prompt, and nothing for a blank lesson', async () => {
  const { sendTeach } = await import('../src/screens/Team.tsx');
  const sent: Request[] = [];
  const ok = async (r: Request): Promise<Asked> => { sent.push(r); return { task_id: 't_99' } as Asked; };
  assert.deepEqual(await sendTeach(ok, ['builder', 'architect'], 'Keep diffs small.', NAMED), { kind: 'sent', task: 't_99' });
  assert.deepEqual(sent, [{ what: 'task.submit', arg: { target: 'orchestrator', prompt: `${HEADER}\n${TEACH_DELIMITER}\nKeep diffs small.` } }]);
  assert.equal(await sendTeach(ok, ['builder'], '  ', NAMED), null);
  assert.equal(await sendTeach(ok, [], 'x', NAMED), null);
  assert.equal(sent.length, 1, 'nothing sent for a blank lesson or no role');
  const refuse = async (): Promise<Asked> => { throw new Error('driver_seat_required: the console on ttys001 is driving‮'); };
  const r = await sendTeach(refuse, ['builder'], 'x', NAMED);
  assert.equal(r?.kind, 'refused');
  assert.ok(r?.kind === 'refused' && r.why.startsWith('driver_seat_required') && !r.why.includes('‮'), 'the refusal is shown, its hidden characters escaped');
  const noId = await sendTeach(async () => ({ request: 'aq-1' }), ['builder'], 'x', NAMED);
  assert.equal(noId?.kind, 'refused', 'no task id: not green');
});

test('specs/151 §11.4 (S9, review P2-b): the lesson\'s room is the turn\'s bound less the header and delimiter, and over it says by how much', () => {
  const room = teachRoom(['builder']);
  const head = Array.from(`Teach request for roles: builder. Check the lesson below against the Rule of 25 and the roles' current lessons for contradictions; do not write any lesson yourself.\n${TEACH_DELIMITER}\n`).length;
  assert.equal(room, PROMPT_MAX - head);
  assert.ok(teachRoom(['builder', 'architect']) < room, 'more roles, less room');
  const full = teachPrompt(['builder'], 'x'.repeat(room), NAMED);
  assert.ok(full !== null && Array.from(full).length === PROMPT_MAX, 'exactly at the bound: sent whole');
  assert.equal(teachPrompt(['builder'], 'x'.repeat(room + 1), NAMED), null, 'one over: not sent');
  const box = (ticked: string[], typed: string) => renderToStaticMarkup(<TeachBox info={info} light={false} v={{ role: 'builder', choices: ['builder', 'architect'], named: NAMED, ticked, typed, cannot: '', busy: false, outcome: null }} onTick={() => {}} onTyped={() => {}} onSend={() => {}} />);
  assert.ok(box(['builder'], 'x').includes(`maxLength="${room}"`) || box(['builder'], 'x').includes(`maxlength="${room}"`), 'the textarea holds no more than the room');
  // Typed to the room with one role, then a second ticked: the box says how far over, and Send stays disabled.
  const over = box(['builder', 'architect'], 'x'.repeat(room));
  const by = room - teachRoom(['builder', 'architect']);
  assert.ok(over.includes(`Over the length limit by ${by} characters: shorten the lesson or tick fewer roles.`));
  assert.match(over, /<button type="button" class="btn primary push" disabled="">Send to /);
});

test('specs/151 §11.4 (S9, review P2-c): only roles the daemon names enter the header; a manifest-only role is left out', () => {
  const named = namedRoles(['builder', 'operator'], ['orchestrator', 'architect']);
  assert.deepEqual(named, ['builder', 'orchestrator', 'architect'], 'theme roles without the operator, and the interactive ones');
  assert.equal(teachPrompt(['custom-role'], 'x', named), null, 'a role known only from a manifest is refused');
  assert.equal(teachPrompt(['builder', 'custom-role'], 'x', named), null);
  assert.deepEqual(teachChoices('custom-role', ['orchestrator', 'architect'], named), ['orchestrator', 'architect'], 'its page offers only named siblings');
  assert.deepEqual(teachChoices('builder', ['orchestrator', 'ghost'], named), ['builder', 'orchestrator'], 'an unnamed sibling is not offered');
  const html = renderToStaticMarkup(<TeachBox info={info} light={false} v={{ role: 'custom-role', choices: ['orchestrator'], named, ticked: ['orchestrator'], typed: 'x', cannot: '', busy: false, outcome: null }} onTick={() => {}} onTyped={() => {}} onSend={() => {}} />);
  assert.ok(html.includes('is not a role the daemon names'));
  assert.ok(html.includes('Teach request for roles: orchestrator.') && !/Teach request for roles:[^.]*custom-role/.test(html), 'the manifest-only role is not in the header');
  assert.equal([...html.matchAll(/type="checkbox"/g)].length, 1);
});
