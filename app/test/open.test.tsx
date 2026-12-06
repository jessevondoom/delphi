// Spec 138b §2.5 H3 item 3, AC-18: items whose names hold a bidirectional mark, a control character and a look-alike open. The case,
// confirmed first (the A2 re-check's P3-1 reached the spec as one line): every string the daemon sends passes `inertBridge`, which
// escapes it for display, so a document named with U+202E was asked for by its escaped name and the knowledge base answered 404.
// Now each openable item keeps its raw name beside the escaped one, out of sight, and the raw name is what is sent back.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { inertBridge, type Bridge, type KbReply } from '../src/bridge.ts';
import { learned, type RoleMemory } from '../src/ency.ts';
import { escapeDeep, escapeHidden, rawOf, RAW_IDS } from '../src/inert.ts';
import { docTarget, listTarget, type DocRow } from '../src/kb.ts';
import { items } from '../src/output.ts';
import { RoleBody } from '../src/screens/Memory.tsx';
import { entryOf } from '../src/view.ts';

const NAMES = {
  bidi: 'notes/report‮fdp.md',
  control: 'notes/bell\u0007and\u001Bescape.md',
  lookAlike: 'notes/gіthub-review.md',
};
const row = (rel_path: string): DocRow => ({ rel_path, kind: 'note', zone: 'context', status: 'active', source_type: 'internal_generated', updated_at: '2026-12-05T10:00:00Z' });

/** A daemon's knowledge base that holds the three documents under their real names, behind the window's one gate. */
function daemon(): { bridge: Bridge; asked: string[] } {
  const asked: string[] = [];
  const kb = async (t: string): Promise<KbReply> => {
    asked.push(t);
    if (t.startsWith('/v1/documents')) return { status: 200, body: Object.values(NAMES).map(row) };
    const path = new URLSearchParams(t.slice(t.indexOf('?'))).get('path') ?? '';
    if (t.startsWith('/v1/doc?') && Object.values(NAMES).includes(path)) return { status: 200, body: { path, collection: 'notes', status: 'active', stale: false, text: '# found' } };
    if (t.startsWith('/v1/search')) return { status: 200, body: { query: 'q', results: Object.values(NAMES).map((p, i) => ({ path: p, pointer: `${p}#${i}`, heading: 'h', preview: 'p', kind: 'note', collection: 'notes', label: 'validated', status: 'active', note: null, vouched_by: null })) } };
    return { status: 404, body: null };
  };
  return { bridge: inertBridge({ kind: 'app', kb } as unknown as Bridge), asked };
}

test('spec 138b AC-18 the case: an escaped name sent back does not open', async () => {
  const { bridge } = daemon();
  const rows = (await bridge.kb(listTarget())).body as DocRow[];
  const bidi = rows.find((r) => r.rel_path.startsWith('notes/report'))!;
  assert.equal(bidi.rel_path, escapeHidden(NAMES.bidi), 'the window draws the name escaped');
  assert.notEqual(bidi.rel_path, NAMES.bidi);
  assert.equal((await bridge.kb(docTarget(bidi.rel_path))).status, 404, 'the escaped name names no document');
});

test('spec 138b AC-18 items whose names hold a bidirectional mark, a control character and a look-alike open', async () => {
  const { bridge, asked } = daemon();
  const rows = (await bridge.kb(listTarget())).body as DocRow[];
  const hits = ((await bridge.kb('/v1/search?q=q')).body as { results: Record<string, unknown>[] }).results;
  for (const [i, raw] of Object.values(NAMES).entries()) {
    // A listing row and a search hit: the raw name is what is sent back, and the document opens.
    for (const sent of [rawOf(rows[i], 'rel_path'), rawOf(hits[i], 'path')]) {
      assert.equal(sent, raw);
      const r = await bridge.kb(docTarget(sent));
      assert.equal(r.status, 200, raw);
      // The document read back keeps its raw path for the next act (its pictures, "Show in Finder"); its drawn path is escaped.
      assert.equal(rawOf(r.body, 'path'), raw);
      assert.equal((r.body as { path: string }).path, escapeHidden(raw));
    }
  }
  assert.ok(asked.every((t) => !t.includes(encodeURIComponent('\\u{'))), 'no escaped name was asked for');
  // The work output's documents and a role's episodes carry the raw name to open, and a waiting card its raw id.
  assert.deepEqual(items(rows, null).filter((x) => x.path).map((x) => x.path).sort(), Object.values(NAMES).sort());
  const m = { role: 'scout', notes: [], findings: [], lessons: '' } as unknown as RoleMemory;
  assert.deepEqual(learned(m, rows).map((l) => l.path).sort(), Object.values(NAMES).sort());
  const ev = escapeDeep({ type: 'approval.requested', timestamp: '2026-12-05T10:00:00Z', payload: { approval_id: 'ap_1‮2', summary: 's' } });
  assert.equal(entryOf(ev, 0)?.card, 'ap_1‮2');
});

test('spec 138b AC-18 the raw name is never drawn: it is kept out of sight and every open site sends it', () => {
  const v = escapeDeep({ rel_path: NAMES.bidi, title: NAMES.control, nested: [{ path: NAMES.control }] });
  // Out of every listing of the item's fields, and kept through a second pass of the gate.
  assert.ok(!JSON.stringify(v).includes('‮') && !Object.values(v).some((x) => typeof x === 'string' && x.includes('‮')));
  assert.equal(rawOf(escapeDeep(v), 'rel_path'), NAMES.bidi);
  assert.equal(rawOf(v.nested[0], 'path'), NAMES.control);
  assert.equal((v as unknown as Record<symbol, unknown>)[RAW_IDS] !== undefined, true);
  assert.equal(rawOf({ rel_path: 'plain.md' }, 'rel_path'), 'plain.md', 'a name escaping leaves alone needs no raw copy');
  assert.equal(rawOf(escapeDeep({ path: 'plain.md' }), 'path'), 'plain.md');
  // A role's memory page draws each episode's name escaped, never the raw one it opens with.
  const html = renderToStaticMarkup(<RoleBody bridge={null} info={null} light={false} role="scout" episodes={escapeDeep([row(NAMES.bidi)])} back={() => {}} open={() => {}} m={{ role: 'scout', notes: [], findings: [], lessons: '' } as unknown as RoleMemory} />);
  assert.ok(!html.includes('‮'), 'the raw name is not drawn');
  // Every place that opens a document by name sends the raw one.
  const uses: [string, RegExp][] = [
    ['../src/screens/Knowledge.tsx', /setOpen\(\{ path: rawOf\(d, 'rel_path'\) \}\)/],
    ['../src/screens/Knowledge.tsx', /setOpen\(\{ path: rawOf\(h, 'path'\), hit: h \}\)/],
    ['../src/screens/Memory.tsx', /open\(rawOf\(d, 'rel_path'\)\)/],
    ['../src/screens/Encyclopedia.tsx', /go\(\{ v: 'doc', path: rawOf\(rec, 'rel_path'\) \}\)/],
    ['../src/DocView.tsx', /reveal\?\.\(rawOf\(doc, 'path'\)\)/],
    ['../src/DocView.tsx', /docPath: rawOf\(doc, 'path'\)/],
  ];
  for (const [file, re] of uses) assert.match(readFileSync(new URL(file, import.meta.url), 'utf8'), re, file);
});
