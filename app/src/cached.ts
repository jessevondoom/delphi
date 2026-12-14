// The app cache's window side (spec 138a §14.2 item 4, slice K2): each screen draws from what the bridge kept (`src-tauri/src/cache.rs`)
// at once, then the daemon's reads replace it. A private row the cache holds only as a placeholder reads "Private: loads when connected";
// staleness shows only in the connection's words ("Updating…"), never as a page-level wait.
import type { Envelope, OState } from './types.ts';

/** What a private row shows while the daemon cannot be asked (§14.2 item 4). The bridge says the same words (`cache::PRIVATE_WORDS`). */
export const PRIVATE_WORDS = 'Private: loads when connected';

/** What a screen draws when there is no state yet, cached or read: no wait is shown on a page (AC-22). */
export const NOTHING_YET = 'Nothing to show yet.';

/** The fields a row's words are drawn from: a placeholder gets the private words in each it lacks. */
const WORD_FIELDS = ['title', 'text', 'summary', 'body', 'question', 'prompt', 'answer'] as const;

/**
 * A view with each placeholder row (`private_ref`, from the bridge's cache) given the private words in its word fields, so a screen draws
 * "Private: loads when connected" where the row's title and body would be. Everything else is returned as it came.
 */
export function withPlaceholders<T>(v: T): T {
  if (Array.isArray(v)) {
    const out = v.map(withPlaceholders);
    return (out.some((x, i) => x !== v[i]) ? out : v) as T;
  }
  if (v && typeof v === 'object') {
    const o = v as Record<string, unknown>;
    const changed: Record<string, unknown> = {};
    for (const [k, x] of Object.entries(o)) { const y = withPlaceholders(x); if (y !== x) changed[k] = y; }
    if (typeof o.private_ref === 'string') for (const f of WORD_FIELDS) if (o[f] === undefined) changed[f] = PRIVATE_WORDS;
    if (!Object.keys(changed).length) return v;
    // A copy that keeps what the escaping put on the object (its raw form for opening, under a symbol), with the changed fields set.
    return Object.assign({}, o, changed) as T;
  }
  return v;
}

/** The bridge's first draw: the state, events and cards it kept or read first, and whether they are the cache's. */
export type FirstDraw = { state: OState; events: Envelope[]; approvals: unknown; cached: boolean };

/** The first draw as the bridge's `cached` command gave it, or null when there is nothing to draw. */
export function firstDrawOf(v: unknown): FirstDraw | null {
  if (!v || typeof v !== 'object') return null;
  const o = v as Record<string, unknown>;
  const state = o.state;
  if (!state || typeof state !== 'object' || Array.isArray(state)) return null;
  const snap = o.snapshot as { events?: unknown } | null | undefined;
  const events = Array.isArray(snap?.events) ? (snap!.events as Envelope[]) : [];
  return { state: withPlaceholders(state) as OState, events: withPlaceholders(events), approvals: o.approvals ?? null, cached: o.cached === true };
}

/** Whether a read came from the app cache (the bridge marks an object it gave from the cache while the daemon is not connected). */
export const fromCache = (v: unknown): boolean => !!v && typeof v === 'object' && (v as Record<string, unknown>).from_cache === true;

/** The connection's words while what is drawn is the cache's and no read of the daemon has replaced it (§14.2 item 4). */
export function staleWords(text: string, stale: boolean): string {
  return stale ? `${text} · Updating…` : text;
}
