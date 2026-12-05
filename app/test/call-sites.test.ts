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
const CONTROL_SITES: string[] = ['requests.ts', 'screens/Start.tsx', 'screens/Work.tsx'];
/** The bridge's own plumbing: the interface, the sample bridge and the app's `invoke` of the command. */
const PLUMBING = ['bridge.ts', 'bridge-app.ts'];

test('spec 138a AC-5 answer and control commands are called only from Card.tsx and the named Stop, Stop all, Stop workspace and composer buttons', () => {
  const all = files(SRC);
  assert.ok(all.length > 30 && all.some((f) => f.name === 'screens/Card.tsx'), 'the window\'s files were read');
  const answers: string[] = [];
  const controls: string[] = [];
  for (const { name, text } of all) {
    // A call of the bridge's answer, by any name the bridge goes by in the window (`bridge.answer(`, `b.answer(`, `bridge?.answer(`,
    // `['answer'](`), or an `invoke` of the command by name.
    const calls = [...text.matchAll(/\.\s*answer\s*\(|\[\s*['"`]answer['"`]\s*\]|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]answer['"`]/g)].length;
    if (calls) answers.push(name);
    // The daemon's method is never named in the window: only the bridge's Rust side does.
    assert.ok(!/['"`](app\.approval_resolve|approval\.resolve|app\.task_cancel|app\.daemon_stop|daemon\.shutdown)['"`]/.test(text), `${name} names a daemon method`);
    // A control is the request the bridge knows as `task.cancel` or `daemon.stop`.
    if (/['"`](task\.cancel|daemon\.stop)['"`]/.test(text)) controls.push(name);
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
  // In the Work view (L1), the two sends are the Stop and Stop all handlers, through the frame's `send`; it never stops the daemon.
  const work = all.find((f) => f.name === 'screens/Work.tsx')!.text;
  assert.equal([...work.matchAll(/['"`]task\.cancel['"`]/g)].length, 2);
  assert.match(work, /const stop = \(id: string\) => \{[\s\S]{0,200}send\(\{ what: 'task\.cancel', arg \}\)/);
  assert.match(work, /const stopAll = \(\) => \{[\s\S]{0,200}send\(\{ what: 'task\.cancel', arg: \{ all: true \} \}\)/);
  assert.ok(!/['"`]daemon\.stop['"`]/.test(work), 'the Work view never stops the daemon');
  // In the card view, the one call is in the click handler that the guard opens.
  const card = all.find((f) => f.name === 'screens/Card.tsx')!.text;
  assert.equal([...card.matchAll(/\bbridge\.answer\(/g)].length, 1);
  assert.match(card, /const send = \(d: Decision\) => \{[\s\S]{0,200}guard\.current\?\.accepts\(\)[\s\S]{0,200}bridge\.answer\(answerArg\(card, d, reason\)\)/);
  // The renderers of text the operator did not type never hold the bridge's answer or a control.
  for (const r of ['Rich.tsx', 'md.ts', 'diagram.ts', 'mermaid-load.ts', 'DocView.tsx', 'EncyParts.tsx', 'screens/Encyclopedia.tsx', 'screens/Memory.tsx', 'screens/Activity.tsx', 'inert.ts', 'card.ts']) {
    const text = all.find((f) => f.name === r)?.text ?? '';
    assert.ok(text, `${r} was read`);
    assert.ok(!answers.includes(r) && !controls.includes(r), `${r} sends an answer or a control`);
  }
});
