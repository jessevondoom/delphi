// Spec 138b K3 (amendment 138b-A3 §14.2 item 2): links to rejected hosts. The list is checked for shape, hosts match exactly on ASCII
// labels (a subdomain matches its parent, a near miss does not), and opening a marked link asks first, once, with the one-time token
// the bridge's `open_url` requires (`src-tauri/src/open_gate.rs`); any other opens as before.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fixtureBridge, inertBridge } from '../src/bridge.ts';
import { BLOCKED_MAX, answerAsk, askingNow, blockedNow, blockedOf, forgetBlocked, hostOf, isSourceEvent, listedHost, openChecked, readBlocked, rejectedHost, type BlockedList } from '../src/blocked.ts';
import { REJECTED } from './hostile.ts';

const listOf = (hosts: string[], subdomains = true): BlockedList => ({ kind: 'read', hosts: new Set(hosts), subdomains, dropped: 0 });
const tick = () => new Promise((r) => setTimeout(r, 0));
const ASK_HOST = (h: string) => new Error(`ask before opening: rejected host ${h}`);
const ASK_UNREAD = new Error('ask before opening: the rejected-source list could not be read');

/** A stand-in for the bridge's `open_url` and `open_ask`, judging as `open_gate` does: a listed host, or any while `unread`, needs the
 * token issued for that address. */
function gateLike(hosts: string[] | 'unread') {
  const opened: { url: string; token: string | null }[] = [];
  let live: { token: string; url: string } | null = null;
  let n = 0;
  const open = async (url: string, token?: string | null) => {
    const host = hosts === 'unread' ? null : rejectedHost(url, listOf(hosts));
    if (hosts === 'unread' || host) {
      const ok = !!token && live?.token === token && live.url === url;
      live = null;
      if (!ok) throw hosts === 'unread' ? ASK_UNREAD : ASK_HOST(host!);
    }
    opened.push({ url, token: token ?? null });
  };
  const issue = async (url: string) => { live = { token: `t${++n}`, url }; return live.token; };
  return { opened, open, issue };
}

test('spec 138b K3 the list keeps only hosts, in ASCII lower case, and counts what it left out; a reply of another shape is a failed read', () => {
  const l = blockedOf(REJECTED.reply);
  assert.equal(l.kind, 'read');
  const read = l as Extract<BlockedList, { kind: 'read' }>;
  assert.deepEqual([...read.hosts].sort(), [...REJECTED.listed].sort());
  assert.equal(read.dropped, REJECTED.reply.hosts.length - REJECTED.listed.length, 'every entry left out is counted, never dropped silently');
  const many = blockedOf({ hosts: Array.from({ length: BLOCKED_MAX + 3 }, (_, i) => `h${i}.example`) });
  assert.equal((many as Extract<BlockedList, { kind: 'read' }>).dropped, 3, 'past the cap is counted too');
  for (const bad of [null, 'x', 42, [], { hosts: 'evil.example' }, { covers_subdomains: true }]) assert.equal(blockedOf(bad).kind, 'failed', JSON.stringify(bad));
  assert.equal((blockedOf({ hosts: ['a.example'], covers_subdomains: false }) as { subdomains: boolean }).subdomains, false);
  assert.equal((blockedOf({ hosts: ['a.example'] }) as { subdomains: boolean }).subdomains, true, 'a reply that does not say covers them, as the daemon does');
  for (const bad of ['münchen.example', 'a..example', '-a.example', 'a.example-', 'a b', `${'a'.repeat(254)}`, '‮a.example', '[::1]']) assert.equal(listedHost(bad), null, bad);
});

test('spec 138b K3 a link matches a rejected host or a subdomain of one, on whole ASCII labels; a near miss or a look-alike does not', () => {
  const l = blockedOf(REJECTED.reply);
  for (const [url, host] of REJECTED.marked) assert.equal(rejectedHost(url, l), host, url);
  for (const url of REJECTED.unmarked) assert.equal(rejectedHost(url, l), null, url);
  // The longest listed parent is named; without subdomains only the host itself.
  assert.equal(rejectedHost('https://a.b.example/', listOf(['example', 'b.example'])), 'b.example');
  assert.equal(rejectedHost('https://a.evil.example/', listOf(['evil.example'], false)), null);
  assert.equal(rejectedHost('https://evil.example/', listOf(['evil.example'], false)), 'evil.example');
  // Nothing is marked before a read, after a failed one, or with an empty list.
  for (const none of [{ kind: 'unread' }, { kind: 'failed' }, listOf([])] as BlockedList[]) assert.equal(rejectedHost('https://evil.example/', none), null);
});

test('spec 138b K3 the host is split as open_url splits it, and every address open_url takes has one', () => {
  // `open_url`'s own list of addresses it takes (`src-tauri/src/lib.rs`, `only_a_plain_web_address_is_handed_to_the_browser`).
  const lib = readFileSync(new URL('../src-tauri/src/lib.rs', import.meta.url), 'utf8');
  const body = lib.split('fn only_a_plain_web_address_is_handed_to_the_browser')[1]!;
  const oks = [...body.matchAll(/for ok in \[([^\]]*)\]/g)].flatMap((m) => [...m[1]!.matchAll(/"([^"]*)"/g)].map((x) => x[1]!));
  assert.ok(oks.length >= 6, `the Rust list was found: ${oks}`);
  for (const ok of oks) assert.ok(hostOf(ok), ok);
  assert.equal(hostOf('https://medium.com/@someone'), 'medium.com', 'an @ in the path is not userinfo');
  assert.equal(hostOf('https://127.0.0.1:8080/x'), '127.0.0.1');
  assert.equal(hostOf('https://münchen.example/x'), 'xn--mnchen-3ya.example');
  assert.equal(hostOf('https://evil.example\\@good.example/'), 'evil.example', 'a backslash ends the authority, as a browser ends it');
  for (const none of ['https://', 'https:///x', 'file:///etc/hosts', 'javascript:alert(1)', '/a/b', '']) assert.equal(hostOf(none), null, none);
});

test('spec 138b K3 a marked link asks once and opens only with the token issued for it; any other opens at once', async () => {
  forgetBlocked();
  await readBlocked(async () => REJECTED.reply);
  const g = gateLike(['evil.example', 'farm.example']);
  await openChecked('https://good.example/', g.open, g.issue);
  assert.deepEqual(g.opened, [{ url: 'https://good.example/', token: null }], 'a link to any other host opens as before, with no token');
  assert.equal(askingNow(), null);

  // Asked; "Open" counts only once the token has come, and the token goes with it.
  const first = openChecked('https://a.evil.example/x', g.open, g.issue);
  await tick();
  const q = askingNow()!;
  assert.deepEqual({ url: q.url, host: q.host }, { url: 'https://a.evil.example/x', host: 'evil.example' });
  assert.equal(g.opened.length, 1, 'not opened before the answer');
  await tick();
  assert.equal(askingNow()!.ready, true, 'the token came');
  answerAsk(true);
  await first;
  assert.deepEqual(g.opened.slice(1), [{ url: 'https://a.evil.example/x', token: 't1' }]);
  assert.equal(askingNow(), null);

  // "Do not open": nothing opened. A second question replaces the first (with a new id, the dialog's key), which is then not opened.
  const no = openChecked('https://evil.example/1', g.open, g.issue);
  await tick();
  const firstId = askingNow()!.id;
  const replaced = openChecked('https://farm.example/2', g.open, g.issue);
  await no;
  await tick();
  assert.equal(askingNow()?.url, 'https://farm.example/2');
  assert.notEqual(askingNow()?.id, firstId);
  answerAsk(false);
  await replaced;
  assert.equal(g.opened.length, 2);
  answerAsk(true);
  assert.equal(g.opened.length, 2, 'an answer with nothing waiting opens nothing');

  // Leaving the daemon forgets the list and answers a waiting question "do not open".
  const left = openChecked('https://evil.example/3', g.open, g.issue);
  await tick();
  forgetBlocked();
  await left;
  assert.equal(g.opened.length, 2);
  assert.equal(blockedNow().kind, 'unread');
});

test('spec 138b K3 when the bridge refuses with the words that ask (its own list), the window asks; a direct call without a token opens nothing', async () => {
  // The window's list does not know the host (not read, or stale); the bridge's copy does, and the bridge decides.
  forgetBlocked();
  const g = gateLike(['evil.example']);
  await assert.rejects(g.open('https://evil.example/x'), /ask before opening: rejected host evil\.example/, 'a direct open_url without a token is refused');
  const opening = openChecked('https://evil.example/x', g.open, g.issue);
  await tick();
  await tick();
  assert.equal(askingNow()?.host, 'evil.example');
  answerAsk(true);
  await opening;
  assert.deepEqual(g.opened, [{ url: 'https://evil.example/x', token: 't1' }]);
  // The bridge could not read its list: every address asks, with no host named.
  const u = gateLike('unread');
  const asking = openChecked('https://good.example/', u.open, u.issue);
  await tick();
  await tick();
  assert.equal(askingNow()?.host, null);
  answerAsk(true);
  await asking;
  assert.deepEqual(u.opened, [{ url: 'https://good.example/', token: 't1' }]);
  // Any other refusal is passed on, and nothing is asked.
  await assert.rejects(openChecked('https://good.example/', async () => { throw new Error('only http and https addresses are opened'); }), /only http/);
  assert.equal(askingNow(), null);
  // Words that only contain the asking words are not taken for them.
  await assert.rejects(openChecked('https://good.example/', async () => { throw new Error('x ask before opening: rejected host good.example'); }), /^Error: x ask/);
});

test('spec 138b K3 a failed read asks rather than allow; a read in flight is waited for; only the newest read is kept', async () => {
  forgetBlocked();
  await readBlocked(async () => { throw new Error('the daemon refused (-32601): unknown method'); });
  assert.equal(blockedNow().kind, 'failed');
  const g = gateLike([]);
  const asking = openChecked('https://evil.example/', g.open, g.issue);
  await tick();
  assert.equal(askingNow()?.host, null, 'the list could not be read: the window asks, naming no host');
  answerAsk(false);
  await asking;
  assert.deepEqual(g.opened, []);
  await readBlocked(async () => 'not a list');
  assert.equal(blockedNow().kind, 'failed');
  // A read in flight: an open waits for it rather than judge by an unread list.
  forgetBlocked();
  let finish: (v: unknown) => void = () => {};
  const reading = readBlocked(() => new Promise((r) => { finish = r; }));
  const waiting = openChecked('https://evil.example/', g.open, g.issue);
  await tick();
  assert.equal(g.opened.length, 0, 'not opened while the read is in flight');
  finish({ hosts: ['evil.example'] });
  await reading;
  await tick();
  assert.equal(askingNow()?.host, 'evil.example');
  answerAsk(false);
  await waiting;
  // Two reads in flight: the older answer, arriving last, is dropped; a forget drops both.
  let late: (v: unknown) => void = () => {};
  const older = readBlocked(() => new Promise((r) => { late = r; }));
  await readBlocked(async () => ({ hosts: ['new.example'], covers_subdomains: true }));
  late({ hosts: ['old.example'], covers_subdomains: true });
  await older;
  assert.equal(rejectedHost('https://new.example/', blockedNow()), 'new.example');
  assert.equal(rejectedHost('https://old.example/', blockedNow()), null);
  const pending = readBlocked(() => new Promise((r) => { late = r; }));
  forgetBlocked();
  late(REJECTED.reply);
  await pending;
  assert.equal(blockedNow().kind, 'unread');
  await readBlocked(undefined);
  assert.equal(blockedNow().kind, 'unread', 'no such read: nothing to mark, nothing failed');
});

test('spec 138b K3 the list is read again on a source event', () => {
  for (const e of [{ type: 'sources.blocked' }, { type: 'source.rejected' }, { type: 'decision.resolved', payload: { kind: 'news' } }, { type: 'decision.raised', payload: { kind: 'source' } }, { type: 'decision.raised' }]) assert.ok(isSourceEvent(e), e.type);
  for (const e of [{ type: 'task.output' }, { type: 'decision.raised', payload: { kind: 'spec' } }, { type: 'approval.raised' }, { type: 'resources.x' }]) assert.ok(!isSourceEvent(e), e.type);
  // The window reads it on an attach, a resync and focus too (`all()`), and the bridge forgets its own copy on the same (`lib.rs`).
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  assert.match(app, /const all = \(\): Promise<boolean> => \{[\s\S]*?blockedRead\(\);\n\s*return read;\n\s*\};/);
  const lib = readFileSync(new URL('../src-tauri/src/lib.rs', import.meta.url), 'utf8');
  for (const forget of ['self.2.forget();\n        let _ = self.0.emit("delphi://resync"', 'if batch.iter().any(open_gate::source_event)', 'gate.forget();\n    // A pick that cannot be kept']) assert.ok(lib.includes(forget), forget);
});

test('spec 138b K3 the window\'s bridge asks before open_url for a rejected host, and the sample bridge has a list', async () => {
  const b = await fixtureBridge();
  assert.deepEqual(blockedOf(await b.sourcesBlocked!()), { kind: 'read', hosts: new Set(['content-farm.example']), subdomains: true, dropped: 0 });
  const opened: { url: string; token: string | null | undefined }[] = [];
  const gate = inertBridge({ ...b, openUrl: async (u, t) => { opened.push({ url: u, token: t }); }, openAsk: async () => 'tok' });
  forgetBlocked();
  await readBlocked(() => gate.sourcesBlocked!());
  await gate.openUrl!('https://docs.example/');
  const asked = gate.openUrl!('https://www.content-farm.example/page');
  await tick();
  await tick();
  assert.equal(askingNow()?.host, 'content-farm.example');
  assert.deepEqual(opened, [{ url: 'https://docs.example/', token: null }]);
  answerAsk(true);
  await asked;
  assert.deepEqual(opened[1], { url: 'https://www.content-farm.example/page', token: 'tok' });
  forgetBlocked();
  // The app's bridge carries the token to `open_url`, which judges by the bridge's own copy (`open_gate`), and asks for one by `open_ask`.
  const app = readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8');
  assert.match(app, /invoke<void>\('open_url', \{ url, token: token \?\? null \}\)/);
  assert.match(app, /invoke<string>\('open_ask', \{ url \}\)/);
  const lib = readFileSync(new URL('../src-tauri/src/lib.rs', import.meta.url), 'utf8');
  const openUrl = lib.split('fn open_url(')[1]!.split('\n}\n')[0]!;
  assert.ok(/gate\.allow\(&url, token\.as_deref\(\)/.test(openUrl), 'open_url is judged by the bridge\'s gate before it opens anything');
});
