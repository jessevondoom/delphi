// Spec 138a §2.2 item 7, AC-5: the answer and control commands are called from named places only, never from a renderer of text
// the operator did not type. A static check over every file of `app/src`: a new call site anywhere else fails here.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { test } from 'node:test';

const SRC = new URL('../src/', import.meta.url);

/** A file's code without its comments, so a comment that names a method or a command is not taken for a use of it. */
const code = (s: string): string => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`\\])\/\/.*$/gm, '$1');

function files(dir: URL, base = ''): { name: string; text: string }[] {
  return readdirSync(dir).flatMap((f) => {
    const url = new URL(f, dir);
    if (statSync(url).isDirectory()) return files(new URL(`${f}/`, dir), `${base}${f}/`);
    return /\.(ts|tsx)$/.test(f) ? [{ name: `${base}${f}`, text: code(readFileSync(url, 'utf8')) }] : [];
  });
}

/** Where each command may be called from. The control places are slice L1's Stop and Stop all (the Work view), W1's Stop workspace
 * (the list's cards, `StopWorkspaceButton` in `screens/Start.tsx`) and the composer (D2). `requests.ts` names the controls in the
 * `AskWhat` type only and sends nothing. */
const ANSWER_SITES = ['screens/Card.tsx'];
const CONTROL_SITES: string[] = ['requests.ts', 'screens/Council.tsx', 'screens/Start.tsx', 'screens/Team.tsx', 'screens/Work.tsx'];
/** The bridge's own plumbing: the interface, the sample bridge and the app's `invoke` of the command. */
const PLUMBING = ['bridge.ts', 'bridge-app.ts'];

test('spec 138a AC-5 answer and control commands are called only from Card.tsx and the named Stop, Stop all, Stop workspace and composer buttons', () => {
  const all = files(SRC);
  assert.ok(all.length > 30 && all.some((f) => f.name === 'screens/Card.tsx'), 'the window\'s files were read');
  const answers: string[] = [];
  const controls: string[] = [];
  const drives: string[] = [];
  for (const { name, text } of all) {
    // A call of the bridge's answer, by any name the bridge goes by in the window (`bridge.answer(`, `b.answer(`, `bridge?.answer(`,
    // `['answer'](`), or an `invoke` of the command by name.
    const calls = [...text.matchAll(/\.\s*answer\s*\(|\[\s*['"`]answer['"`]\s*\]|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]answer['"`]/g)].length;
    if (calls) answers.push(name);
    // The daemon's method is never named in the window: only the bridge's Rust side does.
    assert.ok(!/['"`](app\.approval_resolve|approval\.resolve|app\.task_cancel|app\.daemon_stop|daemon\.shutdown|app\.task_submit|app\.seat_release|task_submit|seat_release|app\.hello|app\.decision_get|app\.decision_resolve|app\.digest_answer|app\.digest_review|app\.council_start|app\.council_follow|app\.export|app\.notes_pin|digest\.act|app\.handoff_resume|app\.handoff_get|app\.handoff_list|app\.session_new|app\.session_context|app\.mission_open|app\.missions_list|app\.kb_save|drop_path)['"`]/.test(text), `${name} names a daemon method`);
    // A control is the request the bridge knows as `task.cancel`, `daemon.stop` or `task.submit`; `seat.release` is gone (138a §13.2).
    if (/['"`](task\.cancel|daemon\.stop|task\.submit|seat\.release|council\.start|council\.follow)['"`]/.test(text)) controls.push(name);
    // No claim of a driver seat anywhere (spec 138a §13.2 item 1, D4): no `drive` of the bridge, by any name, and no `invoke` of it.
    if (/\.\s*drive\s*\(|\[\s*['"`]drive['"`]\s*\]|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]drive['"`]/.test(text)) drives.push(name);
    // The Tauri internals are reached by the bridge's loader only.
    if (/__TAURI_INTERNALS__/.test(text)) assert.equal(name, 'bridge.ts', `${name} reaches the app's commands without the bridge`);
    // `invoke` is imported by the app's bridge alone.
    if (/from '@tauri-apps\/api\/core'/.test(text)) assert.equal(name, 'bridge-app.ts', `${name} imports invoke`);
  }
  assert.deepEqual(answers.filter((n) => !PLUMBING.includes(n)).sort(), ANSWER_SITES, 'the answer is sent from the card view alone');
  assert.ok(answers.includes('bridge-app.ts'), 'the app\'s bridge invokes the command');
  assert.deepEqual(controls.sort(), CONTROL_SITES);
  // `requests.ts` names them in a type, never in a call; Start.tsx sends `daemon.stop` once, from Stop workspace's click handler.
  const req = all.find((f) => f.name === 'requests.ts')!.text;
  assert.ok(!/\(\s*['"`](task\.cancel|daemon\.stop)['"`]/.test(req), 'requests.ts sends no control');
  assert.ok(!/\bbridge\??\.request\(|\binvoke\b/.test(req), 'requests.ts names the controls and sends nothing');
  const start = all.find((f) => f.name === 'screens/Start.tsx')!.text;
  assert.equal([...start.matchAll(/['"`]daemon\.stop['"`]/g)].length, 1);
  assert.match(start, /export function StopWorkspaceButton[\s\S]*?const stop = \(\) => \{[\s\S]{0,120}bridge\.request\('daemon\.stop', \{\}\)/);
  // Spec 138b H4: Stop on a workspace the window is not attached to is the bridge's `stopElsewhere`, called from that button's
  // handler in the workspace list alone, with the row's hash and nothing else.
  const elsewhere = all.filter((f) => /\.\s*stopElsewhere\b|\bstopElsewhere\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]stop_elsewhere['"`]/.test(f.text)).map((f) => f.name);
  assert.deepEqual(elsewhere.filter((n) => !PLUMBING.includes(n)).sort(), ['screens/Workspaces.tsx']);
  const list = all.find((f) => f.name === 'screens/Workspaces.tsx')!.text;
  assert.equal([...list.matchAll(/\bstopElsewhere\(/g)].length, 1);
  assert.match(list, /const onStop = \(\) => \{[\s\S]{0,120}stopElsewhere\(hash\)\.then\(/);
  assert.ok(!/['"`](task\.cancel|daemon\.stop|task\.submit|seat\.release)['"`]/.test(list), 'the list sends no other control');
  // In the Work view (L1), the sends are the Stop and Stop all handlers, through the frame's `send`, and Chat's strip's Stop all (spec 151
  // §9.2 item 2), the same request from its own handler; it never stops the daemon.
  const work = all.find((f) => f.name === 'screens/Work.tsx')!.text;
  assert.equal([...work.matchAll(/['"`]task\.cancel['"`]/g)].length, 3);
  assert.match(work, /export function RunStrip[\s\S]*?const stopAll = \(\) => \{[\s\S]{0,300}send\(\{ what: 'task\.cancel', arg: all\.arg \}\)/);
  assert.match(work, /const stop = \(id: string\) => \{[\s\S]{0,200}send\(\{ what: 'task\.cancel', arg \}\)/);
  assert.match(work, /const stopAll = \(\) => \{[\s\S]{0,300}send\(\{ what: 'task\.cancel', arg: all\.arg \}\)/);
  // What Stop all sends is `stopAllOf`'s (spec 138b §22.1 item 4): `all`, with the project's id in a project, and nothing else.
  assert.equal([...work.matchAll(/const all = stopAllOf\(state, running\);/g)].length, 2);
  assert.ok(!/['"`]daemon\.stop['"`]/.test(work), 'the Work view never stops the daemon');
  // The composer (D4): a turn is sent once, from its send, through the frame's `send`; there is no seat to claim or release.
  assert.equal([...work.matchAll(/['"`]task\.submit['"`]/g)].length, 1);
  assert.equal([...all.map((f) => f.text).join('\n').matchAll(/['"`]seat\.release['"`]/g)].length, 0, 'no window file names `seat.release`');
  assert.match(work, /submit\.current = send \? \(arg\) => send\(\{ what: 'task\.submit', arg \}\) : null;/);
  assert.equal(drives.length, 0, `spec 138a AC-10: nothing in the window claims the driver seat: ${drives.join(', ')}`);
  const acts = code(readFileSync(new URL('../src/work.ts', import.meta.url), 'utf8'));
  assert.ok(!/\.claim\(|takeOver|driveHere|release\(/.test(acts), 'the composer holds no seat act');
  // Teach Lesson (spec 151 §11.4, S9): one `task.submit`, in `sendTeach`, with what `teachArg` built (the orchestrator and the assembled
  // prompt) and nothing else; called from the teach box's Send handler alone. It never claims the seat and sends no other control.
  const team = all.find((f) => f.name === 'screens/Team.tsx')!.text;
  assert.equal([...team.matchAll(/['"`]task\.submit['"`]/g)].length, 1);
  assert.match(team, /export async function sendTeach\([\s\S]{0,200}const arg = teachArg\(roles, typed, named\);\s*if \(!arg\) return null;[\s\S]{0,80}send\(\{ what: 'task\.submit', arg \}\)/);
  assert.equal([...team.matchAll(/\bsendTeach\(/g)].length, 2, 'defined once and called once');
  assert.match(team, /const onSend = \(\) => \{\s*if \(!send \|\| busy \|\| cannot \|\| outcome\?\.kind === 'sent'\) return;[\s\S]{0,120}sendTeach\(send, order, typed, named\)/);
  assert.ok(!/['"`](task\.cancel|daemon\.stop|seat\.release|council\.start|council\.follow)['"`]/.test(team), 'Teach Lesson sends no other control');
  const usesActs = all.filter((f) => /\bcomposer\(/.test(f.text)).map((f) => f.name).sort();
  assert.deepEqual(usesActs, ['screens/Work.tsx', 'work.ts']);
  assert.match(work, /const sendTurn = \(\) => \{[\s\S]{0,80}ctl\.current\.send\(withCites\(typed, cites\)\)/);
  assert.equal([...work.matchAll(/onClick=\{sendTurn\}/g)].length, 1, 'one Send button');
  // In the card view, the three calls are in the click handlers that the guard opens: a broker card's, a source card's (138b K1),
  // which sends only what `sourceAnswerArg` built from the card, the choice, the kind picked and the nonce, and a fetch card's (138b
  // K2), which sends only what `fetchAnswerArg` built from the card, the choice, the ticks and the nonce.
  const card = all.find((f) => f.name === 'screens/Card.tsx')!.text;
  assert.equal([...card.matchAll(/\bbridge\.answer\(/g)].length, 3);
  assert.match(card, /const send = \(d: Decision, trusted = false\) => \{[\s\S]{0,200}guard\.current\?\.accepts\(\) \|\| !nonce[\s\S]{0,200}bridge\.answer\(answerArg\(card, d, reason, nonce, trusted\)\)/);
  assert.match(card, /const sendSource = \(choice: SourceChoice\) => \{[\s\S]{0,200}guard\.current\?\.accepts\(\) \|\| !nonce[\s\S]{0,120}const arg = sourceAnswerArg\(card, choice, kind, nonce\);\s*if \(!arg\) return;[\s\S]{0,300}bridge\.answer\(arg\)/);
  assert.equal([...card.matchAll(/\bsendSource\b/g)].length, 2, 'defined once and handed to the source card body once');
  assert.match(card, /const sendFetch = \(choice: FetchChoice\) => \{[\s\S]{0,200}guard\.current\?\.accepts\(\) \|\| !nonce[\s\S]{0,120}const arg = fetchAnswerArg\(card, choice, ticked, nonce\);\s*if \(!arg\) return;[\s\S]{0,300}bridge\.answer\(arg\)/);
  assert.equal([...card.matchAll(/\bsendFetch\b/g)].length, 2, 'defined once and handed to the fetch card body once');
  // A tick is not an act: it only changes the ticks, which are in the layout, so the guard and the nonce are armed again (AC-15).
  assert.match(card, /const toggle = \(i: number\) => \{ if \(outcome\?\.kind !== 'sending'\) setTicked\(/);
  assert.match(card, /const layout = card && typeof card === 'object' \? JSON\.stringify\(\[card\.id, card\.payload_blake3, can, \[\.\.\.ticked\]\.sort\(\(a, b\) => a - b\), outcome\?\.kind \?\? ''\]\)/);
  // Spec 138b H2: the nonce is asked for and re-armed from the card view alone; no renderer of text holds either call.
  const nonces = all.filter((f) => /\.\s*(nonce|guardRearm)\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`](nonce|guard_rearm)['"`]/.test(f.text)).map((f) => f.name);
  // `armed.ts` (138b P3) holds the nonce of a handoff, the session or a mission for the Handoff and Missions views. `screens/Lessons.tsx`
  // (138b C2) asks for each rule's nonce for "Keep all", one per rule, from the confirm step it opens.
  assert.deepEqual(nonces.filter((n) => !PLUMBING.includes(n)).sort(), ['armed.ts', 'screens/Card.tsx', 'screens/Council.tsx', 'screens/Decision.tsx', 'screens/Lessons.tsx', 'screens/Pin.tsx']);
  assert.match(card, /const ask = \(\) => \(issued\.current !== card\.approval_id \? bridge\.nonce\(item\) : bridge\.guardRearm\(item\)/);
  assert.match(card, /const ask = \(\) => \(issued\.current !== card\.id \? bridge\.nonce\(item\) : bridge\.guardRearm\(item\)/);
  assert.equal([...card.matchAll(/q\.ask\(ask, /g)].length, 3, 'every nonce request goes through the queue');
  assert.equal([...card.matchAll(/\bbridge\.(nonce|guardRearm)\(/g)].length, 9, 'and from those three `ask`s alone');
  // The renderers of text the operator did not type never hold the bridge's answer or a control.
  for (const r of ['Rich.tsx', 'md.ts', 'diagram.ts', 'mermaid-load.ts', 'DocView.tsx', 'EncyParts.tsx', 'screens/Encyclopedia.tsx', 'screens/Memory.tsx', 'screens/Activity.tsx', 'inert.ts', 'card.ts']) {
    const text = all.find((f) => f.name === r)?.text ?? '';
    assert.ok(text, `${r} was read`);
    assert.ok(!answers.includes(r) && !controls.includes(r) && !drives.includes(r), `${r} sends an answer or a control`);
  }
});

test('spec 138b K1b a source card\'s claims are read from the claims view alone, with no answer, nonce or guard', () => {
  const all = files(SRC);
  const reads = all.filter((f) => /\.\s*sourceClaims\s*!?\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]source_claims['"`]/.test(f.text)).map((f) => f.name);
  assert.deepEqual(reads.filter((n) => !PLUMBING.includes(n)).sort(), ['screens/Card.tsx']);
  assert.ok(all.every((f) => !/['"`]sources\.claims['"`]/.test(f.text)), 'the daemon\'s method is named by the bridge alone');
  const card = all.find((f) => f.name === 'screens/Card.tsx')!.text;
  const view = card.slice(card.indexOf('export function SourceClaimsBody'));
  assert.ok(view.length > 500, 'the claims view was found');
  assert.ok(!/\.\s*(answer|nonce|guardRearm|request)\s*\(|ClickGuard|NonceQueue/.test(view), 'the claims view acts on nothing: a read');
  assert.equal([...view.matchAll(/\.sourceClaims\(/g)].length, 2, 'the first page and "Load more"');
  // An address opens only through the bridge's `open_url`, and only one `claimsOf` kept as a web address.
  assert.match(view, /onOpen\(c\.url!\)/);
  assert.match(view, /const open = bridge\?\.openUrl;/);
  // Paging (red-team read of #1069, P2): "Load more" clears a notice, and a malformed or empty page ends it.
  assert.match(view, /setLoading\(true\);\s*setNotice\(null\);\s*bridge\.sourceClaims\(host, cursor\)/);
  assert.match(view, /if \(!p\) \{ setNotice\(NOT_CLAIMS\); setView\(\(v\) => \(v \? \{ \.\.\.v, next: null \} : v\)\); return; \}/);
  assert.match(view, /p\.claims\.length === 0 \? null : p\.next/);
  // A workspace switch clears what was shown before it reads again, and a reply from before the switch is dropped (the lesson of
  // P1's red-team read): the view follows the attached workspace, and the card view that holds it is keyed on it.
  assert.match(view, /useEffect\(\(\) => \{\s*const g = \+\+gen\.current;\s*setView\(null\);\s*setNotice\(null\);/);
  assert.match(view, /\}, \[bridge, host, where, connected, paired\]\);/);
  assert.equal([...view.matchAll(/if \(gen\.current !== g\) return;/g)].length, 4, 'every reply checks it is still for this view');
  assert.match(card, /useEffect\(\(\) => \{ setClaims\(false\); \}, \[where\]\);/);
  const app = all.find((f) => f.name === 'App.tsx')!.text;
  assert.match(app, /<SourceCardView key=\{`\$\{openIn \?\? ''\}:\$\{card\}:\$\{list\?\.current \?\? ''\}`\}[^>]*where=\{list\?\.current \?\? ''\}/);
});

test('spec 138b AC-7 a decision is answered from the decision card alone, and a Council started and followed from the Council view alone', () => {
  const all = files(SRC);
  const decides = all.filter((f) => /\.\s*decide\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]decide['"`]/.test(f.text)).map((f) => f.name);
  assert.deepEqual(decides.filter((n) => !PLUMBING.includes(n)).sort(), ['screens/Decision.tsx']);
  assert.ok(decides.includes('bridge-app.ts'));
  const d = all.find((f) => f.name === 'screens/Decision.tsx')!.text;
  assert.equal([...d.matchAll(/\bbridge\.decide\(/g)].length, 1);
  // The one call is in `act`, reached only from the click (or key) handlers the guard and the nonce open: an answer with what
  // `decideArg` built from the decision, a choice id, the typed note and the nonce; a snooze (138b §19.5, V2) with what `snoozeArg` built.
  assert.match(d, /const act = \(arg: DecideArg \| SnoozeArg, words: string\) => \{[\s\S]{0,240}bridge\.decide\(arg\)/);
  assert.equal([...d.matchAll(/\bact\(arg, /g)].length, 2, 'act is called twice: the answer and the snooze');
  assert.match(d, /const choose = \(choice: string\) => \{[\s\S]{0,200}guard\.current\?\.accepts\(\) \|\| !nonce[\s\S]{0,120}const arg = decideArg\(d, choice, note, nonce\);\s*if \(!arg\) return;\s*act\(arg, decidedWords\(d, choice\)\);/);
  assert.match(d, /const snooze = \(until: Until\) => \{[\s\S]{0,200}guard\.current\?\.accepts\(\) \|\| !nonce[\s\S]{0,120}const arg = snoozeArg\(d, until, nonce\);\s*if \(!arg\) return;\s*act\(arg, snoozedWords\(until\)\);/);
  assert.match(d, /const ask = \(\) => \(issued\.current !== d\.id \? bridge\.nonce\(item\) : bridge\.guardRearm\(item\)/);
  // The Council view: one start, from the form's handler, and one follow, from the follow handler, through the frame's `send`.
  const c = all.find((f) => f.name === 'screens/Council.tsx')!.text;
  assert.equal([...c.matchAll(/['"`]council\.start['"`]/g)].length, 1);
  assert.equal([...c.matchAll(/['"`]council\.follow['"`]/g)].length, 1);
  assert.equal([...c.matchAll(/\bsend\(/g)].length, 2);
  assert.match(c, /const start = \(\) => \{[\s\S]{0,200}send\(req\)/);
  // The follow is bound (red-team read of #1068): sent only with the nonce in hand and the guard open, built by `councilFollow` from the
  // Council's id, its verdict's hash, the option's number and the nonce.
  assert.match(c, /const follow = \(option: number \| null, twice: boolean\) => \{\s*if \(!send \|\| busy \|\| cannot \|\| !nonce \|\| !guard\.current\?\.accepts\(\)\) return;\s*const req = councilFollow\(council, verdict, option, twice, nonce\);[\s\S]{0,120}send\(req\)/);
});

test('spec 138b AC-8 a handoff is resumed from the Handoff view alone, and a session begun and a mission reopened from the Missions view alone', () => {
  const all = files(SRC);
  const acts = all.filter((f) => /\.\s*workAct\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]work_act['"`]/.test(f.text)).map((f) => f.name);
  // Spec 138b C2: `/retro`'s Keep, Keep all and Drop, Unteach and the typed lesson go from `screens/Lessons.tsx` (its own test below).
  assert.deepEqual(acts.filter((n) => !PLUMBING.includes(n)).sort(), ['screens/Handoff.tsx', 'screens/Lessons.tsx', 'screens/Missions.tsx', 'screens/Restart.tsx', 'screens/Review.tsx']);
  assert.ok(acts.includes('bridge-app.ts'));
  const h = all.find((f) => f.name === 'screens/Handoff.tsx')!.text;
  assert.equal([...h.matchAll(/\bbridge\.workAct\(/g)].length, 1);
  // The one call is in Resume's handler, with the nonce the guard hands over and what `resumeArg` built from the opened handoff.
  assert.match(h, /const resume = \(\) => \{[\s\S]{0,120}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = resumeArg\(shown, nonce\);\s*if \(!arg\) return;[\s\S]{0,80}bridge\.workAct\(arg\)/);
  const m = all.find((f) => f.name === 'screens/Missions.tsx')!.text;
  assert.equal([...m.matchAll(/\bbridge\.workAct\(/g)].length, 2);
  assert.match(m, /const newSession = \(\) => \{[\s\S]{0,120}const nonce = session\.take\(\);\s*if \(!nonce\) return;\s*const arg = newSessionArg\(list, nonce\);\s*if \(!arg\) return;[\s\S]{0,80}bridge\.workAct\(arg\)/);
  assert.match(m, /const reopenMission = \(\) => \{[\s\S]{0,120}const nonce = reopen\.take\(\);\s*if \(!nonce\) return;\s*const arg = openArg\(row, nonce\);\s*if \(!arg\) return;[\s\S]{0,80}bridge\.workAct\(arg\)/);
  // The nonce is asked for in `armed.ts` alone, through the queue.
  const armed = all.find((f) => f.name === 'armed.ts')!.text;
  assert.match(armed, /const ask = \(\) => \(issued\.current !== id \? bridge\.nonce\(item\) : bridge\.guardRearm\(item\)/);
  assert.match(armed, /q\.ask\(ask, /);
});

test('spec 138b P4a an export and a pin are sent from their own buttons alone, each with its nonce', () => {
  const all = files(SRC);
  const sites = (re: RegExp) => all.filter((f) => re.test(f.text)).map((f) => f.name).filter((n) => !PLUMBING.includes(n)).sort();
  assert.deepEqual(sites(/\.\s*exportMission\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]export_mission['"`]/), ['screens/Pin.tsx']);
  assert.deepEqual(sites(/\.\s*pin\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]pin['"`]/), ['screens/Pin.tsx']);
  const p = all.find((f) => f.name === 'screens/Pin.tsx')!.text;
  assert.equal([...p.matchAll(/\bbridge\.exportMission\(/g)].length, 1);
  assert.equal([...p.matchAll(/\bbridge\.pin\(/g)].length, 3, 'a reply\'s (shown whole, and from Chat\'s ⋯ menu) and a document\'s');
  // Spec 138b-A8 §19.4 item 1: the ⋯ menu's Pin spends its own nonce, asked for once the menu is open and the reply drawn whole.
  assert.match(p, /const pin = \(\) => \{\s*if \(!bridge \|\| busy \|\| !pinItem\) return;\s*const nonce = pinning\.spend\(\);\s*if \(!nonce\) return;[\s\S]{0,120}bridge\.pin\(\{ from: 'reply', task_id: task!, content_blake3: hash, mission, nonce \}\)/);
  assert.match(p, /const ready = open && whole && bound;/);
  // Each send is in its click handler, after the nonce was spent from the guard (`spend` returns none before 500 ms or without a nonce).
  assert.match(p, /const run = \(scope: 'session' \| 'mission'\) => \{[\s\S]{0,80}const nonce = bound\.spend\(\);\s*if \(!nonce\) return;[\s\S]{0,120}bridge\.exportMission\(\{ scope, mission: mission \|\| undefined, nonce \}\)/);
  assert.match(p, /const pin = \(\) => \{[\s\S]{0,80}const nonce = bound\.spend\(\);\s*if \(!nonce\) return;[\s\S]{0,120}bridge\.pin\(\{ from: 'reply', task_id: task, content_blake3: hash, mission, nonce \}\)/);
  assert.match(p, /const pin = \(\) => \{[\s\S]{0,80}const nonce = bound\.spend\(\);\s*if \(!nonce\) return;[\s\S]{0,120}bridge\.pin\(\{ from: 'document', pointer: path, content_blake3: hash, mission, nonce \}\)/);
  // No button of these views takes its words from a reply, a path or a key name.
  // (`waitingWords` is a count in fixed words: "2 new: show".)
  for (const m of p.matchAll(/<button[^>]*>([^<]*)<\/button>/g)) assert.ok(!/\{(?!open|waitingWords\(steady\.waiting\)\})/.test(m[1]!) , m[0]);
});

test('spec 138b P4b a save is sent from its own buttons alone, a reply\'s with its nonce and a drop\'s by its token; no path and no drag-drop listener', () => {
  const all = files(SRC);
  const sites = (re: RegExp) => all.filter((f) => re.test(f.text)).map((f) => f.name).filter((n) => !PLUMBING.includes(n)).sort();
  assert.deepEqual(sites(/\.\s*kbSave\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]kb_save['"`]/), ['screens/Pin.tsx']);
  const p = all.find((f) => f.name === 'screens/Pin.tsx')!.text;
  assert.equal([...p.matchAll(/\bbridge\.kbSave\(/g)].length, 3, 'a reply\'s (shown whole, and from Chat\'s ⋯ menu) and a dropped file\'s');
  assert.match(p, /const save = \(\) => \{\s*if \(!bridge \|\| busy \|\| !saveItem\) return;\s*const nonce = saving\.spend\(\);\s*if \(!nonce\) return;[\s\S]{0,120}bridge\.kbSave\(\{ from: 'reply', task_id: task!, content_blake3: hash, mission, nonce \}\)/);
  assert.match(p, /const save = \(\) => \{[\s\S]{0,80}const nonce = saving\.spend\(\);\s*if \(!nonce\) return;[\s\S]{0,120}bridge\.kbSave\(\{ from: 'reply', task_id: task, content_blake3: hash, mission, nonce \}\)/);
  assert.match(p, /const save = \(d: DropItem\) => \{[\s\S]{0,120}bridge\.kbSave\(\{ drop_token: d\.token \}\)/);
  // The window never listens to Tauri's own drag-drop events (which carry paths) and never handles a path: only the bridge's tokens.
  for (const { name, text } of all) {
    assert.ok(!/tauri:\/\/drag|onDragDropEvent|getCurrentWebview|\.paths\b/.test(text), `${name} reads a drop's paths`);
  }
  // A cite is a chip the composer sends as `@<pointer>`, added only through `citeResult` and `addCite` (`cites.ts`), which check the
  // pointer form and the limit; App holds them and passes them on, and changes them nowhere else.
  const app = all.find((f) => f.name === 'App.tsx')!.text;
  assert.match(app, /onCite=\{cite\.onCite\}/);
  assert.match(app, /cites=\{cite\.cites\} uncite=\{cite\.uncite\}/);
  assert.ok(!/setCites|addCite\(/.test(app));
  const c = all.find((f) => f.name === 'cites.ts')!.text;
  assert.equal([...c.matchAll(/setCites\(/g)].length, 2, 'added after citeResult says so, removed by the chip, a sent turn or a switch');
  assert.match(c, /const r = citeResult\(cites, p\);\s*if \(r === 'added'\) setCites\(\(c\) => addCite\(c, p\)\);/);
});

test('spec 138b P6 the restart banner acts from its own handlers alone, Resume with its nonce', () => {
  const all = files(SRC);
  const r = all.find((f) => f.name === 'screens/Restart.tsx')!.text;
  // Two acts, two calls: Resume and Leave paused. Nothing on mount: every effect only reads.
  assert.equal([...r.matchAll(/\bbridge\.workAct\(/g)].length, 2);
  assert.match(r, /const resume = \(\) => \{[\s\S]{0,500}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = resumeArg\(banner, nonce, allShown\);\s*if \(!arg\) return;\s*run\(bridge\.workAct\(arg\)/);
  assert.match(r, /const pause = \(\) => \{[\s\S]{0,200}const arg = pauseArg\(banner\);\s*if \(!arg\) return;\s*run\(bridge\.workAct\(arg\)/);
  // What the acts do when clicked is tested mounted in test/restart.test.tsx (red-team read of #1129, P1 g).
  for (const effect of r.split('useEffect(').slice(1).map((e) => e.split('}, [')[0]!)) assert.doesNotMatch(effect, /workAct|nonce\(|guardRearm/, 'an effect never acts');
  // No timer is read or set from the app (the operator's decision of 2026-12-11).
  assert.ok(!all.some((f) => !PLUMBING.includes(f.name) && /workRead\(\s*['"`]timers?['"`]/.test(f.text)));
});

test('spec 138b C2 each review is sent from its own handler in the Lessons view, a bound one only with its nonce', () => {
  const all = files(SRC);
  const l = all.find((f) => f.name === 'screens/Lessons.tsx')!.text;
  // One send for all five, through `send`; Keep and Teach take the nonce from the guard first, Keep all only once every rule's is in hand.
  assert.equal([...l.matchAll(/\bbridge\.workAct\(/g)].length, 1);
  assert.match(l, /const keep = \(\) => \{[\s\S]{0,80}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = keepArg\(r, chosen, nonce\);\s*if \(!arg\) return;\s*after\(send\(bridge, arg\)/);
  assert.match(l, /const keepAll = \(\) => \{\s*if \(!ready \|\| !nonces \|\| busy\) return;\s*const arg = keepAllArg\(rules, nonces\);\s*if \(!arg\) return;[\s\S]{0,80}send\(bridge, arg\)/);
  assert.match(l, /const teach = \(\) => \{[\s\S]{0,80}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = teachArg\(role, typed, nonce\);\s*if \(!arg\) return;[\s\S]{0,40}send\(bridge, arg\)/);
  // Nothing is sent from an effect: the one effect that asks for nonces only asks.
  for (const effect of l.split('useEffect(').slice(1).map((e) => e.split('}, [')[0]!)) assert.doesNotMatch(effect, /workAct|send\(bridge/, 'an effect never acts');
  // The typed-lesson form is never filled in for the operator: it starts empty, and only the operator's typing or a clear sets it.
  assert.match(l, /const \[typed, setTyped\] = useState\(''\);/);
  assert.deepEqual([...l.matchAll(/setTyped\(([^)]*\)?)\)/g)].map((m) => m[1]).sort(), ["''", "''", "''", 'e.target.value'].sort());
});

test('spec 138b C3 a provisional decision is reviewed and held research ratified from the Review view alone, each bound act with its nonce', () => {
  const all = files(SRC);
  const r = all.find((f) => f.name === 'screens/Review.tsx')!.text;
  assert.equal([...r.matchAll(/\bbridge\.workAct\(/g)].length, 1, 'one send, through `send`');
  assert.match(r, /const answer = \(resolution: 'ratified' \| 'rejected'\) => \{[\s\S]{0,80}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = reviewArg\(id, hash, resolution, note, nonce\);\s*if \(!arg\) return;[\s\S]{0,40}send\(bridge, arg\)/);
  assert.match(r, /const ratify = \(\) => \{[\s\S]{0,40}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = ratifyArg\(e, nonce\);\s*if \(!arg\) return;\s*run\(send\(bridge, arg\)/);
  // Spec 138b §19.9 item 6: a staged change is ratified from its own button alone, with its nonce.
  assert.match(r, /const ratifyStaged = \(\) => \{[\s\S]{0,40}const nonce = armed\.take\(\);\s*if \(!nonce\) return;\s*const arg = stagedRatifyArg\(e, nonce\);\s*if \(!arg\) return;\s*run\(send\(bridge, arg\)/);
  assert.equal([...r.matchAll(/onClick=\{ratifyStaged\}/g)].length, 1, 'one Ratify button for a staged change');
  for (const effect of r.split('useEffect(').slice(1).map((e) => e.split('}, [')[0]!)) assert.doesNotMatch(effect, /workAct|send\(bridge/, 'an effect never acts');
  // The note is the operator's: it starts empty and only their typing sets it.
  assert.match(r, /const \[note, setNote\] = useState\(''\);/);
  assert.deepEqual([...r.matchAll(/setNote\(([^)]*\)?)\)/g)].map((m) => m[1]), ['e.target.value']);
});
