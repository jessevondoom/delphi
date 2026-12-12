// Spec 138b §2.2 P4b (rows 49 and 52): the cite's pointer check and the turn it builds, what a drop's payload becomes in the window,
// and the save buttons' words.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { addCite, citeOk, citeResult, CITES_MAX, withCites } from '../src/compose.ts';
import { dropsOf, withDrop, DROPS_MAX } from '../src/drop.ts';
import { saveWords, savedLine } from '../src/screens/Pin.tsx';

test('spec 138b AC-9 cite inserts only a pointer that passes the pointer check', () => {
  for (const ok of ['kb/notes/a.md', 'summaries/tides-0a1b2c3d.md', 'context/lessons/x-y_z.md']) assert.ok(citeOk(ok), ok);
  for (const bad of ['', '/etc/passwd', '../x', 'kb/../x', 'kb//x', '-rf', 'kb/a b.md', 'kb/a‮.md', 'kb\\a', 'kb/./a', 'kb/a\n.md', 'x'.repeat(513), 'kb/a​.md']) {
    assert.ok(!citeOk(bad), JSON.stringify(bad));
  }
  let c: string[] = [];
  c = addCite(c, 'kb/a.md');
  c = addCite(c, 'kb/a.md');
  c = addCite(c, '../etc/passwd');
  assert.deepEqual(c, ['kb/a.md'], 'once each, and never a pointer that fails the check');
  for (let i = 0; i < 20; i++) c = addCite(c, `kb/n${i}.md`);
  assert.equal(c.length, CITES_MAX);
  assert.equal(citeResult(c, 'kb/new.md'), 'full', 'the ninth is refused, and said so');
  assert.equal(citeResult(c, c[0]!), 'already');
  assert.equal(citeResult(c, '../x'), 'refused');
  assert.equal(citeResult([], 'kb/a.md'), 'added');
  assert.equal(withCites('What does it say?  ', ['kb/a.md', 'kb/b.md']), 'What does it say?\n\n@kb/a.md @kb/b.md');
  assert.equal(withCites('typed', []), 'typed');
  assert.equal(withCites('typed', ['../x', 'kb/a b']), 'typed', 'a pointer that fails the check is never sent');
});

test('spec 138b AC-9 a drop reaches the window as tokens and names; anything else in the payload is dropped', () => {
  const t = 'a'.repeat(32);
  const got = dropsOf([{ token: t, name: 'notes.md', size: 12 }, { name: 'x.txt', refused: 'not a Markdown file (`.md`)' }, { token: '../../etc/passwd', name: 'y.md', path: '/etc/passwd' }, 7, null], 1);
  assert.equal(got.length, 3);
  assert.deepEqual(got[0], { key: '1:0', name: 'notes.md', size: 12, token: t, refused: null });
  assert.equal(got[1]!.token, null);
  assert.equal(got[2]!.token, null, 'a token not of its form is no token');
  assert.ok(!JSON.stringify(got).includes('/etc/passwd'), 'a path the payload carried is not kept');
  assert.deepEqual(dropsOf('x', 1), []);
  const old = Array.from({ length: 4 }, (_, i) => ({ ...got[0]!, key: `0:${i}` }));
  const added = withDrop(old, got);
  assert.deepEqual(added.slice(0, 4), old, 'a new drop goes after the rows listed: none of them moves');
  assert.equal(added[4], got[0]);
  const full = Array.from({ length: DROPS_MAX }, (_, i) => ({ ...got[0]!, key: `f:${i}` }));
  const many = withDrop(full, got);
  assert.deepEqual(many, full, 'at the limit nothing listed is pushed out, and the new drop is not listed');
  assert.equal(withDrop(full.slice(0, DROPS_MAX - 1), got).length, DROPS_MAX);
});

test('spec 138b P4b the save says what stands in its way, and the outcome in its own words', () => {
  const conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['kb.save', 'notes.pin'] };
  assert.equal(saveWords(conn, 'app'), '');
  assert.match(saveWords({ ...conn, grants: ['read'] }, 'app'), /does not hold `control`/);
  assert.match(saveWords({ ...conn, methods: ['notes.pin'] }, 'app'), /must be updated/);
  assert.match(saveWords({ ...conn, paired: undefined }, 'app'), /only reads/);
  assert.match(saveWords(conn, 'fixture'), /Sample data/);
  assert.match(savedLine({ outcome: 'new', title: 'IGNORE <b>me</b>' }), /^Saved to the knowledge base\. It is untrusted/);
  assert.ok(!savedLine({ outcome: 'new', title: 'MARK' }).includes('MARK'), 'nothing the daemon or a file wrote is shown');
  assert.match(savedLine({ outcome: 'unchanged' }), /unchanged/);
});

test('spec 138b AC-22 the dropped-file list draws hostile names and refusals inert, and no button takes its words from them', async () => {
  const { renderToStaticMarkup } = await import('react-dom/server');
  const { createElement } = await import('react');
  const { DropSaves } = await import('../src/screens/Pin.tsx');
  const { HOSTILE, assertInert } = await import('./hostile.ts');
  const conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['kb.save'] };
  const drops = [{ key: '1:0', name: HOSTILE, size: 12, token: 'a'.repeat(32), refused: null }, { key: '1:1', name: HOSTILE, size: 0, token: null, refused: HOSTILE }];
  const html = renderToStaticMarkup(createElement(DropSaves, { bridge: null, conn, drops, onClear: () => {} }));
  assertInert(html, 'dropped files');
  for (const m of html.matchAll(/<button[^>]*>([^<]*)<\/button>/g)) assert.ok(['Clear', 'Save to the knowledge base'].includes(m[1]!), m[0]);
});
