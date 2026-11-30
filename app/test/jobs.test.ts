import assert from 'node:assert/strict';
import { test } from 'node:test';
import { canRunJobs, confirmWord, JOBS, modeWords, parsePreflight, preflightRequest, resultWords, spentWords, startRequest, typedBack, whatCanRun } from '../src/jobs.ts';

test('spec 143 §2.8: a job button asks the preflight first and names only its job', () => {
  assert.deepEqual([...JOBS], ['pages', 'consolidation', 'validation']);
  assert.deepEqual(preflightRequest('pages'), { what: 'job.preflight', arg: { job: 'pages' } });
  assert.deepEqual(startRequest('validation', false), { what: 'job.start', arg: { job: 'validation', confirmed: false } });
  assert.deepEqual(startRequest('consolidation', true), { what: 'job.start', arg: { job: 'consolidation', confirmed: true } });
});

test('the button shows the job’s mode and what was spent today', () => {
  const p = parsePreflight({ admission: 'confirm', mode: 'manual', bridged: true, usage: { calls_today: 100, tokens_today: 1_000_000, daily_calls: 100, daily_tokens: 1_000_000 } });
  assert.equal(modeWords(p), 'manual: runs only when you start it');
  assert.equal(spentWords(p.usage), 'today: 100 of 100 calls, 1,000,000 of 1,000,000 tokens');
  assert.equal(modeWords(parsePreflight({ admission: 'not_bridged', mode: 'auto', bridged: false })), 'not through the bridge: its own switches decide');
  assert.equal(modeWords(parsePreflight({ admission: 'admit', mode: 'auto', bridged: true })), 'auto: runs by itself while the daemon is idle, and by hand');
  assert.equal(spentWords(undefined), '');
  // A body of the wrong shape says nothing it does not know.
  assert.deepEqual(parsePreflight('x'), { admission: 'unknown', mode: undefined, bridged: undefined, usage: undefined });
});

test('AC-19, the app’s half: past the daily cap only the typed word passes, and nothing passes the ceiling or off', () => {
  assert.equal(whatCanRun({ admission: 'admit' }).can, 'start');
  assert.equal(whatCanRun({ admission: 'not_bridged' }).can, 'start');
  assert.equal(whatCanRun({ admission: 'confirm' }).can, 'confirm');
  for (const a of ['ceiling', 'off', 'quota', 'no_route', 'unknown']) assert.equal(whatCanRun({ admission: a }).can, 'none', a);
  const word = confirmWord(() => 0.5);
  assert.match(word, /^[a-z]+$/);
  assert.ok(typedBack(` ${word.toUpperCase()} `, word));
  assert.ok(!typedBack('', word) && !typedBack(`${word}x`, word) && !typedBack('yes', word));
  assert.notEqual(confirmWord(() => 0), confirmWord(() => 0.99), 'the word changes');
});

test('only a window whose key holds `jobs` may start a job', () => {
  assert.ok(canRunJobs({ connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'jobs'] }));
  assert.ok(!canRunJobs({ connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request'] }));
  assert.ok(!canRunJobs({ connected: true, detail: '', paired: null, grants: ['jobs'] }));
  assert.ok(!canRunJobs({ connected: false, detail: '', paired: 'app-0a1b2c', grants: ['jobs'] }));
});

test('what a job did is said from the daemon’s answer', () => {
  assert.equal(resultWords('pages', { topics: 3, built: [{}, {}], failed: [{}], stopped: null }), '2 of 3 due pages rebuilt, 1 did not land.');
  assert.equal(resultWords('pages', { topics: 2, built: [], failed: [], stopped: 'today’s limit' }), '0 of 2 due pages rebuilt. Stopped: today’s limit');
  assert.equal(resultWords('consolidation', { merged: 2, proposed: 1, tokens: 12_345 }), '2 merged, 1 proposed, 12,345 tokens.');
  assert.equal(resultWords('validation', { checked: 4, facts: [], stopped: null }), '4 claims checked.');
});
