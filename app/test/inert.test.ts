// Spec 138b H1, AC-22: the shared hostile fixture (`test/hostile.ts`) renders inert in every existing view, by A2's rules: markup
// stays text, bidirectional, control and zero-width characters are escaped, stacked and enclosing marks are escaped, a look-alike
// is marked, and a cut field is cut by character with a count. Every view this spec adds joins `VIEWS` below and is drawn here.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureDaemons, fixtureInfo, inertBridge, type Bridge } from '../src/bridge.ts';
import { CLAIM_TEXT_MAX, CLAIMS_PAGE_MAX, cardsOf as cardList, claimsOf, claimsRefusedOf, decisionOf, fetchRefusedOf, fetchRequestsOf, refusedOf, sourceCardsOf, sourceRefusedOf, webLink } from '../src/card.ts';
import { addressShown, escapeDeep, escapeHidden, hostShown, rawOf, visible } from '../src/inert.ts';
import { waitingWords } from '../src/rows.ts';
import { Rich } from '../src/Rich.tsx';
import { UpdateBanner } from '../src/UpdateBanner.tsx';
import { Activity } from '../src/screens/Activity.tsx';
import { Decisions, HereDetail } from '../src/screens/Decisions.tsx';
import { inboxRows } from '../src/decisions.ts';
import { CardBody, FetchRequestBody, SourceCardBody, SourceClaimsBody } from '../src/screens/Card.tsx';
import { Council, CouncilFollow, CouncilRowCard, CouncilStart } from '../src/screens/Council.tsx';
import { councilsOf } from '../src/councils.ts';
import { DecisionBody, DecisionCard, DecisionFrame } from '../src/screens/Decision.tsx';
import { HandoffBody, HandoffList, Handoffs } from '../src/screens/Handoff.tsx';
import { ContextBody, MissionRows, Missions, ReopenPanel } from '../src/screens/Missions.tsx';
import { handoffOf, handoffRows, missionsOf } from '../src/sessions.ts';
import { Orphans, SourceText } from '../src/screens/Encyclopedia.tsx';
import { Settings } from '../src/screens/Settings.tsx';
import { Cards } from '../src/screens/Start.tsx';
import { LiveReply, OwedList, Work } from '../src/screens/Work.tsx';
import { OrgBody, orgOf } from '../src/screens/Org.tsx';
import { RoleSettings } from '../src/screens/Settings.tsx';
import { ResearchThis, RunningResearch } from '../src/screens/ResearchRun.tsx';
import { settingsOf } from '../src/settings.ts';
import { TimelineBody } from '../src/screens/History.tsx';
import { chaptersOf, sessionsOf, timelineOf } from '../src/timeline.ts';
import { NotesBody, type NoteEntry } from '../src/screens/Notes.tsx';
import { DocPin, ExportButtons, ReplyPin, ReplyText } from '../src/screens/Pin.tsx';
import { BannerBody, RestartBanner } from '../src/screens/Restart.tsx';
import { bannerOf } from '../src/restart.ts';
import { owedRows } from '../src/owed.ts';
import { StopElsewhereView, Workspaces, stopRefusal } from '../src/screens/Workspaces.tsx';
import type { Envelope, OState } from '../src/types.ts';
import { cardsOf } from '../src/work.ts';
import { stopElsewhereConfirm, type WorkspaceList } from '../src/workspaces.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { DocBody } from '../src/DocView.tsx';
import { appBridge } from '../src/bridge-app.ts';
import { cleanSvg } from '../src/diagram.ts';
import type { RoleMemory } from '../src/ency.ts';
import { docTarget, listAll, type Doc } from '../src/kb.ts';
import { RoleBody, episodesOf } from '../src/screens/Memory.tsx';
import { TeamBody } from '../src/screens/Team.tsx';
import { skillRows, teamRows } from '../src/team.ts';
import { HIDDEN, HOSTILE, LOOK_ALIKE_URL, MARKS, REJECTED, assertEscaped, assertInert, hostileRelay } from './hostile.ts';
import { blockedOf, forgetBlocked, readBlocked } from '../src/blocked.ts';
import { AskBody, NoticeFor, NOT_READ, UNREAD_WORDS, droppedWords, markWords } from '../src/BlockedMark.tsx';
import { parseXml, serializeXml } from './mini-dom.ts';

const sim = JSON.parse(readFileSync(new URL('../src/fixture/sim.json', import.meta.url), 'utf8')) as { state: OState; events: Envelope[] };
/** The keys whose strings are words an agent, a page, a host or a daemon wrote: each gets the fixture. */
const TEXT = new Set(['text', 'prompt', 'flow', 'summary', 'proposition', 'synthesis', 'lens_note', 'files', 'error', 'workspace_name', 'name', 'detail', 'mission', 'note', 'by', 'resolution', 'path', 'workspace', 'title', 'label', 'source', 'preview', 'rel_path']);
function poison<T>(v: T, key = ''): T {
  if (typeof v === 'string') return (TEXT.has(key) ? `${v}\n${HOSTILE}` : v) as T;
  if (Array.isArray(v)) return v.map((x) => poison(x, key)) as T;
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, poison(x, k)])) as T;
  return v;
}
/** What a view is given: the fixture's words in every text field, through the one gate every daemon reply passes (`inertBridge`). */
const shown = <T,>(v: T): T => escapeDeep(poison(v));
const draw = (el: ReactElement): string => renderToStaticMarkup(el);
const H = 'cd'.repeat(32);
const conn = { connected: true, detail: `attached\n${HOSTILE}`, paired: 'mac', grants: ['read', 'answer', 'control'] };

/**
 * Every view of the app, and how this suite reaches it. `drawn`: rendered here with the fixture. `reads`: the view draws only what
 * it reads through the bridge after it is shown, so the fixture is put through every read of `inertBridge` (the next test) and
 * the view's own text is drawn as React text nodes (the source check). A new view file fails the suite until it is listed.
 */
const VIEWS: Record<string, 'drawn' | 'reads' | 'no text'> = {
  'screens/Card.tsx': 'drawn', 'screens/Work.tsx': 'drawn', 'screens/Activity.tsx': 'drawn', 'screens/Decisions.tsx': 'drawn', 'screens/Council.tsx': 'drawn',
  'screens/Encyclopedia.tsx': 'drawn', 'DocView.tsx': 'drawn', 'screens/Memory.tsx': 'drawn', 'Rich.tsx': 'drawn',
  'screens/History.tsx': 'drawn', 'screens/Notes.tsx': 'drawn', 'screens/Decision.tsx': 'drawn', 'screens/Pin.tsx': 'drawn', 'screens/Handoff.tsx': 'drawn', 'screens/Missions.tsx': 'drawn', 'screens/Org.tsx': 'drawn', 'screens/Restart.tsx': 'drawn',
  'screens/Settings.tsx': 'drawn', 'screens/ResearchRun.tsx': 'drawn', 'screens/Start.tsx': 'drawn', 'screens/Workspaces.tsx': 'drawn', 'UpdateBanner.tsx': 'drawn',
  'BlockedMark.tsx': 'drawn',
  // Spec 138b R2: Settings' ratification draws only `ratifyPreview`'s reply, read through `inertBridge` (below); drawn with the fixture
  // in test/settings_138b_r2.test.tsx too.
  'screens/Ratify.tsx': 'reads',
  // Spec 151 S12e: Settings' first page draws its own text and `ratifyPreview`'s, `connectPlan`'s and `connectRun`'s replies, read through
  // `inertBridge` (below); drawn with the fixture in test/settings_151_s12e.test.tsx.
  'screens/Connectors.tsx': 'reads', 'screens/Connect.tsx': 'reads',
  // Spec 138b C2: the rules and lessons, drawn with the fixture in test/lessons_138b_c2.test.tsx.
  'screens/Lessons.tsx': 'drawn',
  // Spec 138b C3: provisional decisions and held research, drawn with the fixture in test/review_138b_c3.test.tsx.
  'screens/Review.tsx': 'drawn',
  'screens/Team.tsx': 'reads', 'screens/Knowledge.tsx': 'reads', 'screens/Output.tsx': 'reads', 'RetrievalQuality.tsx': 'reads',
  'EncyParts.tsx': 'reads', 'Jobs.tsx': 'reads', 'App.tsx': 'reads',
  'Badge.tsx': 'no text', 'KindIcon.tsx': 'no text', 'PairCode.tsx': 'no text', 'main.tsx': 'no text',
};

test('spec 138b AC-22 every view of the app is in the suite', () => {
  const files = [...readdirSync(new URL('../src/', import.meta.url)).filter((f) => f.endsWith('.tsx')), ...readdirSync(new URL('../src/screens/', import.meta.url)).filter((f) => f.endsWith('.tsx')).map((f) => `screens/${f}`)];
  assert.deepEqual(files.sort(), Object.keys(VIEWS).sort(), 'a view was added or removed: list it in VIEWS and draw it with the fixture');
  // No view turns text into markup, runs a string, opens a window or moves the page; a link is a button that calls the bridge.
  for (const f of files) {
    const src = readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
    assert.ok(!/dangerouslySetInnerHTML|innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|srcDoc|<(a|iframe|object|embed|base)[\s>]|<[a-z][\w-]*\s[^>]*\b(href|target|action|formAction)=|window\.open|location\.(href|assign|replace)\s*[=(]/.test(src), `${f} has a way for text to become markup or move the page`);
    // A form is the operator's typing, handled in the window: it is never submitted (the policy's `form-action 'none'`).
    for (const form of src.matchAll(/<form\b[^>]*>/g)) assert.match(form[0], /onSubmit=\{/, `${f}: ${form[0]}`);
  }
  // The same for every module the views call, each exception named with why (red-team P2 #5).
  const ALLOWED: Record<string, string> = {
    'bridge.ts': 'the sample bridge in a plain browser hands an export over as a download link it makes and clicks itself',
    'diagram.ts': 'parses Mermaid\'s drawing with DOMParser into an inert document and cleans it (`cleanSvg`, drawn below)',
    'mermaid-load.ts': 'loads the bundled renderer',
  };
  const modules = readdirSync(new URL('../src/', import.meta.url), { recursive: true }).map(String).filter((f) => f.endsWith('.ts') && !f.endsWith('.d.ts'));
  assert.ok(modules.length > 20, `the modules were found: ${modules.length}`);
  const SINK = /dangerouslySetInnerHTML|innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|srcdoc|DOMParser|createElement\(\s*['"`](a|iframe|script|object|embed|form|base)['"`]|\.href\s*=|window\.open|location\.(href|assign|replace)\s*[=(]|import\(\s*[^'"`]/i;
  for (const f of modules) {
    const src = readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
    if (f in ALLOWED) assert.ok(SINK.test(src), `${f} is allowed a sink it no longer has: take it off the list`);
    else assert.ok(!SINK.test(src), `${f} has a way for text to become markup, run or move the page: ${SINK.exec(src)?.[0]}`);
  }
});

test('spec 138b AC-22 every read the window makes passes the fixture through inertBridge', async () => {
  const b = await fixtureBridge();
  const reply = () => Promise.resolve(poison({ text: 'x', nested: [{ summary: 'y', files: ['z'] }], name: 'n' }));
  // Every member of the bridge, by what it hands the window: a read (escaped here), the cards (drawn by the card view's own
  // marks, tested below), the operator's own marks, or an act that hands back no text of another's.
  // `owed` and `privy` (138b P1): the owed list and the private reads, escaped as every read is.
  // `sourceClaims` (138b K1b): a source card's claims, untrusted text, escaped as every read is (and again by `claimsOf`).
  // `usage` (151-A3 OD-7): the mission's token use from `usage.get`, escaped as every read is (Settings draws only its counts).
  // `settings` (138b §18.2 P8): `app.settings_get`, escaped as every read is (Settings draws it as text after `settingsOf`).
  // `researchRunning` (138b §18.2 P9): `app.research_running`, escaped as every read is (drawn as text after `runsOf`).
  // `councils` and `councilEstimate` (138b §19.6, V3): `app.councils_list` and `app.council_estimate`, escaped as every read is (drawn as
  // text after `councilsOf` and `estimateOf`).
  const READS = ['info', 'state', 'snapshot', 'session', 'usage', 'kb', 'ency', 'request', 'daemons', 'workspaces', 'owed', 'privy', 'sourceClaims', 'org', 'settings', 'researchRunning', 'councils', 'councilEstimate'] as const;
  // `nonce` and `guardRearm` (138b H2) hand back 32 hex digits the bridge made, never text of another's.
  // `sourceCards` (138b K1), like `approvals`, is drawn by the card view's own marks after `sourceCardsOf` checks its shape (below).
  // `decision` (138b P2), like the cards, is drawn by the decision card's own marks after `decisionOf` checks its shape (below); `decide`
  // hands back the daemon's `{ok}` only, never drawn. `exportMission` (138b P4a) hands back the path the bridge wrote, which it built
  // from the mission's checked id and the time, drawn inert; `pin` the daemon's `{pinned}`, never drawn. `kbSave` (138b P4b) the daemon's
  // fixed outcome word, read by `savedLine` into this app's own sentence; nothing else of it is drawn.
  // `sourcesBlocked` (138b K3) is checked by `blockedOf`, which keeps only hosts of a host's shape; a view draws only the one a link matched.
  // `openAsk` (138b K3) hands back a token the bridge made, never drawn.
  // `workRead` (138b P3), like `decision`, is drawn by the Handoff and Missions views' own marks after `handoffOf`, `handoffRows` and
  // `missionsOf` check its shape (below); `workAct` hands back ids the views check before drawing.
  // `onMove` (138a-A1) calls back with nothing: only that the window moved.
  // `notify` (138b §19.5 item 6, V2) sends a notice's kind and role and hands back nothing the window draws.
  // `ratifyPreview` (138b R2) is a read of the app's bridge only (the sample has none), escaped as every read is (checked below);
  // `ratifyApply` hands back the daemon's outcome, never drawn.
  // `connectPlan` and `connectRun` (spec 152, 151 S12e) are the app's bridge's only too: a plan and what a run printed, escaped as every read
  // is (checked below).
  // `cached` (138a K2) is the app cache's first draw, escaped as every read is (`test/cache_138a_k2.test.ts`); the fixture has no cache.
  const OTHER = ['kind', 'cached', 'needs', 'subscribe', 'onMove', 'approvals', 'sourceCards', 'sourcesBlocked', 'answer', 'decision', 'decide', 'exportMission', 'pin', 'kbSave', 'workRead', 'workAct', 'nonce', 'guardRearm', 'marks', 'saveMarks', 'exportPage', 'print', 'reveal', 'open', 'openUrl', 'openAsk', 'attach', 'startWorkspace', 'stopElsewhere', 'notify', 'ratifyPreview', 'ratifyApply', 'connectPlan', 'connectRun', 'connectStatus'];
  for (const k of Object.keys(b)) assert.ok([...READS, ...OTHER].includes(k), `the bridge gained ${k}: say what it hands the window and test it here`);
  for (const k of READS) assert.ok(k in b, k);
  // The app's own bridge, member by member: what the window is given inside the app.
  const app = Object.keys(appBridge());
  assert.deepEqual(app.filter((k) => ![...READS, ...OTHER].includes(k)), [], 'the app\'s bridge gained a member: say what it hands the window and test it here');
  for (const k of READS) assert.ok(app.includes(k), k);
  const raw = Object.fromEntries(Object.keys(b).map((k) => [k, typeof (b as unknown as Record<string, unknown>)[k] === 'function' ? reply : (b as unknown as Record<string, unknown>)[k]])) as unknown as Bridge;
  const gate = inertBridge(raw);
  for (const r of READS) assertEscaped(leaves(await (gate[r] as (...a: unknown[]) => Promise<unknown>)('x', {})), `the ${r} read`);
  const ratifying = inertBridge({ ...raw, ratifyPreview: reply, ratifyApply: reply } as Bridge);
  assertEscaped(leaves(await ratifying.ratifyPreview!({ kind: 'setting', target: 'x', proposed: 'x' })), 'the ratify preview');
  const connecting = inertBridge({ ...raw, connectPlan: reply, connectRun: reply, connectStatus: reply } as Bridge);
  // Spec 151 S12f: closed words only, taken by `statusOf` (test/status_151_s12f.test.tsx), and escaped all the same.
  assertEscaped(leaves(await connecting.connectStatus!()), 'the status of the tools');
  assertEscaped(leaves(await connecting.connectPlan!('codex', 'connect')), 'the connect plan');
  assertEscaped(leaves(await connecting.connectRun!({ host: 'codex', action: 'connect', plan_blake3: H, phrase: 'connect codex', nonce: H })), 'the connect run');
  // Events and the connection reach the window through the same gate.
  const seen: unknown[] = [];
  inertBridge({ ...raw, subscribe: (l) => { l.event({ type: 'task.output', timestamp: '', payload: poison({ text: 'x' }) }); l.conn(poison({ connected: true, detail: 'x' })); return () => {}; } })
    .subscribe({ event: (e) => seen.push(e), conn: (c) => seen.push(c), resync: () => {} })();
  assert.equal(seen.length, 2);
  for (const s of seen) assertEscaped(leaves(s), 'an event or the connection');
});

/** Every string in a value, one per line: what a view could draw from it. */
function leaves(v: unknown): string {
  if (typeof v === 'string') return v;
  if (Array.isArray(v)) return v.map(leaves).join('\n');
  if (v && typeof v === 'object') return Object.values(v).map(leaves).join('\n');
  return '';
}

test('spec 138b AC-22 the card draws the fixture inert, marks the look-alike and cuts by character', () => {
  const long = `${HOSTILE}\n${'😀'.repeat(1500)}`;
  const card = cardList([{ approval_id: 'ap_1', task_id: 't_1', role: 'builder', tier: 'red', tool: HOSTILE, pattern: HOSTILE, summary: HOSTILE, payload: { url: LOOK_ALIKE_URL, body: HOSTILE, long }, payload_blake3: H, workspace: 'ws_test', timeout_secs: 60 }])[0]!;
  const props = { card, info: fixtureInfo(), light: false, deadline: 0, now: 0, still: true, can: 'answer' as const, outcome: null, elsewhere: null, open: {}, reason: '', armed: true, onShowAll: () => {}, onReason: () => {}, onAnswer: () => {} };
  const html = draw(createElement(CardBody, props));
  assertInert(html, 'card');
  assert.match(html, /data-code="U\+0456"/, 'the look-alike host is marked');
  // A cut field says how much is hidden and never splits a character in two.
  assert.match(html, /characters hidden/);
  assert.ok(!/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(html), 'no half of a character is drawn');
  assertInert(draw(createElement(CardBody, { ...props, open: { long: true, '\u0000summary': true } })), 'card, shown whole');
  // H2's new path: the bridge held an answer for its nonce. A refusal that carries the fixture draws the app's own words only.
  const held = refusedOf(new Error(`${HOSTILE}: the bridge refused it and asked the daemon nothing`));
  assert.equal(held.kind, 'held');
  const heldHtml = draw(createElement(CardBody, { ...props, outcome: held }));
  assertInert(heldHtml, 'card, an answer held by the bridge');
  assert.match(heldHtml, /data-kind="held"><span>Not sent: /);
  // Everything a card escapes is escaped in every other view too.
  for (const p of visible(HOSTILE)) if (p.t === 'esc') assert.ok(!escapeHidden(HOSTILE).includes(String.fromCodePoint(parseInt(p.s.slice(3, -1), 16))) || /[‌‍︎️]/.test(String.fromCodePoint(parseInt(p.s.slice(3, -1), 16))), p.s);
});

test('spec 138b AC-22 the source card (K1) draws the fixture inert: a hostile host is left out, an IDN look-alike is marked, huge counts are flagged', () => {
  const ev = (host: string, n: number) => ({ host, host_unicode: null, runs: n, pages: n, claims: n, quotes_found: n, contested: n, disproved: n });
  const one = (over: Record<string, unknown>) => ({ id: 'raised:rd_001', mission_id: 'm-1', host: 'pub.example', host_unicode: null, payload_blake3: H, evidence: ev('pub.example', 1), kinds: ['news'], summary: HOSTILE, title: HOSTILE, ...over });
  // A host that is not the daemon's ASCII form (markup, hidden characters, a raw look-alike), or evidence naming another host: no card.
  for (const host of [HOSTILE, 'gіthub.com', 'pub.example‮', 'PUB.example', 'pub.example/x', '']) {
    assert.deepEqual(sourceCardsOf({ cards: [one({ host, evidence: ev(host, 1) })] }), [], JSON.stringify(host));
  }
  assert.deepEqual(sourceCardsOf({ cards: [one({ evidence: ev('other.example', 1) })] }), []);
  // The Unicode form of an IDN (red-team read of #1047, P1 a) is shown only when it is outside ASCII, the evidence's own, and the
  // host once turned back into punycode. Otherwise only the ASCII host is shown: a hostile, spoofed or ASCII "Unicode form" never is.
  const idn = (uni: string, n = 1, evUni: string | null = uni) => {
    const host = new URL(`http://${uni}/`).hostname;
    return one({ host, host_unicode: uni, evidence: { ...ev(host, n), host_unicode: evUni } });
  };
  const evil = `gіthub．com${HIDDEN.map(([c]) => c).join('')}${MARKS.map(([s]) => s).join('')}<img src=x onerror="invoke('answer')"><script>x</script>`;
  const spoofs: [string, Record<string, unknown>][] = [
    ['the hostile fixture', one({ host: 'xn--gthub-n2e.com', host_unicode: evil, evidence: { ...ev('xn--gthub-n2e.com', 1), host_unicode: evil } })],
    ['the hostile fixture, longer than any host', one({ host: 'xn--gthub-n2e.com', host_unicode: `gіthub.com ${HOSTILE}`, evidence: { ...ev('xn--gthub-n2e.com', 1), host_unicode: `gіthub.com ${HOSTILE}` } })],
    ['an ASCII name for an xn-- host', one({ host: 'xn--gthub-n2e.com', host_unicode: 'github.com', evidence: { ...ev('xn--gthub-n2e.com', 1), host_unicode: 'github.com' } })],
    ['another host\'s Unicode form', one({ host: 'xn--gthub-n2e.com', host_unicode: 'münchen.example', evidence: { ...ev('xn--gthub-n2e.com', 1), host_unicode: 'münchen.example' } })],
    ['a form the evidence does not hold', idn('gіthub.com', 1, 'github.com')],
    ['userinfo before the host', one({ host: 'xn--mnchen-3ya.example', host_unicode: 'gіthub.com@münchen.example', evidence: { ...ev('xn--mnchen-3ya.example', 1), host_unicode: 'gіthub.com@münchen.example' } })],
  ];
  for (const [what, raw] of spoofs) {
    const c = sourceCardsOf({ cards: [raw] })[0]!;
    assert.ok(c, `${what}: the card is still listed, by its ASCII host`);
    assert.equal(c.host_unicode, null, what);
    const html = draw(createElement(SourceCardBody, { card: c, can: 'answer', outcome: null, sent: null, kind: null, armed: true, onKind: () => {}, onAnswer: () => {} }));
    assertInert(html, `source card, ${what}`, false);
    assert.ok(!html.includes('Its Unicode form') && !html.includes('github.com') && !html.includes('gіthub'), `${what}: only the ASCII host is drawn`);
  }
  // A round-tripping look-alike is shown, every code point outside ASCII marked: a Cyrillic і, a fullwidth dot, a combining dot (P1 b).
  const card = sourceCardsOf({ cards: [idn('gіthub．com', Number.MAX_SAFE_INTEGER + 2)] })[0]!;
  assert.ok(card?.host_unicode, 'the look-alike is shown, marked');
  const props = { card, can: 'answer' as const, outcome: null, sent: null, kind: null, armed: true, onKind: () => {}, onAnswer: () => {} };
  const html = draw(createElement(SourceCardBody, props));
  assertInert(html, 'source card', false);
  assert.match(html, /data-code="U\+0456"/, 'the look-alike letter is marked');
  assert.match(html, /data-code="U\+FF0E"/, 'the look-alike dot is marked');
  assert.match(html, /xn--gthub-n2e\.com/);
  assert.match(html, /9,007,199,254,740,992.*may not show to the last digit/s, 'a huge count is drawn with its mark');
  const dotted = sourceCardsOf({ cards: [idn('i̇.example')] })[0]!;
  assert.equal(dotted.host_unicode, 'i̇.example');
  const dottedHtml = draw(createElement(SourceCardBody, { ...props, card: dotted }));
  assert.match(dottedHtml, /data-code="U\+0307"/, 'a combining mark in a host is marked');
  assert.deepEqual(visible('i̇', { host: true }).map((x) => x.t), ['text', 'letter']);
  // The daemon's summary and title are never drawn: no page text, no model text.
  assert.ok(!html.includes('Reorder') && !html.includes('script'), 'no summary or title text on the card');
  // A refusal carrying the fixture draws the app's own words, and one that only contains the daemon's words is not taken for them.
  const posing = sourceRefusedOf(new Error(`${HOSTILE} this card was already answered \`reject\`; only that answer can finish it`));
  assert.equal(posing.kind, 'refused');
  for (const outcome of [posing, sourceRefusedOf(new Error(`${HOSTILE}: the bridge refused it and asked the daemon nothing`))]) {
    const refused = draw(createElement(SourceCardBody, { ...props, outcome, sent: { choice: 'reject', kind: null } }));
    assertInert(refused, 'source card, refused', false);
    assert.ok(!refused.includes('Your answer, as this app sent it'), 'no confirmation of an answer the daemon did not take');
  }
});

test('spec 138b AC-22 the fetch card (K2) draws the fixture inert: hostile addresses are refused whole, look-alikes are marked, queries stay text', () => {
  const url = (index: number, over: Record<string, unknown> = {}) => ({ index, type: 'url', url: 'https://pub.example/a', host: 'pub.example', host_unicode: 'pub.example', registrable: 'pub.example', marks: [], ...over });
  const one = (items: unknown[]) => ({ id: 'raised:rd_002', mission_id: 'm-1', topic_id: HOSTILE, payload_blake3: H, raised_at: 1, title: HOSTILE, summary: HOSTILE, items });
  const drawn = (items: unknown[]) => fetchRequestsOf({ cards: [], fetch_requests: [one(items)] });
  // Not drawable, so not drawn and not answerable: the fixture as an address, a raw look-alike host, userinfo that poses as a host,
  // a bidirectional mark, a control character, http, a port, eleven items, a host the address does not name.
  const hostile: [string, unknown[]][] = [
    ['the fixture as the address', [url(0, { url: HOSTILE })]],
    ['the look-alike URL raw', [url(0, { url: LOOK_ALIKE_URL, host: 'gіthub.com', registrable: 'gіthub.com' })]],
    ['userinfo posing as the host', [url(0, { url: 'https://pub.example@evil.example/a', host: 'evil.example', registrable: 'evil.example' })]],
    ['userinfo with a password', [url(0, { url: 'https://pub.example:x@pub.example/a' })]],
    ['a bidirectional mark', [url(0, { url: 'https://pub.example/‮gnp.exe' })]],
    ['a control character', [url(0, { url: 'https://pub.example/a\u0007' })]],
    ['markup in the address', [url(0, { url: 'https://pub.example/<script>x</script>' })]],
    ['http', [url(0, { url: 'http://pub.example/a' })]],
    ['javascript', [url(0, { url: 'javascript:invoke("answer")' })]],
    ['a port', [url(0, { url: 'https://pub.example:444/a' })]],
    ['eleven items', Array.from({ length: 11 }, (_, i) => url(i))],
    ['a host the address does not name', [url(0, { host: 'trusted.gov', registrable: 'trusted.gov' })]],
    ['the fixture as the host', [url(0, { host: HOSTILE })]],
    ['the fixture as the registrable domain', [url(0, { registrable: HOSTILE })]],
    ['the fixture as a mark', [url(0, { marks: [HOSTILE] })]],
    ['a query longer than any drawn whole', [{ index: 0, type: 'query', query: 'x'.repeat(1001), provider: 'brave' }]],
  ];
  for (const [what, items] of hostile) assert.deepEqual(drawn(items), [], what);
  // Drawable: a round-tripping look-alike (its Unicode form marked, code point by code point), a fake "Unicode form" for a plain host
  // (not drawn), and a query and a provider that carry the whole fixture (drawn whole, as text, every hidden character a mark).
  const lookAlike = new URL('http://gіthub．com/').hostname;
  const card = drawn([
    url(0, { url: `https://${lookAlike}/delphi`, host: lookAlike, host_unicode: 'gіthub．com', registrable: lookAlike }),
    url(1, { host_unicode: `github.com ${HOSTILE}` }),
    { index: 2, type: 'query', query: `"${HOSTILE}" site:pub.example`, provider: 'brave' },
  ])[0]!;
  assert.ok(card, 'the card is drawn');
  const props = { card, can: 'answer' as const, outcome: null, sent: null, ticked: [] as number[], armed: true, onTick: () => {}, onAnswer: () => {} };
  const html = draw(createElement(FetchRequestBody, props));
  assertInert(html, 'fetch card', false);
  assert.match(html, /data-code="U\+0456"/, 'the look-alike letter is marked');
  assert.match(html, /data-code="U\+FF0E"/, 'the look-alike dot is marked');
  assert.ok(!html.includes('github.com '), 'a spoofed Unicode form is not drawn');
  assert.ok(!html.includes('Reorder a') || html.includes('esc-mark'), 'hidden characters in the query are marks');
  assert.equal(html.split('Reorder').length, 2, 'the title, the summary and the topic are not drawn; the query is, whole');
  assert.ok(html.includes('brave'), 'the provider is drawn as data');
  // A provider that is not a name of the daemon's form (markup, a hidden character) makes the card undrawable.
  assert.deepEqual(drawn([{ index: 0, type: 'query', query: 'x', provider: 'brave\u202e<img src=x onerror="invoke(1)">' }]), []);
  // K3: a web address to a host the operator rejected since the card was raised is drawn with the "rejected source" mark, and a
  // list that could not be read is said in the footer.
  const rejected = draw(createElement(FetchRequestBody, { ...props, blocked: { kind: 'read' as const, hosts: new Set(['pub.example']), subdomains: true, dropped: 0 } }));
  assert.match(rejected, /data-rejected="pub\.example"/);
  assert.ok(!draw(createElement(FetchRequestBody, props)).includes('data-rejected'), 'nothing is marked without the list');
  assert.match(draw(createElement(FetchRequestBody, { ...props, blocked: { kind: 'failed' as const } })), /could not be read, so no link here is marked/);
  // A refusal carrying the fixture draws the app's words, and one that only contains the daemon's words is not taken for them.
  for (const e of [`${HOSTILE} a research run is going; answer this card again when it ends`, `${HOSTILE}: the bridge refused it and asked the daemon nothing`, `the daemon refused (-32000): ${HOSTILE}`]) {
    const outcome = fetchRefusedOf(new Error(e));
    assert.notEqual(outcome.kind, 'busy');
    const refused = draw(createElement(FetchRequestBody, { ...props, ticked: [0], outcome, sent: { choice: 'approve', selected: [0] } }));
    assertInert(refused, 'fetch card, refused', false);
    assert.ok(!refused.includes('Your answer, as this app sent it'), 'no confirmation of an answer the daemon did not take');
  }
});

test('spec 138b K1b a source card\'s claims are drawn inert, in their own view; only an http(s) address is a link, through open_url', () => {
  const host = 'xn--gthub-n2e.com';
  const claim = (i: number, over: Record<string, unknown> = {}) => ({ id: `cl_${i}`, text: `claim ${i}`, status: 'noted', source_url: null, source_url_text: null, ...over });
  const reply = {
    host, trust: 'untrusted', total: Number.MAX_SAFE_INTEGER * 1000, next_cursor: 'c50',
    claims: [
      claim(1, { text: HOSTILE, status: '<b>validated</b>', source_url: LOOK_ALIKE_URL }),
      claim(2, { text: `‮evil ${'x'.repeat(700)}`, status: 'contested', source_url_text: 'javascript:window.__TAURI_INTERNALS__.invoke("answer",{arg:{decision:"allow"}})' }),
      // A daemon that broke its own rule: an address that is not http(s), or one open_url would refuse, is text, never a link.
      claim(3, { source_url: 'javascript:alert(1)' }),
      claim(4, { source_url: 'https://example.com/a"onclick="invoke(\'answer\')' }),
      claim(5, { source_url: 'HTTPS://pub.example/upper' }),
      claim(6, { id: `cl_6${HOSTILE}`, source_url: 'https://pub.example/ok', status: 'validated' }),
      claim(7, { source_url: 'https://pub.example/‮gpj.exe' }),
      ...Array.from({ length: 60 }, (_, i) => claim(100 + i)),
    ],
  };
  // Through the gate every read passes, and straight from the daemon: `claimsOf` escapes again, so the view is inert either way.
  for (const [how, given] of [['through inertBridge', escapeDeep(reply)], ['raw', reply]] as const) {
    const page = claimsOf(given, host)!;
    assert.ok(page, how);
    assert.equal(page.claims.length, CLAIMS_PAGE_MAX, `${how}: a page holds at most 50`);
    assert.equal(page.total, null, `${how}: a total this window cannot hold is not drawn as a number`);
    assert.equal(page.next, 'c50');
    assert.deepEqual(page.claims.slice(0, 7).map((c) => c.url), [LOOK_ALIKE_URL, null, null, null, null, 'https://pub.example/ok', null], how);
    assert.equal(page.claims[1]!.urlText?.startsWith('javascript:'), true);
    assert.equal(page.claims[2]!.urlText, 'javascript:alert(1)', 'a non-web source_url is kept as text');
    assert.equal(page.claims[1]!.cut, true);
    assert.ok(page.claims.every((c) => Array.from(c.text).length <= CLAIM_TEXT_MAX));
    assert.deepEqual(page.claims.slice(0, 2).map((c) => c.status), [null, 'contested'], 'a status off the closed list is not drawn');
    const opened: string[] = [];
    const html = draw(createElement(SourceClaimsBody, { host, view: page, notice: null, loading: false, onOpen: (u: string) => opened.push(u), onMore: () => {} }));
    assertInert(html, `the claims view, ${how}`, false);
    assert.ok(html.includes('\\u{202E}') && html.includes('&lt;script&gt;'), `${how}: the text is drawn escaped, as text`);
    assert.equal([...html.matchAll(/class="md-link"/g)].length, 2, `${how}: two web addresses, two links; every other address is text`);
    assert.match(html, /gі\[U\+0456\]thub\.com/, 'the look-alike host beside the link is marked');
    assert.ok(html.includes('javascript:window'), 'a javascript: address is text, never a link');
    assert.ok(html.includes('a status this app does not know') && !html.includes('&lt;b&gt;validated'), 'the status is the app\'s own word');
    assert.ok(html.includes('a number of claims this window cannot show') && html.includes('Load more'));
    assert.ok(html.includes('cut at 600 characters'));
    assert.ok(html.startsWith('<section') && html.includes('Untrusted'), 'labelled untrusted');
    assert.deepEqual(opened, [], 'drawing opens nothing');
  }
  for (const u of ['https://a.example/x', 'http://1.2.3.4/', 'https://medium.com/@someone', 'https://a.example:8443/']) assert.ok(webLink(u), u);
  // Red-team read of #1069 (P1): userinfo, a bad port or no host is never a link; such an address is drawn as text.
  for (const u of ['https://trusted.gov@evil.example/x', 'https://user:pw@a.example/', 'https://@a.example/', 'https://a.example:99999/', 'https://a.example:/', 'https://:80/', 'https://.example/', 'https://[::1]/']) assert.ok(!webLink(u), u);
  const spoof = claimsOf({ host, trust: 'untrusted', total: 2, next_cursor: null, claims: [
    { id: 'u1', text: 't', status: 'noted', source_url: 'https://trusted.gov@evil.example/x', source_url_text: null },
    { id: 'u2', text: 't', status: 'noted', source_url: 'https://pub.example/a', source_url_text: 'https://other.example/also' },
  ] }, host)!;
  assert.deepEqual(spoof.claims.map((c) => [c.url, c.urlText]), [[null, 'https://trusted.gov@evil.example/x'], ['https://pub.example/a', null]], 'one source row: a link, or else text');
  const spoofHtml = draw(createElement(SourceClaimsBody, { host, view: spoof, notice: null, loading: false, onOpen: () => {}, onMore: () => {} }));
  assert.equal([...spoofHtml.matchAll(/class="md-link"/g)].length, 1, 'a userinfo address is not a link');
  assert.ok(!spoofHtml.includes('its address') && !spoofHtml.includes('other.example'));
  for (const u of ['javascript:alert(1)', 'HTTPS://a.example', 'https://', 'https:// a', 'https://a.example/\u202E', 'https://a.example/<x>', 'file:///etc/passwd', 'data:text/html,x', `https://a.example/${'x'.repeat(2048)}`]) assert.ok(!webLink(u), u);
  // A reply for another host, or one not marked untrusted, is not drawn at all.
  assert.equal(claimsOf({ ...reply, host: 'other.example' }, host), null);
  assert.equal(claimsOf({ ...reply, trust: 'trusted' }, host), null);
  assert.equal(claimsOf({ ...reply, claims: 'x' }, host), null);
  assert.equal(claimsOf({ ...reply, next_cursor: 'javascript:x' }, host)!.next, null, 'a cursor not of the daemon\'s shape is not sent back');
  // The answered card is a plain notice in the app's words; a refusal that only contains the daemon's words is not taken for it.
  for (const said of ['the daemon refused (-32004): this card was answered or is not open; its claims are not shown here', 'this card was answered; its claims are not shown here']) {
    assert.equal(claimsRefusedOf(new Error(said)).kind, 'answered', said);
  }
  const posing = claimsRefusedOf(new Error(`${HOSTILE} this card was answered or is not open; its claims are not shown here`));
  assert.equal(posing.kind, 'refused');
  for (const notice of [claimsRefusedOf(new Error('the daemon refused (-32004): this card was answered or is not open; its claims are not shown here')), posing]) {
    const html = draw(createElement(SourceClaimsBody, { host, view: null, notice, loading: false, onMore: () => {} }));
    assertInert(html, 'the claims view, refused', false);
  }
  // On the card: a "Show claims" button, and no claim text, on the card or in its confirmation.
  const card = sourceCardsOf({ cards: [{ id: 'raised:rd_1', mission_id: 'm-1', host, host_unicode: null, payload_blake3: H, evidence: { host, runs: 1, pages: 1, claims: 2, quotes_found: 1, contested: 0, disproved: 0 }, kinds: ['news'] }] })[0]!;
  const props = { card, can: 'answer' as const, outcome: null, sent: null, kind: null, armed: true, onKind: () => {}, onAnswer: () => {}, onShowClaims: () => {} };
  const onCard = draw(createElement(SourceCardBody, props));
  assert.ok(onCard.includes('Show claims') && !onCard.includes('claim 1'));
  const done = draw(createElement(SourceCardBody, { ...props, outcome: { kind: 'committed', words: 'Rejected.' }, sent: { choice: 'reject', kind: null } }));
  assert.ok(!done.includes('Show claims'), 'an answered card offers no claims');
});

/** The fixture bridge with the hostile fixture in every text field of every reply, behind `inertBridge`, as the window opens it. */
async function hostileBridge(): Promise<Bridge> {
  const b = await fixtureBridge();
  return inertBridge({ ...b, ency: (r, a) => b.ency(r, a).then(poison), kb: (t) => b.kb(t).then((r) => ({ ...r, body: poison(r.body) })) });
}

test('spec 138b AC-22 the shared hostile fixture is inert in every view', async () => {
  const state = shown(sim.state);
  const events = shown(sim.events);
  const info = fixtureInfo();
  // The cards' ids come from `approval.list`, which the card view draws itself: Work shows them escaped.
  const task = Object.values(state.tasks).find((t) => !t.ended_ms && !['done', 'failed', 'cancelled'].includes(t.status)) ?? Object.values(state.tasks)[0]!;
  const cards = cardsOf([{ approval_id: `ap_1${HOSTILE}`, task_id: task.id }]);
  assertInert(draw(createElement(Work, { bridge: null, state, cards, conn, now: 0, events, openCard: () => {} })), 'Work');
  assertInert(draw(createElement(Work, { bridge: null, state, cards, conn, now: 0, events })), 'Work, without the card view');
  // Spec 138b P7: a reply as it is written, the fixture in it, under its row; and the Org view drawn from a hostile `org.view`.
  assertInert(draw(createElement(Work, { bridge: null, state, cards, conn, now: 0, events, live: new Map([[task.id, { text: HOSTILE, dropped: 7, ended: false }]]) })), 'Work, with a reply as it is written');
  assertInert(draw(createElement(LiveReply, { live: { text: HOSTILE, dropped: 0 }, finished: true })), 'a finished reply in place of the live text');
  const org = orgOf(poison({ bundles: [{ id: 'acme/plat', title: 'x', version: '1', tier: 't', review_by: 'r', source: { kind: 'git', path: 'p' }, update_available: 'u', update_note: 'n', vectors: 'v' }], goals: [{ bundle: 'b', id: 'g', title: 't', horizon: 'h', measure: 'm', status: 's' }], perspectives: [{ bundle: 'b', id: 'p', title: 't', statement: 's' }], open: [`o\n${HOSTILE}`] }));
  assertInert(draw(createElement(OrgBody, { v: org! })), 'the Org view');
  // Spec 138b §18.2 P8: the role tiers and the pace from a hostile `app.settings_get`, and its notice.
  const tiers = settingsOf(shown({ roles: [{ role: 'architect', shipped: 'frontier', override: 'fast', effective: 'fast' }], pace: 'balanced', tokens: { used: 1, calls: 1, council_cap: null }, proposals: { waiting: 1 } }));
  assertInert(draw(createElement(RoleSettings, { read: tiers, said: '', unavailable: false })), 'the role tiers in Settings', false);
  assertInert(draw(createElement(RoleSettings, { read: null, said: `x\n${HOSTILE}`, unavailable: true })), 'the role tiers\' notice', false);
  // Spec 138b §18.2 P9: the running research and "Research this", with a hostile status line (a run's own fields are checked by `runsOf`).
  const rs = { cannot: '', runs: [{ runId: 'r-c1a2b-0', ageS: 75, state: 'running' as const, label: 'Research in a project' }], said: `x\n${HOSTILE}`, busy: '', ask: () => {}, cancel: () => {} };
  assertInert(draw(createElement(RunningResearch, { r: rs, conn: null })), 'the running research', false);
  assertInert(draw(createElement(ResearchThis, { r: { ...rs, cannot: `x\n${HOSTILE}` }, conn: null, typed: 'q' })), 'the research notice', false);
  // Spec 151 §9.2 item 2: the waiting cards' summaries moved from Chat's rail to the Decisions list, which must show every mark escaped;
  // Chat still must draw none raw.
  assertInert(draw(createElement(Activity, { bridge: null, info, state, events, light: false, openCard: () => {} })), 'Activity', false);
  assertInert(draw(createElement(Decisions, { state, info, light: false, cards, sources: [], fetches: [], owed: [], opened: { card: null, fetchCard: null, decision: null }, detail: null })), 'Decisions');
  // Spec 151 §2.2 item 3: the front page lists every Council; each detail is drawn too.
  assertInert(draw(createElement(Council, { info, state, events, light: false, pick: 0 })), 'the Councils front page', false);
  for (const pick of state.councils.keys()) assertInert(draw(createElement(Council, { info, state, events, light: false, pick, view: 'detail' })), `Council ${pick}`);
  // Spec 138b P2: the start form and the follow buttons, with a connection whose words are the fixture's; no label is a ruling's.
  const hostileConn = { ...conn, grants: ['read', 'control'], methods: ['council.start', 'council.follow'] } as unknown as typeof conn;
  assertInert(draw(createElement(CouncilStart, { conn: hostileConn, send: async () => ({}) })), 'the Council start form', false);
  // Spec 138b §19.6 (V3): the start sheet with the workspace's roles as seats, and the front page's rows from a hostile list.
  assertInert(draw(createElement(CouncilStart, { conn: hostileConn, send: async () => ({}), info })), 'the start sheet with seats', false);
  const hostileRows = councilsOf(escapeDeep({ councils: [
    { mission_id: 'm-1', current: false, task_id: 't_1', proposition: `q\n${HOSTILE}`, state: 'awaiting', phase: 'escalated', seats: ['architect'], started_ms: 1, ruling: `r\n${HOSTILE}`, minority: 1, options: 2, chosen: null },
    { mission_id: 'm-2', current: false, task_id: 't_2', proposition: HOSTILE, state: 'ruled', phase: 'verdict', seats: [], started_ms: 2, ruling: HOSTILE, minority: 0, options: 0, chosen: { by: 'app', option: HOSTILE, at_ms: 3 } },
    { mission_id: 'm-3', current: false, task_id: 't_3', proposition: HOSTILE, state: 'running', phase: 'round 2', seats: ['red-team'], started_ms: 3, ruling: null, minority: 0, options: 0, chosen: null },
  ] }))!;
  assert.equal(hostileRows.length, 3);
  for (const row of hostileRows) assertInert(draw(createElement(CouncilRowCard, { row, info })), `the front page's ${row.state} row`, false);
  assertInert(draw(createElement(CouncilFollow, { council: 't_0001', verdict: H, options: 3, conn: hostileConn, send: async () => ({}) })), 'the follow buttons', false);
  // An escalated Council, every word the fixture's, mounted whole with the follow buttons (red-team read of #1068): its options' labels
  // are drawn as text above buttons that carry numbers only.
  const escalated = { ...state, councils: state.councils.map((c, i) => (i === 0 ? { ...c, task_id: 't_0001', phase: 'escalated', escalation: `split\n${HOSTILE}`, options: [[`PROCEED\n${HOSTILE}`, ['architect']], [`HOLD ${HOSTILE}`, ['red-team']]] as [string, string[]][], verdict_blake3: H,
    // Spec 138b §19.6 item 4 (V3): the ruling's decision and its next steps, every word the fixture's.
    decision: `decide\n${HOSTILE}`, next: [[`PROCEED\n${HOSTILE}`, 'builder', `build\n${HOSTILE}`], [`HOLD ${HOSTILE}`, 'architect', HOSTILE]] as [string, string, string][] } : c)) };
  if (escalated.councils.length > 0) {
    const html = draw(createElement(Council, { info, state: escapeDeep(escalated), events, light: false, pick: 0, view: 'detail', conn: hostileConn, send: async () => ({}) }));
    assertInert(html, 'an escalated Council with its follow buttons');
    assert.deepEqual([...html.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]).filter((b) => b.startsWith('Choose')), ['Choose option 1', 'Choose option 2']);
    assert.ok(html.includes('If you choose option 1') && html.includes('If you choose option 2'), 'each option says what follows it');
    // Chosen elsewhere first: the line says where and when, and no button is drawn.
    const chosen = escapeDeep({ ...escalated, councils: escalated.councils.map((c, i) => (i === 0 ? { ...c, chosen: { by: 'host' as const, option: `HOLD ${HOSTILE}`, at_ms: 1 } } : c)) });
    const ch = draw(createElement(Council, { info, state: chosen, events, light: false, pick: 0, view: 'detail', conn: hostileConn, send: async () => ({}) }));
    assertInert(ch, 'a Council chosen in a host session');
    assert.ok(ch.includes('Chosen in a host session') && !ch.includes('Choose option'), 'no choose buttons once chosen');
    // Spec 151 S2-fix: the same Council as a Decisions row, every word the fixture's (red-team P2f).
    assertInert(draw(createElement(Decisions, { state: escapeDeep(escalated), info, light: false, cards: [], sources: [], fetches: [], owed: [], opened: { card: null, fetchCard: null, decision: null }, detail: null })), 'an escalated Council in Decisions');
    const esc = escapeDeep(escalated);
    const row = inboxRows({ state: esc, cards: [], sources: [], fetches: [], owed: [] }).find((r) => r.kind === 'council')!;
    assertInert(draw(createElement(HereDetail, { row, state: esc, info, light: false, cards: [], sources: [], fetches: [], owed: [], opened: { card: null, fetchCard: null, decision: null }, detail: null, conn: hostileConn, send: async () => ({}), onOpenCouncil: () => {} })), 'an escalated Council in the Decisions detail', false);
  }
  // The decision card mounted whole: without `private` (the fixture in the connection's words), and with a hostile refusal read back.
  const hostileDecision = { kind: 'app', decision: async () => { throw new Error(`no\n${HOSTILE}`); } } as unknown as Bridge;
  assertInert(draw(createElement(DecisionCard, { bridge: hostileDecision, conn: { ...conn, detail: `x\n${HOSTILE}` }, id: 'raised:rd_001', mission: 'm-tides', onClose: () => {} })), 'the decision card without private', false);
  assertInert(draw(createElement(DecisionCard, { bridge: hostileDecision, conn: { ...conn, grants: ['read', 'answer', 'private'], methods: ['decision.get'], paired: `app-0a1b2c${HOSTILE}` }, id: 'raised:rd_001', mission: 'm-tides', onClose: () => {} })), 'the decision card reading', false);
  // Spec 138b P4a: the export buttons without `private` and with it, a reply drawn whole for its pin, its pin closed, and a document's pin;
  // every label is the app's own, and the hostile fixture in a reply, a key name or a path is drawn inert.
  const pinConn = { ...conn, paired: `app-0a1b2c${HOSTILE}`, grants: ['read', 'control', 'private'], methods: ['export', 'notes.pin'] };
  const pinBridge = { kind: 'app' } as unknown as Bridge;
  assertInert(draw(createElement(ExportButtons, { bridge: pinBridge, conn: { ...conn, paired: `app-0a1b2c${HOSTILE}`, methods: ['export'] }, mission: 'm-tides' })), 'the export buttons without private', false);
  const exportHtml = draw(createElement(ExportButtons, { bridge: pinBridge, conn: pinConn, mission: 'm-tides' }));
  assertInert(exportHtml, 'the export buttons', false);
  assert.deepEqual([...exportHtml.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]), ['Export session', 'Export mission']);
  assertInert(draw(createElement(ReplyText, { output: `${HOSTILE}\n${'😀'.repeat(3000)}`, hash: H })), 'a reply drawn whole for its pin');
  assert.ok(draw(createElement(ReplyText, { output: `start ${'x'.repeat(5990)} end`, hash: H })).includes(' end'), 'nothing of a reply is cut');
  const closed = draw(createElement(ReplyPin, { bridge: pinBridge, conn: pinConn, mission: 'm-tides', task: 't_0001', output: HOSTILE, hash: H }));
  assertInert(closed, 'a reply pin, closed', false);
  assert.deepEqual([...closed.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]), ['Show the reply']);
  const docPin = draw(createElement(DocPin, { bridge: pinBridge, conn: pinConn, mission: 'm-tides', path: `kb/${HOSTILE}`, hash: H }));
  assertInert(docPin, 'a document pin', false);
  assert.deepEqual([...docPin.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]), ['Pin to the notebook']);
  // The card's frame as it stands after a read that failed with a hostile daemon's words, and with hostile words in place of the body.
  const frame = { cannot: '', outcome: null, note: '', armed: false, onNote: () => {}, onChoose: () => {}, onClose: () => {} };
  assertInert(draw(createElement(DecisionFrame, { ...frame, words: '', readError: `the daemon refused (-32602): ${HOSTILE}`, d: null })), 'the decision card after a hostile refusal');
  assertInert(draw(createElement(DecisionFrame, { ...frame, words: `x ${HOSTILE}`, readError: '', d: null })), 'the decision card in place of its body');
  // The views that read through the bridge once shown, drawn from what a hostile daemon's replies become in the window
  // (`renderToStaticMarkup` runs no effects, so each view's body is drawn from the bridge's own reply).
  const bridge = await hostileBridge();
  const nothing = () => {};
  const episodes = (await listAll((t) => bridge.kb(t), { collection: 'episodes' })).rows;
  for (const role of ['scout', 'architect']) {
    const m = (await bridge.ency('memory.role', { role })) as RoleMemory;
    assertInert(draw(createElement(RoleBody, { bridge, info, light: false, role, episodes: episodesOf(episodes, role), back: nothing, open: nothing, m })), `Memory, ${role}`);
  }
  for (const path of ['agents/builder/AGENT.md', 'context/domains/retry-queues.md', 'missions/2026-10-25-rail/report.md']) {
    const doc = (await bridge.kb(docTarget(path))).body as Doc;
    assertInert(draw(createElement(DocBody, { bridge, info, light: false, doc, back: null, said: '', setSaid: nothing, follow: nothing })), `DocView, ${path}`);
  }
  // A role or a skill is named by its folder: a manifest under a hostile folder name, read through the same gate.
  const plain = await fixtureBridge();
  const folder = HOSTILE.replace(/\//g, '_');
  const listed = async (where: { collection?: string; kind?: string }, extra: string) => [...(await listAll((t) => plain.kb(t), where)).rows, ...escapeDeep([{ ...(await listAll((t) => plain.kb(t), where)).rows[0]!, rel_path: extra, source_type: HOSTILE }])];
  const agents = teamRows(await listed({ collection: 'agents' }, `agents/${folder}/AGENT.md`), await bridge.session());
  const skills = skillRows(await listed({ kind: 'skill' }, `skills/${folder}/SKILL.md`));
  assert.ok(agents.length > 0 && skills.length > 0, 'the fixture lists agents and skills');
  assertInert(draw(createElement(TeamBody, { info, light: false, agents, skills, problem: '', filter: '', setFilter: nothing, open: nothing })), 'Team');
  // Spec 001 A6-S3: a message relayed from another session, the fixture in its text, its session and its record, through the gate.
  for (const source of ['agent', 'operator'] as const) {
    const relayed = draw(createElement(Activity, { bridge: null, info, state, events: escapeDeep([hostileRelay('cross_session', source)]) as Envelope[], light: false }));
    assertInert(relayed, `a relayed message (${source})`);
    assert.match(relayed, /relays from/);
  }
  // A long reply is folded by character, with the count of characters.
  const reply: Envelope = { type: 'task.output', timestamp: '2026-12-05T00:00:00Z', task_id: task.id, agent: 'builder', payload: { text: escapeHidden(`${'😀'.repeat(700)}${HOSTILE}`) } };
  const folded = draw(createElement(Activity, { bridge: null, info: fixtureInfo(), state, events: [reply], light: false }));
  assertInert(folded, 'a folded reply', false);
  assert.ok(!/[\uD800-\uDBFF](?![\uDC00-\uDFFF])/.test(folded), 'the fold does not split a character');
  assert.match(folded, new RegExp(`Show more \\(${Array.from(reply.payload.text as string).length.toLocaleString('en')} characters\\)`));
});

test('spec 138b AC-22 the Encyclopedia, DocView, Memory and Mermaid draw the fixture inert, and a look-alike address is marked', async () => {
  const b = await fixtureBridge();
  const bridge: Bridge = { ...b, openUrl: async () => {} };
  const text = `# ${HOSTILE}\n\n${HOSTILE}\n\n\`\`\`mermaid\ngraph TD\n  A["${HOSTILE.replace(/\n/g, ' ')}"] --> B\n  click A href "javascript:alert(1)"\n\`\`\`\n`;
  for (const [view, ctx] of [['Encyclopedia', { bridge, cite: () => {}, openPage: () => {}, anchors: true }], ['DocView', { bridge, docPath: 'docs/notes.md', openDoc: () => {} }], ['Memory', undefined]] as const) {
    const html = draw(createElement(Rich, { text, ctx }));
    assertInert(html, view);
    // The look-alike host is written with its code point, in the open and on the link.
    assert.ok(html.includes('(address: https://gі[U+0456]thub.com/delphi)'), `${view}: ${html.slice(html.indexOf('the repo') - 40, html.indexOf('the repo') + 200)}`);
  }
  assert.equal(addressShown('https://github.com/x'), 'https://github.com/x', 'an ASCII address is shown as it is');
  assertInert(draw(createElement(SourceText, { text: shown({ text: 'source' }).text, quote: 'source' })), 'a source');
  assertInert(draw(createElement(Orphans, { orphans: [shown({ claim: 'c-0123456789ab', quote: 'q', version: '1', date: '', why: 'x', text: 'q' })].map((o) => ({ ...o, quote: o.text })) })), 'orphaned anchors');
});

test('spec 138b AC-22 the owed list, History and the Notebook (P1) draw the fixture inert', () => {
  // The owed list: a label, an id and a count, each a string a hostile daemon could have filled.
  const rows = owedRows(shown({ items: [
    { kind: 'decision', id: `raised:rd_1${HOSTILE}`, label: `decision: spec${HOSTILE}`, at: null, age_secs: 30, count: 1 },
    { kind: 'rule', id: `m-1/lp_1${HOSTILE}`, label: HOSTILE, at: null, age_secs: 7200, count: 2 },
    { kind: 'proposal', id: HOSTILE, label: HOSTILE, at: null, age_secs: null, count: 1 },
  ] }));
  assert.equal(rows.length, 3);
  const owed = draw(createElement(OwedList, { rows }));
  assertInert(owed, 'the owed list');
  assert.ok(owed.includes('(unusual id: copy from `delphi chat`)') && !owed.includes('delphi retro show'), 'a hostile id is never put in a command');
  // Spec 138b §19.7 (V5): the History timeline. Milestones as `workRead` hands them over (raw), session moments as the private read does
  // (escaped by the bridge); the timeline draws each with its own marks.
  const page = timelineOf({ more: false, next_before: null,
    chapters: [{ id: 'm1', kind: 'mission', started: '2026-12-01T00:00:00Z', current: true, open: true }, { id: `m2${HOSTILE}`, kind: 'mission' }],
    milestones: [{ kind: `merge${HOSTILE}`, at: '2026-12-02T10:00:00Z', chapter: 'm1', title: `Merged ${HOSTILE}`, seq: 4, task_id: `t_1${HOSTILE}` }, { kind: 'merge', at: '2026-12-02T10:00:00Z', chapter: `m2${HOSTILE}`, title: 'x', seq: 1 }] })!;
  assert.deepEqual(page.milestones.map((m) => m.chapter), ['m1'], 'a chapter id not of the daemon\'s form is left out');
  const poisoned = poisonAll({ state: 'records', total: 1, verified: 1, chain_broken: 0, unverifiable: 0,
    records: [{ id: 'r1', at: 'x', mission: 'x', trigger: 'merge', kind: 'exchange', status: 'verified', prompt: { text: 'x', cut: true }, reply: { label: 'reply', asked: 'a', did: 'd', open: 'o' }, outcome: { value: 'done', provenance: 'observed' } }] });
  Object.assign(poisoned.records[0]!, { at: '2026-12-02T09:00:00Z', mission: 'm1' });
  const hist = sessionsOf(poisoned);
  assert.equal(hist.sessions.length, 1);
  const timeline = draw(createElement(TimelineBody, { groups: chaptersOf(page, hist.sessions, 'week', Date.parse('2026-12-05T00:00:00Z'), page.chapters[0]!), handoffs: [{ id: `ho_host_abcdef01${HOSTILE}`, host: `codex${HOSTILE}`, at: `x${HOSTILE}`, size: 1 }], now: Date.parse('2026-12-05T00:00:00Z'), onMission: () => {}, onHandoff: () => {} }));
  assertInert(timeline, 'History');
  assert.deepEqual([...timeline.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]), ['Mission details', 'Open to resume'], 'every button is in the app\'s words');
  const entries: NoteEntry[] = [poisonAll({ at: 'x', attribution: 'x', text: 'x', cut: false, taint: 'x', selected_by: 'x' }), poisonAll({ at: 'x', attribution: 'x', text: 'x', cut: true, taint: null, selected_by: null })];
  assertInert(draw(createElement(NotesBody, { entries })), 'the Notebook');
});

/** Every string of a value with the fixture added, through `inertBridge`'s gate: for views whose fields are not in `TEXT`. */
function poisonAll<T>(v: T): T {
  const go = (x: unknown): unknown => (typeof x === 'string' ? `${x}\n${HOSTILE}` : Array.isArray(x) ? x.map(go) : x && typeof x === 'object' ? Object.fromEntries(Object.entries(x).map(([k, y]) => [k, go(y)])) : x);
  return escapeDeep(go(v)) as T;
}

test('spec 138b AC-22 Settings, the start screen, the workspace list and the update banner draw the fixture inert', () => {
  const info = shown({ ...fixtureInfo(), workspace: '~/w', workspace_name: 'w', version: '0.7.0' });
  assertInert(draw(createElement(Settings, { bridge: null, info, conn: shown(conn), prefs: DEFAULTS, update: () => {} })), 'Settings', false);
  const list = shown({ daemons: fixtureDaemons(0), home: '~/.delphi' });
  assertInert(draw(createElement(Cards, { list: list as never, now: 0, current: null, conn: null, onChoose: () => {} })), 'the start screen');
  const ws: WorkspaceList = shown({ home: '~/.delphi', not_shown: 0, overflow: null, workspaces: [{ hash: 'h1', name: 'w', state: 'running', path: '~/.delphi/workspaces/w', version: '0.7.0', needs_you: 1, started_from: 'launchd', pid: 4, selector: '--workspace w', command: 'delphi --workspace w' }] });
  assertInert(draw(createElement(Workspaces, { list: ws, current: null, conn: null, onChoose: () => {} })), 'the workspace list');
  // Spec 138b H4: the list with Stop on a workspace the window is not attached to, and Stop's confirmation with a refusal that
  // carries the fixture (as the bridge's error would): fixed words and the count only, and the refusal as text.
  const stopping = { ...ws, workspaces: ws.workspaces.map((w) => ({ ...w, state: 'working', running: 2 })) };
  const withStop = { kind: 'app' as const, stopElsewhere: async () => ({}) } as unknown as Bridge;
  assertInert(draw(createElement(Workspaces, { list: stopping, current: 'other', conn: shown(conn), onChoose: () => {}, bridge: withStop })), 'the workspace list with Stop');
  assertInert(draw(createElement(StopElsewhereView, { ask: stopElsewhereConfirm(2), s: { confirming: true, busy: false, said: stopRefusal(new Error(`refused: ${HOSTILE}`)) }, onStop: () => {}, onAsk: () => {}, onKeep: () => {} })), 'Stop\'s confirmation', false);
  // The refusal is cut at 300 characters (`refusalWords`); what is kept of the fixture is shown as marks, never raw.
  assert.ok(stopRefusal(new Error(`refused: ${HOSTILE}`)).includes('<'), 'markup is kept as text');
  assertInert(draw(createElement(UpdateBanner, { d: { ...list.daemons[0]!, update_available: '0.7.1' }, attached: false, paired: false })), 'the update banner', false);
});

test('spec 138b AC-22 every view escapes zero-width characters and stacked marks, and keeps the ones written languages need', () => {
  // Kept: two marks on a letter, the joiners of emoji and of Persian or Indic text, the text and emoji selectors.
  for (const ok of ['tiếng', 'ế', '👩‍💻', 'می‌خواهم', '❤️', 'क्षि']) assert.equal(escapeHidden(ok), ok, ok);
  // Escaped: what hides or smuggles text, a third mark, an enclosing mark, and a mark with no letter under it.
  assert.equal(escapeHidden('a​b⁠c﻿d\u{E0041}e'), 'a\\u{200B}b\\u{2060}c\\u{FEFF}d\\u{E0041}e');
  assert.equal(escapeHidden('ế̀'), 'e\\u{302}\\u{301}\\u{300}');
  assert.equal(escapeHidden('o⃝'), 'o\\u{20DD}');
  assert.equal(escapeHidden('́x y ́'), '\\u{301}x y \\u{301}');
  // Escaping twice changes nothing, so a view may escape what the bridge already escaped.
  assert.equal(escapeHidden(escapeHidden(HOSTILE)), escapeHidden(HOSTILE));
  // Red-team P2 #2: every format character but the two joiners, as on a card; marks counted per letter through joiners.
  for (const cf of ['؀', '۝', '\u{110BD}','￹', '⁤', '\u{E0001}']) assert.equal(escapeHidden(`a${cf}b`), `a\\u{${cf.codePointAt(0)!.toString(16).toUpperCase()}}b`, cf);
  assert.equal(escapeHidden('e̶‍̶‍̶'), 'e\\u{336}‍\\u{336}‍\\u{336}', 'a joiner between marks does not reset the count');
  assert.equal(escapeHidden('e̶‍̶'), 'e̶‍̶', 'two marks through a joiner are kept');
  assert.equal(escapeHidden('र्त्स्न्य'), 'र्त्स्न्य', 'a conjunct of several letters keeps each letter\'s mark');
});

test('spec 138b AC-22 a link names its host in the open, and every code point outside ASCII in its address', () => {
  // Red-team P2 #3: look-alike punctuation is named too: a fullwidth full stop, a one-dot leader, a division slash.
  assert.equal(addressShown('https://example．com․evil∕x'), 'https://example．[U+FF0E]com․[U+2024]evil∕[U+2215]x');
  assert.equal(hostShown('https://user@docs.example.com:8443/a?b#c'), 'docs.example.com');
  assert.equal(hostShown('https://gіthub.com/x'), 'gі[U+0456]thub.com');
  const bridge = { openUrl: async () => {} } as unknown as Bridge;
  const html = draw(createElement(Rich, { text: '[the docs](https://example.com/docs) and [this](https://example．com/x)', ctx: { bridge } }));
  assert.match(html, /<button[^>]*><span>the docs<\/span><\/button><span class="md-addr"> \(example\.com\)<\/span>/, html);
  assert.ok(html.includes('(address: https://example．[U+FF0E]com/x)'), html);
});

test('spec 138b AC-22 a drawn Mermaid diagram is cleaned of script, handlers, links and loads (cleanSvg)', () => {
  const svg = [
    '<?xml-stylesheet href="http://127.0.0.1:9/s.css"?><!-- a comment -->',
    '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" onload="pwn()">',
    '<script>pwn()</script>',
    '<style>@import url(http://127.0.0.1:9/a.css); .a{background:url(http://127.0.0.1:9/b.png)} .b{fill:url(#ok)}</style>',
    '<a href="javascript:pwn()" xlink:href="javascript:pwn()"><text onclick="pwn()" x="1">a label</text></a>',
    '<image href="http://127.0.0.1:9/i.png"/><use xlink:href="http://127.0.0.1:9/u.svg#a"/><iframe srcdoc="x"/>',
    '<rect fill="url(http://127.0.0.1:9/p.png)" style="fill:\\75rl(http://127.0.0.1:9/q)"/><rect fill="url(#ok)"/>',
    '<foreignObject><div xmlns="http://www.w3.org/1999/xhtml"><iframe srcdoc="x"></iframe><span onmouseover="pwn()">html label</span><img src="x"/></div></foreignObject>',
    '<animate attributeName="href" to="javascript:pwn()"/><set attributeName="onclick" to="pwn()"/>',
    '</svg>',
  ].join('');
  const doc = parseXml(svg);
  assert.equal(cleanSvg(doc, true), true);
  const out = serializeXml(doc);
  for (const gone of [/<script/, /\son[a-z]+=/i, /javascript:/, /<(a|image|use|iframe|img|animate|set)[\s>]/, /url\(\s*['"]?http/, /@import/, /xml-stylesheet/, /<!--/, /srcdoc/]) assert.doesNotMatch(out, gone, out);
  // What it drew stays: the labels, a link's content as a plain group, a reference inside the drawing, and the stillness rule.
  for (const kept of ['a label', 'html label', 'url(#ok)', '<g>', 'animation:none']) assert.ok(out.includes(kept), `${kept}: ${out}`);
  assert.equal(cleanSvg(parseXml('<html xmlns="http://www.w3.org/1999/xhtml"><script>pwn()</script></html>'), false), false, 'not a drawing: refused');
});

// Spec 138b H3 joins the suite: the raw names kept beside the escaped ones for opening (`rawOf`) are never drawn, and the words a
// held list adds ("N new: show", "No longer waiting") are the window's own.
test('spec 138b AC-22 a raw name kept for opening is never drawn', async () => {
  const bridge = await hostileBridge();
  const episodes = (await listAll((t) => bridge.kb(t), { collection: 'episodes' })).rows;
  assert.ok(episodes.some((d) => rawOf(d, 'rel_path') !== d.rel_path), 'the hostile names are kept raw for opening');
  const m = (await bridge.ency('memory.role', { role: 'scout' })) as RoleMemory;
  assertInert(draw(createElement(RoleBody, { bridge, info: fixtureInfo(), light: false, role: 'scout', episodes: episodesOf(episodes, 'scout'), back: () => {}, open: () => {}, m })), 'Memory, with raw names kept');
  for (const file of ['screens/Work.tsx', 'screens/Activity.tsx', 'screens/Knowledge.tsx', 'screens/Memory.tsx', 'screens/Encyclopedia.tsx', 'DocView.tsx']) {
    const src = readFileSync(new URL(`../src/${file}`, import.meta.url), 'utf8');
    assert.ok(!/>\{rawOf\(|\{rawOf\([^)]*\)\}</.test(src), `${file} draws no raw name`);
  }
  assert.equal(waitingWords(3), '3 new: show');
});

test('spec 138b AC-22 and AC-7 the decision card (P2) draws every field an agent wrote inert, whole, and no button takes its words from it', () => {
  // Raw, as `decision` hands it over (not through `escapeDeep`): the card draws each hidden character as a mark of its own.
  const raw = poison({ mission_id: 'm-tides', answer: { method: 'app.decision_resolve', act: 'resolve', grant: 'answer', seat: false, choices: ['approve', 'hold'] },
    decision: { id: 'raised:rd_001', kind: 'spec', tier: 'red', requester: 'architect', raised_at: '2026-12-06T10:00:00Z', payload_blake3: H,
      title: 'Approve spec 200', summary: 'It adds a stream frame', changes: ['adds a frame'], related: 'specs/200.md', items: null, evidence: null,
      recommendation: { choice_id: 'approve', why: 'two reviews passed' },
      choices: [{ id: 'approve', label: 'Approve it', reversible: false }, { id: 'hold', label: 'Hold', reversible: true }] } });
  const d = decisionOf(raw)!;
  assert.ok(d && d.act === 'resolve' && d.offered.length === 2);
  const html = draw(createElement(DecisionBody, { d, cannot: '', outcome: null, note: '', armed: true, onNote: () => {}, onChoose: () => {} }));
  assertInert(html, 'the decision card');
  const buttons = [...html.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]);
  assert.deepEqual(buttons, ['Choose 1', 'Choose 2'], 'a button carries its number only');
  assert.ok(!/<(input|textarea)[^>]*value="[^"]+"/.test(html), 'the note is never pre-filled');
  // A digest pick, record-only, with an accept-all style choice id: drawn the same way.
  const pick = decisionOf(poison({ mission_id: 'm-tides', answer: { act: 'answer', grant: 'answer', seat: false, choices: ['keep'] },
    decision: { id: 'digest:ln_1', kind: 'staged_note', payload_blake3: H, title: 'A note', summary: 'x', changes: [], items: [{ text: 'quoted' }], choices: [{ id: 'keep', label: 'Keep' }, { id: 'promote', label: 'Promote' }] } }))!;
  const pickHtml = draw(createElement(DecisionBody, { d: pick, cannot: '', outcome: null, note: '', armed: true, onNote: () => {}, onChoose: () => {} }));
  assertInert(pickHtml, 'a digest pick');
  assert.ok(pickHtml.includes('answered in the console only') && !pickHtml.includes('<input'), 'promote stays the console\'s; no note on a digest pick');
});

test('spec 138b AC-22 and AC-8 the handoff and missions views (P3) draw what a host, an agent or the operator wrote inert, and no button takes its words from it', () => {
  // Raw, as `workRead` hands it over: the views draw each hidden character as a mark of their own.
  const id = 'ho_host_abcdef0123456789';
  const rows = handoffRows({ handoffs: [{ handoff_id: id, host: `codex${HOSTILE}`, at: `2026-12-07T10:00:00Z${HOSTILE}`, size_bytes: 2048 }, { handoff_id: `${id}${HOSTILE}`, host: 'x', at: '', size_bytes: 1 }] });
  assert.deepEqual(rows.map((r) => [r.id, r.host]), [[id, 'unknown']], 'a hostile id is left out, a hostile host word is not drawn');
  assertInert(draw(createElement(HandoffList, { rows, onOpen: () => {} })), 'the handoff list', false);
  // A host, taint or role not of its form makes the whole handoff undrawable (no stand-in word), so Resume is never armed on it.
  assert.equal(handoffOf({ handoff: { handoff_id: id, host: 'codex', taint: `external_untrusted${HOSTILE}`, target_agent: 'builder', runs_as: 'orchestrator', falls_back: true, body: 'x', payload_blake3: H } }), null);
  const h = handoffOf({ handoff: { handoff_id: id, host: 'codex', taint: 'external_untrusted', target_agent: 'builder', runs_as: 'orchestrator', falls_back: true, body: `Objective: <b>ship</b>\n${HOSTILE}`, payload_blake3: H } })!;
  assert.ok(h && h.body.includes(HOSTILE), 'the body is kept whole');
  const body = draw(createElement(HandoffBody, { h, cannot: '', armed: true, said: `the daemon refused (-32000): ${HOSTILE}`, sent: false, busy: false, onResume: () => {} }));
  assertInert(body, 'an opened handoff');
  assert.deepEqual([...body.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]), ['Resume in this mission'], 'one button, in the app\'s words');
  assert.ok(body.includes('the orchestrator takes it'), 'the fallback is said beforehand');
  assertInert(draw(createElement(HandoffBody, { h, cannot: `x ${HOSTILE}`, armed: false, said: '', sent: false, busy: false, onResume: () => {} })), 'a handoff that cannot be resumed');
  const m = missionsOf({ mission_id: 'm-now', session_id: `s3${HOSTILE}`, session_blake3: H, missions: [{ mission_id: 'm-now', last_active: `2026-12-07${HOSTILE}`, open: true, held: false, current: true, mission_blake3: H }, { mission_id: 'm-held', last_active: null, open: false, held: true, current: false, mission_blake3: H }, { mission_id: `m-x${HOSTILE}`, mission_blake3: H }] })!;
  assert.deepEqual(m.rows.map((r) => r.id), ['m-now', 'm-held'], 'a mission id not of the daemon\'s form is left out');
  assertInert(draw(createElement(MissionRows, { rows: m.rows, chosen: 'm-held', onChoose: () => {} })), 'the missions', false);
  const panel = draw(createElement(ReopenPanel, { row: m.rows[1]!, cannot: '', armed: true, said: `no ${HOSTILE}`, busy: false, onReopen: () => {} }));
  assertInert(panel, 'a held mission\'s panel');
  assert.ok(!panel.includes('<button'), 'a held mission is not reopened from the app');
  assertInert(draw(createElement(ContextBody, { c: { session: `s3${HOSTILE}`, turns: 2, tokens: 40, budget_tokens: 4000, text: `you said: <img src=x>${HOSTILE}` } })), 'the context');
  // Mounted whole, with a hostile daemon's refusal and the connection's words the fixture's.
  const hostile = { kind: 'app', workRead: async () => { throw new Error(`no\n${HOSTILE}`); }, nonce: async () => 'x', guardRearm: async () => 'x' } as unknown as Bridge;
  const c = { ...conn, detail: `x\n${HOSTILE}`, grants: ['read', 'control', 'private'], methods: ['handoff.list', 'handoff.get', 'missions.list', 'session.context', 'handoff.resume', 'session.new', 'mission.open'], paired: `app-0a1b2c${HOSTILE}` };
  assertInert(draw(createElement(Handoffs, { bridge: hostile, conn: c, where: 'a' })), 'the handoff view', false);
  assertInert(draw(createElement(Missions, { bridge: hostile, conn: c, where: 'a', events: [] })), 'the missions view', false);
});

test('spec 138b K3 links to rejected hosts are marked, inert, and only the matched host of the list is drawn', async () => {
  forgetBlocked();
  await readBlocked(async () => REJECTED.reply);
  const links = [...REJECTED.marked.map(([u]) => u), ...REJECTED.unmarked];
  const md = `${HOSTILE}\n\n${links.map((u, i) => `- [link ${i}](${u})`).join('\n')}\n\n![a picture](https://cdn.evil.example/p.png)`;
  for (const [how, ctx] of [['followed', { bridge: inertBridge(await fixtureBridge()) }], ['not followed', {}]] as const) {
    const html = draw(createElement(Rich, { text: md, ctx }));
    assertInert(html, `Rich with rejected links, ${how}`);
    const marks = [...html.matchAll(/data-rejected="([^"]*)"/g)].map((m) => m[1]);
    // Every marked link, and the picture on a subdomain, opened or not; no near miss, no look-alike from another script.
    assert.deepEqual(marks, [...REJECTED.marked.map(([, h]) => h), 'evil.example'], how);
    assert.equal([...html.matchAll(/rejected source: /g)].length, marks.length);
    // Nothing of the list is drawn but a matched host: its entries that are not hosts never are.
    assert.ok(!html.includes('elpmaxe') && !html.includes('&lt;script&gt;alert(1)&lt;/script&gt;.example') && !html.includes('ev il.example'), how);
    assert.match(html, /е\[U\+0435\]vil\.example/, 'the Cyrillic look-alike is shown with its code point, unmarked');
    assert.ok(!html.includes(NOT_READ), 'a read list is not said to be unread');
    // Entries of the reply left out are never left out silently (red-team read of #1073, P2).
    assert.ok(html.includes(droppedWords(REJECTED.reply.hosts.length - REJECTED.listed.length)), 'the foot says what was left out');
  }
  // A failed read: nothing marked, and the foot of a text with a link says so; a text without a link says nothing.
  await readBlocked(async () => { throw new Error(HOSTILE); });
  const failed = draw(createElement(Rich, { text: md }));
  assert.ok(!failed.includes('data-rejected') && failed.includes(NOT_READ), 'a failed read is said, never silent');
  assert.ok(!draw(createElement(Rich, { text: 'no links here' })).includes(NOT_READ));
  assertInert(failed, 'Rich, the list unread');
  assert.equal(draw(createElement(NoticeFor, { list: { kind: 'read', hosts: new Set<string>(), subdomains: true, dropped: 0 } })), '');
  assert.ok(draw(createElement(NoticeFor, { list: { kind: 'read', hosts: new Set<string>(), subdomains: true, dropped: 1 } })).includes(droppedWords(1)));
  // The claims view: a claim's address on a rejected host is marked; a failed read is said at its foot.
  const page = claimsOf({ host: 'evil.example', trust: 'untrusted', total: 2, next_cursor: null, claims: [
    { id: 'c1', text: HOSTILE, status: 'noted', source_url: 'https://www.evil.example/a', source_url_text: null },
    { id: 'c2', text: 't', status: 'noted', source_url: 'https://notevil.example/a', source_url_text: null },
  ] }, 'evil.example')!;
  const claims = draw(createElement(SourceClaimsBody, { host: 'evil.example', view: page, notice: null, loading: false, onOpen: () => {}, onMore: () => {}, blocked: blockedOf(REJECTED.reply) }));
  assertInert(claims, 'the claims view with a rejected host', false);
  assert.deepEqual([...claims.matchAll(/data-rejected="([^"]*)"/g)].map((m) => m[1]), ['evil.example']);
  assert.ok(draw(createElement(SourceClaimsBody, { host: 'evil.example', view: page, notice: null, loading: false, onMore: () => {}, blocked: { kind: 'failed' } })).includes(NOT_READ));
  // The question before opening: fixed words, the matched host, and the whole address drawn through `addressShown`.
  const url = `https://a.evil.example/‮gpj.exe?q=<script>x</script>&${HOSTILE.slice(0, 40)}`;
  for (const armed of [false, true]) {
    const ask = draw(createElement(AskBody, { url, host: 'evil.example', armed, onOpen: () => {}, onCancel: () => {} }));
    assertInert(ask, 'the question before opening', false);
    assert.ok(ask.includes('role="alertdialog"') && ask.includes('This link goes to a host you rejected as a source.'));
    assert.ok(ask.includes('a.evil.example') && ask.includes('\\u{202E}gpj.exe') && ask.includes('&lt;script&gt;'), 'the host and the whole address, escaped');
    const buttons = [...ask.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]);
    assert.deepEqual(buttons, ['Open it in your browser', 'Do not open it'], 'the buttons are the app\'s own words');
    assert.equal(/aria-disabled="true"/.test(ask), !armed, 'open takes a click only once armed');
  }
  // The bridge could not read its list: the question names no host and says why.
  const unread = draw(createElement(AskBody, { url, host: null, armed: true, onOpen: () => {}, onCancel: () => {} }));
  assertInert(unread, 'the question, the list unread', false);
  assert.ok(unread.includes(UNREAD_WORDS) && !unread.includes('Rejected host') && !unread.includes('This link goes to a host you rejected'));
  assert.equal(markWords('evil.example'), 'rejected source: evil.example');
  forgetBlocked();
});

test('spec 138b AC-22 and AC-10 the restart banner (P6) draws every role and id inert, and no button takes its words from them', () => {
  const banner = bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: H, paused: false, tasks: [{ task_id: 't_0001', role: 'builder', action: `review ${HOSTILE}` }] } })!;
  assert.ok(banner, 'a banner of the daemon\'s shape is drawn');
  // A task not of its form makes the whole banner undrawable, so Resume is never armed on a list not drawn whole.
  assert.equal(bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: H, tasks: [{ task_id: `t_1${HOSTILE}`, role: 'builder', action: 'x' }] } }), null);
  assert.equal(bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: H, tasks: [{ task_id: 't_0001', role: '<b>builder</b>', action: 'x' }] } }), null);
  // The planned action is drawn (the hash covers it: red-team read of #1129, P0-1), inert, and never as a button or a link.
  const body = draw(createElement(BannerBody, { b: banner }));
  assertInert(body, 'the restart banner', false);
  assert.ok(!body.includes('<button') && !body.includes('<a ') && body.includes('review'), 'the action drawn as text; no button or link from what the daemon listed');
  // Mounted whole against a hostile daemon: nothing is drawn of the banner until a read lists one.
  const hostile = { kind: 'app', session: async () => { throw new Error(HOSTILE); }, workRead: async () => { throw new Error(`no\n${HOSTILE}`); }, nonce: async () => 'x', guardRearm: async () => 'x' } as unknown as Bridge;
  const c = { ...conn, detail: `x\n${HOSTILE}`, grants: ['read', 'control'], methods: ['recovery.resume', 'recovery.pause'], paired: `app-0a1b2c${HOSTILE}` };
  assertInert(draw(createElement(RestartBanner, { bridge: hostile, conn: c, mission: 'm-tides' })), 'the banner slot', false);
});
