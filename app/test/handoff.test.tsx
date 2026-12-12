// Spec 138b §2.2 P3 (AC-8): host handoffs, sessions and missions in the window. Pure checks of `sessions.ts` and the views as drawn.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { HandoffBody, HandoffList, resumeWords } from '../src/screens/Handoff.tsx';
import { actWords, MissionRows, ReopenPanel } from '../src/screens/Missions.tsx';
import { handoffItem, handoffOf, sessionBegan, handoffRows, missionCommand, missionItem, missionsOf, newSessionArg, openArg, refusalOf, resumeArg, sessionItem } from '../src/sessions.ts';
import { UNUSUAL_ID } from '../src/owed.ts';

const H = 'ab'.repeat(32);
const ID = 'ho_host_abcdef0123456789';
const buttons = (html: string): string[] => [...html.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]!);

test('spec 138b AC-8 resume only on an opened handoff', () => {
  const rows = handoffRows({ handoffs: [{ handoff_id: ID, host: 'codex', at: '2026-12-07T10:00:00.000Z', size_bytes: 900 }] });
  // The list's rows open a handoff beside it (specs/151 §11.5 row 14) and nothing there resumes: there is no default and no "latest".
  const list = buttons(renderToStaticMarkup(createElement(HandoffList, { rows, onOpen: () => {} })));
  assert.equal(list.length, 1);
  assert.ok(list[0]!.includes(ID) && !/Resume/.test(list[0]!), list[0]);
  const h = handoffOf({ handoff: { handoff_id: ID, host: 'codex', taint: 'external_untrusted', target_agent: 'builder', runs_as: 'builder', falls_back: false, body: 'Objective: finish', payload_blake3: H } })!;
  const html = renderToStaticMarkup(createElement(HandoffBody, { h, cannot: '', armed: false, said: '', sent: false, busy: false, onResume: () => {} }));
  assert.deepEqual(buttons(html), ['Resume in this mission']);
  assert.match(html, /aria-disabled="true"/, 'not armed: the click does not count yet');
  assert.ok(html.includes('external_untrusted') && html.includes('the host') && html.includes(H), 'the taint, the author and the hash are drawn');
  // Resumed: the button is gone. Cannot resume: the reason, and no button.
  assert.deepEqual(buttons(renderToStaticMarkup(createElement(HandoffBody, { h, cannot: '', armed: true, said: 'Resumed.', sent: true, busy: false, onResume: () => {} }))), []);
  assert.deepEqual(buttons(renderToStaticMarkup(createElement(HandoffBody, { h, cannot: 'no seat', armed: true, said: '', sent: false, busy: false, onResume: () => {} }))), []);
  // What it sends: the id and the hash, and the nonce; never the body. The nonce's item is the handoff and its hash.
  assert.deepEqual(resumeArg(h, 'n'), { act: 'resume', handoff_id: ID, payload_blake3: H, nonce: 'n' });
  assert.deepEqual(handoffItem(h), { id: `handoff:${ID}`, hash: H });
  // A reply not of the daemon's shape draws nothing to act on.
  for (const bad of [{}, { handoff: { handoff_id: 'latest', payload_blake3: H, body: 'x', target_agent: 'a', runs_as: 'a' } }, { handoff: { handoff_id: ID, payload_blake3: 'x', body: 'x', target_agent: 'a', runs_as: 'a' } }, { handoff: { handoff_id: ID, payload_blake3: H, target_agent: 'a', runs_as: 'a' } }]) {
    assert.equal(handoffOf(bad), null, JSON.stringify(bad));
  }
});

test('spec 138b AC-8 a new session and a reopened mission send ids and hashes; a held mission is not reopened; a hostile id is not put in a command', () => {
  const m = missionsOf({ mission_id: 'm-now', session_id: 's2', session_blake3: H, missions: [
    { mission_id: 'm-now', last_active: '2026-12-07T10:00:00.000Z', open: true, held: false, current: true, mission_blake3: H },
    { mission_id: 'm-earlier', last_active: null, open: false, held: false, current: false, mission_blake3: H },
    { mission_id: 'm-held', last_active: null, open: false, held: true, current: false, mission_blake3: H },
  ] })!;
  assert.deepEqual(newSessionArg(m, 'n'), { act: 'new_session', mission_id: 'm-now', payload_blake3: H, nonce: 'n' });
  assert.deepEqual(sessionItem(m), { id: 'session:m-now', hash: H });
  const [now, earlier, held] = m.rows;
  assert.deepEqual(openArg(earlier!, 'n'), { act: 'open_mission', mission_id: 'm-earlier', payload_blake3: H, nonce: 'n' });
  assert.deepEqual(missionItem(earlier!), { id: 'mission:m-earlier', hash: H });
  assert.equal(openArg(held!, 'n'), null, 'a held mission is not reopened');
  assert.equal(openArg(now!, 'n'), null, 'the current one is not reopened');
  assert.deepEqual(buttons(renderToStaticMarkup(createElement(ReopenPanel, { row: held!, cannot: '', armed: true, said: '', busy: false, onReopen: () => {} }))), []);
  assert.deepEqual(buttons(renderToStaticMarkup(createElement(ReopenPanel, { row: earlier!, cannot: '', armed: true, said: '', busy: false, onReopen: () => {} }))), ['Reopen this mission here']);
  assert.deepEqual(buttons(renderToStaticMarkup(createElement(MissionRows, { rows: m.rows, onChoose: () => {} }))), ['Choose', 'Choose'], 'the current mission is not chosen again');
  // A host session and an id not of the form are left out of the list.
  assert.deepEqual(missionsOf({ mission_id: 'm-now', session_blake3: H, missions: [{ mission_id: 'host-abcdef0123456789', mission_blake3: H }, { mission_id: "m'; rm -rf ~", mission_blake3: H }] })!.rows, []);
  // The copyable command: an id of the daemon's form, shell-quoted; anything else is never put in a command.
  assert.deepEqual(missionCommand('m-earlier'), { command: "delphi chat --mission 'm-earlier'", words: 'Or at a terminal:' });
  for (const bad of ["m'; rm -rf ~", '$(id)', 'M-1', 'host-abcdef0123456789', '-m']) assert.deepEqual(missionCommand(bad), { command: null, words: UNUSUAL_ID }, bad);
});

test('spec 138b AC-8 the acts need control, the daemon that has them and the driver seat, and the fixed refusals are matched whole', () => {
  const base = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control', 'private'], methods: ['handoff.resume', 'session.new', 'mission.open'] };
  assert.match(resumeWords({ ...base, grants: ['read'] }, 'app'), /does not hold `control`/);
  assert.match(resumeWords({ ...base, methods: [] }, 'app'), /must be updated/);
  assert.match(resumeWords(base, 'app'), /needs the driver seat/);
  assert.equal(resumeWords({ ...base, seat: { state: 'driving' } } as typeof base, 'app'), '');
  assert.match(actWords(base, 'app', 'session.new'), /needs the driver seat/);
  assert.equal(actWords({ ...base, seat: { state: 'driving' } } as typeof base, 'app', 'mission.open'), '');
  assert.equal(refusalOf(new Error('the daemon refused (-32602): the handoff changed since it was drawn: open it again')), 'The handoff changed since it was drawn. Nothing was started: open it again.');
  assert.equal(refusalOf(new Error('the daemon refused (-32602): the session changed since it was drawn: read the missions again')), 'Another session began since this was drawn. Nothing was started: read again.');
  // Anchored: a refusal that only contains the words is shown as given, not taken for the fixed one.
  const forged = 'the daemon refused (-32000): x the handoff changed since it was drawn: open it again';
  assert.equal(refusalOf(new Error(forged)), forged);
  assert.equal(refusalOf(new Error(`the daemon refused (-32602): the handoff changed since it was drawn: open it again\nmore`)), `the daemon refused (-32602): the handoff changed since it was drawn: open it again\nmore`);
});

test('spec 138b AC-8 the view waits for its own mission\'s session.started, and a handoff with a field not of its form is not drawn', () => {
  const ev = (mission: string, session: string) => ({ type: 'session.started', mission_id: mission, payload: { session_id: session } });
  // The console's mission begins a session with the same id: the app's view does not clear (red-team read of #1072).
  assert.equal(sessionBegan([ev('m-console', 's3')], 'm-app', 's3'), false);
  assert.equal(sessionBegan([ev('m-app', 's2')], 'm-app', 's3'), false);
  assert.equal(sessionBegan([ev('m-console', 's3'), ev('m-app', 's3')], 'm-app', 's3'), true);
  assert.equal(sessionBegan([{ type: 'session.started', payload: { session_id: 's3' } }], 'm-app', 's3'), false, 'an event with no mission is not the app\'s');
  const ok = { handoff_id: ID, host: 'codex', taint: 'external_untrusted', target_agent: 'builder', runs_as: 'builder', falls_back: false, body: 'x', payload_blake3: H };
  assert.ok(handoffOf({ handoff: ok }));
  for (const bad of [{ host: 'co dex' }, { host: '' }, { taint: '' }, { taint: 'External' }, { runs_as: 'orchestrator' }, { falls_back: 'no' }, { target_agent: '../x' }]) {
    assert.equal(handoffOf({ handoff: { ...ok, ...bad } }), null, JSON.stringify(bad));
  }
  assert.ok(handoffOf({ handoff: { ...ok, runs_as: 'orchestrator', falls_back: true } }), 'a fallback said by the daemon is drawn');
  assert.equal(refusalOf(new Error('the daemon refused (-32601): this handoff was already resumed')), 'This handoff was already resumed. Nothing was started.');
  assert.equal(refusalOf(new Error('the daemon refused (-32602): the mission changed since it was drawn: read the missions again')), 'The mission changed since it was drawn. Nothing was opened: read again.');
});
