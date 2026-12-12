// The composer's one insert point (spec 151 §9.2 item 2; seam asked for by spec 138b P4b row 49): a validated pointer put at the cursor of
// what the operator is typing. Pure: the text and the selection in, the new text and cursor out. Nothing calls it: spec 138b §2.2 P4b
// item 4 makes a cite a pointer chip beside the composer, not text in it, so "Cite in prompt" uses `citeOk` and `withCites` below.

/** The longest pointer it inserts. */
export const POINTER_MAX = 512;

/** A pointer is one line of printable text with no space in it (`path#L10-L20`, `kb:<id>`, a URL): anything else is refused. */
export function validPointer(p: string): boolean {
  return p.length > 0 && p.length <= POINTER_MAX && !/[\s\p{C}]/u.test(p);
}

/**
 * Put `pointer` in place of the selection `[start, end)` of `text`, with a space on either side where the text has none. Returns the new
 * text and where the cursor goes (after the pointer), or `null` for a pointer that is not valid or a selection outside the text.
 */
export function insertAtCursor(text: string, start: number, end: number, pointer: string): { text: string; cursor: number } | null {
  if (!validPointer(pointer) || !Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end < start || end > text.length) return null;
  const before = text.slice(0, start);
  const after = text.slice(end);
  const lead = before === '' || /\s$/.test(before) ? '' : ' ';
  const tail = after === '' || /^\s/.test(after) ? '' : ' ';
  const put = `${lead}${pointer}${tail}`;
  return { text: before + put + after, cursor: before.length + lead.length + pointer.length };
}

/**
 * A knowledge-base pointer "Cite in prompt" may put in the composer (spec 138b §2.2 P4b item 4, AC-9): a relative path of one line, with
 * no whitespace, control or bidirectional character, no backslash, no `.`, `..` or empty segment, not starting with `/` or `-`. The
 * daemon's pointer form (`app_export::is_pointer`).
 */
export function citeOk(p: string): boolean {
  return validPointer(p) && !p.startsWith('/') && !p.startsWith('-') && !/[\\\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/u.test(p) && !p.split('/').some((s) => s === '' || s === '.' || s === '..');
}

/** At most this many cites go with one turn. */
export const CITES_MAX = 8;

/** The cites the composer holds after adding `p`: once each, in order, at most `CITES_MAX`; a pointer that fails `citeOk` is not added. */
/** What "Cite in prompt" did: the pointer added, already there, refused because the turn carries [`CITES_MAX`] already, or refused. */
export type CiteResult = 'added' | 'already' | 'full' | 'refused';

/** What adding `p` to `cites` would do, without doing it. */
export function citeResult(cites: readonly string[], p: string): CiteResult {
  if (!citeOk(p)) return 'refused';
  if (cites.includes(p)) return 'already';
  return cites.length >= CITES_MAX ? 'full' : 'added';
}

export function addCite(cites: readonly string[], p: string): string[] {
  if (!citeOk(p) || cites.includes(p) || cites.length >= CITES_MAX) return [...cites];
  return [...cites, p];
}

/** The turn as sent: what the operator typed, then each cite that passes `citeOk` as `@<pointer>`, on a line of its own. */
export function withCites(typed: string, cites: readonly string[]): string {
  const ok = cites.filter(citeOk).slice(0, CITES_MAX);
  if (ok.length === 0) return typed;
  return `${typed.trimEnd()}\n\n${ok.map((c) => `@${c}`).join(' ')}`;
}
