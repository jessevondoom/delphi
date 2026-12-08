// Host handoffs, sessions and missions (spec 138b §2.2 P3; rows 46, 34, 35, 37). Pure: the daemon's replies in, checked rows and words
// out. A handoff's body, its host and a mission's id are text a host, an agent or the operator wrote: the views draw them inert, never as
// a label, a link or a command. An id goes into a copyable command only when it has the daemon's form, shell-quoted; any other id is
// shown as `UNUSUAL_ID` and never put in a command. The daemon's fixed refusals are matched with anchored patterns.
import type { NonceItem } from './card.ts';
import { shellQuote, UNUSUAL_ID } from './owed.ts';

/** A host handoff's id as the daemon makes one: `ho_host_` and a host session's id. */
export const HANDOFF_ID = /^ho_host_[a-z0-9]{8,32}$/;
/** A mission's id as the daemon takes one, never a host session's. */
export const MISSION_ID = /^(?!host-)[a-z0-9][a-z0-9-]{0,63}$/;
/** The daemon's content hash. */
const HASH = /^[0-9a-f]{64}$/;
/** A host word: an identifier the daemon built from the host's tool name. */
const HOST = /^[A-Za-z0-9._-]{1,40}$/;

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

export type HandoffRow = { id: string; host: string; at: string; size: number };

/** The rows of an `app.handoff_list` reply: a row whose id is not of the daemon's form is left out; a host word not of its form is
 * `unknown`. No body is read from it. */
export function handoffRows(reply: unknown): HandoffRow[] {
  const list = (reply as { handoffs?: unknown } | null)?.handoffs;
  if (!Array.isArray(list)) return [];
  return list.flatMap((x) => {
    const o = (x ?? {}) as Record<string, unknown>;
    const id = str(o.handoff_id);
    if (!HANDOFF_ID.test(id)) return [];
    const size = typeof o.size_bytes === 'number' && Number.isFinite(o.size_bytes) && o.size_bytes >= 0 ? Math.floor(o.size_bytes) : 0;
    return [{ id, host: HOST.test(str(o.host)) ? str(o.host) : 'unknown', at: str(o.at), size }];
  });
}

export type HandoffView = { id: string; host: string; taint: string; target: string; runsAs: string; fallsBack: boolean; body: string; hash: string };

/** A taint level as the daemon names one (`external_untrusted`), and a role id. */
const TAINT = /^[a-z_]{1,40}$/;
const ROLE = /^[a-z][a-z0-9_-]{0,63}$/;

/** One handoff of an `app.handoff_get` reply, or `null` when it is not of the daemon's shape. Every field the daemon's hash covers is
 * kept whole and as sent, so the view draws exactly what the hash binds (§2.1 rule 6): a field not of its form is never replaced by a
 * word of this app's; the whole handoff is not drawn, and Resume is not armed (red-team read of #1072). */
export function handoffOf(reply: unknown): HandoffView | null {
  const h = ((reply ?? {}) as { handoff?: unknown }).handoff as Record<string, unknown> | undefined;
  if (!h || !HANDOFF_ID.test(str(h.handoff_id)) || !HASH.test(str(h.payload_blake3)) || typeof h.body !== 'string') return null;
  if (!HOST.test(str(h.host)) || !TAINT.test(str(h.taint)) || !ROLE.test(str(h.target_agent)) || !ROLE.test(str(h.runs_as)) || typeof h.falls_back !== 'boolean') return null;
  if (h.falls_back !== (h.runs_as !== h.target_agent)) return null;
  return { id: str(h.handoff_id), host: str(h.host), taint: str(h.taint), target: str(h.target_agent), runsAs: str(h.runs_as), fallsBack: h.falls_back, body: h.body, hash: str(h.payload_blake3) };
}

/** Whether the daemon said the session the view waits for began: a `session.started` of the app's mission with that id. An event of
 * another mission (the console's, a host session's) never ends the wait, whatever its session id (red-team read of #1072). */
export function sessionBegan(events: { type: string; mission_id?: string; payload?: Record<string, unknown> }[], mission: string, session: string): boolean {
  return events.some((e) => e.type === 'session.started' && e.mission_id === mission && e.payload?.session_id === session);
}

export type MissionRow = { id: string; last: string; open: boolean; held: boolean; current: boolean; hash: string };
export type Missions = { mission: string; session: string; sessionHash: string; rows: MissionRow[] };

/** An `app.missions_list` reply, or `null` when it is not of the daemon's shape. A row whose id or hash is not of its form is left out. */
export function missionsOf(reply: unknown): Missions | null {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (!MISSION_ID.test(str(r.mission_id)) || !HASH.test(str(r.session_blake3)) || !Array.isArray(r.missions)) return null;
  const rows = (r.missions as unknown[]).flatMap((x) => {
    const o = (x ?? {}) as Record<string, unknown>;
    if (!MISSION_ID.test(str(o.mission_id)) || !HASH.test(str(o.mission_blake3))) return [];
    return [{ id: str(o.mission_id), last: str(o.last_active), open: o.open === true, held: o.held === true, current: o.current === true, hash: str(o.mission_blake3) }];
  });
  return { mission: str(r.mission_id), session: str(r.session_id), sessionHash: str(r.session_blake3), rows };
}

/** The console's way to reopen a mission, as copyable text: the id only when it has the daemon's form, shell-quoted. */
export function missionCommand(id: string): { command: string | null; words: string } {
  if (!MISSION_ID.test(id)) return { command: null, words: UNUSUAL_ID };
  return { command: `delphi chat --mission ${shellQuote(id)}`, words: 'Or at a terminal:' };
}

/** The nonce items of P3's acts: the drawn handoff, the app's session and a mission's row, each with the daemon's hash. */
export const handoffItem = (h: HandoffView): NonceItem => ({ id: `handoff:${h.id}`, hash: h.hash });
export const sessionItem = (m: Missions): NonceItem => ({ id: `session:${m.mission}`, hash: m.sessionHash });
export const missionItem = (r: MissionRow): NonceItem => ({ id: `mission:${r.id}`, hash: r.hash });

export type WorkAct =
  | { act: 'resume'; handoff_id: string; payload_blake3: string; nonce: string }
  | { act: 'new_session'; mission_id: string; payload_blake3: string; nonce: string }
  | { act: 'open_mission'; mission_id: string; payload_blake3: string; nonce: string };

/** What each act sends: ids and the daemon's hash, with the nonce. `null` when an id is not of its form. Never a body or a folder. */
export const resumeArg = (h: HandoffView, nonce: string): WorkAct | null => (HANDOFF_ID.test(h.id) && HASH.test(h.hash) ? { act: 'resume', handoff_id: h.id, payload_blake3: h.hash, nonce } : null);
export const newSessionArg = (m: Missions, nonce: string): WorkAct | null => (MISSION_ID.test(m.mission) && HASH.test(m.sessionHash) ? { act: 'new_session', mission_id: m.mission, payload_blake3: m.sessionHash, nonce } : null);
export const openArg = (r: MissionRow, nonce: string): WorkAct | null => (MISSION_ID.test(r.id) && HASH.test(r.hash) && !r.held && !r.current ? { act: 'open_mission', mission_id: r.id, payload_blake3: r.hash, nonce } : null);

/** The daemon's fixed refusals for these acts, matched whole after the bridge's prefix, and what the view says for each. Anything else
 * is shown as the bridge gave it, inert. */
const REFUSALS: [RegExp, string][] = [
  [/^the daemon refused \(-?\d+\): the handoff changed since it was drawn: open it again$/, 'The handoff changed since it was drawn. Nothing was started: open it again.'],
  [/^the daemon refused \(-?\d+\): this handoff was already resumed$/, 'This handoff was already resumed. Nothing was started.'],
  [/^the daemon refused \(-?\d+\): this handoff has no envelope from its host, so it cannot be checked: resume it at a terminal with \/resume-host$/, 'This handoff has no envelope from its host, so this app cannot check it: resume it at a terminal with /resume-host.'],
  [/^the daemon refused \(-?\d+\): `handoff_id` is required: the app resumes the handoff it opened, and there is no "latest"$/, 'Open a handoff first: nothing resumes "the latest".'],
  [/^the daemon refused \(-?\d+\): this handoff was changed after its host left it: it is not shown or resumed$/, 'This handoff was changed after its host left it. It is not shown or resumed.'],
  [/^the daemon refused \(-?\d+\): no host handoff with that id waits for this mission's project$/, 'That handoff no longer waits for this mission\'s project.'],
  [/^the daemon refused \(-?\d+\): the session changed since it was drawn: read the missions again$/, 'Another session began since this was drawn. Nothing was started: read again.'],
  [/^the daemon refused \(-?\d+\): the mission changed since it was drawn: read the missions again$/, 'The mission changed since it was drawn. Nothing was opened: read again.'],
  [/^the daemon refused \(-?\d+\): this session was opened in a held folder and stays read-only; Delphi uses home scope: ask the operator$/, 'That mission was opened in a held folder: it is not reopened from the app.'],
  [/^this app does not hold the driver seat: press Drive here in the Work view first$/, 'This needs the driver seat: press Drive here in the Work view first. Nothing was sent.'],
  [/^the daemon refused \(-?\d+\): (`[a-z._]+` needs the driver seat: claim it with `driver` in `app\.hello`|another client holds the driver seat|another client holds the driver seat now)$/, 'This needs the driver seat, which this app no longer holds: press Drive here in the Work view. Nothing was started.'],
];

export function refusalOf(e: unknown): string {
  const said = e instanceof Error ? e.message : String(e);
  for (const [re, words] of REFUSALS) if (re.test(said)) return words;
  return said;
}

/** `12 KB`, `840 bytes`: a handoff's size, from the daemon's count. */
export const sizeWords = (n: number): string => (n < 1024 ? `${n} bytes` : `${Math.round(n / 1024)} KB`);
