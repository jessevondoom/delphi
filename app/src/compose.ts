// The composer's one insert point (spec 151 §9.2 item 2; seam asked for by spec 138b P4b row 49): a validated pointer put at the cursor of
// what the operator is typing, so Knowledge's "Cite in prompt" can call it later. Pure: the text and the selection in, the new text and
// cursor out. Nothing calls it yet.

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
