// Spec 138a §14 (amendment 138a-A3), slice K2: the app cache's window side. The cache itself, its byte scans and its wipes are tested
// in Rust (`src-tauri/src/cache_tests.rs`, `bridge.rs`).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { NOTHING_YET, PRIVATE_WORDS, firstDrawOf, fromCache, staleWords, withPlaceholders } from '../src/cached.ts';
import { inertBridge, type Bridge } from '../src/bridge.ts';

const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
const sources = (): [string, string][] => {
  const out: [string, string][] = [];
  for (const d of ['', 'screens/', 'components/']) {
    for (const f of readdirSync(new URL(`../src/${d}`, import.meta.url))) if (/\.tsx?$/.test(f)) out.push([d + f, src(d + f)]);
  }
  return out;
};

test('specs/138a AC-22: a private row the cache holds only as a placeholder reads "Private: loads when connected"', () => {
  const view = { pages: [{ slug: 'a', title: 'Tides', cache_private: false }, { private_ref: 'ab12', kind: 'pages.list', time: '2026-12-13', author_role: 'scout' }] };
  const shown = withPlaceholders(view);
  assert.equal(shown.pages[0].title, 'Tides');
  const p = shown.pages[1] as Record<string, unknown>;
  assert.equal(p.title, PRIVATE_WORDS);
  assert.equal(p.text, PRIVATE_WORDS);
  assert.equal(p.author_role, 'scout');
  assert.equal(PRIVATE_WORDS, 'Private: loads when connected');
  // The bridge says the same words for a private read it holds only as a placeholder.
  assert.ok(readFileSync(new URL('../src-tauri/src/cache.rs', import.meta.url), 'utf8').includes(`pub const PRIVATE_WORDS: &str = "${PRIVATE_WORDS}";`));
});

test('specs/138a AC-22: every read the window draws passes through the placeholder words', async () => {
  const placeholder = { private_ref: 'cd34', kind: 'pages.get', time: null, author_role: null };
  const fake = { kind: 'app', ency: async () => placeholder, state: async () => ({ approvals: { ap: placeholder } }), cached: async () => ({ state: {}, cached: true }) } as unknown as Bridge;
  const b = inertBridge(fake);
  assert.equal(((await b.ency('pages.get', { slug: 'x' })) as Record<string, unknown>).title, PRIVATE_WORDS);
  assert.equal(((await b.state()) as unknown as { approvals: Record<string, Record<string, unknown>> }).approvals.ap.summary, PRIVATE_WORDS);
  assert.deepEqual(await b.cached!(), { state: {}, cached: true });
  // The cache's first draw is escaped as every read is: a bidirectional mark in a kept prompt is not drawn raw.
  const hostile = inertBridge({ ...fake, cached: async () => ({ state: { tasks: { t: { prompt: 'a\u202Eb' } } }, cached: true }) } as unknown as Bridge);
  const drawn = (await hostile.cached!()) as { state: { tasks: { t: { prompt: string } } } };
  assert.ok(!drawn.state.tasks.t.prompt.includes('\u202E'), drawn.state.tasks.t.prompt);
});

test('specs/138a AC-22: the first draw comes from the bridge\'s cache, and staleness shows only in the connection\'s words', () => {
  const d = firstDrawOf({ state: { agents: {}, tasks: {} }, snapshot: { events: [{ type: 'task.output', seq: 1 }] }, approvals: [], cached: true });
  assert.ok(d);
  assert.equal(d.cached, true);
  assert.equal(d.events.length, 1);
  assert.equal(firstDrawOf(null), null);
  assert.equal(firstDrawOf({ state: null }), null);
  assert.equal(staleWords('Not connected', true), 'Not connected · Updating…');
  assert.equal(staleWords('Connected · read-only', false), 'Connected · read-only');
  const app = src('App.tsx');
  // The cache is asked for at once, a read of the daemon that came first wins, and a read replaces it and clears "Updating…".
  assert.match(app, /void b\.cached\?\.\(r\.mission \?\? undefined\)\.then\(\(v\) => \{\s*const d = firstDrawOf\(v\);\s*if \(gone \|\| !d \|\| readLive\.current \|\| shown\.current !== at \|\| \(r\.mission && d\.state\.mission_id !== r\.mission\)\) return;/);
  assert.match(app, /const kept = fromCache\(s\); readLive\.current \|\|= !kept; setStale\(kept\); setState\(s\);/);
  assert.equal(fromCache({ from_cache: true }), true);
  assert.equal(fromCache({ tasks: {} }), false);
  assert.ok(readFileSync(new URL('../src-tauri/src/lib.rs', import.meta.url), 'utf8').includes('m.insert("from_cache".into(), Value::Bool(true));'));
  // Spec 138b-A8 §19.3 item 2: the bar's word and the connection popover carry it; the popover's Status row through `staleWords`.
  assert.match(app, /<ConnButton conn=\{conn\} fixture=\{fixture\} stale=\{stale \|\| refreshing === 'reading'\}/);
  assert.match(app, /<ConnPopover anchor=\{connRef\} strip=\{stripAt\} conn=\{conn\} info=\{info\} project=\{openName\} fixture=\{fixture\} stale=\{stale\}/);
  assert.match(src('components/Conn.tsx'), /staleWords\(conn\.connected \? 'Connected' : escapeHidden\(conn\.detail \|\| 'Not connected'\), stale\)/);
});

test('specs/138a AC-22: no page shows "Waiting for the daemon\'s state."', () => {
  for (const [f, s] of sources()) assert.ok(!s.includes("Waiting for the daemon's state"), f);
  for (const f of ['screens/Work.tsx', 'screens/Activity.tsx', 'screens/Decisions.tsx']) assert.ok(src(f).includes('{NOTHING_YET}'), f);
  assert.ok(!/wait/i.test(NOTHING_YET));
});

test('specs/138a AC-21: the WebView keeps no daemon view on disk: storage holds only the operator\'s own preferences and notes', () => {
  // Daemon views reach the window over IPC only (the CSP allows no other connection), and the window writes none of them to storage.
  const conf = JSON.parse(readFileSync(new URL('../src-tauri/tauri.conf.json', import.meta.url), 'utf8'));
  assert.match(conf.app.security.csp, /connect-src ipc: http:\/\/ipc\.localhost(;|$)/);
  const writes = sources().flatMap(([f, s]) => [...s.matchAll(/(localStorage|sessionStorage)\?*\.setItem\(([^,]+),/g)].map((m) => `${f}:${m[2].trim()}`));
  assert.deepEqual(writes.sort(), ['bridge.ts:MARKS_KEY', 'prefs.ts:KEY', 'screens/Missions.tsx:scratchKey'], 'a new storage write needs a look: it must not hold a daemon view');
  for (const [f, s] of sources()) assert.ok(!/indexedDB|caches\.open|serviceWorker/.test(s), f);
});
