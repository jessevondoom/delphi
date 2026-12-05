// Text the operator did not type, drawn as text (spec 138a §2.2 items 1 and 7, AC-5). Agents, pages and the daemon's records
// of them are not the operator, and the window can call the app's commands, so such text never becomes markup or script: it
// is always a React text node. What a text node alone would hide is made visible here: bidirectional and control characters
// are shown escaped (`\u{202E}`), and on a card, where what is drawn must be what the hash covers, every run of whitespace and
// every line end is drawn as a mark (`␠×N`, `⏎`), and a field cut for length says how much is hidden.

/** Characters that reorder text or control the terminal, and the line and paragraph separators: shown escaped in every view. */
const BIDI_OR_CONTROL = /[\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069\u2028\u2029]|(?![\n\t])\p{Cc}/gu;

/** `\u{202E}`: how an escaped character is written. */
export const escaped = (ch: string): string => `\\u{${(ch.codePointAt(0) ?? 0).toString(16).toUpperCase()}}`;

/**
 * Text for any view, with its bidirectional and control characters escaped. A line end is kept (Windows line ends become one),
 * and so is a tab. Used by the Markdown renderer (`Rich.tsx`) for documents, pages, memory and diagrams alike.
 */
export function escapeHidden(s: string): string {
  return s.replace(/\r\n/g, '\n').replace(BIDI_OR_CONTROL, escaped);
}

/** A piece of a field on a card: its own text, or a mark the window drew in its place. */
export type Piece = { t: 'text'; s: string } | { t: 'mark'; s: string; title: string };

/** The marks a card draws. A field that itself holds one of these characters has it escaped, so a mark is never imitated. */
export const SPACE_MARK = '␠';
export const LINE_MARK = '⏎';
export const TAB_MARK = '⇥';

/** On a card, anything that is not plainly visible: every format, control, private-use or unpaired character, every space
 * that is not the plain one, and the marks themselves. */
const CARD_HIDDEN = /[\p{Cf}\p{Co}\p{Cs}\p{Zl}\p{Zp}␠⏎⇥\u00A0\u1680\u2000-\u200A\u202F\u205F\u3000\u180E\u115F\u1160\u3164\uFFA0]|(?![\n\t])\p{Cc}/u;

/**
 * A field of a card, in pieces: runs of plain spaces of two or more (or any at the start or end) as `␠×N`, each line end as
 * `⏎`, each tab run as `⇥×N`, and every hidden character escaped. A single space between two words is a space.
 */
export function visible(s: string): Piece[] {
  const out: Piece[] = [];
  const text = (x: string) => { const last = out[out.length - 1]; if (last && last.t === 'text') last.s += x; else out.push({ t: 'text', s: x }); };
  const chars = Array.from(s);
  for (let i = 0; i < chars.length;) {
    const c = chars[i]!;
    if (c === ' ' || c === '\t') {
      let j = i;
      while (j < chars.length && chars[j] === c) j++;
      const n = j - i;
      const edge = i === 0 || j === chars.length || chars[i - 1] === '\n' || chars[j] === '\n';
      if (c === '\t') out.push({ t: 'mark', s: `${TAB_MARK}×${n}`, title: `${n} tab${n === 1 ? '' : 's'}` });
      else if (n > 1 || edge) out.push({ t: 'mark', s: `${SPACE_MARK}×${n}`, title: `${n} space${n === 1 ? '' : 's'}` });
      else text(' ');
      i = j;
    } else if (c === '\r' && chars[i + 1] === '\n') {
      out.push({ t: 'mark', s: `\\r${LINE_MARK}`, title: 'a carriage return and a line end' });
      out.push({ t: 'text', s: '\n' });
      i += 2;
    } else if (c === '\n') {
      out.push({ t: 'mark', s: LINE_MARK, title: 'a line end' });
      out.push({ t: 'text', s: '\n' });
      i++;
    } else if (CARD_HIDDEN.test(c)) {
      out.push({ t: 'mark', s: escaped(c), title: 'a character that is not shown, escaped' });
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

/** Cut a field longer than [`FIELD_MAX`] characters (counted as the operator sees them, by code point); a shorter one is whole. */
export function cut(s: string): Cut | null {
  const chars = Array.from(s);
  if (chars.length <= FIELD_MAX) return null;
  return { head: chars.slice(0, HEAD).join(''), tail: chars.slice(chars.length - TAIL).join(''), hidden: chars.length - HEAD - TAIL };
}

/** "1,234 characters hidden". */
export const hiddenWords = (n: number): string => `${n.toLocaleString('en')} character${n === 1 ? '' : 's'} hidden`;
