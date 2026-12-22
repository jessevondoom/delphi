// Spec 151 amendment 151-A3 §11.5 rows 9-10, slice S10a: an agent's page from its manifest's front matter (`kb.get /v1/doc`, read
// by a fixed-key reader) and its lessons and open notes (`memory.role`), with the counts on the overview (`memory.roles`). Rendered.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureInfo } from '../src/bridge.ts';
import { inlineList, lessonItems, manifestFacts, roleRows } from '../src/team.ts';
import { assertInert, HOSTILE } from './hostile.ts';
import { html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { AGENT_NOT_SERVED, AgentFacts, AgentPage, TeamBody, lessonTag, memoryWords } = await import('../src/screens/Team.tsx');

const info = fixtureInfo();
const repo = new URL('../../', import.meta.url);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

test('specs/151 §11.5 row 9 (S10a): the fixed-key reader reads the five keys of every agent manifest in the repository', () => {
  const roles = readdirSync(new URL('agents/', repo)).filter((r) => !r.startsWith('.') && !r.includes('.'));
  assert.ok(roles.length >= 13);
  for (const role of roles) {
    const m = manifestFacts(readFileSync(new URL(`agents/${role}/AGENT.md`, repo), 'utf8'));
    for (const k of ['job', 'tier', 'budget', 'skills', 'read', 'write', 'execute'] as const) assert.ok(m[k] !== undefined, `${role}: ${k}`);
  }
  const b = manifestFacts(readFileSync(new URL('agents/builder/AGENT.md', repo), 'utf8'));
  assert.equal(b.job, 'Lead Engineer: Builds, Fixes Bugs, Runs Gates & PRs');
  assert.equal(b.tier, 'workhorse');
  assert.equal(b.budget, 40);
  assert.deepEqual(b.write, ['@worktree/**', 'skills/custom/**/scripts/**'], 'a trailing comment is cut');
  assert.ok(b.skills!.includes('tdd-execution') && b.skills!.includes('cross-session-coordination'));
});

test('specs/151 §11.5 (S10a): a key the reader cannot read is left out, and nothing else is read', () => {
  const fm = (body: string) => `---\n${body}\n---\n# x\n`;
  assert.deepEqual(manifestFacts('# no front matter\nrole: x\n'), {});
  assert.deepEqual(manifestFacts(fm('default_tier: "Work horse"\nmax_turn_budget: lots\nauthorized_skills: [ok, "Not A Skill"]')), {});
  assert.deepEqual(manifestFacts(fm('default_tier: fast\ndefault_tier: frontier')), {}, 'a key written twice is not read');
  assert.deepEqual(manifestFacts(fm('default_access_scope: {read: ["*"]}')), {}, 'a flow map is not read');
  assert.deepEqual(manifestFacts(fm('default_access_scope:\n  write: "@worktree/**"\n  execute: []')), { execute: [] }, 'a scope that is not a list is left out');
  assert.deepEqual(manifestFacts(fm('role: "a‮b"\nmemory_scope: "memory/x"\ntitle: X')), {}, 'a hidden character, and keys not named, are not read');
  assert.deepEqual(manifestFacts(fm('authorized_skills:\n  - a\n  - b\nmax_turn_budget: 9')), { skills: ['a', 'b'], budget: 9 });
  // Red-team read of #1142: a block scalar's marker alone is unreadable (P2-2); only a line of exactly `---` closes (P2-3).
  for (const marker of ['>', '|', '>-', '|-']) assert.deepEqual(manifestFacts(fm(`role: ${marker}\n  Lead Engineer\ndefault_tier: ${marker}\nmax_turn_budget: ${marker}`)), {}, marker);
  assert.deepEqual(manifestFacts('---\ndefault_tier: fast\n----\nmax_turn_budget: 9\n---  \n# x\n'), { tier: 'fast', budget: 9 }, 'a ---- line does not close the front matter');
  assert.deepEqual(manifestFacts('---\ndefault_tier: fast\n---\n'), { tier: 'fast' });
  assert.deepEqual(inlineList('["*", \'a b\', c-d]  # note'), ['*', 'a b', 'c-d']);
  assert.deepEqual(inlineList('[]'), []);
  for (const bad of ['["a"', 'a, b', '[a, "b]']) assert.equal(inlineList(bad), null, bad);
});

test('specs/151 §11.5 row 10 (S10a): lessons from each `###` of a lessons file, ratified with their scope; notes open', () => {
  const lessons = readFileSync(new URL('memory/agents/builder/lessons.md', repo), 'utf8');
  const items = lessonItems({ lessons: [{ from: 'workspace ratified', text: lessons }], notes: [{ text: 'Run the app gates first.', label: 'unreviewed note by builder, 2026-11-16' }] });
  assert.equal(items[0]!.title, '[L-BLD-001] TUI State Animation & Blink Anchors');
  assert.ok(items[0]!.note.startsWith('T: Implementing stateful terminal avatars. D: '), items[0]!.note);
  assert.equal(items.length, lessons.split(/^### /m).length, 'one item a `###` lesson, and the note');
  assert.ok(items.slice(0, -1).every((i) => i.state === 'ratified' && i.from === 'workspace') && items.at(-1)!.state === 'open');
  assert.deepEqual(lessonItems({ lessons: [{ from: 'w', text: '- one\n- two\n' }], notes: [] }).map((i) => i.title), ['one', 'two'], 'a file with no `###` gives its bullets');
  // Red-team read of #1142, P1: the daemon's plain "workspace" source is the working copy (local/memory/agents/<role>/lessons.md), not ratified.
  const three = lessonItems({ lessons: [{ from: 'operator ratified', text: '### A\n' }, { from: 'workspace ratified', text: '### B\n' }, { from: 'workspace', text: '### C\n' }], notes: [] });
  assert.deepEqual(three.map((i) => [i.state, i.from]), [['ratified', 'operator'], ['ratified', 'workspace'], ['working', 'workspace']]);
  assert.deepEqual(three.map(lessonTag), ['Ratified · operator', 'Ratified · workspace', 'Workspace lessons file · not ratified']);
  const tags = renderToStaticMarkup(createElement(AgentFacts, { m: {}, lessons: three }));
  assert.equal(tags.split('class="tag green"').length - 1, 2, 'only the two ratified files are drawn green');
  assert.ok(tags.includes('<span class="tag">Workspace lessons file · not ratified</span>'));
});

test('specs/151 §11.5 rows 9-10 (S10a): the page draws the manifest\'s facts, the lessons and the skills, and says what is not served', () => {
  const m = manifestFacts(readFileSync(new URL('agents/scout/AGENT.md', repo), 'utf8'));
  const items = lessonItems({ lessons: [{ from: 'workspace ratified', text: '### Ask one page at a time\n- slow site\n' }], notes: [{ text: 'A second ledger.', label: 'unreviewed note by scout' }] });
  const page = renderToStaticMarkup(createElement(AgentFacts, { m, lessons: items, openSkill: (s: string) => (s === 'repo-cartography' ? () => {} : null) }));
  for (const s of ['Broad Discovery, Repository Cartographer &amp; Literature Scout', 'Default Tier', 'fast', '25 turns', 'Write Scope', 'missions/**/research/**, context/domains/**', 'Deterministic Tools', 'repo-mapper, web-search, dependency-auditor', 'Open &amp; system lessons (2)', 'Ask one page at a time', 'Ratified · workspace', 'Open · not reviewed', 'Authorized skills (6)']) assert.ok(page.includes(s), s);
  assert.ok(page.includes(AGENT_NOT_SERVED.replace(/'/g, '&#x27;')), 'the configured tier and the hardening stay not served');
  assert.ok(page.includes('<button type="button" class="skill-pill">repo-cartography</button>') && page.includes('<span class="skill-pill">literature-survey</span>'), 'a skill the catalog holds opens; another is text');
  assert.ok(!/lessons and the skill matrix are not served/.test(page));
  // Nothing read: no fact card and no invented value; the lessons say why there are none.
  const none = renderToStaticMarkup(createElement(AgentFacts, { m: {}, lessons: null, lessonsSaid: 'the daemon refused (-32000): no role `x`' }));
  assert.ok(!none.includes('Default Tier') && !none.includes('turns') && !none.includes('Authorized skills'));
  assert.ok(none.includes('no role `x`'));
  assert.ok(renderToStaticMarkup(createElement(AgentFacts, { m: null, lessons: [] })).includes('This role has no lesson and no open note.'));
  // Lessons and notes as a daemon wrote them are text.
  assertInert(renderToStaticMarkup(createElement(AgentFacts, { m: {}, lessons: lessonItems({ lessons: [{ from: HOSTILE, text: `### ${HOSTILE}\n- ${HOSTILE}\n` }], notes: [{ text: HOSTILE, label: HOSTILE }] }) })), 'the agent page lessons');
});

test('specs/151 §11.5 row 10 (S10a): the overview cards carry the counts memory.roles serves, and nothing for a role it was not read for', () => {
  const memory = [{ role: 'scout', lesson_files: 2, notes: 1, findings: 0 }];
  assert.equal(memoryWords('scout', memory), '2 lesson files · 1 open note');
  assert.equal(memoryWords('builder', memory), 'No lessons or open notes', 'memory.roles lists every role with any');
  assert.equal(memoryWords('scout', null), '', 'not read: nothing drawn');
  const rows = roleRows(Object.keys(info.roles), [], {}, null);
  const body = renderToStaticMarkup(createElement(TeamBody, { info, light: false, agents: rows, skills: [], problem: '', filter: '', setFilter: () => {}, open: () => {}, memory }));
  assert.ok(body.includes('2 lesson files · 1 open note') && body.includes('No lessons or open notes'));
  assert.ok(!body.includes('per-role skill, lesson and authorization counts'), 'the old not-wired line is gone');
});

test('specs/151 §11.5 rows 9-10 (S10a) mounted: the page reads the manifest and memory.role through the bridge', async () => {
  const bridge = await fixtureBridge();
  const a = roleRows(Object.keys(info.roles), [{ rel_path: 'agents/builder/AGENT.md', kind: 'agent', zone: '', status: 'active', source_type: 'user_ratified', updated_at: '' }], {}, null).find((r) => r.role === 'builder')!;
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(createElement(AgentPage, { bridge, info, light: false, a, home: { label: 'Agents & Skills', go: () => {} }, fresh: 'x' })); await sleep(20); });
  const got = html(host);
  for (const s of ['Lead Engineer, Builder &amp; Verification Specialist', 'workhorse', '40 turns', '@worktree/**', 'Keep one slice to a commit', 'Run the app gates before the Rust ones', 'tdd-execution']) assert.ok(got.includes(s), s);
  await act(async () => { root.unmount(); });
  doc.body.removeChild(host);
});
