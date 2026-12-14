// Spec 138b §2.3 C3 (AC-13, AC-22): provisional decisions and held research in the window. Pure checks of `review.ts`, and the views as
// drawn with the hostile fixture.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { owedRows } from '../src/owed.ts';
import { decisionIdOf, discardArg, heldItem, heldOf, heldWords, NOTE_MAX, PASS, provisionalItem, ratifyArg, reviewArg } from '../src/review.ts';
import { HeldFacts, HeldResearch, ProvisionalReview } from '../src/screens/Review.tsx';
import { assertInert, HOSTILE } from './hostile.ts';

const H = 'ab'.repeat(32);
const E = 'he-0123456789abcdef01234567';
const conn = { connected: true, detail: 'attached', paired: 'app-0a1b2c', grants: ['read', 'review', 'private'], methods: ['pending.list', 'pending.ratify', 'pending.discard', 'pending.pass', 'decisions.review'] };
const entry = (o: Record<string, unknown> = {}) => ({ entry_id: E, source: { host: 'example.org', url: 'https://example.org/x', class: 'weak', retrieved: '2026-12-14' }, taint: 'external_untrusted', summary: 'A page', content_blake3: H, ...o });

test('spec 138b C3 AC-13 a provisional decision is kept or reverted by its id and payload hash, with the note typed', () => {
  assert.equal(decisionIdOf('provisional:dec_a'), 'dec_a');
  for (const bad of ['dec_a', 'provisional:../x', 'provisional:', 'raised:dec_a']) assert.equal(decisionIdOf(bad), null, bad);
  assert.deepEqual(provisionalItem('dec_a', H), { id: 'provisional:dec_a', hash: H });
  assert.deepEqual(reviewArg('dec_a', H, 'rejected', '  keep t_016 paused ', 'n'), { act: 'decisions_review', decision_id: 'dec_a', payload_blake3: H, resolution: 'rejected', note: 'keep t_016 paused', nonce: 'n' });
  assert.deepEqual(reviewArg('dec_a', H, 'ratified', '', 'n'), { act: 'decisions_review', decision_id: 'dec_a', payload_blake3: H, resolution: 'ratified', nonce: 'n' });
  assert.equal(reviewArg('dec_a', H, 'ratified', 'x'.repeat(NOTE_MAX + 1), 'n'), null);
  assert.equal(reviewArg('dec_a', 'x', 'ratified', '', 'n'), null);
  assert.equal(reviewArg('dec_a', H, 'ratified', '', ''), null);
  // The owed list's provisional row carries the hash and the task; a hash not of its form is dropped.
  const rows = owedRows({ items: [{ kind: 'provisional', id: 'provisional:dec_a', label: 'provisional decision of a build', payload_blake3: H, task: 't_0001' }, { kind: 'provisional', id: 'provisional:dec_b', label: 'x', payload_blake3: `${H}<b>` }] });
  assert.deepEqual([rows[0]!.hash, rows[0]!.task, rows[1]!.hash], [H, 't_0001', undefined]);
});

test('spec 138b C3 AC-13 held research is named by its id, never a path; ratify carries the hash drawn', () => {
  const [e] = heldOf({ items: [entry(), entry({ entry_id: 'example.org/a.md' }), entry({ entry_id: '../x' }), entry({ content_blake3: 'x' })] });
  assert.ok(e);
  assert.equal(heldOf({ items: [entry(), entry({ entry_id: 'example.org/a.md' })] }).length, 1, 'an id not of the daemon\'s form is left out');
  assert.deepEqual(heldItem(e), { id: `held:${E}`, hash: H });
  assert.deepEqual(ratifyArg(e, 'n'), { act: 'pending_ratify', entry_id: E, content_blake3: H, nonce: 'n' });
  assert.equal(ratifyArg(e, ''), null);
  assert.deepEqual(discardArg(e), { act: 'pending_discard', entry_id: E });
  assert.deepEqual(PASS, { act: 'pending_pass' });
  assert.equal(heldWords(conn, 'app'), '');
  assert.match(heldWords({ ...conn, grants: ['read', 'review'] }, 'app'), /`private` grant/);
});

test('spec 138b C3 AC-22 held research and the review are drawn inert, and no button takes its words from them', () => {
  const [e] = heldOf({ items: [entry({ summary: `A page\n${HOSTILE}`, taint: HOSTILE, source: { host: HOSTILE, url: `https://example.org/${HOSTILE}`, class: HOSTILE, retrieved: HOSTILE } })] });
  assertInert(renderToStaticMarkup(createElement(HeldFacts, { e: e! })), 'a held entry');
  const hostile = { kind: 'app', workRead: async () => { throw new Error(HOSTILE); }, workAct: async () => ({}), nonce: async () => 'x', guardRearm: async () => 'x' } as unknown as Bridge;
  const c = { ...conn, paired: `app-0a1b2c${HOSTILE}` };
  assertInert(renderToStaticMarkup(createElement(HeldResearch, { bridge: hostile, conn: c })), 'the held research', false);
  const review = renderToStaticMarkup(createElement(ProvisionalReview, { owedId: 'provisional:dec_a', hash: H, task: `t_1${HOSTILE}`, bridge: hostile, conn: c }));
  assertInert(review, 'a provisional decision\'s review', false);
  assert.deepEqual([...review.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]), ['Keep', 'Revert']);
  assert.match(review, /<textarea[^>]*><\/textarea>/, 'the note starts empty');
  // Without `review`: no button, the command that gives it.
  const no = renderToStaticMarkup(createElement(ProvisionalReview, { owedId: 'provisional:dec_a', hash: H, task: '', bridge: hostile, conn: { ...conn, grants: ['read', 'private'] } }));
  assert.ok(!no.includes('<button') && /does not hold `review`/.test(no));
});
