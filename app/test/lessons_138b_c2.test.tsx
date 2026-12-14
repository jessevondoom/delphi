// Spec 138b §2.3 C2 (AC-13, AC-22): `/retro`'s rules and the accepted lessons in the window. Pure checks of `lessons.ts`, and the views
// as drawn with the hostile fixture.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { BATCH_MAX, dropArg, keepAllArg, keepArg, keepable, reviewWords, ruleItem, rulesOf, rulesWords, teachArg, TEACH_MAX, unteachArg } from '../src/lessons.ts';
import { RoleLessons, RuleFacts, RuleReview } from '../src/screens/Lessons.tsx';
import { assertInert, HOSTILE } from './hostile.ts';

const H = 'ab'.repeat(32);
const H2 = 'cd'.repeat(32);
const KEY = `rule:${'0'.repeat(24)}`;
const rule = (o: Record<string, unknown> = {}) => ({ ref: 'm-1/p_1', key: KEY, op: 'add', scope: 'workspace', scopes: ['workspace'], text: 'Pin the toolchain.', rationale: 'two builds failed', target: '', at: '2026-12-14T00:00:00Z', source: { by: 'suggest_rule', mission: 'm-1' }, taint: 'L3', blocked: [], content_blake3: H, ...o });
const conn = { connected: true, detail: 'attached', paired: 'app-0a1b2c', grants: ['read', 'review', 'private'], methods: ['rules.list', 'retro.accept', 'retro.reject', 'lesson.unteach', 'lesson.teach'] };

test('spec 138b C2 AC-13 a rule is kept by its reference and the hash drawn, into a scope the daemon offers; never by its text', () => {
  const rs = rulesOf({ rules: [rule({ scopes: ['operator', 'workspace'], scope: 'operator' }), rule({ ref: 'm-1/p_2', key: `rule:${'1'.repeat(24)}`, content_blake3: H2, blocked: ['contradicts L-W-002'] })], promotions: 1, lessons: [] });
  assert.equal(rs.rules.length, 2);
  assert.equal(rs.promotions, 1);
  const [a, b] = [rs.rules[0]!, rs.rules[1]!];
  assert.deepEqual(keepArg(a, 'operator', 'n'), { act: 'retro_accept', ref: 'm-1/p_1', content_blake3: H, scope: 'operator', nonce: 'n' });
  assert.equal(keepArg(b, 'operator', 'n'), null, 'a scope the daemon does not offer for it');
  assert.equal(keepArg(a, 'workspace', ''), null, 'no nonce');
  assert.deepEqual(dropArg(b), { act: 'retro_reject', ref: 'm-1/p_2' });
  assert.deepEqual(ruleItem(a), { id: KEY, hash: H });
  // "Keep all" covers what nothing blocks, each rule with its own nonce; one missing and nothing is built.
  assert.deepEqual(keepable(rs.rules).map((r) => r.ref), ['m-1/p_1']);
  assert.deepEqual(keepAllArg(rs.rules, { [a.key]: 'n1', [b.key]: 'n2' }), { act: 'retro_accept', batch: [{ ref: 'm-1/p_1', content_blake3: H, nonce: 'n1' }, { ref: 'm-1/p_2', content_blake3: H2, nonce: 'n2' }] });
  assert.equal(keepAllArg(rs.rules, { [a.key]: 'n1' }), null);
  assert.equal(keepAllArg(Array.from({ length: BATCH_MAX + 1 }, () => a), { [a.key]: 'n' }), null);
  assert.equal(keepAllArg([], {}), null);
  // A row whose reference, key or hash is not of the daemon's form is left out.
  for (const bad of [{ ref: '../x' }, { ref: 'm-1/p 1' }, { key: 'rule:x' }, { content_blake3: 'x' }]) assert.equal(rulesOf({ rules: [rule(bad)] }).rules.length, 0, JSON.stringify(bad));
});

test('spec 138b C2 AC-13 a lesson is unlearned by its role and id; a typed lesson is sent as typed with the form\'s nonce', () => {
  const ls = rulesOf({ lessons: [{ role: 'builder', scope: 'workspace', id: 'L-W-001', text: 'T: a D: b', content_blake3: H, history: [{ event: 'taught', date: '2026-12-14', channel: 'app:app-0a1b2c' }] }, { role: '../x', id: 'L', content_blake3: H }] }).lessons;
  assert.equal(ls.length, 1);
  assert.deepEqual(unteachArg(ls[0]!), { act: 'lesson_unteach', role: 'builder', id: 'L-W-001' });
  assert.deepEqual(teachArg('builder', 'T: a D: b', 'n'), { act: 'lesson_teach', role: 'builder', text: 'T: a D: b', nonce: 'n' });
  assert.equal(teachArg('builder', '  ', 'n'), null);
  assert.equal(teachArg('builder', 'x'.repeat(TEACH_MAX + 1), 'n'), null);
  assert.equal(teachArg('builder', 'T: a', ''), null);
  // The grants: the read takes `private`, the acts `review`; an older daemon is told to update.
  assert.equal(rulesWords(conn, 'app'), '');
  assert.match(rulesWords({ ...conn, grants: ['read', 'review'] }, 'app'), /`private` grant/);
  assert.equal(reviewWords(conn, 'retro.accept'), '');
  assert.match(reviewWords({ ...conn, grants: ['read', 'private'] }, 'retro.accept'), /does not hold `review`/);
  assert.match(reviewWords({ ...conn, methods: ['rules.list'] }, 'lesson.teach'), /must be updated/);
});

test('spec 138b C2 AC-22 a proposed rule and the lessons are drawn inert, and no button takes its words from them', () => {
  const r = rulesOf({ rules: [rule({ text: `Pin it.\n${HOSTILE}`, rationale: HOSTILE, op: 'add', target: HOSTILE, scope: HOSTILE, taint: HOSTILE, source: { by: HOSTILE, mission: HOSTILE }, blocked: [HOSTILE] })] }).rules[0]!;
  assert.ok(r, 'a hostile text keeps the row; its reference and hash are of the daemon\'s form');
  const html = renderToStaticMarkup(createElement(RuleFacts, { r }));
  assertInert(html, 'a proposed rule');
  // Mounted, with a hostile daemon's refusal: what is drawn before the read returns, and the words are the app's.
  const hostile = { kind: 'app', workRead: async () => { throw new Error(HOSTILE); }, workAct: async () => ({}), nonce: async () => 'x', guardRearm: async () => 'x' } as unknown as Bridge;
  const c = { ...conn, paired: `app-0a1b2c${HOSTILE}` };
  assertInert(renderToStaticMarkup(createElement(RuleReview, { reference: 'm-1/p_1', bridge: hostile, conn: c })), 'the rule review', false);
  assertInert(renderToStaticMarkup(createElement(RoleLessons, { role: 'builder', bridge: hostile, conn: c })), 'the role\'s lessons', false);
  // Without `private` the view says so and reads nothing; without `review` there is no Teach.
  const noPrivate = renderToStaticMarkup(createElement(RoleLessons, { role: 'builder', bridge: hostile, conn: { ...conn, grants: ['read', 'review'] } }));
  assert.match(noPrivate, /`private` grant/);
  assert.ok(!noPrivate.includes('<textarea'), 'the teach form is never open on its own');
});
