// @ mentions in the composer (spec 138a §13.5 item 1, slice D4; first built as spec 151-A3 §11.6, slice S8). The composer has no "To"
// field: typing `@` at the start of the text or after a space opens a list of the daemon's interactive roles (`interactive_agents` of
// `session.snapshot`), each with its badge, the name the active theme gives it (`info.roles`) and its role ID, filtered by what follows the
// `@`. Picking one writes the mention into the text (`@<name> `); the daemon reads mentions and routes the turn (§13.3 item 1), so the
// app never sends a target of its own. Pure: the text, the caret and the roles in, what to draw and what a pick does out.

/** One row of the list: the role ID, the name the active theme gives it (the ID again when the theme names none) and its badge. */
export type AtRole = { role: string; name: string; badge: string };

/** A word a mention can be written as: what the daemon's mention reader takes (letters, digits, `_` and `-`). */
const WORD = /^[A-Za-z0-9_-]{1,64}$/;

/** The `@word` that ends at the caret, standing at the start of the text or after whitespace: where it starts and what follows the `@`. */
function wordAt(text: string, caret: number): { start: number; query: string } | null {
  if (!Number.isInteger(caret) || caret < 1 || caret > text.length) return null;
  const m = /(^|\s)@([^\s@]*)$/.exec(text.slice(0, caret));
  if (!m) return null;
  const start = m.index + m[1]!.length;
  // A word that runs on past the caret (`@arch|itect`) is still being written; the list follows the part before the caret.
  return { start, query: m[2]! };
}

/** The query: what lies between the `@` and the caret, while the caret is in an `@word`; `null` when the list is closed. */
export function atQuery(text: string, caret: number = text.length): string | null {
  return wordAt(text, caret)?.query ?? null;
}

/** Each role with the theme's display name and its badge: `names` is `info.roles`; `badge` gives a role's face as text. */
export function atRoles(roles: readonly string[], names?: Readonly<Record<string, { name?: unknown }>> | null, badge: (role: string) => string = () => ''): AtRole[] {
  return roles.map((role) => {
    const n = names?.[role]?.name;
    return { role, name: typeof n === 'string' && n.trim() ? n : role, badge: badge(role) };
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

/** How a picked role is written in the text: its theme name when that is one plain word, else its role ID. */
export const mentionOf = (r: AtRole): string => (WORD.test(r.name) ? r.name : r.role);

/**
 * What a pick does to the text: the `@word` up to the caret becomes `@<mention>` and one space (none added when a space already follows),
 * and the caret goes after it. Everything after the caret is kept exactly, so a pick never deletes text typed after it.
 */
export function atPick(text: string, caret: number, r: AtRole): { text: string; caret: number } {
  const w = wordAt(text, caret);
  if (!w) return { text, caret };
  const rest = text.slice(caret);
  const head = `${text.slice(0, w.start)}@${mentionOf(r)}`;
  const glue = rest.startsWith(' ') ? '' : ' ';
  return { text: head + glue + rest, caret: head.length + 1 };
}

/** The next active row for an arrow key, wrapping at both ends; `-1` when there is no row. */
export function atMove(active: number, count: number, key: 'ArrowDown' | 'ArrowUp'): number {
  if (count <= 0) return -1;
  if (active < 0 || active >= count) return key === 'ArrowDown' ? 0 : count - 1;
  return key === 'ArrowDown' ? (active + 1) % count : (active - 1 + count) % count;
}
