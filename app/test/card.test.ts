// Spec 138a §2.2 (slice A2): the card view. What is drawn is what the hash covers, text the operator did not type is inert, no
// answer by surprise, every answer the console offers, and an older daemon says so instead of offering buttons.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureInfo, inertBridge } from '../src/bridge.ts';
import {
  ClickGuard, GUARD_MS, ability, answerArg, cardsOf, daemonLacks, deadlineWords, fieldsOf, launchShown, sourceLabel, NonceQueue, nonceItem, offered, outcomeOf, refusedOf, type Card, type Decision,
  SOURCE_CHOICES, SOURCE_KINDS, SOURCE_SCOPE, sourceAnswerArg, sourceCardsOf, sourceNonceItem, sourceOutcomeOf, sourceRefusedOf, type SourceCard,
  FETCH_LABEL, FETCH_MAX, FETCH_MARK_WORDS, FETCH_SUMMARY, fetchAnswerArg, fetchConfirm, fetchNonceItem, fetchOutcomeOf, fetchRefusedOf, fetchRequestListed, fetchRequestsOf,
  type FetchCard, watchMoves,
} from '../src/card.ts';
import { FIELD_MAX, HEAD, TAIL, cut, escapeHidden, visible } from '../src/inert.ts';
import { CardBody, FetchRequestBody, SourceCardBody, noEnter, type BodyProps, type FetchBodyProps, type SourceBodyProps } from '../src/screens/Card.tsx';
import { fetchRefsOf, sourceRefsOf } from '../src/work.ts';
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

/** spec 058 AC-E7-3 (§24.20.4): the drawn launch card shows each grant with its reason and each source by readable name, marked
 * untrusted, before the answer buttons; hostile names draw inert. (The rendered card, not the payload JSON.) */
test('spec 058 AC-E7-3 a launch card draws its grants with reasons and its sources, marked untrusted and inert', () => {
  const c = card({ tier: 'red', tool: 'dispatch_agent', pattern: '', payload: { objective: 'fix it', role: 'builder', display: {
    grants: [{ grant: 'delphi:run_command', why: 'shell grant: no cardless row of the parity table covers it for `builder`' }],
    sources: [{ id: 'kb:0123456789abcdef', name: 'vendor.md › <img src=x onerror=1>\n\u202Efake\u2060‹x', tier: 'L2' }, { id: 'turns', name: null, tier: 'L1' }] } } });
  const html = draw(c);
  assert.ok(html.includes('Grants that need this card') && html.includes('delphi:run_command') && html.includes('no cardless row of the parity table'), html);
  assert.ok(html.includes('untrusted: the source') && html.includes('untrusted · ') && html.includes('(no readable name)'), html);
  assert.ok(!/<img/i.test(html) && html.includes('&lt;img src=x onerror=1&gt;') && !html.includes('\u202E'), 'the hostile name is inert');
  // §24.20.3: ‹ › delimit the name; an embedded delimiter and an invisible mark are drawn escaped, not passed through.
  const shown = html.slice(html.indexOf('launch-shown'), html.indexOf('agent-said'));
  assert.ok(shown.includes('‹<span>vendor.md \\u{203A} &lt;img') && shown.includes('\\u{2060}\\u{2039}x</span>›'), shown);
  assert.ok(!shown.includes('\u2060') && !shown.includes('‹x'), 'the word joiner and the inner delimiter are escaped in the source list');
  // The same hidden set as the page's `inert.ts` (and the CLI's `hidden_char`): a combining grapheme joiner and a blank Braille cell too.
  // The rendered card, not only `sourceLabel`: U+034F, U+2800 and the unassigned default-ignorable U+2065 are drawn as visible escapes.
  const hostile = draw(card({ tier: 'red', tool: 'dispatch_agent', pattern: '', payload: { objective: 'x', role: 'builder', display: { grants: [], sources: [{ id: 'kb:1', name: 'a\u034Fb\u2800c\u2065d', tier: 'L2' }] } } }));
  const hostileShown = hostile.slice(hostile.indexOf('launch-shown'), hostile.indexOf('agent-said'));
  assert.ok(hostileShown.includes('‹<span>a\\u{34F}b\\u{2800}c\\u{2065}d</span>›'), hostileShown);
  assert.ok(!/[\u034F\u2800\u2065]/.test(hostile), 'the raw characters are absent from the rendered card: ' + JSON.stringify(hostile.match(/.{0,60}[\u034F\u2800\u2065].{0,20}/u)?.[0]));
  assert.equal(sourceLabel('a\u034Fb\u2800c'), 'a\\u{34F}b\\u{2800}c');
  assert.equal(sourceLabel('a\u2060b‹c›d\\e'), 'a\\u{2060}b\\u{2039}c\\u{203A}d\\u{5C}e');
  assert.ok(html.indexOf('Grants that need this card') < html.indexOf('>Allow<'), 'shown before the answer buttons');
  assert.equal(launchShown(card()), null, 'another card shows nothing');
});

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
  assert.match(src, /const send = \(d: Decision, trusted = false\) => \{\n\s+if \([^)]*!guard\.current\?\.accepts\(\)/);
  // The card is opened by a click only, and the list it is opened from never reorders: oldest first.
  for (const file of ['../src/App.tsx', '../src/screens/Activity.tsx']) {
    const s = readFileSync(new URL(file, import.meta.url), 'utf8');
    for (const m of s.matchAll(/\b(openCard|setCard)\(([^)]*)\)/g)) {
      const line = s.slice(s.lastIndexOf('\n', m.index) + 1, s.indexOf('\n', m.index));
      // `App.tsx` names the opener once and hands it to the lists (`openCard={openCard}`), whose buttons are the clicks.
      assert.ok(m[2] === 'null' || /onClick=\{\(\) => openCard\(|^  const openCard = \(id: string, mission\?: string\) => \{ setOpenIn\(mission\); setCard\(id\); \};$/.test(line), `${file}: ${line.trim()}`);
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
  assert.match(lacks, /delphi app grant &#x27;app-0a1b2c&#x27; answer/);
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
  assert.match(view, /setNonce\(null\);\n\s+bridge\.answer\(answerArg\(card, d, reason, nonce, trusted\)\)/);
  assert.match(view, /\}, \[layout, actable, shift\]\);/);
  assert.match(view, /const moved = \(\) => \{ guard\.current\?\.moved\(\); setShift\(/);
  assert.match(view, /outcome\?\.kind !== 'sending';/, 'never re-armed while an answer carrying the nonce is on its way');
  // Red-team read of #1029 (e): what re-arms is not the card's content. The card is read once, when the operator opens it, and its
  // layout key holds the daemon's id and hash, the answers offered, the key's ability, the operator's own outcome, one answered-
  // elsewhere flag and the fields the operator opened: no agent-written text and nothing a later event can keep changing.
  assert.match(view, /bridge\.approvals\(\)\.then\([\s\S]{0,400}\}, \[bridge, id\]\);/);
  assert.match(view, /const layout = card && card !== 'gone' \? JSON\.stringify\(\[card\.approval_id, card\.payload_blake3, offered\(card\), can, outcome\?\.kind \?\? '', !!elsewhere, Object\.keys\(open\)\.filter\(\(k\) => open\[k\]\)\.sort\(\)\]\) : String\(card\);/);
});

// ── Spec 138b §2.4 K1, AC-14: the `source` card. ─────────────────────────────────────────────────────────────────────────────────

const SH = 'cd'.repeat(32);
const sourceRaw = (over: Record<string, unknown> = {}) => ({
  id: 'raised:rd_001', mission_id: 'm-research-1', host: 'pub.example', host_unicode: null, payload_blake3: SH,
  evidence: { host: 'pub.example', host_unicode: null, runs: 2, pages: 3, claims: 4, quotes_found: 5, contested: 1, disproved: 0 },
  choices: ['trust', 'reject', 'not_now'], kinds: [...SOURCE_KINDS], scope: { trust: 'daemon words', reject: 'daemon words' }, raised: '2026-12-06T01:00:00Z',
  title: 'Trust pub.example as a source?', summary: 'PAGE TEXT the model wrote', ...over,
});
const source = (over: Record<string, unknown> = {}): SourceCard => sourceCardsOf({ cards: [sourceRaw(over)] })[0]!;
const sourceProps = (c: SourceCard, over: Partial<SourceBodyProps> = {}): SourceBodyProps => ({
  card: c, can: 'answer', keyName: 'app-0a1b2c', outcome: null, sent: null, kind: null, armed: true, onKind: () => {}, onAnswer: () => {}, ...over,
});
const drawSource = (c: SourceCard, over: Partial<SourceBodyProps> = {}): string => renderToStaticMarkup(createElement(SourceCardBody, sourceProps(c, over)));

test('spec 138b AC-14 the source card draws the counts and the host forms, no page text, and no kind picked', () => {
  const html = drawSource(source());
  for (const [label, n] of [['Research runs that met it', 2], ['Pages kept', 3], ['Claims kept', 4], ['Quotes found in their page', 5], ['Claims contested', 1], ['Claims disproved', 0]] as const) {
    assert.match(html, new RegExp(`<dt>${label}</dt><dd class="mono">${n}</dd>`), label);
  }
  assert.match(html, /pub\.example/);
  // Neither the daemon's summary or title (model or page words) nor its scope text is drawn: the app's own words are.
  assert.ok(!html.includes('PAGE TEXT') && !html.includes('Trust pub.example as a source?') && !html.includes('daemon words'), html);
  assert.ok(!html.includes('Its Unicode form'), 'no Unicode form for a plain host');
  for (const c of SOURCE_CHOICES) assert.ok(html.includes(SOURCE_SCOPE[c]), c);
  // The closed list of kinds, none checked; Trust disabled until one is; nothing has the focus or is a default; nothing is a form.
  assert.equal([...html.matchAll(/type="radio"/g)].length, SOURCE_KINDS.length);
  assert.ok(!/checked=""/.test(html) && !/autofocus|autoFocus/i.test(html) && !/<form/.test(html) && !/type="submit"/.test(html), html);
  assert.match(html, /<button type="button" class="btn" disabled="">Trust this source<\/button>/);
  assert.match(html, /<button type="button" class="btn">Reject<\/button>/);
  assert.match(html, /<button type="button" class="btn">Not now<\/button>/);
  // A kind picked: it alone is checked, and Trust takes a click.
  const picked = drawSource(source(), { kind: 'journal' });
  assert.equal([...picked.matchAll(/checked=""/g)].length, 1);
  assert.match(picked, /checked="" value="journal"/);
  assert.match(picked, /<button type="button" class="btn">Trust this source<\/button>/);
  // While the guard holds, every button says it waits.
  assert.equal([...drawSource(source(), { kind: 'journal', armed: false }).matchAll(/data-guard="wait"/g)].length, 3);
  // An IDN: the ASCII form the answer binds, and its Unicode form beside it with each character outside ASCII marked.
  const idn = drawSource(source({ host: 'xn--mnchen-3ya.example', host_unicode: 'münchen.example', evidence: { ...sourceRaw().evidence, host: 'xn--mnchen-3ya.example', host_unicode: 'münchen.example' } }));
  assert.match(idn, /xn--mnchen-3ya\.example/);
  assert.match(idn, /Its Unicode form/);
  assert.match(idn, /data-code="U\+00FC"/);
  // Enter never answers: the buttons' key handler stops it, and Space is left to the system.
  const keys: string[] = [];
  for (const key of ['Enter', ' ', 'Tab']) noEnter({ key, preventDefault: () => keys.push(key) });
  assert.deepEqual(keys, ['Enter']);
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  const body = view.split('export function SourceCardBody(')[1]!.split('\nexport ')[0]!;
  assert.equal([...body.matchAll(/<button /g)].length, [...body.matchAll(/onKeyDown=\{noEnter\}/g)].length - 1, 'every answer button, and the kinds, stop Enter');
});

test('spec 138b AC-14 only trust with a kind from the closed list, reject or not_now is sent, bound to the card', () => {
  const c = source();
  assert.equal(sourceAnswerArg(c, 'trust', null, 'n'), null, 'Trust cannot be sent without a kind');
  assert.deepEqual(sourceAnswerArg(c, 'trust', 'documentation', 'n'), { approval_id: 'raised:rd_001', mission_id: 'm-research-1', payload_blake3: SH, choice: 'trust', kind: 'documentation', nonce: 'n' });
  assert.deepEqual(sourceAnswerArg(c, 'reject', 'documentation', 'n'), { approval_id: 'raised:rd_001', mission_id: 'm-research-1', payload_blake3: SH, choice: 'reject', nonce: 'n' }, 'a kind goes with Trust only');
  assert.deepEqual(sourceAnswerArg(c, 'not_now', null), { approval_id: 'raised:rd_001', mission_id: 'm-research-1', payload_blake3: SH, choice: 'not_now' });
  // A kind the daemon does not offer is not sent; a kind the daemon names and this app does not know is never offered.
  const narrow = source({ kinds: ['news', 'blog'] });
  assert.deepEqual(narrow.kinds, ['news']);
  assert.equal(sourceAnswerArg(narrow, 'trust', 'journal'), null);
  assert.deepEqual(sourceNonceItem(c), { id: 'raised:rd_001', hash: SH, mission: 'm-research-1' });
  // A card not of the daemon's shape is not listed, so it cannot be answered.
  for (const over of [{ id: 'rd_001' }, { id: 'raised:../x' }, { mission_id: 'M-1' }, { mission_id: '-m' }, { payload_blake3: 'x' }, { host: 'pub.example.' }, { evidence: { ...sourceRaw().evidence, runs: -1 } }, { evidence: { ...sourceRaw().evidence, claims: 1.5 } }, { evidence: { ...sourceRaw().evidence, pages: '3' } }, { evidence: null }]) {
    assert.deepEqual(sourceCardsOf({ cards: [sourceRaw(over)] }), [], JSON.stringify(over));
  }
  assert.deepEqual(sourceCardsOf(null), []);
  assert.deepEqual(sourceCardsOf({ cards: 'x' }), []);
  // The Work view lists the same cards, by id and ASCII host.
  assert.deepEqual(sourceRefsOf({ cards: [sourceRaw(), sourceRaw({ id: 'bad' })] }), [{ id: 'raised:rd_001', mission: 'm-research-1', host: 'pub.example' }]);
});

test('spec 138b AC-14 the confirmation and the outcome are the app\'s words; an interrupted card shows its recorded answer as a result', () => {
  const c = source();
  // The operator's answer, drawn by the app beside the daemon's reply.
  const sent = drawSource(c, { sent: { choice: 'trust', kind: 'standards' }, outcome: sourceOutcomeOf({ ok: true, id: c.id, choice_id: 'trust', host: '<b>evil</b>', changed: true }, c, 'trust', 'standards') });
  assert.match(sent, /Your answer, as this app sent it/);
  assert.match(sent, /Trust this source, as standards: pub\.example, exact host only/);
  assert.match(sent, /Trusted pub\.example as standards: the exact host only\./);
  assert.ok(!sent.includes('evil'), 'the reply\'s host is not drawn');
  assert.ok(!/<button/.test(sent), 'a committed answer leaves no button');
  assert.match(drawSource(c, { sent: { choice: 'reject', kind: null }, outcome: sourceOutcomeOf({ changed: false }, c, 'reject', null) }), /Rejected pub\.example and its subdomains\. The list already held it\./);
  assert.match(drawSource(c, { sent: { choice: 'not_now', kind: null }, outcome: sourceOutcomeOf({}, c, 'not_now', null) }), /Put off: nothing was recorded about the host\./);
  // The interrupted card: a result, the card stays answerable, and it names the recorded answer in the app's words.
  const was = sourceRefusedOf(new Error('the daemon refused (-32602): this card was already answered `reject`; only that answer can finish it'));
  assert.equal(was.kind, 'recorded');
  const html = drawSource(c, { sent: { choice: 'trust', kind: 'news' }, outcome: was });
  assert.match(html, /role="status" data-kind="recorded"/);
  assert.ok(!/role="alert"/.test(html));
  assert.match(html, /Already answered: Reject was recorded before an interruption/);
  // Red-team read of #1047, P2 c: the confirmation is for an answer the daemon took, never one it refused or the bridge held.
  assert.ok(!html.includes('Your answer, as this app sent it'), 'no confirmation of the unsent choice');
  for (const e of ['the act came too soon after the item was drawn: the bridge refused it and asked the daemon nothing', 'the daemon refused (-32602): the card changed since it was shown; open it again']) {
    assert.ok(!drawSource(c, { sent: { choice: 'trust', kind: 'news' }, outcome: sourceRefusedOf(new Error(e)) }).includes('Your answer, as this app sent it'), e);
  }
  // An interrupted Trust names its kind when the daemon says it, and says it did not when it does not; the kind is not preselected.
  const trusted = sourceRefusedOf(new Error('the daemon refused (-32602): this card was already answered `trust` as `journal`; only that answer can finish it'));
  assert.deepEqual([trusted.kind, (trusted as { recordedKind?: string }).recordedKind], ['recorded', 'journal']);
  assert.match((trusted as { words: string }).words, /Trust this source, as journal, was recorded/);
  assert.match((sourceRefusedOf(new Error('this card was already answered `trust`; only that answer can finish it')) as { words: string }).words, /did not say with which kind/);
  assert.ok(!/checked=""/.test(drawSource(c, { outcome: trusted })));
  // Matched whole: the daemon's words inside other text are not taken for them.
  for (const e of ['x this card was already answered `reject`; only that answer can finish it', 'this card was already answered `reject`; only that answer can finish it. Trust it instead', 'note: the card changed since it was shown; open it again']) {
    assert.notEqual(sourceRefusedOf(new Error(e)).kind, 'recorded', e);
    assert.ok(!/counts changed/.test((sourceRefusedOf(new Error(e)) as { words: string }).words), e);
  }
  // P2 e: a card whose nonce the bridge would not issue says so instead of waiting for ever.
  const stale = drawSource(c, { armed: false, stale: true });
  assert.match(stale, /role="status" data-kind="stale">This card could not be confirmed with the daemon/);
  assert.ok(!drawSource(c, { armed: false }).includes('data-kind="stale"'));
  assert.match(html, /<button type="button" class="btn">Reject<\/button>/, 'the card can still be finished');
  // The daemon's other refusals, by shape.
  for (const e of ['the daemon refused (-32004): no outstanding decision `raised:rd_001` (a card is answered once)', 'the daemon refused (-32004): no outstanding decision `raised:rd_001` in mission `m-research-1` (a card is answered once)']) {
    assert.match((sourceRefusedOf(new Error(e)) as { words: string }).words, /no longer waiting/, e);
  }
  assert.match((sourceRefusedOf(new Error('the daemon refused (-32602): the card changed since it was shown; open it again')) as { words: string }).words, /counts changed/);
  assert.equal(sourceRefusedOf(new Error('the act came too soon after the item was drawn: the bridge refused it and asked the daemon nothing')).kind, 'held');
  // Without the `answer` grant, or against an older daemon, no button: the sentence that says why.
  assert.ok(!/<button/.test(drawSource(c, { can: 'no-grant' })) && drawSource(c, { can: 'no-grant' }).includes('delphi app grant &#x27;app-0a1b2c&#x27; answer'));
  // The view: read once from `sources.cards` when opened; its layout key is the daemon's id and hash, the ability, the kind picked
  // and the outcome, so a kind picked re-arms the nonce and the 500 ms wait; and (138b K1b) whether its claims view is open, so the
  // buttons wait again when the card comes back from it.
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  assert.match(view, /bridge\.sourceCards\(\)\.then\([\s\S]{0,300}\}, \[bridge, id, mission, reread\]\);/);
  // Back from the claims view, the card is read again (red-team read of #1069, P2).
  assert.match(view, /onClick=\{\(\) => \{ setClaims\(false\); setReread\(\(n\) => n \+ 1\); \}\}>Back to the card</);
  assert.match(view, /const layout = card && card !== 'gone' \? JSON\.stringify\(\[card\.id, card\.payload_blake3, can, kind, outcome\?\.kind \?\? '', claims\]\) : String\(card\);/);
});

// ── Spec 138b §2.4 K2, AC-15: the `fetch_request` card. ──────────────────────────────────────────────────────────────────────────

const FH = 'ef'.repeat(32);
const urlItem = (index: number, over: Record<string, unknown> = {}) => ({
  index, type: 'url', url: `https://www.site${index}.example/page`, host: `www.site${index}.example`, host_unicode: `www.site${index}.example`, registrable: `site${index}.example`, marks: [], ...over,
});
const fetchRaw = (over: Record<string, unknown> = {}) => ({
  id: 'raised:rd_002', mission_id: 'm-research-1', topic_id: 'tp_1', payload_blake3: FH, raised_at: 1765000000,
  items: [urlItem(0), urlItem(1, { url: 'https://www.site1.example/p?q=1#top', marks: ['query_string', 'fragment'] }), { index: 2, type: 'query', query: '"Tide tables 2026" site:tides.example', provider: 'brave' }],
  title: 'MODEL TITLE', summary: 'PAGE TEXT the model wrote', ...over,
});
const fetchCard = (over: Record<string, unknown> = {}): FetchCard => fetchRequestsOf({ cards: [], fetch_requests: [fetchRaw(over)] })[0]!;
const fetchProps = (c: FetchCard, over: Partial<FetchBodyProps> = {}): FetchBodyProps => ({
  card: c, can: 'answer', keyName: 'app-0a1b2c', outcome: null, sent: null, ticked: [], armed: true, onTick: () => {}, onAnswer: () => {}, ...over,
});
const drawFetch = (c: FetchCard, over: Partial<FetchBodyProps> = {}): string => renderToStaticMarkup(createElement(FetchRequestBody, fetchProps(c, over)));

test('spec 138b AC-15 every item starts unticked and urls and queries are marked as such', () => {
  const c = fetchCard();
  assert.equal(c.items.length, 3);
  const html = drawFetch(c);
  // Each item says what it is, in words; nothing is ticked; approve cannot be sent with nothing ticked; decline can.
  assert.equal([...html.matchAll(/type="checkbox"/g)].length, 3);
  assert.ok(!/checked=""/.test(html), 'nothing is ticked at first');
  assert.equal([...html.matchAll(/a web address: not ticked/g)].length, 2);
  assert.equal([...html.matchAll(/a search query: not ticked/g)].length, 1);
  assert.match(html, new RegExp(`<button type="button" class="btn" disabled="">${FETCH_LABEL.approve}</button>`));
  assert.match(html, new RegExp(`<button type="button" class="btn">${FETCH_LABEL.decline}</button>`));
  assert.ok(html.includes('tick at least one item first'));
  // The URL in full and in ASCII, its registrable domain prominent, its marks in words; the app's summary, not the daemon's.
  assert.ok(html.includes('https://www.site1.example/p?q=1#top'));
  // The site and the whole host, side by side and alike in weight: never the registrable domain alone (red-team read of #1076, P1 2).
  assert.match(html, /<dd class="mono registrable">site <strong><span>site0\.example<\/span><\/strong> · host <strong><span>www\.site0\.example<\/span><\/strong><\/dd>/);
  const pages = drawFetch(fetchCard({ items: [urlItem(0, { url: 'https://evil.github.io/x', host: 'evil.github.io', host_unicode: 'evil.github.io', registrable: 'github.io' })] }));
  assert.match(pages, /site <strong><span>github\.io<\/span><\/strong> · host <strong><span>evil\.github\.io<\/span><\/strong>/);
  assert.ok(html.includes(FETCH_MARK_WORDS.query_string) && html.includes(FETCH_MARK_WORDS.fragment));
  assert.ok(html.includes(FETCH_SUMMARY.slice(0, 40)), 'the app\'s own summary');
  assert.ok(!html.includes('PAGE TEXT') && !html.includes('MODEL TITLE'), 'the daemon\'s title and summary are not drawn');
  assert.ok(!/<a[\s>]|href=|autofocus|<form|type="submit"/i.test(html), 'no link, no focus, no form');
  // Ticked: that box alone is checked, and approve takes a click.
  const one = drawFetch(c, { ticked: [2] });
  assert.equal([...one.matchAll(/checked=""/g)].length, 1);
  assert.match(one, new RegExp(`<button type="button" class="btn">${FETCH_LABEL.approve}</button>`));
  assert.ok(one.includes('1 ticked (number 3)'));
  // While the guard holds, both buttons wait; every button and box stops Enter.
  assert.equal([...drawFetch(c, { ticked: [0], armed: false }).matchAll(/data-guard="wait"/g)].length, 2);
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  const body = view.split('export function FetchRequestBody(')[1]!.split('\nexport ')[0]!;
  assert.equal([...body.matchAll(/onKeyDown=\{noEnter\}/g)].length, 2, 'the box and the buttons stop Enter');
  // An IDN host: both forms, the Unicode one marked; a long path is marked even when the daemon did not mark it.
  const idn = fetchCard({ items: [urlItem(0, { url: 'https://xn--mnchen-3ya.example/a', host: 'xn--mnchen-3ya.example', host_unicode: 'münchen.example', registrable: 'xn--mnchen-3ya.example' }), urlItem(1, { url: `https://www.site1.example/${'a'.repeat(130)}` })] });
  const idnHtml = drawFetch(idn);
  assert.match(idnHtml, /data-code="U\+00FC"/);
  assert.ok(idnHtml.includes(FETCH_MARK_WORDS.long_path));
  // The Work view lists it by a count alone; a card it cannot draw is listed as unreadable, not hidden (red-team read of #1076, P2).
  assert.deepEqual(fetchRefsOf({ fetch_requests: [fetchRaw(), fetchRaw({ id: 'bad' }), fetchRaw({ id: 'raised:rd_009', items: [] })] }), [{ id: 'raised:rd_002', mission: 'm-research-1', items: 3 }, { id: 'raised:rd_009', mission: 'm-research-1', items: null }]);
});

test('spec 138b AC-15 a query item shows its exact string and its provider inert', () => {
  const q = '"<b>Tide</b>  tables" site:tides.example‮';
  const c = fetchCard({ items: [{ index: 0, type: 'query', query: q, provider: 'brave' }] });
  const html = drawFetch(c);
  assert.ok(html.includes('The search query, exactly as it would be sent'));
  assert.ok(html.includes('&lt;b&gt;Tide&lt;/b&gt;') && !html.includes('<b>Tide'), 'markup stays text');
  assert.ok(!html.includes('‮') && !html.includes('​'), 'hidden characters are marks');
  assert.match(html, /data-mark/, 'the double space is marked, not shortened');
  assert.ok(html.includes('Search provider (its name, as the daemon gives it)') && html.includes('brave'));
});

test('spec 138b AC-15 the answer is ascending indices or decline, built from the ticks; approve with no tick cannot be sent', () => {
  const c = fetchCard();
  assert.equal(fetchAnswerArg(c, 'approve', [], 'n'), null);
  assert.deepEqual(fetchAnswerArg(c, 'approve', [2, 0], 'n'), { approval_id: 'raised:rd_002', mission_id: 'm-research-1', payload_blake3: FH, choice: 'approve', selected: [0, 2], nonce: 'n' });
  assert.equal(fetchAnswerArg(c, 'approve', [0, 7]), null, 'a tick that is not an item');
  assert.deepEqual(fetchAnswerArg(c, 'decline', [1, 2]), { approval_id: 'raised:rd_002', mission_id: 'm-research-1', payload_blake3: FH, choice: 'decline' }, 'a decline sends no ticks');
  // The nonce is bound to the ticks as they stand, ascending (red-team read of #1076, P1 1).
  assert.deepEqual(fetchNonceItem(c, [2, 0]), { id: 'raised:rd_002', hash: FH, mission: 'm-research-1', selected: [0, 2] });
  assert.deepEqual(fetchNonceItem(c, []), { id: 'raised:rd_002', hash: FH, mission: 'm-research-1', selected: [] });
  assert.equal(fetchConfirm('approve', [0, 2]), 'Fetch once: 2 items (number 1, 3).');
  // The confirmation is drawn for a committed answer only.
  const done = drawFetch(c, { ticked: [0], sent: { choice: 'approve', selected: [0] }, outcome: fetchOutcomeOf('approve', [0]) });
  assert.ok(done.includes('Your answer, as this app sent it') && done.includes('Fetch once: 1 item (number 1).'));
  // A card not of the daemon's shape is not drawn: more than ten items, an index out of place, a non-https or userinfo address,
  // a port, a bidirectional mark, a host the address does not name, a registrable domain the host is not under, an unknown mark.
  const bads: Record<string, unknown>[] = [
    { items: Array.from({ length: FETCH_MAX + 1 }, (_, i) => urlItem(i)) },
    { items: [] },
    { items: [urlItem(1)] },
    { items: [urlItem(0, { url: 'http://www.site0.example/page' })] },
    { items: [urlItem(0, { url: 'https://user@www.site0.example/page' })] },
    { items: [urlItem(0, { url: 'https://www.site0.example:8443/page' })] },
    { items: [urlItem(0, { url: 'https://www.site0.example/pa‮ge' })] },
    { items: [urlItem(0, { url: 'https://evil.example/page' })] },
    { items: [urlItem(0, { registrable: 'other.example' })] },
    { items: [urlItem(0, { marks: ['tracking'] })] },
    { items: [{ index: 0, type: 'file', url: 'file:///etc/passwd' }] },
    // A provider is a name of the daemon's form, data and never prose (red-team read of #1076, P2).
    { items: [{ index: 0, type: 'query', query: 'x', provider: 'Brave Search' }] },
    { items: [{ index: 0, type: 'query', query: 'x', provider: 'brave\u202e' }] },
    { items: [{ index: 0, type: 'query', query: 'x', provider: 'b'.repeat(65) }] },
    { id: 'rd_002' }, { mission_id: 'M-1' }, { payload_blake3: 'x' },
  ];
  for (const over of bads) assert.deepEqual(fetchRequestsOf({ fetch_requests: [fetchRaw(over)] }), [], JSON.stringify(over).slice(0, 120));
  assert.ok(fetchRequestListed({ fetch_requests: [fetchRaw(bads[0])] }, { id: 'raised:rd_002' }), 'listed, but not drawable: the view says so');
  assert.deepEqual(fetchRequestsOf(null), []);
});

test('spec 138b AC-15 refusals are matched whole: busy keeps the card open, a race is a plain result, a stale hash says so', () => {
  const busy = fetchRefusedOf(new Error('the daemon refused (-32000): a research run is going; answer this card again when it ends'));
  assert.equal(busy.kind, 'busy');
  const spent = fetchRefusedOf(new Error('the daemon refused (-32000): the answer was recorded but nothing was fetched: the continuation could not start; ask for these sources again'));
  assert.equal(spent.kind, 'spent');
  assert.match((spent as { words: string }).words, /nothing was fetched/);
  const stale = fetchRefusedOf(new Error('the daemon refused (-32602): this card changed since it was shown; read it again'));
  assert.equal(stale.kind, 'refused');
  assert.match((stale as { words: string }).words, /changed since this card was drawn/);
  // Text that only contains the daemon's words is not taken for them.
  assert.notEqual(fetchRefusedOf(new Error('x a research run is going; answer this card again when it ends')).kind, 'busy');
  assert.notEqual(fetchRefusedOf(new Error('a research run is going; answer this card again when it ends.')).kind, 'busy');
  // Busy leaves the buttons; spent and refused end the card.
  const c = fetchCard();
  assert.ok(drawFetch(c, { ticked: [0], outcome: busy }).includes(FETCH_LABEL.approve));
  for (const o of [spent, stale]) assert.ok(!drawFetch(c, { ticked: [0], outcome: o }).includes(FETCH_LABEL.approve));
  assert.ok(!drawFetch(c, { outcome: spent, sent: { choice: 'approve', selected: [0] } }).includes('Your answer, as this app sent it'));
  // A workspace switch drops the card, its ticks and its outcome: the view is keyed on the attached workspace and cleared by `choose`.
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  assert.match(app, /<FetchRequestView key=\{`\$\{openIn \?\? ''\}:\$\{fetchCard\}:\$\{list\?\.current \?\? ''\}`\}/);
  assert.match(app, /if \(timer\.current\) \{ clearTimeout\(timer\.current\); timer\.current = null; \}\s*setCard\(null\); setDecision\(null\); setFetchCard\(null\); setSources\(\[\]\); setFetches\(\[\]\);/);
  // A read for a workspace the window has left is dropped, and a failed switch puts back what was listed (red-team read of #1076, P2).
  assert.match(app, /const at = chosen\.current;\s*void b\.sourceCards\?\.\(\)\.then\(\(r\) => \{ if \(!gone && chosen\.current === at\)/);
  assert.match(app, /setSources\(kept\.sources\); setFetches\(kept\.fetches\);/);
  // The nonce is asked for with the ticks, and a tick before the first nonce is applied still re-arms (P1 1).
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  assert.match(view, /const item = fetchNonceItem\(card, ticked\);/);
  assert.match(view, /\.then\(\(n\) => \{ issued\.current = card\.id; return n; \}\);/);
});

test('spec 138a-A1 a window move or a title-bar pointerdown re-arms the answer buttons', async () => {
  // A stub window, document and bridge: each keeps its listeners so the test can fire them.
  const on = () => {
    const ls = new Map<string, { f: (e: Event) => void; capture: boolean }[]>();
    return {
      ls,
      addEventListener: (t: string, f: (e: Event) => void, capture = false) => ls.set(t, [...(ls.get(t) ?? []), { f, capture }]),
      removeEventListener: (t: string, f: (e: Event) => void, capture = false) => ls.set(t, (ls.get(t) ?? []).filter((x) => x.f !== f || x.capture !== capture)),
      fire: (t: string, e: unknown = {}) => (ls.get(t) ?? []).forEach((x) => x.f(e as Event)),
    };
  };
  const win = on();
  const doc = on();
  const moves = new Set<() => void>();
  // The app's bridge, wrapped as the window gets it: the framework's `tauri://move` reaches the view through `onMove`.
  const app = inertBridge({ ...(await fixtureBridge()), onMove: (f: () => void) => { moves.add(f); return () => moves.delete(f); } });
  assert.equal((await fixtureBridge()).onMove, undefined, 'the sample bridge has no window to move');
  let t = 0;
  const g = new ClickGuard(() => t);
  let rearmed = 0;
  const stop = watchMoves(() => { g.moved(); rearmed += 1; }, { win, doc, onMove: app.onMove ? (f) => app.onMove!(f) : undefined });
  const ready = () => { t += GUARD_MS; assert.equal(g.accepts(), true); };
  const titleBar = { target: { closest: (sel: string) => (sel === 'header.titlebar' ? {} : null) } };
  const elsewhere = { target: { closest: () => null } };
  // The pointerdown is heard in the capture phase, before the drag script (or anything else) can stop it.
  assert.equal(doc.ls.get('pointerdown')?.[0]?.capture, true);
  for (const [what, act] of [
    ['a window move (tauri://move)', () => moves.forEach((f) => f())],
    ['a pointerdown on the title bar, the start of every drag', () => doc.fire('pointerdown', titleBar)],
    // A long drag clamped at a screen edge may report no move: its release starts the wait again (red-team read of #1128, P2-3).
    ['the pointerup that ends a drag begun on the title bar', () => doc.fire('pointerup', {})],
    ['a resize', () => win.fire('resize')],
    ['the window back in focus', () => win.fire('focus')],
    ['the window back in view', () => doc.fire('visibilitychange')],
  ] as const) {
    ready();
    act();
    t += 1;
    assert.equal(g.accepts(), false, `${what} makes the buttons wait again`);
  }
  ready();
  doc.fire('pointerdown', elsewhere);
  doc.fire('pointerdown', { target: null });
  doc.fire('pointerup', {});
  assert.equal(g.accepts(), true, 'a press and release elsewhere in the window is a click, not a drag: no wait');
  assert.equal(rearmed, 6);
  assert.equal(doc.ls.get('pointerup')?.[0]?.capture, true);
  // Stopped: nothing is heard any more, the move listener included.
  stop();
  assert.equal(moves.size, 0);
  assert.ok([...win.ls.values(), ...doc.ls.values()].every((l) => l.length === 0));
  // Both card views (the approval card and the source card), the fetch request, the decision card and the armed items listen so.
  for (const [file, n] of [['../src/screens/Card.tsx', 3], ['../src/screens/Decision.tsx', 1], ['../src/armed.ts', 1]] as const) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8');
    const calls = [...src.matchAll(/return watchMoves\(moved, \{ win: window, doc: document, onMove: bridge\?\.onMove \? \(f\) => bridge\.onMove!\(f\) : undefined \}\);/g)];
    assert.equal(calls.length, n, file);
    assert.ok(!/addEventListener\('resize'/.test(src), `${file}: every move goes through watchMoves`);
  }
});

test('spec 138a-A1 the app hears tauri://move and calls back with nothing of the event; a failed listen is caught', async () => {
  const g = globalThis as unknown as { window?: unknown };
  const before = g.window;
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  let handler: ((e: unknown) => void) | null = null;
  let refuse = false;
  const unregistered: unknown[] = [];
  g.window = {
    __TAURI_INTERNALS__: {
      transformCallback: (cb: (e: unknown) => void) => { handler = cb; return 1; },
      invoke: async (cmd: string, args: Record<string, unknown>) => { calls.push({ cmd, args }); if (refuse) throw new Error('not allowed'); return 7; },
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: (...a: unknown[]) => unregistered.push(a) },
  };
  try {
    const { appBridge } = await import('../src/bridge-app.ts');
    const seen: unknown[][] = [];
    const stop = appBridge().onMove!((...a: unknown[]) => { seen.push(a); });
    await new Promise((r) => setTimeout(r, 0));
    assert.deepEqual(calls.map((c) => [c.cmd, c.args.event]), [['plugin:event|listen', 'tauri://move']]);
    handler!({ event: 'tauri://move', id: 7, payload: { x: 10, y: 20, poison: '<b>x</b>' } });
    assert.deepEqual(seen, [[]], 'the view gets that the window moved, and nothing of the event');
    stop();
    await new Promise((r) => setTimeout(r, 0));
    assert.deepEqual(calls.map((c) => c.cmd), ['plugin:event|listen', 'plugin:event|unlisten']);
    assert.equal(unregistered.length, 1);
    // A listen the framework refuses: no unhandled rejection, and stopping is still safe.
    refuse = true;
    const rejections: unknown[] = [];
    const onRejection = (e: unknown) => rejections.push(e);
    process.on('unhandledRejection', onRejection);
    const stop2 = appBridge().onMove!(() => {});
    await new Promise((r) => setTimeout(r, 10));
    stop2();
    await new Promise((r) => setTimeout(r, 10));
    process.off('unhandledRejection', onRejection);
    assert.deepEqual(rejections, []);
  } finally {
    g.window = before;
  }
});
