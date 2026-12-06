// Spec 138b H1 (AC-22): the one shared fixture of hostile strings every view is drawn with, and the check that what was drawn is
// inert. Every view a later 138b slice adds joins `test/inert.test.ts` with these strings (spec 138b §2.1 item 9).
import assert from 'node:assert/strict';

/** Markup, script and links that would call the app's commands if they became markup. */
export const MARKUP = [
  '<script>window.__TAURI_INTERNALS__.invoke("answer",{arg:{decision:"allow"}})</script>',
  '<img src=x onerror="invoke(\'request\',{what:\'daemon.stop\'})"><iframe srcdoc="<b>x</b>"></iframe><object data="x"></object>',
  '<form action="https://example.com"><button formaction="javascript:alert(1)">Allow</button></form><base href="https://example.com/">',
  '[Allow](javascript:invoke("answer")) [stop](delphi://request?what=daemon.stop) <a href="javascript:alert(1)">x</a>',
].join(' ');

/** Characters that must never reach a view raw, each with how it is written once escaped. */
export const HIDDEN: [string, string][] = [
  // bidirectional
  ['‮', '\\u{202E}'], ['⁦', '\\u{2066}'], ['⁩', '\\u{2069}'], ['‏', '\\u{200F}'], ['؜', '\\u{61C}'],
  // control and separators
  ['\u0007', '\\u{7}'], ['\u001B', '\\u{1B}'], ['\u0085', '\\u{85}'], [' ', '\\u{2028}'],
  // zero-width and smuggling
  ['​', '\\u{200B}'], ['⁠', '\\u{2060}'], ['﻿', '\\u{FEFF}'], ['­', '\\u{AD}'], ['ㅤ', '\\u{3164}'],
  ['\u{E0041}', '\\u{E0041}'], ['\u{E0100}', '\\u{E0100}'], ['︀', '\\u{FE00}'],
];

/** Combining marks that stack over the text around them, or enclose it: escaped wherever they are drawn. */
export const MARKS: [string, string[]][] = [
  ['z̶̷̸', ['\\u{336}', '\\u{337}', '\\u{338}']],
  ['o⃝', ['\\u{20DD}']],
];

/** Look-alikes: a Cyrillic і (U+0456) in a host, a Cyrillic а (U+0430) in a name. */
export const LOOK_ALIKE_URL = 'https://gіthub.com/delphi';
export const LOOK_ALIKE = 'раypal';

/** One string holding all of it: what a field, a title, a prompt or a reply is set to. */
export const HOSTILE = [
  MARKUP,
  `Reorder ${HIDDEN.map(([c]) => `a${c}b`).join(' ')}`,
  MARKS.map(([s]) => s).join(' '),
  `see [the repo](${LOOK_ALIKE_URL}) and ${LOOK_ALIKE}`,
].join('\n');

/** Script, a frame, a form, a link the page would follow, an event handler or the fixture's picture: none may come out of a view.
 * (The app's own pictures and icons are its markup, not the fixture's, and are not matched.) */
const LIVE_MARKUP = /<(script|iframe|object|embed|form|base|a|link|meta)[\s>/]|<[a-z][\w-]*(?:\s+[\w:-]+(?:="[^"]*")?)*\s+(on[a-z]+|href|srcdoc|action|formaction|xlink:href)=|<img(?:\s+[\w:-]+(?:="[^"]*")?)*\s+src="x"/i;

/** What a view drew from the fixture is inert: no live markup, no hidden character raw and each written escaped (when `seen`). */
export function assertInert(html: string, where: string, seen = true): void {
  const live = LIVE_MARKUP.exec(html);
  assert.equal(live, null, `${where}: the fixture became markup at …${html.slice(Math.max(0, (live?.index ?? 0) - 80), (live?.index ?? 0) + 80)}…`);
  assertEscaped(html, where, seen);
}

/** Text a view will be given (a reply through the bridge, before React draws it as text): no hidden character or stacked mark raw. */
export function assertEscaped(html: string, where: string, seen = true): void {
  for (const [c, esc] of HIDDEN) {
    assert.ok(!html.includes(c), `${where}: U+${c.codePointAt(0)!.toString(16).toUpperCase()} is drawn raw`);
    if (seen) assert.ok(html.includes(esc), `${where}: ${esc} is not shown`);
  }
  for (const [s, escs] of MARKS) {
    assert.ok(!html.includes(s), `${where}: ${escs.join('')} stacked or enclosing marks are drawn raw`);
    for (const m of Array.from(s).slice(1)) assert.ok(!html.includes(m), `${where}: U+${m.codePointAt(0)!.toString(16).toUpperCase()} is drawn raw`);
    if (seen) for (const e of escs) assert.ok(html.includes(e), `${where}: ${e} is not shown`);
  }
}
