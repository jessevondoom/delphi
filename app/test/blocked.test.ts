// Spec 138b K3 (amendment 138b-A3 §14.2 item 2): links to rejected hosts. The list is checked for shape, hosts match exactly on ASCII
// labels (a subdomain matches its parent, a near miss does not), and opening a marked link asks first, once; any other opens as before.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fixtureBridge, inertBridge } from '../src/bridge.ts';
import { answerAsk, askingNow, blockedNow, blockedOf, forgetBlocked, hostOf, isSourceEvent, listedHost, openChecked, readBlocked, rejectedHost, type BlockedList } from '../src/blocked.ts';
import { REJECTED } from './hostile.ts';

const listOf = (hosts: string[], subdomains = true): BlockedList => ({ kind: 'read', hosts: new Set(hosts), subdomains });
const tick = () => new Promise((r) => setTimeout(r, 0));

test('spec 138b K3 the list keeps only hosts, in ASCII lower case; a reply of another shape is a failed read', () => {
  const l = blockedOf(REJECTED.reply);
  assert.equal(l.kind, 'read');
  assert.deepEqual([...(l as { hosts: ReadonlySet<string> }).hosts].sort(), [...REJECTED.listed].sort());
  for (const bad of [null, 'x', 42, [], { hosts: 'evil.example' }, { covers_subdomains: true }]) assert.equal(blockedOf(bad).kind, 'failed', JSON.stringify(bad));
  assert.equal((blockedOf({ hosts: ['a.example'], covers_subdomains: false }) as { subdomains: boolean }).subdomains, false);
  assert.equal((blockedOf({ hosts: ['a.example'] }) as { subdomains: boolean }).subdomains, true, 'a reply that does not say covers them, as the daemon does');
  for (const bad of ['münchen.example', 'a..example', '-a.example', 'a.example-', 'a b', `${'a'.repeat(254)}`, '‮a.example']) assert.equal(listedHost(bad), null, bad);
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

test('spec 138b K3 a marked link asks once before it opens; any other opens at once, through the bridge\'s own open_url', async () => {
  forgetBlocked();
  await readBlocked(async () => REJECTED.reply);
  assert.equal(blockedNow().kind, 'read');
  const opened: string[] = [];
  const open = async (u: string) => { opened.push(u); };
  await openChecked('https://good.example/', open);
  assert.deepEqual(opened, ['https://good.example/'], 'a link to any other host opens as before');
  assert.equal(askingNow(), null);

  // Asked, and answered "open": opened once.
  const first = openChecked('https://a.evil.example/x', open);
  await tick();
  assert.deepEqual(askingNow(), { url: 'https://a.evil.example/x', host: 'evil.example' });
  assert.equal(opened.length, 1, 'not opened before the answer');
  answerAsk(true);
  await first;
  assert.deepEqual(opened.slice(1), ['https://a.evil.example/x']);
  assert.equal(askingNow(), null);

  // Asked, and answered "do not open": nothing opened. A second marked link replaces the first, which is then not opened.
  const no = openChecked('https://evil.example/1', open);
  const replaced = openChecked('https://farm.example/2', open);
  await no;
  assert.equal(askingNow()?.url, 'https://farm.example/2');
  answerAsk(false);
  await replaced;
  assert.equal(opened.length, 2);
  answerAsk(true);
  assert.equal(opened.length, 2, 'an answer with nothing waiting opens nothing');

  // Leaving the daemon forgets the list and answers a waiting question "do not open".
  const left = openChecked('https://evil.example/3', open);
  forgetBlocked();
  await left;
  assert.equal(opened.length, 2);
  assert.equal(blockedNow().kind, 'unread');
});

test('spec 138b K3 a failed read marks nothing and is not silent; only the newest read is kept', async () => {
  forgetBlocked();
  await readBlocked(async () => { throw new Error('the daemon refused (-32601): unknown method'); });
  assert.equal(blockedNow().kind, 'failed');
  const opened: string[] = [];
  await openChecked('https://evil.example/', async (u) => { opened.push(u); });
  assert.deepEqual(opened, ['https://evil.example/'], 'a failed read never blocks a link');
  await readBlocked(async () => 'not a list');
  assert.equal(blockedNow().kind, 'failed');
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
});

test('spec 138b K3 the window\'s bridge asks before open_url for a rejected host, and the sample bridge has a list', async () => {
  const b = await fixtureBridge();
  assert.deepEqual(blockedOf(await b.sourcesBlocked!()), { kind: 'read', hosts: new Set(['content-farm.example']), subdomains: true });
  const opened: string[] = [];
  const gate = inertBridge({ ...b, openUrl: async (u) => { opened.push(u); } });
  forgetBlocked();
  await readBlocked(() => gate.sourcesBlocked!());
  await gate.openUrl!('https://docs.example/');
  const asked = gate.openUrl!('https://www.content-farm.example/page');
  await tick();
  assert.equal(askingNow()?.host, 'content-farm.example');
  assert.deepEqual(opened, ['https://docs.example/']);
  answerAsk(true);
  await asked;
  assert.deepEqual(opened, ['https://docs.example/', 'https://www.content-farm.example/page']);
  forgetBlocked();
  // `open_url` stays a plain http(s) opener: the question is the window's, and the Rust command has no list of its own.
  const lib = readFileSync(new URL('../src-tauri/src/lib.rs', import.meta.url), 'utf8');
  const openUrl = lib.split('fn open_url(')[1]!.split('\n}\n')[0]!;
  assert.ok(!/blocked|Sources/.test(openUrl), 'open_url decides nothing about rejected hosts');
});
