// Spec 138b P1 (AC-6): the mission notebook in the app, read, under the `private` grant. Without it the view says what the grant is
// and how to give it; with it, each entry is drawn inert with its attribution, its taint and `selected_by` ("not recorded" where the
// console that pinned it recorded neither). Nothing in the view pins, saves or exports.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { escapeDeep } from '../src/inert.ts';
import { Notes, NotesBody, type NoteEntry } from '../src/screens/Notes.tsx';
import type { Conn } from '../src/types.ts';
import { HOSTILE, assertInert } from './hostile.ts';

const app = { kind: 'app' } as unknown as Bridge;
const base: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'answer', 'control'], methods: ['owed.list', 'answer'] };

test('spec 138b AC-6 the Notebook without `private` says what the grant is and how to give it, and shows nothing else', () => {
  const html = renderToStaticMarkup(createElement(Notes, { bridge: app, conn: base }));
  assert.ok(html.includes('`private` grant') && html.includes('delphi app grant &#x27;app-0a1b2c&#x27; private'), html);
  assert.ok(!html.includes('Reading the notebook'));
});

test('spec 138b AC-6 the Notebook shows each entry with its attribution, taint and selected_by, inert', () => {
  const entries: NoteEntry[] = escapeDeep([
    { at: '2026-12-01T10:00:00Z', attribution: `reply from builder ${HOSTILE}`, text: `The build passed. ${HOSTILE}`, cut: false, taint: null, selected_by: null },
    { at: '2026-12-02T10:00:00Z', attribution: 'read kb/notes.md', text: 'kb/notes.md\nsha256:abc', cut: true, taint: 'external_untrusted', selected_by: 'app:app-0a1b2c' },
  ]);
  const html = renderToStaticMarkup(createElement(NotesBody, { entries }));
  assertInert(html, 'the Notebook');
  assert.ok(html.includes('reply from builder') && html.includes('taint: not recorded · selected by: not recorded'), html);
  assert.ok(html.includes('taint: external_untrusted · selected by: app:app-0a1b2c') && html.includes('… (cut)'), html);
  assert.ok(!/<button/.test(html), 'an entry carries no button');
  assert.ok(renderToStaticMarkup(createElement(NotesBody, { entries: [] })).includes('Nothing is pinned'));
  const src = readFileSync(new URL('../src/screens/Notes.tsx', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
  assert.match(src, /useEffect\(\(\) => \{\s*setEntries\(null\);/);
  assert.match(src, /\[bridge, blocked, conn\.connected, conn\.paired, where, mission\]/);
  assert.ok(src.includes("bridge.privy('notes', mission)") && !src.includes('app.notes_get') && !/notes_pin|kb_save|\.request\(|\.answer\(/.test(src));
});
