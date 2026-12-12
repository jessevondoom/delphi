// Files dropped on the window (spec 138b §2.2 P4b item 2): what the bridge sent after a native drop, read here. The bridge keeps each
// path and sends a token, a name and a size, or a name and why it took no token; the window never holds a path, and has no command that
// takes one. Names are drawn inert where they are shown.

/** One dropped file as the window holds it: a token to save it by, or why the bridge took none. */
export type DropItem = { key: string; name: string; size: number; token: string | null; refused: string | null };

/** The most dropped items the window lists at once. */
export const DROPS_MAX = 32;

const TOKEN = /^[0-9a-f]{32}$/;

/** The items of one `delphi://drop` payload, in its order: a well-formed token or none; a name of at most 120 characters; a size. */
export function dropsOf(payload: unknown, at: number): DropItem[] {
  if (!Array.isArray(payload)) return [];
  return payload.slice(0, DROPS_MAX).flatMap((x, i): DropItem[] => {
    if (!x || typeof x !== 'object') return [];
    const o = x as Record<string, unknown>;
    const name = typeof o.name === 'string' ? Array.from(o.name).slice(0, 120).join('') : '';
    const token = typeof o.token === 'string' && TOKEN.test(o.token) ? o.token : null;
    const refused = token ? null : typeof o.refused === 'string' ? o.refused.slice(0, 200) : 'not taken';
    const size = typeof o.size === 'number' && Number.isFinite(o.size) && o.size >= 0 ? Math.floor(o.size) : 0;
    return [{ key: `${at}:${i}`, name, size, token, refused }];
  });
}

/** A new drop goes after the rows already listed, so none of them moves (AC-18). Nothing listed is pushed out: once the list holds
 * [`DROPS_MAX`], a further drop is not listed (the view says to clear it first). */
export function withDrop(old: readonly DropItem[], added: readonly DropItem[]): DropItem[] {
  return old.length >= DROPS_MAX ? [...old] : [...old, ...added.slice(0, DROPS_MAX - old.length)];
}

/** A size as the operator reads it. */
export function sizeWords(n: number): string {
  if (n < 1024) return `${n} bytes`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
