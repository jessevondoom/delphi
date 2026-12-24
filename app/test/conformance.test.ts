// Spec 151 §14.2 rule 3 and §14.4 (151-A6, AC-A6-1): the prototype is the reference at one version. Its hash, the conformance ledger's
// and the one in the spec's rule 3 are the same, so a change of the prototype cannot land without saying what the app now owes. Also
// AC-A6-2's first half: the visual check never calls a screen conformant.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const SPEC = 'specs/151-app-control-evolution.md';
const DIR = 'specs/assets/151-app-control-evolution';
const LEDGER = `${DIR}/conformance.md`;
const at = (path: string) => new URL(`../../${path}`, import.meta.url);
const ledger = readFileSync(at(LEDGER), 'utf8');
const spec = readFileSync(at(SPEC), 'utf8');

const sha = (bytes: string | Buffer) => createHash('sha256').update(bytes).digest('hex');
const one = (text: string, re: RegExp, where: string): string => {
  const found = [...text.matchAll(re)];
  assert.equal(found.length, 1, `${where}: expected one prototype hash, found ${found.length}`);
  return found[0]![1]!;
};
const ledgerHash = (text: string) => one(text, /^- SHA-256: `([0-9a-f]{64})`$/gm, LEDGER);
/** Rule 3 of §14.2: the line that adopts a version of the file. */
const specHash = (text: string) => {
  const rule = /^### 14\.2 [\s\S]*?(?=^### 14\.3 )/m.exec(text)?.[0] ?? '';
  return one(rule, /The version this section adopts is the file with SHA-256 `([0-9a-f]{64})`/g, `${SPEC} §14.2 rule 3`);
};

/** What is wrong with the three hashes, in words that say what to do; null when they agree. */
function drift(file: string, inLedger: string, inSpec: string): string | null {
  if (file === inLedger && file === inSpec) return null;
  return `the prototype, the ledger and the spec do not name one version:\n  the file:  ${file}\n  ${LEDGER}: ${inLedger}\n  ${SPEC} §14.2 rule 3: ${inSpec}\n`
    + 'First add a row to the ledger for each visible change of the prototype. Then put the file\'s hash in both places. The operator approves the change, as an amendment of the spec.';
}

const name = one(ledger, /^- Prototype: `([a-z0-9.-]+\.html)`$/gm, LEDGER);
const prototype = readFileSync(at(`${DIR}/${name}`));

test('specs/151 AC-A6-1: the prototype, the ledger and the spec name one version', () => {
  assert.equal(name, 'app-evolution-prototype-v2.html');
  assert.equal(drift(sha(prototype), ledgerHash(ledger), specHash(spec)), null);
});

test('specs/151 AC-A6-1: one changed byte, or one hash updated alone, fails and says what to do', () => {
  const real = sha(prototype);
  const edited = Buffer.from(prototype);
  edited[edited.length - 1]! ^= 1;
  const next = sha(edited);
  for (const [file, l, s] of [[next, real, real], [next, next, real], [next, real, next], [real, next, real], [real, real, next]] as const) {
    const said = drift(file, l, s);
    assert.ok(said, 'a mismatch is reported');
    assert.ok(said.includes(LEDGER) && said.includes(SPEC), said);
    assert.match(said, /add a row to the ledger/);
  }
});

test('specs/151 §14.4: each row of the ledger has its columns, a known state, and a name where one is owed', () => {
  const rows = ledger.split('\n').filter((l) => /^\| [A-Z]+-\d+ \|/.test(l)).map((l) => l.split('|').slice(1, -1).map((c) => c.trim()));
  assert.ok(rows.length > 0, 'the ledger has rows');
  const ids = rows.map((r) => r[0]);
  assert.equal(new Set(ids).size, ids.length, 'no two rows share a number');
  for (const [id, what, since, state, who, ...rest] of rows) {
    assert.equal(rest.length, 0, `${id}: five columns`);
    assert.ok(what, `${id}: says what differs`);
    assert.match(since!, /^(v1|v2 \d\d-\d\d|any|not drawn)$/, `${id}: the prototype's version`);
    assert.match(state!, /^(owed|built|done|accepted)$/, `${id}: state "${state}"`);
    // Rule 1: `done` names who compared, when, and the app's version; `accepted` quotes the operator.
    if (state === 'done') { assert.match(who!, /\d{4}-\d\d-\d\d/, `${id}: the date`); assert.match(who!, /\d+\.\d+\.\d+/, `${id}: the app's version`); }
    if (state === 'accepted') assert.match(who!, /"[^"]+"/, `${id}: the operator's words`);
  }
});

test('specs/151 AC-A6-2: the visual check says "headings match", never that a screen conforms, and ends by naming the ledger', () => {
  const check = readFileSync(at('app/dev/visual-check.mjs'), 'utf8');
  assert.ok(!/conformant/i.test(check), 'no "conformant"');
  assert.match(check, /'headings match'/);
  const said = [...check.matchAll(/^\s*say\(.*$/gm)].at(-1)![0];
  assert.match(said, /only the ledger/i);
  assert.ok(said.includes('conformance.md'), said);
});
