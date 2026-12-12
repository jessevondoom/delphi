// @ autocomplete in the composer (spec 151-A3 §11.1 item 3, §11.6; slice S8). Typing `@` as the FIRST character of the turn opens a
// list of the daemon's interactive roles (`interactive_agents` of `session.snapshot`, already read by the composer), each named by the
// active theme (`info.roles`) with its role ID, filtered by what follows the `@`. Picking one sets the composer's `To` exactly as the
// picker does and removes the `@` through the caret (and one following space at the word's end). An `@` anywhere else is plain text and never changes `To`.
// Pure: the text, the caret and the roles in, what to draw and what a pick does out. No daemon read, method or grant of its own.

/** One row of the list: the role ID and the name the active theme gives it (the ID again when the theme names none). */
export type AtRole = { role: string; name: string };

/**
 * The query: what lies between a leading `@` and the caret, while the caret is inside that leading word; `null` when the list is
 * closed. Only text before the caret counts, so a pick never touches what follows it (`atPick`).
 */
export function atQuery(text: string, caret: number = text.length): string | null {
  const m = /^@\S*/.exec(text);
  if (!m) return null;
  if (!Number.isInteger(caret) || caret < 1 || caret > m[0].length) return null;
  return text.slice(1, caret);
}

/** Each role with the theme's display name: `names` is `info.roles` (role ID to its look); a name is drawn as plain text by React. */
export function atRoles(roles: readonly string[], names?: Readonly<Record<string, { name?: unknown }>> | null): AtRole[] {
  return roles.map((role) => {
    const n = names?.[role]?.name;
    return { role, name: typeof n === 'string' && n.trim() ? n : role };
  });
}

/**
 * The rows that match `query`, case ignored, against the role ID or the display name: those that begin with it first, then those that
 * contain it, each group in the daemon's order. An empty query lists every role.
 */
export function atMatches(rows: readonly AtRole[], query: string): AtRole[] {
  const q = query.toLowerCase();
  if (!q) return [...rows];
  const starts: AtRole[] = [];
  const inside: AtRole[] = [];
  for (const r of rows) {
    const id = r.role.toLowerCase();
    const name = r.name.toLowerCase();
    if (id.startsWith(q) || name.startsWith(q)) starts.push(r);
    else if (id.includes(q) || name.includes(q)) inside.push(r);
  }
  return [...starts, ...inside];
}

/**
 * What a pick does to the text: the `@` through the caret is removed, and one following space when the caret is at the end of the
 * leading word. Everything after the caret is kept exactly, so a pick never deletes text the operator typed after it.
 */
export function atPick(text: string, caret: number = text.length): string {
  const m = /^@\S*/.exec(text);
  if (!m || !Number.isInteger(caret) || caret < 1 || caret > m[0].length) return text;
  const end = caret === m[0].length && text[caret] === ' ' ? caret + 1 : caret;
  return text.slice(end);
}

/** The next active row for an arrow key, wrapping at both ends; `-1` when there is no row. */
export function atMove(active: number, count: number, key: 'ArrowDown' | 'ArrowUp'): number {
  if (count <= 0) return -1;
  if (active < 0 || active >= count) return key === 'ArrowDown' ? 0 : count - 1;
  return key === 'ArrowDown' ? (active + 1) % count : (active - 1 + count) % count;
}
