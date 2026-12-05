// Text the operator did not type, drawn as text (spec 138a §2.2 items 1 and 7, AC-5). Agents, pages and the daemon's records
// of them are not the operator, and the window can call the app's commands, so such text never becomes markup or script: it
// is always a React text node. What a text node alone would hide is made visible here: bidirectional and control characters
// are shown escaped (`\u{202E}`), and on a card, where what is drawn must be what the hash covers, every run of whitespace and
// every line end is drawn as a mark (`␠×N`, `⏎`), and a field cut for length says how much is hidden.

/**
 * Shown escaped in every view: characters that reorder text or control the terminal, the line and paragraph separators, and
 * (spec 138b H1) the characters that take no space and hide or smuggle text: zero-width spaces and joiners other than the two
 * that written languages and emoji need (U+200C, U+200D), the word joiner and invisible operators, the byte-order mark, the
 * soft hyphen, the Mongolian vowel separator, the Hangul fillers, the combining grapheme joiner, the blank Braille pattern, the
 * variation selectors other than the two that choose text or emoji (U+FE0E, U+FE0F), and the tag characters.
 */
const HIDDEN_ANYWHERE = /[\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069\u2028\u2029\u200B\u2060-\u2064\u206A-\u206F\uFEFF\u00AD\u180E\u115F\u1160\u3164\uFFA0\u034F\u2800\uFE00-\uFE0D\u{E0000}-\u{E007F}\u{E0100}-\u{E01EF}]|(?![\n\t])\p{Cc}/gu;
/** A run of combining marks: escaped whole in every view when it encloses, stacks more than [`MARKS_MAX`] or has no letter under it. */
const MARK_RUN = /[\p{Mn}\p{Me}]+/gu;

/** `\u{202E}`: how an escaped character is written. */
export const escaped = (ch: string): string => `\\u{${(ch.codePointAt(0) ?? 0).toString(16).toUpperCase()}}`;

/**
 * Text for any view, with its bidirectional, control and hidden characters escaped, and combining marks that enclose, stack
 * or stand alone escaped too. A line end is kept (Windows line ends become one), and so is a tab. Used by the Markdown renderer
 * (`Rich.tsx`) for documents, pages, memory and diagrams alike, and by `inertBridge` for everything the daemon sends.
 */
export function escapeHidden(s: string): string {
  return s.replace(/\r\n/g, '\n').replace(HIDDEN_ANYWHERE, escaped).replace(MARK_RUN, (run, at: number, all: string) => {
    const marks = Array.from(run);
    const bare = at === 0 || /\s/u.test(all[at - 1]!);
    return marks.length > MARKS_MAX || bare || marks.some((m) => ENCLOSING.test(m)) ? marks.map(escaped).join('') : run;
  });
}

/**
 * An address as a view may show it beside a link (spec 138b H1): hidden characters escaped ([`escapeHidden`]) and every letter
 * or digit outside ASCII written as its code point after it (`g\u0456[U+0456]thub.com`), so a look-alike host cannot pass for another.
 */
export function addressShown(s: string): string {
  return Array.from(escapeHidden(s)).map((c) => (c.codePointAt(0)! > 0x7f && NOT_ASCII_LETTER.test(c) ? `${c}[${codeOf(c)}]` : c)).join('');
}

/** Every string in a value the daemon sent, with its bidirectional and control characters escaped ([`escapeHidden`]): the one
 * place every view's text passes through (`inertBridge`), so no screen draws one raw. Keys are kept as they are. */
export function escapeDeep<T>(v: T): T {
  if (typeof v === 'string') return escapeHidden(v) as T;
  if (Array.isArray(v)) return v.map(escapeDeep) as T;
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, escapeDeep(x)])) as T;
  return v;
}

/**
 * A piece of a field on a card:
 * - `text`: its own text;
 * - `ws`: whitespace drawn as a mark (`␠×N`, `⇥×N`, `⏎`). The mark is drawn by the style sheet (`data-mark`), and the real
 *   whitespace stays in the page, unseen, so a copy of the field holds what the field holds;
 * - `esc`: a character that is not plainly visible, written as its escape (`\u{202E}`);
 * - `letter`: a letter or digit outside ASCII where one could pass for another (`gіthub.com`), drawn with its code point.
 */
export type Piece =
  | { t: 'text'; s: string }
  | { t: 'ws'; mark: string; real: string; title: string }
  | { t: 'esc'; s: string; title: string }
  | { t: 'letter'; s: string; code: string; title: string };

/** The marks a card draws. A field that itself holds one of these characters has it escaped, so a mark is never imitated. */
export const SPACE_MARK = '␠';
export const LINE_MARK = '⏎';
export const TAB_MARK = '⇥';

/** On a card, anything that is not plainly visible: every format, control, private-use or unpaired character, every space
 * that is not the plain one, the marks themselves, the variation selectors, the combining grapheme joiner and the blank
 * Braille pattern. Enclosing marks (`\p{Me}`) and runs of more than [`MARKS_MAX`] combining marks are escaped as well (`visible`). */
const CARD_HIDDEN = /[\p{Cf}\p{Co}\p{Cs}\p{Zl}\p{Zp}␠⏎⇥\u00A0\u1680\u2000-\u200A\u202F\u205F\u3000\u180E\u115F\u1160\u3164\uFFA0\uFE00-\uFE0F\u{E0100}-\u{E01EF}\u034F\u2800]|(?![\n\t])\p{Cc}/u;
const COMBINING = /[\p{Mn}\p{Me}]/u;
const ENCLOSING = /\p{Me}/u;
/** How many combining marks one character may carry before they are escaped: enough for any written language, not for text
 * stacked over its neighbours. */
export const MARKS_MAX = 2;
/** A letter or digit that is not ASCII. */
const NOT_ASCII_LETTER = /[\p{L}\p{N}]/u;

const ESCAPED_TITLE = 'a character that is not shown, escaped';
const codeOf = (c: string): string => `U+${(c.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, '0')}`;

/**
 * A field of a card, in pieces: runs of plain spaces of two or more (or any at the start or end) as `␠×N`, each line end as
 * `⏎`, each tab run as `⇥×N`, and every hidden character escaped; combining marks escaped when a character carries more than
 * [`MARKS_MAX`] or one encloses. With `letters`, every letter or digit outside ASCII is marked with its code point (the tool,
 * the pattern and the arguments: where `gіthub.com` must not pass for `github.com`). A single space between two words is a space.
 */
export function visible(s: string, opts: { letters?: boolean } = {}): Piece[] {
  const out: Piece[] = [];
  const text = (x: string) => { const last = out[out.length - 1]; if (last && last.t === 'text') last.s += x; else out.push({ t: 'text', s: x }); };
  const esc = (c: string) => out.push({ t: 'esc', s: escaped(c), title: ESCAPED_TITLE });
  const chars = Array.from(s);
  for (let i = 0; i < chars.length;) {
    const c = chars[i]!;
    if (c === ' ' || c === '\t') {
      let j = i;
      while (j < chars.length && chars[j] === c) j++;
      const n = j - i;
      const edge = i === 0 || j === chars.length || chars[i - 1] === '\n' || chars[j] === '\n';
      const real = chars.slice(i, j).join('');
      if (c === '\t') out.push({ t: 'ws', mark: `${TAB_MARK}×${n}`, real, title: `${n} tab${n === 1 ? '' : 's'}` });
      else if (n > 1 || edge) out.push({ t: 'ws', mark: `${SPACE_MARK}×${n}`, real, title: `${n} space${n === 1 ? '' : 's'}` });
      else text(' ');
      i = j;
    } else if (c === '\r' && chars[i + 1] === '\n') {
      out.push({ t: 'ws', mark: `\\r${LINE_MARK}`, real: '\r', title: 'a carriage return and a line end' });
      out.push({ t: 'text', s: '\n' });
      i += 2;
    } else if (c === '\n') {
      out.push({ t: 'ws', mark: LINE_MARK, real: '', title: 'a line end' });
      out.push({ t: 'text', s: '\n' });
      i++;
    } else if (CARD_HIDDEN.test(c)) {
      esc(c);
      i++;
    } else if (COMBINING.test(c)) {
      // A run of combining marks on one character: kept when short and none encloses, escaped whole otherwise.
      let j = i;
      while (j < chars.length && COMBINING.test(chars[j]!) && !CARD_HIDDEN.test(chars[j]!)) j++;
      const run = chars.slice(i, j);
      if (run.length > MARKS_MAX || run.some((m) => ENCLOSING.test(m)) || i === 0) run.forEach(esc);
      else run.forEach((m) => text(m));
      i = j;
    } else if (opts.letters && c.codePointAt(0)! > 0x7f && NOT_ASCII_LETTER.test(c)) {
      out.push({ t: 'letter', s: c, code: codeOf(c), title: `${codeOf(c)}: a letter or digit that is not ASCII` });
      i++;
    } else {
      text(c);
      i++;
    }
  }
  return out;
}

/** The most characters a card's field shows before it is cut; the head and tail a cut field keeps. */
export const FIELD_MAX = 1_200;
export const HEAD = 600;
export const TAIL = 300;

/** A field cut for length: its head, its tail and how many characters are between them. `null` when it is shown whole. */
export type Cut = { head: string; tail: string; hidden: number };

/** Cut a field longer than `max` characters ([`FIELD_MAX`] for an argument) (counted as the operator sees them, by code point); a shorter one is whole. */
export function cut(s: string, max = FIELD_MAX, head = HEAD, tail = TAIL): Cut | null {
  const chars = Array.from(s);
  if (chars.length <= max) return null;
  return { head: chars.slice(0, head).join(''), tail: chars.slice(chars.length - tail).join(''), hidden: chars.length - head - tail };
}

/** The agent's description is cut sooner than an argument: it is the agent's words, and the action must stay beside the buttons. */
export const SUMMARY_MAX = 400;
export const SUMMARY_HEAD = 240;
export const SUMMARY_TAIL = 100;

/** "1,234 characters hidden". */
export const hiddenWords = (n: number): string => `${n.toLocaleString('en')} character${n === 1 ? '' : 's'} hidden`;
