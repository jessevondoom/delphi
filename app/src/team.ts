// Agents and skills, and the daemon's settings, as the window lists them (spec 111 §5.5). Pure.
import { MARK_ROLES } from './avatar.ts';
import { sourceWords, type DocRow } from './kb.ts';
import type { Conn, OState } from './types.ts';
import { composerMode, noControlWords, PROMPT_MAX, seatLine } from './work.ts';
import { roster } from './view.ts';
import { tokenWords } from './daemons.ts';

/** `flag` marks a role the operator has forbidden; nothing else about a role's standing is shown (operator, 2026-11-14). */
export type AgentRow = { role: string; path: string; flag: '' | 'not allowed' };
/** Where a skill comes from, by where the daemon indexed it: `skills/custom/` is this instance's, `bundles/<org>/<name>/skills/` an org
 * bundle's, the rest ship with Delphi. */
export type Layer = 'local' | 'org' | 'system';
export type SkillRow = { name: string; path: string; source: string; layer: Layer };
/**
 * A role as Agents & Skills lists it (specs/151 §2.4 item 2, §9.2 item 2): every role the daemon's theme names, joined with its
 * manifest and with what `observe.state` says it is doing. `live`: `yes` when the state lists it, `absent` when the state does not
 * (it has no seat in this mission), `unread` when no state was read. Skill, lesson and authorization counts and the tier are not
 * served (§9.3), so they are not here.
 */
export type Seat = { activity: string; doing: string; family: string };
export type RoleRow = AgentRow & { live: 'yes' | 'absent' | 'unread'; activity: string; doing: string; family: string; seats: Seat[] };

const names = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);

/** One row per role with a manifest under `agents/<role>/`, the six of the mark first. */
export function teamRows(docs: DocRow[], session: Record<string, unknown>): AgentRow[] {
  const byRole = new Map<string, string>();
  for (const d of docs) {
    const m = /^agents\/([^/]+)\/([^/]+)$/.exec(d.rel_path);
    if (!m) continue;
    // The manifest is `AGENT.md`; another file there is listed only when the role has no manifest.
    if (!byRole.has(m[1]!) || m[2] === 'AGENT.md') byRole.set(m[1]!, d.rel_path);
  }
  const forbidden = names(session.forbidden_agents);
  const rank = (r: string) => { const i = MARK_ROLES.indexOf(r); return i < 0 ? MARK_ROLES.length : i; };
  return [...byRole].sort((a, b) => rank(a[0]) - rank(b[0]) || a[0].localeCompare(b[0])).map(([role, path]) => ({
    role, path,
    flag: forbidden.includes(role) ? 'not allowed' : '',
  }));
}

/** Every role of the theme (`info.roles`) and every role with a manifest, the six of the mark first; each with its live state. */
export function roleRows(roles: string[], docs: DocRow[], session: Record<string, unknown>, state: OState | null): RoleRow[] {
  const manifests = teamRows(docs, session);
  const forbidden = names(session.forbidden_agents);
  // `operator` is the operator's own look in the avatar table, not an agent (the avatar library leaves it out of the roster too).
  const all = new Set([...roles, ...manifests.map((m) => m.role)].filter((r) => r !== 'operator'));
  const seated = state ? roster(state) : [];
  const rank = (r: string) => { const i = MARK_ROLES.indexOf(r); return i < 0 ? MARK_ROLES.length : i; };
  return [...all].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b)).map((role) => {
    // Every seat the state lists for the role (a role can hold several), the first one's face on the chip.
    const seats = seated.filter((x) => x.role === role).map((x) => ({ activity: x.activity, doing: x.doing, family: x.family }));
    const r = seats[0];
    return {
      role, path: manifests.find((m) => m.role === role)?.path ?? '', flag: forbidden.includes(role) ? 'not allowed' : '',
      live: !state ? 'unread' : r ? 'yes' : 'absent', activity: r?.activity ?? 'idle', doing: r?.doing ?? '', family: r?.family ?? '', seats,
    };
  });
}

/** What a role's live line says: the state's own words, or why there are none. */
export const liveWords = (r: Pick<RoleRow, 'live' | 'doing'>): string => (r.live === 'yes' ? r.doing || 'Idle' : r.live === 'absent' ? 'No seat in this mission' : 'No live state read');

/** One row per skill (`skills/<name>/SKILL.md`, `skills/custom/<name>/SKILL.md`, a bundle's `…/skills/<name>/SKILL.md`), by name. */
export function skillRows(docs: DocRow[]): SkillRow[] {
  const out: SkillRow[] = [];
  for (const d of docs) {
    const m = /^(bundles\/[^/]+\/[^/]+\/)?skills\/(custom\/)?([^/]+)\/SKILL\.md$/.exec(d.rel_path);
    if (m) out.push({ name: m[3]!, path: d.rel_path, source: sourceWords(d.source_type), layer: m[1] ? 'org' : m[2] ? 'local' : 'system' });
  }
  return out.sort((a, b) => a.name.localeCompare(b.name));
}

export type Fact = { label: string; value: string };
/**
 * What the daemon says about itself in `session.snapshot`, as label and value pairs; a field it did not send is left out. The budget's
 * dollar fields are not drawn: limits are tokens, never money (specs/151 §11.7 OD-7); token use is `usageFacts`'s.
 */
export function daemonFacts(session: Record<string, unknown>): Fact[] {
  const facts: Fact[] = [];
  const add = (label: string, value: string) => { if (value) facts.push({ label, value }); };
  add('Mission', typeof session.mission_id === 'string' ? session.mission_id : '');
  add('Approvals', typeof session.mode === 'string' ? session.mode : '');
  if (typeof session.solo_mode === 'boolean') add('Solo mode', session.solo_mode ? 'on' : 'off');
  const running = Array.isArray(session.running_tasks) ? session.running_tasks.length : null;
  if (running !== null) add('Tasks running', String(running));
  const waits = Array.isArray(session.pending_approvals) ? session.pending_approvals.length : null;
  if (waits !== null) add('Waiting on you', String(waits));
  return facts;
}

const count = (v: unknown): number => (typeof v === 'number' && Number.isInteger(v) && v >= 0 ? v : 0);
const TOKEN_FIELDS = ['input_tokens', 'cache_read_tokens', 'cache_write_tokens', 'output_tokens', 'thinking_tokens'] as const;

/**
 * The mission's token use from a `usage.get` reply (specs/151 §11.7 OD-7): the token columns and the calls, summed over its rows.
 * Tokens only: the reply's `cost_usd` and `budget` are not read. Empty for a reply of another shape or with no rows.
 */
export function usageFacts(reply: unknown): Fact[] {
  const rows = (reply as { rows?: unknown } | null)?.rows;
  if (!Array.isArray(rows) || rows.length === 0) return [];
  const total = { calls: 0, input_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, output_tokens: 0, thinking_tokens: 0 };
  for (const r of rows) {
    const o = (r ?? {}) as Record<string, unknown>;
    total.calls += count(o.calls);
    for (const f of TOKEN_FIELDS) total[f] += count(o[f]);
  }
  const all = TOKEN_FIELDS.reduce((n, f) => n + total[f], 0);
  return [
    { label: 'Tokens used', value: tokenWords(all) },
    { label: 'Input', value: tokenWords(total.input_tokens) },
    { label: 'Output', value: tokenWords(total.output_tokens) },
    { label: 'Cache read', value: tokenWords(total.cache_read_tokens) },
    { label: 'Model calls', value: String(total.calls) },
  ];
}

// ---- Teach Lesson (specs/151 §11.4, slice S9) ----

/** The role every teach request goes to: the orchestrator, which never writes a lesson itself (§11.4). */
export const TEACH_TARGET = 'orchestrator';
/** The line between the code-written header and the operator's own text. */
export const TEACH_DELIMITER = '----- lesson as typed by the operator -----';
const ROLE_ID = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const TASK = /^t_\d{1,22}$/;

/** The two sibling checkboxes: the first two other interactive roles, in the order the daemon lists them (138a D2). */
export const teachSiblings = (role: string, interactive: string[]): string[] => interactive.filter((r) => r !== role).slice(0, 2);

/**
 * The role ids the daemon names (red-team read of #1135, P2-c): its theme's roles (`info.roles`, without `operator`, the operator's
 * own look) and its interactive roles. Only these may enter a teach header; a role known only from a manifest in the knowledge base
 * may not.
 */
export const namedRoles = (themeRoles: string[], interactive: string[]): string[] => [...new Set([...themeRoles.filter((r) => r !== 'operator'), ...interactive])];

/** The checkboxes, in order: the page's role when the daemon names it, then its two siblings. */
export const teachChoices = (role: string, interactive: string[], named: string[]): string[] =>
  [...(named.includes(role) ? [role] : []), ...teachSiblings(role, interactive).filter((r) => named.includes(r))];

/** The code-written part of the prompt, up to and with the delimiter line. */
const teachHead = (roles: string[]): string =>
  `Teach request for roles: ${roles.join(', ')}. Check the lesson below against the Rule of 25 and the roles' current lessons for contradictions; do not write any lesson yourself.\n${TEACH_DELIMITER}\n`;

/** How many characters the lesson may hold with these roles ticked: a turn's bound less the header and the delimiter (P2-b). */
export const teachRoom = (roles: string[]): number => Math.max(0, PROMPT_MAX - Array.from(teachHead(roles)).length);

/**
 * The prompt a teach request sends (§11.4): a header written by code naming the ticked roles by id, in checkbox order, the delimiter
 * line, then the operator's text exactly as typed. `null` when no role is ticked, a role is not of a role id's shape or is not one the
 * daemon names (`named`), the text is blank, or the whole is longer than a turn may be (`PROMPT_MAX`).
 */
export function teachPrompt(roles: string[], typed: string, named: string[]): string | null {
  if (roles.length === 0 || roles.some((r) => !ROLE_ID.test(r) || r.length > 64 || !named.includes(r)) || !typed.trim()) return null;
  return Array.from(typed).length > teachRoom(roles) ? null : `${teachHead(roles)}${typed}`;
}

/** The turn a teach request is: `app.task_submit` to the orchestrator with the assembled prompt. */
export function teachArg(roles: string[], typed: string, named: string[]): { target: string; prompt: string } | null {
  const prompt = teachPrompt(roles, typed, named);
  return prompt === null ? null : { target: TEACH_TARGET, prompt };
}

/**
 * Why Send cannot be pressed, or `''` when it can (§11.4): sample data, no daemon or no `control`, the orchestrator not interactive,
 * or the driver seat not held by this app. Pressing Send never claims the seat: the composer in Chat does that.
 */
export function teachCannot(conn: Conn | null, kind: 'app' | 'fixture' | null, interactive: string[], who: string): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to send a teach request to.';
  if (kind !== 'app') return 'Not attached to a daemon.';
  const mode = composerMode(conn);
  if (mode === 'none') return noControlWords(conn);
  if (!interactive.includes(TEACH_TARGET)) return `${who} is not an interactive role in this workspace, so a teach request cannot be routed: add \`orchestrator\` to \`[agents] interactive\` in config.toml.`;
  if (mode === 'reader') return `Sending to ${who} needs the driver seat: press Drive here in Chat's composer, then come back.`;
  if (mode !== 'driving') return seatLine(conn);
  return '';
}

/** What came back from a teach request: the task id the daemon made, or the refusal to show. Green only on a task id (§11.4). */
export type TeachOutcome = { kind: 'sent'; task: string } | { kind: 'refused'; why: string };

export function teachOutcome(reply: unknown): TeachOutcome {
  const id = (reply as { task_id?: unknown } | null)?.task_id;
  return typeof id === 'string' && TASK.test(id) ? { kind: 'sent', task: id } : { kind: 'refused', why: 'The daemon returned no task id, so the request is not known to be queued.' };
}
