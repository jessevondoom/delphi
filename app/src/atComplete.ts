// @ autocomplete in the composer (spec 151-A3 §11.1 item 3, §11.6; slice S8). Typing `@` as the FIRST character of the turn opens a
// list of the daemon's interactive roles (`interactive_agents` of `session.snapshot`, already read by the composer), each named by the
// active theme (`info.roles`) with its role ID, filtered by what follows the `@`. Picking one sets the composer's `To` exactly as the
// picker does and removes the leading `@word` and one following space. An `@` anywhere else is plain text and never changes `To`.
// Pure: the text, the caret and the roles in, what to draw and what a pick does out. No daemon read, method or grant of its own.

/** One row of the list: the role ID and the name the active theme gives it (the ID again when the theme names none). */
export type AtRole = { role: string; name: string };

/** The query: what follows a leading `@` up to the first space, while the caret is inside that word; `null` when the list is closed. */
export function atQuery(text: string, caret: number = text.length): string | null {
  const m = /^@(\S*)/.exec(text);
  if (!m) return null;
  if (!Number.isInteger(caret) || caret < 1 || caret > m[0].length) return null;
  return m[1];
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

/** What a pick does to the text: the leading `@word` and at most one space after it are removed; the rest is kept exactly. */
export function atPick(text: string): string {
  return text.replace(/^@\S*( )?/, '');
}

/** The next active row for an arrow key, wrapping at both ends; `-1` when there is no row. */
export function atMove(active: number, count: number, key: 'ArrowDown' | 'ArrowUp'): number {
  if (count <= 0) return -1;
  if (active < 0 || active >= count) return key === 'ArrowDown' ? 0 : count - 1;
  return key === 'ArrowDown' ? (active + 1) % count : (active - 1 + count) % count;
}
