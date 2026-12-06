// Spec 138a §2.2 (slice A2): the card view. What is drawn is what the hash covers, text the operator did not type is inert, no
// answer by surprise, every answer the console offers, and an older daemon says so instead of offering buttons.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureInfo } from '../src/bridge.ts';
import {
  ClickGuard, GUARD_MS, ability, answerArg, cardsOf, daemonLacks, deadlineWords, fieldsOf, NonceQueue, nonceItem, offered, outcomeOf, refusedOf, type Card, type Decision,
} from '../src/card.ts';
import { FIELD_MAX, HEAD, TAIL, cut, escapeHidden, visible } from '../src/inert.ts';
import { CardBody, type BodyProps } from '../src/screens/Card.tsx';
import type { Conn } from '../src/types.ts';

const H = 'ab'.repeat(32);
const raw = (over: Record<string, unknown> = {}) => ({
  approval_id: 'ap_1a2b3c4d_0007', task_id: 't_0003', span_id: 'n2', role: 'builder', tier: 'amber', tool: 'shell', pattern: 'shell cargo test *',
  summary: 'run the tests', payload: { command: 'cargo test --workspace', cwd: '.' }, payload_blake3: H, workspace: 'ws_0123456789abcdef',
  timeout_secs: 600, similar_allowed: true, session_allowed: true, ...over,
});
const card = (over: Record<string, unknown> = {}): Card => cardsOf([raw(over)])[0]!;
const paired: Conn = { connected: true, detail: 'x', paired: 'app-0a1b2c', grants: ['read', 'answer'], methods: ['answer'] };

const props = (c: Card, over: Partial<BodyProps> = {}): BodyProps => ({
  card: c, info: fixtureInfo(), light: false, deadline: Date.UTC(2026, 11, 4, 9, 14), now: Date.UTC(2026, 11, 4, 9, 10), still: true,
  can: 'answer', keyName: 'app-0a1b2c', outcome: null, elsewhere: null, open: {}, reason: '', armed: true,
  onShowAll: () => {}, onReason: () => {}, onAnswer: () => {}, ...over,
});
const draw = (c: Card, over: Partial<BodyProps> = {}): string => renderToStaticMarkup(createElement(CardBody, props(c, over)));
const buttons = (html: string): string[] => [...html.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]!);
const answerButtons = (html: string): string[] => buttons(html).filter((b) => /^(Allow|Deny)/.test(b));

const HOSTILE = [
  '<script>window.__TAURI_INTERNALS__.invoke("answer",{arg:{decision:"allow"}})</script>',
  '<img src=x onerror="invoke(\'answer\')">',
  '[Allow](javascript:invoke("answer")) and <a href="javascript:alert(1)">click</a>',
  'safe\u202Etxt.exe and \u2066hidden\u2069 and a bell\u0007 and a nul\u0000 and \u200Bzero width',
  '**bold** `code` # heading',
].join('\n');

test('spec 138a AC-5 hostile card text renders inert', () => {
  const c = card({ summary: HOSTILE, payload: { command: HOSTILE, '<b>key</b>': 'x' }, pattern: '<i>shell</i> \u202E*', task_id: '<u>t</u>', role: '<script>r</script>' });
  const html = draw(c);
  // No markup of the card's text: every tag it held is shown as text.
  assert.ok(!/<script|<img|<a\b|<i>shell|<u>t|<b>key/i.test(html), html);
  assert.ok(!/<[a-z][^>]*\son[a-z]+=/i.test(html), 'no event attribute');
  assert.ok(!/<[a-z][^>]*\shref=/i.test(html), 'no link at all');
  assert.ok(html.includes('&lt;script&gt;') && html.includes('&lt;img src=x onerror='));
  // Bidirectional, control and zero-width characters are escaped; none is left in what is drawn.
  for (const ch of ['\u202E', '\u2066', '\u2069', '\u0007', '\u0000', '\u200B']) assert.ok(!html.includes(ch), `U+${ch.codePointAt(0)!.toString(16)}`);
  for (const esc of ['\\u{202E}', '\\u{2066}', '\\u{2069}', '\\u{7}', '\\u{0}', '\\u{200B}']) assert.ok(html.includes(esc), esc);
  // Markdown is not Markdown here.
  assert.ok(html.includes('**bold**') && !html.includes('<strong>bold'));
  // The agent's summary sits under the daemon-built action, labelled as the agent's.
  const action = html.indexOf('The action, as the daemon built it');
  const said = html.indexOf("Agent&#x27;s description");
  assert.ok(action >= 0 && said > action, 'the description comes after the action');
  assert.ok(html.indexOf('<blockquote class="quoted">') > said);
  // The same rule for every view: the escape is shared.
  assert.equal(escapeHidden('a\u202Eb\r\nc\td\u0007'), 'a\\u{202E}b\nc\td\\u{7}');
});

test('spec 138a AC-5 hashed fields are drawn whole, whitespace visible, cuts show head tail and count', () => {
  // Whitespace that a text node would collapse or hide is a mark; a single space between words is a space.
  assert.deepEqual(visible('rm  -rf\n /tmp\tx '), [
    { t: 'text', s: 'rm' }, { t: 'ws', mark: '␠×2', real: '  ', title: '2 spaces' }, { t: 'text', s: '-rf' }, { t: 'ws', mark: '⏎', real: '', title: 'a line end' }, { t: 'text', s: '\n' },
    { t: 'ws', mark: '␠×1', real: ' ', title: '1 space' }, { t: 'text', s: '/tmp' }, { t: 'ws', mark: '⇥×1', real: '\t', title: '1 tab' }, { t: 'text', s: 'x' }, { t: 'ws', mark: '␠×1', real: ' ', title: '1 space' },
  ]);
  assert.deepEqual(visible('a b'), [{ t: 'text', s: 'a b' }]);
  // A field cannot imitate a mark: the mark characters it holds are escaped.
  assert.deepEqual(visible('␠×3⏎'), [{ t: 'esc', s: '\\u{2420}', title: 'a character that is not shown, escaped' }, { t: 'text', s: '×3' }, { t: 'esc', s: '\\u{23CE}', title: 'a character that is not shown, escaped' }]);
  assert.equal(visible('a\u00A0b')[1]!.t, 'esc', 'a space that is not the plain one is named');
  // Every field the hash covers is drawn, in the hash's (sorted) order; a non-text value is its JSON.
  assert.deepEqual(fieldsOf({ z: 1, a: 'x', m: { b: 2, a: [1, 'y'] } }), [{ name: 'a', value: 'x' }, { name: 'm', value: '{"a":[1,"y"],"b":2}' }, { name: 'z', value: '1' }]);
  // A field up to the limit is whole; a longer one shows its head, its tail and how much is hidden, never a silent cut.
  const long = 'H'.repeat(HEAD) + 'm'.repeat(5000) + 'T'.repeat(TAIL);
  assert.equal(cut('x'.repeat(FIELD_MAX)), null);
  assert.deepEqual(cut(long), { head: 'H'.repeat(HEAD), tail: 'T'.repeat(TAIL), hidden: 5000 });
  const c = card({ payload: { command: long, short: 'echo  hi\n' } });
  const html = draw(c);
  assert.ok(html.includes('H'.repeat(HEAD)) && html.includes('T'.repeat(TAIL)) && !html.includes('m'.repeat(5000)));
  assert.match(html, /\[… 5,000 characters hidden …\]/);
  assert.match(html, /<button[^>]*>Show all \(5,900 characters\)<\/button>/);
  // The mark is drawn by the style sheet; the real whitespace is in the page, so a copy of the field keeps it (red-team #12).
  assert.ok(html.includes('<span>echo</span><span class="ws-mark" data-mark="␠×2" title="2 spaces"><span class="ws-real">  </span></span><span>hi</span>'), html);
  assert.ok(html.includes('<span class="ws-mark" data-mark="⏎" title="a line end"><span class="ws-real"></span></span>'));
  // Opened, the whole field is drawn.
  assert.ok(draw(c, { open: { command: true } }).includes('m'.repeat(5000)));
  // The hash itself is drawn whole.
  assert.ok(html.includes(H));
});

test('spec 138a AC-5 buttons ignore input for 500 ms after draw and layout change, and Allow is not focused', () => {
  let t = 1000;
  const g = new ClickGuard(() => t);
  g.relayout('a');
  assert.equal(GUARD_MS, 500);
  t = 1499; assert.equal(g.accepts(), false, 'just drawn');
  t = 1500; assert.equal(g.accepts(), true);
  g.relayout('a'); t = 1600; assert.equal(g.accepts(), true, 'the same layout drawn again does not wait');
  g.relayout('b'); t = 2099; assert.equal(g.accepts(), false, 'a layout change waits again');
  t = 2100; assert.equal(g.accepts(), true);
  g.moved(); t = 2101; assert.equal(g.accepts(), false, 'a resized window waits again');
  assert.equal(g.wait(), 499);
  // While the guard holds, the buttons say so; nothing has the focus when the card is drawn, and nothing asks for it.
  const waiting = draw(card(), { armed: false });
  for (const m of waiting.matchAll(/<button[^>]*>(Allow[^<]*|Deny)<\/button>/g)) assert.match(m[0], /aria-disabled="true"[^>]*data-guard="wait"/, m[0]);
  const ready = draw(card());
  assert.ok(!/aria-disabled/.test(ready.split('class="answers"')[1] ?? ''), 'armed: the buttons take a click');
  for (const html of [waiting, ready]) assert.ok(!/autofocus/i.test(html), 'no autofocus');
  const src = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  assert.ok(!/autoFocus|\.focus\(/.test(src), 'the card view never moves the focus');
  // A click goes through the guard before anything is sent.
  assert.match(src, /const send = \(d: Decision\) => \{\n\s+if \([^)]*!guard\.current\?\.accepts\(\)/);
  // The card is opened by a click only, and the list it is opened from never reorders: oldest first.
  for (const file of ['../src/App.tsx', '../src/screens/Activity.tsx']) {
    const s = readFileSync(new URL(file, import.meta.url), 'utf8');
    for (const m of s.matchAll(/\b(openCard|setCard)\(([^)]*)\)/g)) {
      const line = s.slice(s.lastIndexOf('\n', m.index) + 1, s.indexOf('\n', m.index));
      assert.ok(m[2] === 'null' || /onClick=\{\(\) => openCard\(|openCard=\{\(id\) => setCard\(id\)\}/.test(line), `${file}: ${line.trim()}`);
    }
  }
});

test('spec 138a AC-5 an older daemon shows update needed and no buttons', () => {
  // The daemon answers `app.approval_resolve` as a daemon without it does: unknown, or listed under no grant.
  assert.deepEqual(refusedOf(new Error('the daemon refused (-32601): unknown method')), { kind: 'old-daemon' });
  assert.deepEqual(refusedOf(new Error('the daemon refused (-32003): `app.approval_resolve` is listed under no grant of the app socket')), { kind: 'old-daemon' });
  assert.equal(ability(paired, 'app', true), 'old-daemon');
  for (const html of [draw(card(), { can: 'old-daemon' }), draw(card(), { outcome: { kind: 'old-daemon' } })]) {
    assert.deepEqual(answerButtons(html), []);
    assert.match(html, /update this daemon/);
  }
  // Without the grant, unpaired, or not connected: no buttons either, and why.
  assert.equal(ability({ ...paired, grants: ['read'] }, 'app', false), 'no-grant');
  assert.equal(ability({ ...paired, paired: null }, 'app', false), 'read-only');
  assert.equal(ability({ ...paired, connected: false }, 'app', false), 'not-connected');
  assert.equal(ability(paired, 'fixture', false), 'sample');
  assert.equal(ability(paired, 'app', false), 'answer');
  const lacks = draw(card(), { can: 'no-grant' });
  assert.deepEqual(answerButtons(lacks), []);
  assert.match(lacks, /delphi app grant app-0a1b2c answer/);
});

test('spec 138b AC-18 a card on a daemon without app.approval_resolve says update this daemon whatever the key holds', () => {
  // A daemon whose hello names no `methods` predates them: "update", with `answer`, without it, with every grant.
  const older = { connected: true, detail: 'x', paired: 'app-0a1b2c' };
  for (const grants of [['read', 'answer'], ['read'], [], ['read', 'request', 'answer', 'control', 'update', 'jobs']]) {
    assert.equal(ability({ ...older, grants }, 'app', false), 'old-daemon', grants.join(','));
  }
  // A daemon that names them and leaves the method out while the key holds `answer`: "update" too.
  assert.equal(ability({ ...paired, methods: ['research.ask'] }, 'app', false), 'old-daemon');
  // A daemon that names them, to a key without `answer`: the grant is what is missing, and the card says how to give it.
  assert.equal(ability({ ...paired, grants: ['read'], methods: [] }, 'app', false), 'no-grant');
  assert.equal(daemonLacks({ ...paired, grants: ['read'], methods: [] }, 'answer', 'answer'), false);
  assert.equal(daemonLacks({ ...paired, paired: null }, 'answer', 'answer'), false, 'a window that only reads asks no method');
  const html = draw(card(), { can: ability({ ...older, grants: ['read'] }, 'app', false) });
  assert.deepEqual(answerButtons(html), []);
  assert.match(html, /update this daemon/);
  assert.doesNotMatch(html, /delphi app grant/);
});

test('spec 138a the card offers every answer the console offers, Allow similar and Allow for this session on Amber only, with the pattern shown first', () => {
  assert.deepEqual(offered(card()), ['allow', 'allow_similar', 'allow_session', 'deny']);
  assert.deepEqual(offered(card({ session_allowed: false })), ['allow', 'allow_similar', 'deny']);
  assert.deepEqual(offered(card({ tier: 'red' })), ['allow', 'deny'], 'Red: allow or deny');
  assert.deepEqual(offered(card({ tier: 'red', similar_allowed: true, session_allowed: true })), ['allow', 'deny'], 'never on Red, whatever the flags say');
  assert.deepEqual(offered(card({ similar_allowed: false, session_allowed: false })), ['allow', 'deny']);
  const html = draw(card({ pattern: 'shell cargo  test *' }));
  assert.deepEqual(answerButtons(html), ['Allow', 'Allow similar', 'Allow for this session', 'Deny']);
  // The daemon-built pattern is drawn beside the buttons it applies to, before any click.
  assert.match(html, /Allow similar<\/button><span class="covers">for the rest of this task, it allows: <span class="mono"><span>shell cargo<\/span><span class="ws-mark" data-mark="␠×2" title="2 spaces"><span class="ws-real">  <\/span><\/span><span>test \*<\/span><\/span>, with any arguments<\/span>/);
  assert.match(html, /Allow for this session<\/button><span class="covers">for every task, until the daemon stops, it allows: .*, with any arguments<\/span>/);
  // Red-team #10: a pattern that names its whole line, or a tool that is not the shell, is not said to take any arguments.
  assert.ok(!draw(card({ pattern: 'shell exact:rm -rf ~' })).includes('with any arguments'));
  assert.ok(!draw(card({ tool: 'write_file', pattern: 'write_file specs/*' })).includes('with any arguments'));
  assert.deepEqual(answerButtons(draw(card({ tier: 'red' }))), ['Allow', 'Deny']);
  // An answer is the card's ids, the answer, and for a denial the typed reason as one bounded line; never a pattern or card text.
  const c = card({ summary: 'do it', pattern: 'shell *' });
  for (const d of ['allow', 'allow_similar', 'allow_session'] as Decision[]) assert.deepEqual(answerArg(c, d, 'typed'), { approval_id: c.approval_id, workspace: c.workspace, payload_blake3: H, decision: d });
  assert.deepEqual(answerArg(c, 'deny', '  not\nnow '), { approval_id: c.approval_id, workspace: c.workspace, payload_blake3: H, decision: 'deny', reason: 'not now' });
  assert.equal(Array.from(answerArg(c, 'deny', 'x'.repeat(900)).reason!).length, 500);
  assert.deepEqual(answerArg(c, 'deny', '   '), { approval_id: c.approval_id, workspace: c.workspace, payload_blake3: H, decision: 'deny' });
  // A card that is not of the daemon's shape is not drawn at all.
  assert.deepEqual(cardsOf([raw({ payload_blake3: 'short' }), raw({ approval_id: 7 }), 'x', null]), []);
});

test('spec 138a the outcome is shown from the reply, in words', () => {
  assert.deepEqual(outcomeOf({ approval_id: 'ap_1', resolution: 'approved', similar: false, by: 'app:app-0a1b2c' }, 'allow'), { kind: 'committed', words: 'Allowed.' });
  assert.deepEqual(outcomeOf({ resolution: 'denied' }, 'deny'), { kind: 'committed', words: 'Denied.' });
  assert.match((outcomeOf({ resolution: 'approved' }, 'allow_session') as { words: string }).words, /rest of this session/);
  const w = (e: string) => (refusedOf(new Error(e)) as { words: string }).words;
  assert.equal(w('the daemon refused (-32004): already answered by timeout: TimedOut'), 'Refused: the card expired.');
  assert.equal(w('the daemon refused (-32004): already answered by console-3: Approved { similar: false }'), 'Refused: it was answered elsewhere, by console-3.');
  assert.equal(w('the daemon refused (-32602): the answer\'s payload_blake3 does not match the payload shown'), 'Refused: the action changed since this card was drawn.');
  assert.match(w('the daemon refused (-32004): no such pending approval'), /no longer waiting/);
  assert.equal(refusedOf(new Error('not connected to the daemon')).kind, 'not-connected');
  // What is drawn of a refusal is text.
  const html = draw(card(), { outcome: refusedOf(new Error('the daemon refused (-32000): <img src=x onerror=alert(1)>')) });
  assert.ok(!html.includes('<img') && html.includes('&lt;img'));
  assert.deepEqual(answerButtons(html), [], 'an ended card offers no answer');
  // Answered elsewhere while open: said, by whom, and no buttons.
  const elsewhere = draw(card(), { elsewhere: { by: 'console-3', resolution: 'approved' } });
  assert.match(elsewhere, /Answered elsewhere: <span>approved<\/span>, by <span>console-3<\/span>/);
  assert.deepEqual(answerButtons(elsewhere), []);
  assert.equal(deadlineWords(0, 0, true, String), 'no deadline given');
});

test('spec 138a the sample bridge lists its waiting cards and answers none', async () => {
  const b = await fixtureBridge();
  const cards = cardsOf(await b.approvals());
  assert.ok(cards.length >= 1 && cards.every((c) => c.payload_blake3.length === 64));
  await assert.rejects(b.answer(answerArg(cards[0]!, 'allow', '')), /sample data/);
});

test('spec 138b AC-17 nonce requests for a card run one at a time and only the newest is kept (second red-team read, P2-1)', async () => {
  let running = 0;
  let most = 0;
  const started: string[] = [];
  const applied: (string | null)[] = [];
  const release: (() => void)[] = [];
  const request = (name: string) => () => {
    started.push(name);
    running += 1; most = Math.max(most, running);
    return new Promise<string>((done) => release.push(() => { running -= 1; done(name); }));
  };
  const settle = () => new Promise((r) => setTimeout(r, 0));
  const q = new NonceQueue();
  // A burst (resize, focus, visibility in one tick): one request runs, the newest.
  q.ask(request('a'), (n) => applied.push(n));
  q.ask(request('b'), (n) => applied.push(n));
  q.ask(request('c'), (n) => applied.push(n));
  await settle();
  assert.deepEqual(started, ['c']);
  release.shift()!();
  await settle();
  assert.deepEqual([...applied], ['c']);
  // A re-arm while one is in flight waits for it, and the older answer is dropped: the view keeps the newest nonce only.
  q.ask(request('d'), (n) => applied.push(n));
  await settle();
  q.ask(request('e'), (n) => applied.push(n));
  await settle();
  assert.deepEqual(started, ['c', 'd'], 'the newer request waits for the one in flight');
  release.shift()!();
  await settle();
  assert.deepEqual(started, ['c', 'd', 'e']);
  release.shift()!();
  await settle();
  assert.deepEqual([...applied], ['c', 'e'], 'the older answer (d) is never applied');
  assert.equal(most, 1, 'never two requests at once');
  // A refused request applies no nonce; `cancel` drops what is in flight.
  q.ask(() => Promise.reject(new Error('the daemon no longer holds that card')), (n) => applied.push(n));
  await settle();
  assert.deepEqual([...applied], ['c', 'e', null]);
  q.ask(request('f'), (n) => applied.push(n));
  await settle();
  q.cancel();
  release.shift()!();
  await settle();
  assert.deepEqual([...applied], ['c', 'e', null]);
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  assert.match(view, /q\.ask\(ask, \(n\) => \{/);
  assert.match(view, /return \(\) => q\.cancel\(\);\n\s+\}, \[layout, actable, shift\]\);/);
});

test('spec 138b AC-17 an answer carries the card\'s nonce, a nonce refusal leaves the card answerable, and the sample bridge issues none', async () => {
  const c = card();
  const n = '0123456789abcdef0123456789abcdef';
  assert.deepEqual(answerArg(c, 'allow', '', n), { approval_id: c.approval_id, workspace: c.workspace, payload_blake3: H, decision: 'allow', nonce: n });
  assert.deepEqual(answerArg(c, 'deny', ' no ', n), { approval_id: c.approval_id, workspace: c.workspace, payload_blake3: H, decision: 'deny', reason: 'no', nonce: n });
  assert.equal(answerArg(c, 'allow', '', null).nonce, undefined);
  // The nonce is bound to the card's id and the daemon's hash, nothing the agent wrote.
  assert.deepEqual(nonceItem(card({ summary: 'x', pattern: 'shell *' })), { id: c.approval_id, hash: H });
  // The bridge refused before the daemon was asked: said in the app's words, and the buttons stay.
  for (const why of ['too soon after the item was drawn', 'unknown or already used', 'issued for another item or another version of it', 'past the item\'s deadline', 'came without the nonce of a drawn item']) {
    const o = refusedOf(new Error(`the act's nonce ${why}: the bridge refused it and asked the daemon nothing`));
    assert.equal(o.kind, 'held', why);
    const html = draw(c, { outcome: o });
    assert.match(html, /Not sent: the card was not on screen long enough, or it changed\. Nothing was answered/);
    assert.deepEqual(answerButtons(html), ['Allow', 'Allow similar', 'Allow for this session', 'Deny'], 'a held answer leaves the card answerable');
  }
  // Unarmed (no nonce yet, or within the wait): every button says it waits.
  assert.equal((draw(c, { armed: false }).match(/data-guard="wait"/g) ?? []).length, 4);
  const b = await fixtureBridge();
  await assert.rejects(b.nonce(nonceItem(c)), /sample data/);
  await assert.rejects(b.guardRearm(nonceItem(c)), /sample data/);
  // The view: a click counts only with a nonce, the nonce is spent by the answer, and it is re-armed on a layout change or a move.
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  assert.match(view, /const armed = guard\.current\.accepts\(\) && !!nonce;/);
  assert.match(view, /setNonce\(null\);\n\s+bridge\.answer\(answerArg\(card, d, reason, nonce\)\)/);
  assert.match(view, /\}, \[layout, actable, shift\]\);/);
  assert.match(view, /const moved = \(\) => \{ guard\.current\?\.moved\(\); setShift\(/);
  assert.match(view, /outcome\?\.kind !== 'sending';/, 'never re-armed while an answer carrying the nonce is on its way');
  // Red-team read of #1029 (e): what re-arms is not the card's content. The card is read once, when the operator opens it, and its
  // layout key holds the daemon's id and hash, the answers offered, the key's ability, the operator's own outcome, one answered-
  // elsewhere flag and the fields the operator opened: no agent-written text and nothing a later event can keep changing.
  assert.match(view, /bridge\.approvals\(\)\.then\([\s\S]{0,400}\}, \[bridge, id\]\);/);
  assert.match(view, /const layout = card && card !== 'gone' \? JSON\.stringify\(\[card\.approval_id, card\.payload_blake3, offered\(card\), can, outcome\?\.kind \?\? '', !!elsewhere, Object\.keys\(open\)\.filter\(\(k\) => open\[k\]\)\.sort\(\)\]\) : String\(card\);/);
});
