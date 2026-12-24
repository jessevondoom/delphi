import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureProjects } from '../src/bridge.ts';
import {
  INSTALL_COMMAND, REGISTER_COMMAND, selfInstallCommand, tokenWords,
} from '../src/daemons.ts';
import type { ProjectList } from '../src/projects.ts';
import { Start } from '../src/screens/Start.tsx';

const list = (lines: ProjectList['lines'], program?: ProjectList['program']): ProjectList => ({ lines, more: 0, last: null, held: true, current: null, program });
const start = (l: ProjectList | null, extra: Partial<Parameters<typeof Start>[0]> = {}) => renderToStaticMarkup(<Start list={l} strip={null} say="" focus={null} open={null} mac update={null} onPick={() => {}} {...extra} />);

test('the counts are words, tokens and never dollars', () => {
  assert.deepEqual([1, 999, 1000, 12_300, 1_250_000].map(tokenWords), ['1 token', '999 tokens', '1k tokens', '12.3k tokens', '1.3M tokens']);
});

test('spec 151 §14.6 item 7: with no project the start screen says how to add one, and how to get Delphi', () => {
  const empty = start(list([]));
  assert.ok(empty.includes('No project yet') && empty.includes(REGISTER_COMMAND) && empty.includes(INSTALL_COMMAND));
  assert.equal((empty.match(/>Copy command</g) ?? []).length, 2, 'a copy button for each command');
  assert.match(INSTALL_COMMAND, /releases\/latest\/download\/install\.sh \| sh$/);
  // With `delphi` installed there is nothing to install, and with a project nothing to add; while the list is read it says only that.
  assert.ok(!start(list([], { installed: true, bundled: null })).includes(INSTALL_COMMAND));
  assert.ok(!start(list(fixtureProjects('3'))).includes('Copy command'));
  assert.match(start(null), /Reading the projects…/);
  // A release a running Delphi names: the command to copy, and nothing that installs it.
  const update = start(list(fixtureProjects('3')), { update: '9.9.9' });
  assert.ok(update.includes('Update to v9.9.9 available') && update.includes('delphi update'));
});

test('nothing on the start screen moves, and the reduce-motion rule says so (AC-10)', () => {
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const from = css.indexOf('/* The start screen and the switcher');
  const block = css.slice(from, css.indexOf('@media print', from));
  const outsideMotion = block.replace(/@media \(prefers-reduced-motion: reduce\)[^\n]*/g, '');
  assert.ok(!/@keyframes|animation\s*:|transition\s*:/.test(outsideMotion), 'no animation or transition is declared for it');
  assert.match(block, /@media \(prefers-reduced-motion: reduce\) \{ \.start \*, \.switcher \*[^}]*animation: none !important; transition: none !important/);
  const html = start(list(fixtureProjects('odd')));
  assert.ok(!/style="[^"]*(animation|transition)/.test(html) && !/class="[^"]*(spin|pulse|blink)/.test(html));
});

test('with no installed delphi and a bundled one, the empty state names its self-install command (spec 122 AC-11)', () => {
  const bundled = '/Applications/Delphi.app/Contents/Resources/delphi';
  const html = start(list([], { installed: false, bundled }));
  assert.ok(html.includes('Install the delphi command'));
  assert.ok(html.includes(`&quot;${bundled}&quot; self-install`));
  assert.equal((html.match(/>Copy command</g) ?? []).length, 3, 'a copy button for each command');
  // An installed delphi, or no bundled copy: no offer.
  for (const program of [{ installed: true, bundled }, { installed: false, bundled: null }, undefined]) {
    assert.ok(!start(list([], program)).includes('Install the delphi command'));
  }
  // A path a shell would read inside double quotes is single-quoted; a relative one is not offered.
  assert.equal(selfInstallCommand({ installed: false, bundled: '/a b/$x/delphi' }), "'/a b/$x/delphi' self-install");
  assert.equal(selfInstallCommand({ installed: false, bundled: 'delphi' }), null);
  // A control character, DEL or a line or paragraph separator in the path: no command is offered (V3-14).
  for (const odd of ['\n', '\u007f', '\u2028', '\u2029']) {
    assert.equal(selfInstallCommand({ installed: false, bundled: `/a${odd}b/delphi` }), null, JSON.stringify(odd));
  }
});

