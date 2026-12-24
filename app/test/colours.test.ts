// Spec 151 §15.2 item 1 (erratum 151-A6-E1, AC-A6-11): the window's colours are the prototype's. What is expected is read from the
// prototype and from the spec's own table, never copied here. Then the contrast of what the stylesheet draws is computed from the
// stylesheet itself: words at 4.5 to 1, marks and focus lines at 3 to 1, in dark and in light, tints and transparency included.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { BUILT_IN, colorOf, fillOf } from '../src/avatar.ts';

const file = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const bare = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const CSS = bare(file('app/src/theme.css'));
const PROTOTYPE = bare(file('specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html'));
const SPEC = file('specs/151-app-control-evolution.md');

type Mode = 'dark' | 'light';
type Tokens = Record<string, string>;
const MODES: Mode[] = ['dark', 'light'];
/** One way to write a value: `#FFF` or `#ffffff`, `0.5` or `.5`. */
const plain = (v: string) => v.trim().toLowerCase().replace(/\s+/g, ' ').replace(/(^|[ (,])0\./g, '$1.');
/** The tokens a block sets, by its opening words. */
const block = (css: string, opening: string): Tokens => {
  const at = css.indexOf(opening);
  assert.ok(at >= 0, `no block "${opening}"`);
  return Object.fromEntries([...css.slice(at, css.indexOf('}', at)).matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1]!, plain(m[2]!)]));
};
const DARK = ':root {', PINNED = ":root[data-theme='light'] {", SYSTEM = ":root:not([data-theme='dark']) {";
const APP = { dark: block(CSS, DARK), light: block(CSS, PINNED) };
const THEIRS = { dark: block(PROTOTYPE, ':root {'), light: block(PROTOTYPE, 'html[data-theme="light"] {') };
/** A token's value in a mode, following `var()`: light sets only what differs. */
const value = (app: Record<Mode, Tokens>, mode: Mode, name: string): string => {
  const v = (mode === 'light' ? app.light[name] : undefined) ?? app.dark[name];
  assert.ok(v, `${name} is not defined`);
  const to = /^var\((--[\w-]+)\)$/.exec(v);
  return to ? value(app, mode, to[1]!) : v;
};
const ours = (mode: Mode, name: string) => value(APP, mode, name);

/** The table of §15.2: | token | mode | the prototype's | its ratio | used | ratio | ground |. */
const TABLE = [...SPEC.matchAll(/^\s*\| `(--[\w-]+)`(?: \(new\))? \| (dark|light) \| `(#[0-9A-F]{6})` \| ([\d.]+) \| `(#[0-9A-F]{6})`[^|]*\| ([\d.]+) \|/gm)]
  .map(([, token, mode, theirs, , used, ratio]) => ({ token: token!, mode: mode as Mode, theirs: plain(theirs!), used: plain(used!), ratio: Number(ratio) }));
const row = (token: string, mode: Mode) => TABLE.find((r) => r.token === token && r.mode === mode);

const FONTS = ['--mono', '--sans', '--display']; // The families: `fonts.test.ts`.
/** The tokens only the app has, and the token each takes (§15.2). */
const TAKES: Tokens = { '--text2': '--text', '--note-fg': '--text', '--line2': '--field-border', '--sel': '--hover', '--note-bg': '--badge-bg', '--primary-bg': '--text', '--primary-fg': '--bg' };
/** The ones §15.2 leaves as they were. */
const KEPT: Record<Mode, Tokens> = {
  dark: { '--eye': '#ffffff', '--ink': '#141210', '--gold': '#facc15', '--ok-bg': '#14532d', '--ok-fg': '#dcfce7', '--warn-bg': '#7c2d12', '--warn-fg': '#ffedd5' },
  light: { '--eye': '#0f172a', '--ink': '#1c1917', '--gold': '#a16207', '--ok-bg': '#dcfce7', '--ok-fg': '#14532d', '--warn-bg': '#ffedd5', '--warn-fg': '#7c2d12' },
};
/** A tag's, a button's and a notice's tint and border, and the line under a link: one shade in both modes (ledger AL-7, AL-8). That each
 * is the prototype's is read from its rules below. */
const TINTS = ['--red-tint', '--amber-tint', '--live-tint', '--blue-tint'];
const GLOW: Record<Mode, number> = { dark: 0.18, light: 0.16 };

test('specs/151 AC-A6-11: every token has the prototype\'s value, or the one the spec gives it', () => {
  assert.equal(TABLE.length, 7, 'the seven shades of the spec\'s table were read');
  assert.deepEqual(block(CSS, SYSTEM), APP.light, 'light from the system and light pinned are the same');
  const shared = Object.keys(APP.dark).filter((t) => t in THEIRS.dark && !FONTS.includes(t));
  for (const t of ['--bg', '--side', '--panel', '--inset', '--field-bg', '--field-border', '--field-shadow', '--hover', '--line', '--text', '--muted', '--dim', '--live', '--red', '--amber', '--blue', '--badge-bg']) assert.ok(shared.includes(t), `${t} is one both name`);
  for (const mode of MODES) {
    for (const t of shared) {
      const given = row(t, mode);
      if (given) assert.equal(given.theirs, THEIRS[mode][t], `${t} ${mode}: the table's prototype shade is the prototype's`);
      assert.equal(ours(mode, t), given?.used ?? THEIRS[mode][t], `${t} in ${mode}`);
    }
    for (const plainToken of ['--red', '--amber', '--live', '--blue']) {
      const ink = `${plainToken}-ink`;
      assert.equal(ours(mode, ink), row(ink, mode)?.used ?? THEIRS[mode][plainToken], `${ink} in ${mode}`);
    }
    for (const [t, from] of Object.entries(TAKES)) assert.equal(ours(mode, t), ours(mode, from), `${t} takes ${from} in ${mode}`);
    for (const [t, v] of Object.entries(KEPT[mode])) assert.equal(ours(mode, t), v, `${t} in ${mode} does not change`);
    const blue = [1, 3, 5].map((i) => parseInt(THEIRS[mode]['--blue']!.slice(i, i + 2), 16)).join(', ');
    assert.equal(ours(mode, '--focus-ring'), plain(`rgba(${blue}, ${GLOW[mode]})`), `the glow is the prototype's blue in ${mode}`);
  }
  // No token beside these, so a new one has to say where its colour comes from.
  const known = new Set([...shared, ...FONTS, ...Object.keys(TAKES), ...Object.keys(KEPT.dark), ...TINTS, '--red-ink', '--amber-ink', '--live-ink', '--blue-ink', '--focus-ring']);
  assert.deepEqual([...Object.keys(APP.dark), ...Object.keys(APP.light)].filter((t) => !known.has(t)), []);
  assert.deepEqual(TINTS.filter((t) => t in APP.light), [], 'a tint is the same in light');
});

// ---- Colours written outside the tokens ----

type Rule = { sel: string; at: string; set: Tokens };
/** Every rule of a stylesheet, with the at-rule around it, without the token blocks. */
const rulesOf = (css: string): Rule[] => {
  const out: Rule[] = [];
  const walk = (text: string, at: string) => {
    for (let i = 0; i < text.length;) {
      const open = text.indexOf('{', i);
      if (open < 0) return;
      let depth = 1, end = open + 1;
      for (; depth && end < text.length; end++) depth += text[end] === '{' ? 1 : text[end] === '}' ? -1 : 0;
      const head = text.slice(i, open).trim().replace(/\s+/g, ' '), body = text.slice(open + 1, end - 1);
      if (body.includes('{')) walk(body, `${at} ${head}`.trim());
      else if (!head.startsWith(':root')) out.push({ sel: head, at, set: Object.fromEntries(body.split(';').map((d) => d.trim()).filter(Boolean).map((d) => [d.slice(0, d.indexOf(':')).trim(), d.slice(d.indexOf(':') + 1).trim()])) });
      i = end;
    }
  };
  walk(css, '');
  return out;
};
const RULES = rulesOf(CSS);
const LITERAL = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\([^)]*\)|(?<![\w-])(?:white|black|red|green|blue|yellow|orange|purple|gr[ae]y|silver|navy|teal|gold|pink|brown|cyan|magenta)(?![\w-])/gi;
/** What a rule may write itself (§15.2, "Colours written outside the tokens"): shadows, the waiting ring, print; else what is not one of these. */
const strays = (rules: Rule[]): string[] => rules.flatMap(({ sel, at, set }) => Object.entries(set).flatMap(([prop, v]) => {
  const found = v.replace(/var\([^()]*\)/g, '').match(LITERAL) ?? [];
  if (!found.length || at.startsWith('@media print')) return [];
  if (prop === 'box-shadow' && at === '@keyframes bdg-ring' && found.every((c) => /^rgba\(250, 204, 21, /.test(c))) return [];
  // A shadow, and the prototype's own dark behind a sheet, are black at some strength.
  if ((prop === 'box-shadow' || (sel === '.sheet-backdrop' && prop === 'background')) && found.every((c) => /^rgba\(0, 0, 0, [\d.]+\)$/.test(c))) return [];
  return [`${sel} { ${prop}: ${v} }`];
}));

test('specs/151 AC-A6-11: no colour is written outside the tokens but shadows, the waiting ring, print, the lockup and the agents\'', () => {
  assert.deepEqual(strays(RULES), []);
  assert.equal(strays(rulesOf('.x { color: #38bdf8; } .y { border: 1px solid rgba(0, 0, 0, .2); } .z { background: white; } .bdg-ring { box-shadow: 0 0 1px #000; }')).length, 4, 'a stray one is seen');
  // The dark behind a sheet is the prototype's.
  assert.equal(plain(RULES.find((r) => r.sel === '.sheet-backdrop')!.set.background!), plain(/\.sheet-backdrop \{[^}]*background: ([^;]+);/.exec(PROTOTYPE)![1]!));
  const code = (readdirSync(new URL('../src', import.meta.url), { recursive: true }) as string[]).filter((f) => /\.tsx?$/.test(f));
  assert.ok(code.length > 50, 'the sources were read');
  for (const f of code) {
    // Comments are not drawn; `#1048` in one is a pull request.
    const src = file(`app/src/${f}`).replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|\s)\/\/.*$/gm, '');
    const found = (src.match(/#[0-9a-f]{8}\b|#[0-9a-f]{6}\b|['"`]#[0-9a-f]{3,4}['"`]|\b(?:rgba?|hsla?|oklch|oklab)\(|(?:color|background|backgroundColor|borderColor|fill|stroke)\s*[:=]\s*['"](?!none|transparent|inherit|currentColor)[a-z]+['"]/gi) ?? []);
    if (f === 'avatar.ts' || f === 'components/Chrome.tsx') { assert.ok(found.length > 0, `${f}: the agents' colours and the lockup's are seen`); continue; }
    assert.deepEqual(found, [], `${f} names a colour itself`);
  }
  // A token used is a token defined: a slip would draw nothing and fail nothing.
  const local = new Set(['--c', '--tag-ground']);
  for (const [f, src] of [['theme.css', CSS], ...code.map((f) => [f, file(`app/src/${f}`)] as const)] as const) {
    for (const [, t] of src.matchAll(/var\((--[\w-]+)/g)) assert.ok(t! in APP.dark || local.has(t!), `${f}: ${t} is not a token`);
  }
});

test('specs/151 AC-A6-11: a red, amber, green or blue word takes the -ink token', () => {
  const PLAIN = /var\(--(red|amber|live|blue|gold)\)/;
  assert.deepEqual(RULES.filter((r) => PLAIN.test(r.set.color ?? '') && !r.sel.startsWith('.fixture-banner')).map((r) => r.sel), []);
  for (const f of (readdirSync(new URL('../src', import.meta.url), { recursive: true }) as string[]).filter((x) => x.endsWith('.tsx'))) assert.ok(!/color: 'var\(--(red|amber|live|blue|gold)\)'/.test(file(`app/src/${f}`)), f);
  assert.equal(RULES.find((r) => r.sel.startsWith('.field:focus'))?.set['border-color'], 'var(--blue-ink)', 'the border that marks the focus');
  assert.match(RULES.find((r) => r.sel === '.at-option.active')!.set['box-shadow']!, /var\(--blue-ink\)$/, 'the bar that marks the picked line');
  assert.deepEqual(RULES.find((r) => r.sel === '::placeholder')?.set, { color: 'var(--dim)', opacity: '1' }, 'a field\'s hint is not the browser\'s own grey');
  // Two grounds where a word would fall short: a tag on a raised row keeps the card's ground, and a role's tint has no `--dim` on it.
  const raised = RULES.filter((r) => r.set['--tag-ground'] === 'var(--panel)');
  assert.equal(raised.length, 1);
  for (const part of ['.card.link', '.related-card', '.split-row', '.skill-card', ':hover', '.on', '.table tr.on']) assert.ok(raised[0]!.sel.includes(part), `${part} keeps the tag's ground`);
  for (const t of ['.tag.red, .chip.warn', '.tag.amber', '.tag.green, .chip.ok', '.tag.blue']) assert.match(RULES.find((r) => r.sel === t)!.set.background!, /8%, var\(--tag-ground, transparent\)\)$/, t);
  assert.equal(RULES.find((r) => r.sel === '.card.tint .time')?.set.color, 'var(--muted)');
  assert.equal(RULES.find((r) => r.sel === '.cap-check.no')?.set.opacity, undefined, 'the "no" mark is not half transparent');
});

/** `rgba(r, g, b, a)` as the prototype writes it, or a token of `theme.css` mixed with nothing: its shade and its strength. */
const strength = (v: string): string => {
  const rgba = /rgba\((\d+), ?(\d+), ?(\d+), ?([\d.]+)\)/.exec(v);
  if (rgba) return `${rgba.slice(1, 4).join(' ')} at ${Number(rgba[4])}`;
  const mix = /color-mix\(in srgb, var\((--[\w-]+)\) ([\d.]+)%, (?:transparent|var\(--tag-ground, transparent\))\)/.exec(v);
  assert.ok(mix, `not a tint: ${v}`);
  return `${[1, 3, 5].map((i) => parseInt(ours('light', mix[1]!).slice(i, i + 2), 16)).join(' ')} at ${Number(mix[2]) / 100}`;
};

test('specs/151 AL-7, AL-8: the tint and border of a tag, a button and a notice, and the line under a link, are the prototype\'s', () => {
  const theirs = rulesOf(/<style>([\s\S]*?)<\/style>/.exec(PROTOTYPE)![1]!);
  const rule = (rules: Rule[], sel: string) => { const r = rules.find((x) => x.sel === sel); assert.ok(r, sel); return r.set; };
  // Ours, theirs, and what of the rule is compared.
  for (const [mine, proto, ...props] of [
    ['.tag.red, .chip.warn', '.tag.red', 'background', 'border'], ['.tag.amber', '.tag.amber', 'background', 'border'],
    ['.tag.green, .chip.ok', '.tag.green', 'background', 'border'], ['.tag.blue', '.tag.blue', 'background', 'border'],
    ['.btn.danger', '.btn.danger', 'border'], ['.btn.good', '.btn.good', 'border'], ['.red-banner', '.red-banner', 'background', 'border'],
    ['.answer-card.tier-red', '.daemon-card-inline', 'border'],
    ['.md-link', '.inapp-link', 'text-decoration-color'], ['.md-link.no-page', '.red-link', 'text-decoration-color'],
  ] as const) {
    for (const p of props) {
      const of = (set: Tokens) => set[p] ?? set[`${p}-color`]!;
      assert.equal(strength(of(rule(RULES, mine))), strength(of(rule(theirs, proto))), `${mine}: ${p}`);
    }
  }
  // A link: its words in the readable shade, the prototype's dashed line, weight and offset, solid under the pointer.
  const link = rule(RULES, '.md-link'), missing = rule(RULES, '.md-link.no-page'), inapp = rule(theirs, '.inapp-link');
  assert.equal(link.color, 'var(--blue-ink)');
  assert.equal(missing.color, 'var(--red-ink)');
  // Apart, as in the prototype: an older WebKit drops the whole of `underline dashed`.
  assert.deepEqual([link['text-decoration'], link['text-decoration-style']], [inapp['text-decoration'], inapp['text-decoration-style']]);
  assert.deepEqual([missing['text-decoration'], missing['text-decoration-style']], [undefined, undefined], 'red keeps the line');
  assert.equal(link['font-weight'], inapp['font-weight']);
  assert.equal(link['text-underline-offset'], inapp['text-underline-offset']);
  assert.deepEqual(rule(RULES, '.md-link:hover'), rule(theirs, '.inapp-link:hover'));
  assert.equal(RULES.find((r) => r.at.startsWith('@media print') && r.sel === '.md-link, .md-link.no-page')?.set.color, 'inherit', 'on paper both are the text\'s colour');
});

// ---- Contrast ----

type Rgb = [number, number, number];
const hex = (s: string): Rgb => { assert.match(s, /^#[0-9a-f]{6}$/i, `not a shade: ${s}`); return [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16)) as Rgb; };
const over = (top: Rgb, strength: number, under: Rgb): Rgb => top.map((v, i) => v * strength + under[i]! * (1 - strength)) as Rgb;
const lum = (c: Rgb): number => { const [r, g, b] = c.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!; };
const ratio = (a: Rgb, b: Rgb): number => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x! + 0.05) / (y! + 0.05); };

type App = Record<Mode, Tokens>;
const shade = (app: App, mode: Mode, name: string): Rgb => hex(value(app, mode, name));
/** What a declared colour draws over a ground: a token, `transparent`, or a mix of tokens (one mixed with `transparent` lets the ground through). */
const drawn = (app: App, mode: Mode, v: string, ground: Rgb): Rgb | null => {
  const mix = /^color-mix\(in srgb, (.+?) ([\d.]+)%, (.+)\)$/.exec(v);
  if (mix) { const [top, under] = [drawn(app, mode, mix[1]!, ground), drawn(app, mode, mix[3]!, ground)]; return top && under && over(top, Number(mix[2]) / 100, under); }
  if (v === 'transparent' || v === 'none' || /^var\(--tag-ground, transparent\)$/.test(v)) return ground;
  const token = /^var\((--[\w-]+)\)$/.exec(v);
  return token && token[1] !== '--c' ? shade(app, mode, token[1]!) : null;
};
/** The grounds a page, a card, a box, a field, a row under the pointer and a badge are. */
const GROUNDS = ['--bg', '--side', '--panel', '--inset', '--field-bg', '--hover', '--sel', '--badge-bg', '--note-bg'];
const ROLES = Object.keys(BUILT_IN.roles);

/** Every pair of the window that is too faint, in words. */
const tooFaint = (app: App, name = (role: string, light: boolean) => colorOf(null, role, light)): string[] => {
  const out: string[] = [];
  const need = (what: string, least: number, ink: Rgb, ground: Rgb) => { const r = ratio(ink, ground); if (r < least) out.push(`${what}: ${r.toFixed(2)} to 1, needs ${least}`); };
  for (const mode of MODES) {
    const on = (t: string) => shade(app, mode, t);
    // Words on a plain ground. A blue word is never on a badge's ground, where light would give it 4.44.
    for (const g of GROUNDS) {
      for (const ink of ['--text', '--text2', '--muted', '--dim', '--red-ink', '--amber-ink', '--live-ink', '--warn-fg', '--blue-ink']) {
        if (ink === '--blue-ink' && ['--badge-bg', '--note-bg'].includes(g)) continue;
        need(`${mode}: ${ink} on ${g}`, 4.5, on(ink), on(g));
      }
      // Marks: the lines that show the focus, the bar of the picked line, and the dots and rings of a state.
      for (const mark of ['--text2', '--blue-ink', '--muted', '--live', '--red', '--amber']) need(`${mode}: the mark ${mark} on ${g}`, 3, on(mark), on(g));
    }
    for (const g of ['--bg', '--panel']) need(`${mode}: the handoff's dot on ${g}`, 3, on('--blue'), on(g));
    // Every rule that sets both a word's colour and its ground, or a tint: whatever is added is measured. A tag keeps the card's
    // ground on a raised row (`--tag-ground`), so the page and the card are the grounds a tint is drawn over.
    let measured = 0;
    for (const { sel, at, set } of RULES) {
      if (at.startsWith('@media print') || !set.color || !(set.background || set['background-color'])) continue;
      for (const g of ['--bg', '--panel']) {
        const ground = drawn(app, mode, set.background ?? set['background-color']!, on(g));
        const ink = drawn(app, mode, set.color, on(g));
        if (!ground || !ink) { assert.ok(/var\(--c\b/.test(set.background ?? '') || set.color === 'inherit', `${sel}: its colours could not be read`); continue; }
        need(`${mode}: ${sel} over ${g}`, 4.5, ink, ground);
        measured++;
      }
    }
    assert.ok(measured > 60, `the rules were read (${measured})`);
    // Words inside a tinted box whose rule does not set them.
    const tint = (t: string, part: number) => over(on(t), part, on('--panel'));
    for (const ink of ['--text', '--text2', '--muted']) need(`${mode}: ${ink} on the gold card`, 4.5, on(ink), tint('--gold', 0.10));
    need(`${mode}: a quoted passage`, 4.5, on('--text'), tint('--gold', 0.38));
    // The sidebar's icons are drawn at 85%.
    need(`${mode}: a sidebar icon`, 3, over(on('--muted'), 0.85, on('--side')), on('--side'));
    // The agents: each name on every ground one is drawn on, and what stands on a role's own tint (a Council's cards).
    for (const role of ROLES) {
      const light = mode === 'light', own = hex(name(role, light));
      const card = over(hex(fillOf(null, role, light)), 0.08, on('--panel'));
      for (const g of GROUNDS) need(`${mode}: ${role}'s name on ${g}`, 4.5, own, on(g));
      need(`${mode}: ${role}'s name on its tinted card`, 4.5, own, card);
      for (const ink of ['--text', '--text2', '--muted']) need(`${mode}: ${ink} on ${role}'s tinted card`, 4.5, on(ink), card);
      need(`${mode}: an output's tile in ${role}'s colour`, 4.5, on('--text2'), over(hex(fillOf(null, role, light)), 0.1, on('--inset')));
      need(`${mode}: the face on ${role}'s chip`, 4.5, on('--ink'), hex(fillOf(null, role, light)));
    }
  }
  return out;
};

test('specs/151 AC-A6-11: every word reads at 4.5 to 1 and every mark at 3 to 1, dark and light, the 13 agents\' names included', () => {
  assert.equal(ROLES.filter((r) => r !== 'operator').length, 13);
  assert.deepEqual(tooFaint(APP), []);
});

test('specs/151 AC-A6-11: the ratios are the ones the spec\'s table gives', () => {
  const ground = (token: string, mode: Mode): Rgb => {
    const on = (t: string) => shade(APP, mode, t);
    if (token === '--dim') return on(mode === 'dark' ? '--hover' : '--badge-bg');
    const base = token.replace('-ink', '');
    return over(on(base), { '--red': 0.12, '--amber': 0.12, '--live': 0.14, '--blue': 0.08 }[base]!, on('--panel'));
  };
  for (const r of TABLE) assert.ok(Math.abs(ratio(hex(r.used), ground(r.token, r.mode)) - r.ratio) < 0.01, `${r.token} ${r.mode}`);
});

test('specs/151 AC-A6-11: a shade that is too faint fails, in either mode', () => {
  for (const r of TABLE) {
    const app: App = { dark: { ...APP.dark }, light: { ...APP.light } };
    app[r.mode][r.token] = r.theirs;
    assert.ok(tooFaint(app).some((l) => l.startsWith(r.mode)), `the prototype's ${r.token} in ${r.mode}`);
  }
  for (const [mode, token, faint] of [['dark', '--muted', '#5b6068'], ['light', '--blue-ink', '#008fd5'], ['light', '--text', '#9aa1ac'], ['dark', '--panel', '#3a3f47']] as const) {
    const app: App = { dark: { ...APP.dark }, light: { ...APP.light } };
    app[mode][token] = faint;
    assert.ok(tooFaint(app).length > 0, `${token} ${faint} in ${mode}`);
  }
  // The five names as the shared table has them, before the operator's answer of 2026-12-24.
  const before = tooFaint(APP, (role, light) => (light ? colorOf(null, role, true) : BUILT_IN.roles[role]!.chassis));
  for (const role of ['orchestrator', 'red-team', 'administrator', 'assistant', 'advocate']) assert.ok(before.some((l) => l.startsWith(`dark: ${role}'s name`)), role);
  assert.deepEqual([...new Set(before.map((l) => /^dark: ([\w-]+)'s name/.exec(l)?.[1]))].sort(), ['administrator', 'advocate', 'assistant', 'orchestrator', 'red-team']);
});
