// What Settings shows of `/settings` (spec 138b §18.2 P8, spec 146 row 40): each role's shipped tier, the operator's override and the
// tier in force; the pace; the mission's token use and the Council's token ceiling; and a count of the setting proposals waiting. It is
// read from the daemon's `app.settings_get` (`read`), through the bridge's fixed word `settings`, and drawn as text. Nothing here
// changes a setting: each row names the terminal command that does. Tokens, never money (§18.2 P8 item 3).
import { daemonLacks } from './card.ts';
import { tokenWords } from './daemons.ts';
import type { Conn } from './types.ts';

export type RoleTier = { role: string; shipped: string; override: string | null; effective: string };
export type SettingsRead = {
  roles: RoleTier[];
  pace: string;
  tokens: { used: number; calls: number; councilCap: number | null };
  /** How many setting proposals wait for a yes. Their text is never sent to the app; they are answered at a terminal. */
  waiting: number;
};

/**
 * The daemon's canonical roles, in its order (`crates/delphi-engine/src/frontmatter.rs`, `ROLES`; `test/settings_138b_p8.test.tsx` holds
 * the two equal). Settings draws one row for each, in this order, in every state, so a reply that is partial or in another order moves
 * no row (AC-18). A role the reply does not carry keeps its row with `—`.
 */
export const CANONICAL_ROLES = ['orchestrator', 'builder', 'architect', 'investigator', 'scout', 'strategist', 'red-team', 'writer', 'messenger', 'validator', 'administrator', 'assistant', 'advocate'] as const;
const word = (v: unknown, max: number): string | null => (typeof v === 'string' && v.length > 0 && v.length <= max ? v : null);
const count = (v: unknown): number | null => (typeof v === 'number' && Number.isSafeInteger(v) && v >= 0 ? v : null);

/**
 * `app.settings_get`'s reply, as Settings draws it, or `null` when any part is not of the daemon's shape: a role row that is malformed,
 * names no canonical role or repeats one, or a Council ceiling that is neither `null` (off) nor a count. Nothing is guessed: a cap that
 * cannot be read is never shown as "off", the less restrictive reading (red-team t_0015 P1-5); the view keeps its last good values.
 */
export function settingsOf(reply: unknown): SettingsRead | null {
  if (!reply || typeof reply !== 'object') return null;
  const r = reply as Record<string, unknown>;
  const t = (r.tokens ?? {}) as Record<string, unknown>;
  const p = (r.proposals ?? {}) as Record<string, unknown>;
  const pace = word(r.pace, 64);
  const used = count(t.used);
  const calls = count(t.calls);
  const waiting = count(p.waiting);
  const councilCap = t.council_cap === null ? null : count(t.council_cap);
  if (!Array.isArray(r.roles) || r.roles.length > CANONICAL_ROLES.length || pace === null || used === null || calls === null || waiting === null) return null;
  if (t.council_cap !== null && councilCap === null) return null;
  const roles: RoleTier[] = [];
  for (const x of r.roles) {
    const o = (x ?? {}) as Record<string, unknown>;
    const role = word(o.role, 64);
    const shipped = word(o.shipped, 64);
    const effective = word(o.effective, 64);
    const override = o.override === null ? null : word(o.override, 64);
    if (role === null || shipped === null || effective === null || (o.override !== null && override === null)) return null;
    if (!(CANONICAL_ROLES as readonly string[]).includes(role) || roles.some((y) => y.role === role)) return null;
    roles.push({ role, shipped, override, effective });
  }
  return { roles, pace, tokens: { used, calls, councilCap }, waiting };
}

/** How many tokens, in words; the Council's ceiling says when it is off. */
export const tokensShown = (n: number): string => tokenWords(n);
export const councilShown = (n: number | null): string => (n === null ? 'off' : tokenWords(n));
/** The proposals row: a count, and where they are answered. */
export function waitingWords(n: number): string {
  if (n === 0) return 'none waiting';
  return `${n} waiting for your yes · answered at a terminal`;
}

/**
 * Why Settings cannot read these values here, or `''` when it can: not attached, a sample window, no paired key, a key without `read`,
 * or a daemon that predates `app.settings_get` (spec 138b §2.1 rule 11, H3: the notice takes the rows' place, at the same size).
 */
export function settingsCannot(kind: string | null, conn: Conn): string {
  if (kind === null) return 'Not attached to a daemon: these are read from it.';
  if (kind !== 'app') return '';
  if (!conn.connected) return 'Shown when a daemon is connected.';
  if (!conn.paired) return 'Read with a paired key: run `delphi app` in a terminal to pair this window. Until then, /settings in `delphi chat` shows them.';
  if (!(conn.grants ?? []).includes('read')) return "This app's key does not hold `read`.";
  if (daemonLacks(conn, 'settings.get', 'read')) return 'This daemon must be updated to show these settings here: `delphi update`, then restart it. Until then, /settings in `delphi chat` shows them.';
  return '';
}

/**
 * A failed `app.settings_get`, in words. The daemon's text is data: only its shape picks the words. FORBIDDEN (-32001, the key may
 * not read, or no longer may) and every other failure clear the values shown (red-team t_0016 (a)); only a malformed reply keeps them.
 */
export function readRefusedWords(e: unknown): string {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  if (/^the daemon refused \(-32001\)/.test(raw)) return "Refused: this app's key may not read these settings now (`delphi app grant <name> read` gives it). Nothing is shown.";
  if (/paired key/.test(raw)) return 'Not read: this window has no paired key (run `delphi app` in a terminal once). Nothing is shown.';
  return `Not read: ${raw.slice(0, 200)}. Nothing is shown until the daemon answers.`;
}
