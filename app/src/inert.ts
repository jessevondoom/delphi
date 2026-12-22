// Text the operator did not type, drawn as text (spec 138a §2.2 items 1 and 7, AC-5). Agents, pages and the daemon's records
// of them are not the operator, and the window can call the app's commands, so such text never becomes markup or script: it
// is always a React text node. What a text node alone would hide is made visible here: bidirectional and control characters
// are shown escaped (`\u{202E}`), and on a card, where what is drawn must be what the hash covers, every run of whitespace and
// every line end is drawn as a mark (`␠×N`, `⏎`), and a field cut for length says how much is hidden.

/**
 * Shown escaped in every view: control characters (but a line end and a tab), and (spec 138b H1, as on a card) every format
 * character but the two joiners that written languages and emoji need (U+200C, U+200D): the bidirectional marks, zero-width
 * spaces, the word joiner and invisible operators, the byte-order mark, the soft hyphen, the tag characters and the rest. Also
 * the line and paragraph separators, the Hangul fillers, the combining grapheme joiner, the blank Braille pattern and the
 * variation selectors other than the two that choose text or emoji (U+FE0E, U+FE0F).
 */
const HIDDEN_ANYWHERE = /(?![\u200C\u200D])\p{Cf}|[\u2028\u2029\u115F\u1160\u3164\uFFA0\u034F\u2800\u2065\u17B4\u17B5\u180B-\u180F\uFFF0-\uFFF8\uFE00-\uFE0D\u{E0000}-\u{E0FFF}]|(?![\n\t])\p{Cc}/gu;
/** Whether one character is shown escaped in every view (the set above); the launch card's source labels use it too. */
export const isHidden = (c: string): boolean => new RegExp(HIDDEN_ANYWHERE.source, 'u').test(c);
const MARK = /[\p{Mn}\p{Me}]/u;
const JOINER = /[\u200C\u200D\uFE0E\uFE0F]/u;
const GRAPHEMES = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter('en', { granularity: 'grapheme' }) : null;

/**
 * Whether a character as drawn (one grapheme cluster) carries marks that must be escaped: one that encloses, a mark with no
 * letter under it, or more than [`MARKS_MAX`] on one letter. A joiner between marks does not end the count (`e\u0336\u200D\u0336\u200D\u0336` is three
 * on one letter); another letter does, so a conjunct of several letters keeps its marks.
 */
function marksHidden(cluster: string): boolean {
  let on = 0;
  let base = false;
  for (const c of cluster) {
    if (JOINER.test(c)) continue;
    if (MARK.test(c)) {
      if (!base || ENCLOSING.test(c) || ++on > MARKS_MAX) return true;
    } else {
      base = !/\s/u.test(c);
      on = 0;
    }
  }
  return false;
}

/** `\u{202E}`: how an escaped character is written. */
export const escaped = (ch: string): string => `\\u{${(ch.codePointAt(0) ?? 0).toString(16).toUpperCase()}}`;

/**
 * Text for any view, with its bidirectional, control and hidden characters escaped, and combining marks that enclose, stack
 * or stand alone escaped too. A line end is kept (Windows line ends become one), and so is a tab. Used by the Markdown renderer
 * (`Rich.tsx`) for documents, pages, memory and diagrams alike, and by `inertBridge` for everything the daemon sends.
 */
export function escapeHidden(s: string): string {
  const plain = s.replace(/\r\n/g, '\n').replace(HIDDEN_ANYWHERE, escaped);
  if (!MARK.test(plain)) return plain;
  const clusters = GRAPHEMES ? Array.from(GRAPHEMES.segment(plain), (g) => g.segment) : Array.from(plain);
  return clusters.map((g) => (MARK.test(g) && (!GRAPHEMES || marksHidden(g)) ? Array.from(g, (c) => (MARK.test(c) && !JOINER.test(c) ? escaped(c) : c)).join('') : g)).join('');
}

/**
 * An address as a view shows it beside a link (spec 138b H1): hidden characters escaped ([`escapeHidden`]) and every code point
 * outside ASCII, letters and punctuation alike (`g\u0456[U+0456]thub.com`, `example\uff0ecom` with U+FF0E), written as its code point
 * after it, so a look-alike host or a look-alike dot or slash cannot pass for another.
 */
export function addressShown(s: string): string {
  return Array.from(escapeHidden(s)).map((c) => (c.codePointAt(0)! > 0x7f ? `${c}[${codeOf(c)}]` : c)).join('');
}

/** The host of a web address, as [`addressShown`] writes it; `''` when there is none. */
export function hostShown(url: string): string {
  const host = /^https?:\/\/(?:[^/?#@]*@)?([^/?#:]+)/i.exec(url)?.[1];
  return host ? addressShown(host) : '';
}

/**
 * The fields that name an item the window opens or sends back by name (spec 138b §2.5 H3 item 3): a document's path, a card's id.
 * Escaped for display like every string, they would no longer name the item, so a name holding a bidirectional mark or a control
 * character would fail to open. Each such field's raw value is kept beside the escaped one, under [`RAW_IDS`].
 */
export const OPEN_KEYS = ['path', 'rel_path', 'approval_id'] as const;
export type OpenKey = (typeof OPEN_KEYS)[number];

/** Where an item keeps the raw values of its [`OPEN_KEYS`]: a symbol, so no view that lists an object's fields
 * (`Object.entries`, `JSON.stringify`) ever draws them. */
export const RAW_IDS: unique symbol = Symbol('raw ids');
type WithRaw = { [RAW_IDS]?: Partial<Record<OpenKey, string>> };

/**
 * The value to send back for an item's `key`: the raw one the daemon sent when escaping changed it, else the field as it is. Never
 * drawn: the view draws the field itself, escaped.
 */
export function rawOf(item: unknown, key: OpenKey): string {
  if (!item || typeof item !== 'object') return '';
  const raw = (item as WithRaw)[RAW_IDS]?.[key];
  if (typeof raw === 'string') return raw;
  const v = (item as Record<string, unknown>)[key];
  return typeof v === 'string' ? v : '';
}

/** Every string in a value the daemon sent, with its bidirectional and control characters escaped ([`escapeHidden`]): the one
 * place every view's text passes through (`inertBridge`), so no screen draws one raw. Keys are kept as they are, and so, out of
 * sight, are the raw values of the fields that name an item ([`OPEN_KEYS`], [`rawOf`]). */
export function escapeDeep<T>(v: T): T {
  if (typeof v === 'string') return escapeHidden(v) as T;
  if (Array.isArray(v)) return v.map(escapeDeep) as T;
  if (v && typeof v === 'object') {
    const o = v as Record<string, unknown> & WithRaw;
    const out = Object.fromEntries(Object.entries(o).map(([k, x]) => [k, escapeDeep(x)])) as Record<string, unknown> & WithRaw;
    const raw: Partial<Record<OpenKey, string>> = { ...o[RAW_IDS] };
    for (const k of OPEN_KEYS) if (typeof o[k] === 'string' && out[k] !== o[k]) raw[k] = o[k] as string;
    if (Object.keys(raw).length) out[RAW_IDS] = raw;
    return out as T;
  }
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
const CARD_HIDDEN = /[\p{Cf}\p{Co}\p{Cs}\p{Zl}\p{Zp}␠⏎⇥\u00A0\u1680\u2000-\u200A\u202F\u205F\u3000\u180E\u115F\u1160\u3164\uFFA0\uFE00-\uFE0F\u{E0000}-\u{E0FFF}\u034F\u2800\u2065\u17B4\u17B5\u180B-\u180F\uFFF0-\uFFF8]|(?![\n\t])\p{Cc}/u;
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
 * the pattern and the arguments: where `gіthub.com` must not pass for `github.com`). With `host` (a host's Unicode form, spec 138b
 * K1), every code point outside ASCII is marked, punctuation too, so a look-alike dot (`U+FF0E`) is marked as a look-alike letter is.
 * A single space between two words is a space.
 */
export function visible(s: string, opts: { letters?: boolean; host?: boolean } = {}): Piece[] {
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
    } else if (opts.host && c.codePointAt(0)! > 0x7f) {
      // A host's Unicode form: every code point outside ASCII is marked, a combining mark too (`i` and U+0307 must not pass for `i`).
      out.push({ t: 'letter', s: c, code: codeOf(c), title: `${codeOf(c)}: ${NOT_ASCII_LETTER.test(c) ? 'a letter or digit' : COMBINING.test(c) ? 'a combining mark' : 'a character'} that is not ASCII` });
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
