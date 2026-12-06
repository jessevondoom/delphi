// The relay line (spec 001 §6E.4 item 1, with 001-A7's `· local`, §6F.1 item 4; slice A6-S3): a message from an agent this
// workspace's session does not control is shown under the messenger, never under the receiver's name or as the operator's words.
// Pure: an event in, a line out. The line is made by code from the envelope's code-set fields (`route`, `from.role`,
// `from.session`, `provenance`, `xenia_tier`) and the viewer's theme names; nothing is read from the message's text, which the view
// draws as plain text after it. An `internal` envelope has no line and shows nothing (§6E.4 item 2). Display only: nothing here is
// sent anywhere, and it binds no act.
import type { Envelope } from './types.ts';

/** A role id as the daemon writes one (the envelope holds role ids only, §6E.2 item 1). */
const ROLE = /^[a-z][a-z0-9-]{0,63}$/;

/** The roles with a badge of their own (spec 087 §3); a host session's agent (`host`) is written without one. */
const BADGED = new Set(['orchestrator', 'builder', 'architect', 'red-team', 'strategist', 'scout', 'administrator', 'assistant', 'advocate', 'messenger', 'validator', 'writer', 'investigator']);

export type Relay = {
  /** The sender's role id. */
  from: string;
  /** The sender's session, cut to six letters and digits. */
  session: string;
  /** `null`: agent text. Otherwise where the daemon recorded the operator's words. */
  record: string | null;
  local: boolean;
  /** What was relayed: drawn as text after the line, never as markup. */
  text: string;
};

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

/**
 * The relay of a `messenger.delivered` event that carries a `cross_session` envelope, or `null`: another event, an `internal`
 * envelope, or one not of the daemon's shape (any doubt shows no line, and so no claim about who sent it).
 */
export function relayOf(e: Envelope): Relay | null {
  if (e.type !== 'messenger.delivered') return null;
  const env = (e.payload?.envelope ?? null) as Record<string, unknown> | null;
  if (!env || typeof env !== 'object' || env.route !== 'cross_session') return null;
  const from = (env.from ?? {}) as Record<string, unknown>;
  const prov = (env.provenance ?? {}) as Record<string, unknown>;
  const role = str(from.role);
  if (!ROLE.test(role) || !str(from.session)) return null;
  if (prov.source !== 'agent' && !(prov.source === 'operator' && str(prov.record))) return null;
  const session = Array.from(str(from.session)).filter((c) => /[A-Za-z0-9]/.test(c)).slice(0, 6).join('') || '?';
  const record = prov.source === 'operator' ? Array.from(str(prov.record).replace(/\s+/g, ' ').trim()).slice(0, 80).join('') : null;
  return { from: role, session, record, local: env.xenia_tier === 'local', text: str(e.payload?.text) };
}

/** A role as the line writes it: its badge (`⟦cells⟧`), its theme name and its role id, or the role id alone when the theme has no name for it. */
export function who(role: string, nameOf: (role: string) => string | undefined, cellsOf: (role: string) => string | undefined): string {
  const n = (nameOf(role) ?? '').replace(/[\p{Cc}\p{Cf}\u2028\u2029]/gu, '').trim();
  const text = n && n !== role ? `${n} (${role})` : role;
  const cells = BADGED.has(role) ? cellsOf(role) : undefined;
  return cells ? `⟦${cells}⟧ ${text}` : text;
}

/** `⟦•w•⟧ <messenger name> (messenger) relays from ⟦…⟧ <sender name> (<role>) · session 3f9a01 · agent text · local`. */
export function relayLine(r: Relay, nameOf: (role: string) => string | undefined, cellsOf: (role: string) => string | undefined): string {
  const source = r.record === null ? 'agent text' : `operator's words, recorded at ${r.record}`;
  return `${who('messenger', nameOf, cellsOf)} relays from ${who(r.from, nameOf, cellsOf)} · session ${r.session} · ${source}${r.local ? ' · local' : ''}`;
}
