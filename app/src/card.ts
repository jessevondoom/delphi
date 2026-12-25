// A card waiting on the operator, as the app draws and answers it (spec 138a §2.2, slice A2). Pure: the daemon's fields in, what
// to draw and what to send out. The view is `screens/Card.tsx`, the only place that sends an answer.
//
// What the card shows is built from the daemon's fields (`approval.list`): role, task, tier, tool, the exact arguments the hash
// covers, the deadline, why it was raised, and for "Allow similar" the pattern the daemon built. The agent's own summary is drawn
// under that, as quoted text labelled "agent's description". An answer is the card's ids, one of the console's four answers, and
// for a denial what the operator typed; never a pattern, never any text of the card.
import { escaped, escapeHidden, hostShown, isHidden } from './inert.ts';
import { typedLine } from './requests.ts';
import type { CardProject, Conn, Envelope, OState, Placed } from './types.ts';

/** One card as `approval.list` gives it (`Request::event_payload` in the engine). */
export type Card = {
  approval_id: string; task_id: string; role: string; tier: string; tool: string; pattern: string; summary: string;
  payload: unknown; payload_blake3: string; workspace: string; timeout_secs: number; similar_allowed: boolean; session_allowed: boolean;
  /** The plan hash and the instance nonce the daemon showed with the card (spec 058 §24.14 E3-6 item 2); an approving answer echoes both. */
  plan_hash: string; instance: string;
  /** The arguments as the app's bridge wrote them from the daemon's JSON, one field each in the hash's order (`payload_fields`): a
   * number is the daemon's own digits, not what JavaScript makes of them. Absent from the sample bridge. */
  fields?: Field[];
  /** When it was raised, by the daemon's clock; 0 from a daemon that does not say. */
  since_ms: number;
} & Placed;

/** One argument the hash covers. `approx`: a number JavaScript may have changed, drawn with a mark (no bridge text to draw it from). */
export type Field = { name: string; value: string; approx?: boolean };

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

/** The most of a project's name or folder that is drawn (spec 151 §14.6 item 1). */
const PROJECT_MAX = 80;
/** The project a daemon's card names, or that it has none; nothing from a daemon that does not say, or of another form. */
export function placedOf(card: unknown): Placed {
  const p = (card as { project?: unknown } | null)?.project;
  if ((card as { project_unread?: unknown } | null)?.project_unread === true) return { project: { name: null, under: null, unread: true } };
  if (p === null) return { project: null };
  if (typeof p !== 'object') return {};
  const o = p as Record<string, unknown>;
  const short = (v: unknown): string | null => { const s = Array.from(str(v)); return s.length === 0 ? null : s.length > PROJECT_MAX ? `${s.slice(0, PROJECT_MAX - 1).join('')}…` : s.join(''); };
  return { project: { name: short(o.name), under: short(o.under) } };
}

/** What a card says of its project: its name with what tells it from another of the same name, or that there is none. Drawn inert. */
export const projectWords = (p: CardProject | null): string => (p === null ? 'No project' : p.unread ? 'Its project cannot be read' : p.name === null ? 'A project Delphi has no record of now' : p.under ? `${p.name} (${p.under})` : p.name);

/** A raised card or decision by its id and its mission: they are numbered in each mission, so two missions each have an `rd_001`. The
 * mission is absent only where the reply names none. */
export type CardAt = { id: string; mission?: string };
export const cardKey = (c: CardAt): string => (c.mission ? `${c.mission}/${c.id}` : c.id);
export const sameCard = (a: CardAt, b: CardAt): boolean => a.id === b.id && (!a.mission || !b.mission || a.mission === b.mission);
/** The mission a card of a reply is of, in the daemon's form, else nothing. */
export const missionOf = (card: unknown): { mission?: string } => { const m = str((card as { mission_id?: unknown } | null)?.mission_id); return MISSION_ID.test(m) ? { mission: m } : {}; };

/** The cards of an `approval.list` reply; anything not shaped as a card is left out. */
export function cardsOf(list: unknown): Card[] {
  if (!Array.isArray(list)) return [];
  return list.flatMap((x): Card[] => {
    const c = (x ?? {}) as Record<string, unknown>;
    if (!str(c.approval_id) || !/^[0-9a-f]{64}$/.test(str(c.payload_blake3)) || !str(c.workspace)) return [];
    return [{
      approval_id: str(c.approval_id), task_id: str(c.task_id), role: str(c.role), tier: str(c.tier), tool: str(c.tool), pattern: str(c.pattern),
      summary: str(c.summary), payload: c.payload ?? null, payload_blake3: str(c.payload_blake3), workspace: str(c.workspace),
      timeout_secs: typeof c.timeout_secs === 'number' && Number.isFinite(c.timeout_secs) ? c.timeout_secs : 0,
      similar_allowed: c.similar_allowed === true, session_allowed: c.session_allowed === true, plan_hash: str(c.plan_hash), instance: str(c.instance),
      since_ms: typeof c.since_ms === 'number' && c.since_ms > 0 ? c.since_ms : 0, ...placedOf(c),
      ...(Array.isArray(c.payload_fields) && c.payload_fields.every((f) => Array.isArray(f) && f.length === 2 && typeof f[0] === 'string' && typeof f[1] === 'string')
        ? { fields: (c.payload_fields as [string, string][]).map(([name, value]) => ({ name, value })) } : {}),
    }];
  });
}

/** JSON with every object's keys sorted, as the daemon hashes it (`canonical_json`): so the fields are drawn in the hash's order. */
export function canonical(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(canonical).join(',')}]`;
  if (v && typeof v === 'object') return `{${Object.keys(v).sort().map((k) => `${JSON.stringify(k)}:${canonical((v as Record<string, unknown>)[k])}`).join(',')}}`;
  return JSON.stringify(v) ?? 'null';
}

/** The arguments the hash covers, one field each, in the hash's order: a text field is its text, any other its JSON. */
export function fieldsOf(payload: unknown): Field[] {
  const one = (name: string, v: unknown): Field => ({ name, value: typeof v === 'string' ? v : canonical(v), ...(changedNumber(v) ? { approx: true } : {}) });
  if (payload && typeof payload === 'object' && !Array.isArray(payload)) {
    const o = payload as Record<string, unknown>;
    return Object.keys(o).sort().map((name) => one(name, o[name]));
  }
  return [one('(the whole action)', payload)];
}

/** A source's own name for the launch card (§24.20.3): the text a reader sees between `‹ ›`, with an embedded `‹`, `›` or `\` and every
 * invisible format character (a word joiner U+2060, a bidi control, a zero-width mark, a tag character) drawn as `\u{…}`, so the name
 * can neither close its own delimiters nor hide text. The card puts the delimiters around it; the page draws it inert as well. */
export function sourceLabel(name: string): string {
  return Array.from(name).map((c) => (isHidden(c) || /[\u200C\u200D‹›\\]/u.test(c) ? escaped(c) : c)).join('');
}

/** What a launch card (`dispatch_agent`) shows beside its arguments (spec 058 §24.20.2 item 4, AC-E7-3): each grant that needs the card with
 * its reason, and each below-threshold source the turn read, by its readable name. All text is the daemon's or a source's own; the view draws
 * it inert. `null` for any other card, or a launch card with neither. */
export interface LaunchShown { grants: { grant: string; why: string }[]; sources: { id: string; name: string | null; tier: string }[] }
export function launchShown(card: Card): LaunchShown | null {
  const p = card.payload as Record<string, unknown> | null;
  const d = card.tool === 'dispatch_agent' && p && typeof p === 'object' ? (p.display as Record<string, unknown> | undefined) : undefined;
  if (!d || typeof d !== 'object') return null;
  const str = (v: unknown): string => (typeof v === 'string' ? v : '');
  const grants = (Array.isArray(d.grants) ? d.grants : []).map((g) => g as Record<string, unknown>).filter((g) => g && typeof g === 'object').map((g) => ({ grant: str(g.grant), why: str(g.why) }));
  const sources = (Array.isArray(d.sources) ? d.sources : []).map((s) => s as Record<string, unknown>).filter((s) => s && typeof s === 'object').map((s) => ({ id: str(s.id), name: typeof s.name === 'string' && s.name ? s.name : null, tier: str(s.tier) }));
  return grants.length || sources.length ? { grants, sources } : null;
}

/** The fields a card draws: the bridge's text of them when it sent it, else what the window makes of the payload. */
export const cardFields = (card: Card): Field[] => card.fields ?? fieldsOf(card.payload);

/** Whether a value holds a number JavaScript may not hold exactly: an integer past 2^53, or a fraction (which may have lost digits). */
export function changedNumber(v: unknown): boolean {
  if (typeof v === 'number') return !Number.isSafeInteger(v);
  if (Array.isArray(v)) return v.some(changedNumber);
  if (v && typeof v === 'object') return Object.values(v).some(changedNumber);
  return false;
}

/** What "Allow similar" or "Allow for this session" covers, in words: the daemon's pattern, and for a shell pattern that keeps
 * only the programs (`shellsafe::pattern`) that any arguments are allowed. */
export function coversWords(card: Card, d: 'allow_similar' | 'allow_session'): { lead: string; tail: string } {
  const shell = (card.tool === 'shell' || card.tool === 'run_command') && card.pattern.startsWith('shell ') && !card.pattern.startsWith('shell exact:');
  const lead = d === 'allow_similar' ? 'for the rest of this task, it allows: ' : 'for every task, until the daemon stops, it allows: ';
  return { lead, tail: shell ? ', with any arguments' : '' };
}

export type Decision = 'allow' | 'allow_similar' | 'allow_session' | 'deny';
export const DECISION_LABEL: Record<Decision, string> = { allow: 'Allow', allow_similar: 'Allow similar', allow_session: 'Allow for this session', deny: 'Deny' };

/** The answers this card offers: every answer the console offers it (OD-2). "Allow similar" and "Allow for this session" on an
 * Amber card only, and only where the daemon says the card takes them. */
export function offered(card: Card): Decision[] {
  const amber = card.tier === 'amber';
  return ['allow', ...(amber && card.similar_allowed ? ['allow_similar' as const] : []), ...(amber && card.session_allowed ? ['allow_session' as const] : []), 'deny'];
}

/** Why the card was raised, in words, from its tier. */
export function raisedWords(card: Card): string {
  if (card.tier === 'red') return 'Red: this action always asks you. No mode and no earlier answer covers it.';
  if (card.tier === 'amber') return 'Amber: this action asks you in the current mode.';
  return `The daemon asked (${card.tier || 'no tier given'}).`;
}

/** The longest reason a denial carries (the daemon keeps 500 characters). */
export const REASON_MAX = 500;

/** What the window sends for an answer: the card's ids, the answer, and for a denial what the operator typed in the reason field. */
export type AnswerArg = { approval_id: string; workspace: string; payload_blake3: string; decision: Decision; reason?: string; nonce?: string; instance?: string; plan_hash?: string; trusted?: boolean };
/** `nonce`: the card's nonce from the bridge (spec 138b §2.5 H2); the bridge checks it and takes it out before the daemon is asked. */
/** `trusted`: the button press's `isTrusted` (spec 058 §24.14 E3-6 item 3). An approving answer also carries the card's instance and plan hash. */
export function answerArg(card: Card, decision: Decision, typed: string, nonce?: string | null, trusted?: boolean): AnswerArg {
  const base: AnswerArg = { approval_id: card.approval_id, workspace: card.workspace, payload_blake3: card.payload_blake3, decision };
  if (decision !== 'deny') {
    if (card.instance) base.instance = card.instance;
    if (card.plan_hash) base.plan_hash = card.plan_hash;
    if (trusted !== undefined) base.trusted = trusted;
  }
  const reason = decision === 'deny' ? typedLine(typed, REASON_MAX) : '';
  if (reason) base.reason = reason;
  if (nonce) base.nonce = nonce;
  return base;
}

/** What a nonce is bound to (spec 138b §2.5 H2 item 1): a drawn item's id and the daemon's content hash, or an opened form. */
export type NonceItem =
  | {
      id: string; hash: string; /** A `raised:` id drawn on the generic decision card (138b P2), read again there in `mission`. */ of?: 'decision'; /** Also the mission a Council, a handoff or a provisional decision was drawn in (§21.2 item 1). */ mission?: string;
      /** A fetch card's ticks (138b K2), ascending: its nonce is bound to them, and an approve must send exactly these. */ selected?: number[];
    }
  /** A reply or a document to pin (138b P4a): the bridge builds the item's id from the mission and the task or the pointer. */
  | { of: 'pin'; from: 'reply' | 'document'; mission: string; task_id?: string; pointer?: string; hash: string }
  /** A reply to save to the knowledge base (138b P4b): the bridge builds the item's id (`save:<mission>:<task id>`), so a pin's nonce is not a save's. */
  | { of: 'save'; from: 'reply'; mission: string; task_id: string; hash: string }
  | { form: 'lesson' | 'settings' | 'export' };
export const nonceItem = (card: Card): NonceItem => ({ id: card.approval_id, hash: card.payload_blake3 });

/**
 * One card's nonce requests, one at a time and in order (second red-team read of #1029, P2-1). A burst of re-arms (resize events,
 * focus with visibility) runs as one: a request still queued when a newer one is asked for is skipped, and only the newest request's
 * answer is applied, so the view never keeps a nonce the bridge has already voided. `cancel` drops whatever is queued or in flight.
 */
export class NonceQueue {
  private chain: Promise<void> = Promise.resolve();
  private gen = 0;
  ask(request: () => Promise<string>, apply: (nonce: string | null) => void): void {
    const mine = ++this.gen;
    this.chain = this.chain.then(async () => {
      if (mine !== this.gen) return;
      let n: string | null = null;
      try { n = await request(); } catch { n = null; }
      if (mine === this.gen) apply(n);
    });
  }
  cancel(): void { this.gen++; }
}

/** When the card was raised: what `observe.state` says, else the time of its `approval.requested` event. */
export function raisedAt(id: string, state: OState | null, events: Envelope[]): number {
  const s = state?.approvals?.[id]?.since_ms;
  if (typeof s === 'number' && s > 0) return s;
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i]!;
    if (e.type === 'approval.requested' && e.payload?.approval_id === id) return Date.parse(e.timestamp) || 0;
  }
  return 0;
}

/** The card's deadline: when it was raised plus its timeout. 0 when either is not known. */
export const deadlineOf = (raised: number, card: Card): number => (raised > 0 && card.timeout_secs > 0 ? raised + card.timeout_secs * 1000 : 0);

/** "expires 09:14", and the time left only when motion is allowed (spec 138a §2.2 item 5, AC-9). */
export function deadlineWords(deadline: number, now: number, still: boolean, clock: (ms: number) => string): string {
  if (!deadline) return 'no deadline given';
  const at = `expires ${clock(deadline)}`;
  if (still) return at;
  const left = Math.max(0, Math.round((deadline - now) / 1000));
  return left === 0 ? `${at} · now` : `${at} · ${Math.floor(left / 60)} min ${String(left % 60).padStart(2, '0')} s left`;
}

/** Whether motion is stilled: the operator's `DELPHI_REDUCE_MOTION=1` or `NO_COLOR` (the bridge says), or the system's setting. */
export function stillMotion(reduceMotion: boolean | undefined, media: ((q: string) => { matches: boolean }) | undefined): boolean {
  if (reduceMotion) return true;
  try { return !!media?.(REDUCE_QUERY).matches; } catch { return false; }
}

export const REDUCE_QUERY = '(prefers-reduced-motion: reduce)';
type MediaList = { matches: boolean; addEventListener?: (t: 'change', f: () => void) => void; removeEventListener?: (t: 'change', f: () => void) => void };

/** Call `changed` whenever the system's reduce-motion setting changes, so a card drawn before the change follows it. Returns how
 * to stop listening. */
export function watchMotion(media: ((q: string) => MediaList) | undefined, changed: () => void): () => void {
  let list: MediaList | undefined;
  try { list = media?.(REDUCE_QUERY); } catch { return () => {}; }
  if (!list?.addEventListener) return () => {};
  list.addEventListener('change', changed);
  return () => list?.removeEventListener?.('change', changed);
}

/** The workspace's `/reduce-motion`, from `session.snapshot` (a window started from the Dock never sees the shell's environment). */
export const sessionStill = (session: unknown): boolean => (session as { reduce_motion?: unknown } | null)?.reduce_motion === true;

/** The answer buttons ignore input for this long after the card is first drawn and after its layout changes (AC-5). */
export const GUARD_MS = 500;

/**
 * No answer by surprise: a click counts only once the card has stood still for [`GUARD_MS`]. `relayout` is told what the card's
 * layout is each time it is drawn; when that changes (a field opened, a button appeared or went, an outcome shown), the wait
 * starts again. `moved` starts it again for a change the card does not draw itself (the window was resized).
 */
export class ClickGuard {
  private at: number;
  private key: string | null = null;
  constructor(private readonly now: () => number) { this.at = now(); }
  relayout(key: string): void { if (key !== this.key) { this.key = key; this.at = this.now(); } }
  /** Start the wait again for a change the card does not draw itself: the window resized, came back into focus or into view. */
  moved(): void { this.at = this.now(); }
  accepts(): boolean { return this.now() - this.at >= GUARD_MS; }
  /** How long until a click counts. */
  wait(): number { return Math.max(0, GUARD_MS - (this.now() - this.at)); }
}

/** What `watchMoves` listens on: the window, the document and the bridge's report of a window move (the app's alone). */
type Listens = {
  addEventListener(type: string, f: (e: Event) => void, capture?: boolean): void;
  removeEventListener(type: string, f: (e: Event) => void, capture?: boolean): void;
};
export type MoveSources = { win?: Listens; doc?: Listens; onMove?: (f: () => void) => () => void };

/** Whether a pointer went down on the title bar, the window's one drag region (spec 138a-A1 §12.2 item 5). */
const onTitleBar = (e: Event): boolean => {
  const t = e.target as { closest?: (sel: string) => unknown } | null;
  return typeof t?.closest === 'function' && !!t.closest('header.titlebar');
};

/**
 * Call `moved` whenever what is under the pointer may have moved without the card drawing anything: the window resized, came back
 * into focus or into view, a drag of the window may start or has ended (a pointer down on the title bar, the next pointer up) or the
 * window moved (the framework's `tauri://move`, through the bridge). A drag held against a screen edge stops the window while the pointer goes on, so after the
 * release an answer could sit under it (spec 138a-A1 §12.2 item 6). Returns how to stop listening.
 */
export function watchMoves(moved: () => void, s: MoveSources): () => void {
  // A drag held against a screen edge may report no move at all: the release that ends a drag begun on the bar starts the wait again too.
  let dragging = false;
  const down = (e: Event) => { if (onTitleBar(e)) { dragging = true; moved(); } };
  const up = () => { if (dragging) { dragging = false; moved(); } };
  s.win?.addEventListener('resize', moved);
  s.win?.addEventListener('focus', moved);
  s.doc?.addEventListener('visibilitychange', moved);
  // In the capture phase, so nothing on the way (the framework's drag script stops its `mousedown`) keeps it from this view.
  s.doc?.addEventListener('pointerdown', down, true);
  s.doc?.addEventListener('pointerup', up, true);
  const off = s.onMove?.(moved);
  return () => {
    s.win?.removeEventListener('resize', moved);
    s.win?.removeEventListener('focus', moved);
    s.doc?.removeEventListener('visibilitychange', moved);
    s.doc?.removeEventListener('pointerdown', down, true);
    s.doc?.removeEventListener('pointerup', up, true);
    off?.();
  };
}

/** What stands between this window and answering: nothing (`answer`), or why it cannot. */
export type Ability = 'answer' | 'old-daemon' | 'no-grant' | 'read-only' | 'not-connected' | 'sample';
export function ability(conn: Conn, kind: 'app' | 'fixture' | undefined, oldDaemon: boolean): Ability {
  if (kind !== 'app') return 'sample';
  if (!conn.connected) return 'not-connected';
  if (!conn.paired) return 'read-only';
  // Before the key's grants (spec 138b AC-18): a daemon without the method says so whatever the key holds.
  if (oldDaemon || daemonLacks(conn, 'answer', 'answer')) return 'old-daemon';
  return conn.grants?.includes('answer') ? 'answer' : 'no-grant';
}

/**
 * Whether the attached daemon lacks `method` (in the window's words, as the bridge gives them: `answer`, `task.cancel`), which `grant`
 * lists (spec 138b §2.5 H3 item 1, §2.1 rule 11). A daemon whose hello
 * named no `methods` predates the list, and every such released daemon also predates the app's methods, so it lacks them whatever
 * the key holds. A daemon that named them lacks `method` when the key holds `grant` and the list leaves the method out; when the key
 * does not hold `grant` the list says nothing of the method, and the key's grant is what is missing.
 */
export function daemonLacks(conn: Conn, method: string, grant: string): boolean {
  if (!conn.paired) return false;
  if (!Array.isArray(conn.methods)) return true;
  return (conn.grants ?? []).includes(grant) && !conn.methods.includes(method);
}

/** What the card says in place of the buttons when it cannot answer. */
export function abilityWords(a: Ability, keyName?: string | null): string {
  switch (a) {
    case 'answer': return '';
    case 'old-daemon': return 'This daemon is older than the app and cannot take an answer from it: update this daemon (`delphi update`, then restart it). Until then, answer this card in the console (`delphi chat`).';
    case 'no-grant': return `This app's key does not hold \`answer\`. ${grantCommand(keyName, 'answer')} Until then, answer in the console (\`delphi chat\`).`;
    case 'read-only': return 'This window only reads: it has no paired key. `delphi app` in a terminal pairs it; until then, answer in the console (`delphi chat`).';
    case 'not-connected': return 'Not connected to the daemon, so nothing can be answered from here.';
    default: return 'Sample data: there is no daemon to answer.';
  }
}

/** Where an answer stands: being sent, or what the reply said. */
export type Outcome =
  | { kind: 'sending'; decision: Decision }
  | { kind: 'committed'; words: string }
  | { kind: 'refused'; words: string }
  | { kind: 'old-daemon' }
  | { kind: 'not-connected'; words: string }
  /** The bridge refused the act before the daemon was asked (spec 138b H2: the nonce): nothing was answered, the card stays. */
  | { kind: 'held'; words: string };

/** What the daemon's reply to an answer means, in words (spec 138a §2.2 item 6). */
export function outcomeOf(reply: unknown, decision: Decision): Outcome {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (r.resolution === 'approved') return { kind: 'committed', words: decision === 'allow_similar' ? 'Allowed, and similar actions for the rest of this task.' : decision === 'allow_session' ? 'Allowed, and similar actions for the rest of this session.' : 'Allowed.' };
  if (r.resolution === 'denied') return { kind: 'committed', words: 'Denied.' };
  if (r.resolution === 'timed_out') return { kind: 'refused', words: 'Refused: the card expired before the answer reached it.' };
  return { kind: 'committed', words: 'Answered.' };
}

/** A refusal, in words. The daemon's text is data: it is drawn as text, and only its shape decides which words are shown. */
export function refusedOf(e: unknown): Outcome {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  const text = raw.replace(/^the daemon refused \(-?\d+\): /, '');
  if (/unknown method|is listed under no grant/.test(text)) return { kind: 'old-daemon' };
  if (/the bridge refused it and asked the daemon nothing/.test(raw)) return { kind: 'held', words: 'Not sent: the card was not on screen long enough, or it changed. Nothing was answered; answer again in a moment.' };
  if (/^not connected to (?:the daemon|Delphi)|closed the connection/.test(raw)) return { kind: 'not-connected', words: 'Not connected to the daemon: nothing was answered.' };
  const by = /already answered by ([^:\s]{1,80}): (\w+)/.exec(text);
  if (by) return by[1] === 'timeout' || by[2] === 'TimedOut' ? { kind: 'refused', words: 'Refused: the card expired.' } : { kind: 'refused', words: `Refused: it was answered elsewhere, by ${by[1]}.` };
  if (/no such pending approval/.test(text)) return { kind: 'refused', words: 'Refused: the card is no longer waiting (it expired or was answered).' };
  if (/does not match the payload shown/.test(text)) return { kind: 'refused', words: 'Refused: the action changed since this card was drawn.' };
  if (/another workspace/.test(text)) return { kind: 'refused', words: "Refused: the card belongs to another workspace." };
  if (/never covers a Red action|only where|allow_similar|allow_session/.test(text)) return { kind: 'refused', words: 'Refused: this card does not take that answer.' };
  if (/does not hold `answer`|needs the `answer` grant|no longer holds `answer`/.test(text)) return { kind: 'refused', words: "Refused: this app's key does not hold `answer` (`delphi app grant <name> answer` gives it)." };
  return { kind: 'refused', words: `Refused: ${text.slice(0, 300)}` };
}

// ── Spec 138b §2.4 K1: the `source` card ("Trust this source?"). ────────────────────────────────────────────────────────────────
//
// The daemon raises one for a host that is not on the trusted list (spec 098 R4-R8) and lists it on `sources.cards`: the host in
// ASCII (what the answer binds), its Unicode form for an IDN, and counts. The card is drawn from those counts and the host alone,
// never from a summary and never with page text. The answer is `trust` with a kind from the closed list (no kind is preselected),
// `reject` or `not_now`, bound to the card's id, its mission and the daemon's hash of the host, the counts and the choices. What each
// answer covers, and the operator's answer once sent, are words of this file, never the daemon's or a model's.

/** The closed list of kinds a trusted source is recorded as (spec 028 §10.3; the bridge's `answer::SOURCE_KINDS`). */
export const SOURCE_KINDS = ['standards', 'government', 'journal', 'encyclopedia', 'documentation', 'news'] as const;
export type SourceKind = (typeof SOURCE_KINDS)[number];
export type SourceChoice = 'trust' | 'reject' | 'not_now';
export const SOURCE_CHOICES: readonly SourceChoice[] = ['trust', 'reject', 'not_now'];
export const SOURCE_LABEL: Record<SourceChoice, string> = { trust: 'Trust this source', reject: 'Reject', not_now: 'Not now' };
/** What each answer covers, in the app's words (spec 098 §20.9 P1 3): drawn by code beside its button. */
export const SOURCE_SCOPE: Record<SourceChoice, string> = {
  trust: 'exact host only: this host, not its subdomains',
  reject: 'host and subdomains: never fetched again',
  not_now: 'nothing is recorded about the host; the card is put off',
};

/** The counts a source card is drawn from, in the order they are drawn. */
export const SOURCE_COUNTS = [
  ['runs', 'Research runs that met it'], ['pages', 'Pages kept'], ['claims', 'Claims kept'], ['quotes_found', 'Quotes found in their page'],
  ['contested', 'Claims contested'], ['disproved', 'Claims disproved'],
] as const;
export type SourceCount = (typeof SOURCE_COUNTS)[number][0];

/** One open `source` card as `sources.cards` gives it, checked for shape. `inexact`: counts JavaScript may not hold to the last digit. */
export type SourceCard = {
  id: string; mission_id: string; host: string; host_unicode: string | null; payload_blake3: string;
  counts: Record<SourceCount, number>; inexact: SourceCount[]; project?: CardProject | null;
  /** The kinds offered: the closed list, less any the daemon does not list. Never one the daemon names and this app does not know. */
  kinds: SourceKind[];
};

const RAISED_ID = /^raised:[A-Za-z0-9_-]{1,64}$/;
const MISSION_ID = /^[a-z0-9][a-z0-9-]{0,63}$/;
/** A host as the daemon gives it: ASCII, lower case, its IDN labels in punycode. */
const ASCII_HOST = /^(?=.{1,253}$)[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)*$/;

/** A host's Unicode form, or `null` when it is not one to show: not a string of at most 253 code points, all ASCII, not the
 * evidence's, or not this host once the system's own IDNA turns it back into punycode (`URL`). */
export function unicodeOf(uni: unknown, evidence: unknown, host: string): string | null {
  // Its ASCII is a host's alone (no `@`, `/`, `:` or capital that the URL parser would read as something else or fold).
  if (typeof uni !== 'string' || uni !== evidence || !/[^\x00-\x7f]/.test(uni) || /[\x00-\x2c\x2f\x3a-\x60\x7b-\x7f]/.test(uni) || Array.from(uni).length > 253) return null;
  try { return new URL(`http://${uni}/`).hostname === host ? uni : null; } catch { return null; }
}

/** The cards of a `sources.cards` reply. A card not of the daemon's shape (an id, a mission, a hash or a host of another shape, a
 * count that is not a whole number, evidence that names another host) is left out, so nothing malformed can be answered. */
export function sourceCardsOf(reply: unknown): SourceCard[] {
  const list = (reply as { cards?: unknown } | null)?.cards;
  if (!Array.isArray(list)) return [];
  return list.flatMap((x): SourceCard[] => {
    const c = (x ?? {}) as Record<string, unknown>;
    const ev = (c.evidence ?? {}) as Record<string, unknown>;
    const host = str(c.host);
    if (!RAISED_ID.test(str(c.id)) || !MISSION_ID.test(str(c.mission_id)) || !/^[0-9a-f]{64}$/.test(str(c.payload_blake3)) || !ASCII_HOST.test(host) || ev.host !== host) return [];
    // The Unicode form is shown only when it is the daemon's for this host (red-team read of #1047, P1 a): outside ASCII, the same in
    // the evidence the hash covers, and turned back into punycode it is the host itself. Otherwise only the ASCII host is shown, so
    // an `xn--` host never passes for a clean name.
    const uni = unicodeOf(c.host_unicode, ev.host_unicode, host);
    const counts = {} as Record<SourceCount, number>;
    const inexact: SourceCount[] = [];
    for (const [k] of SOURCE_COUNTS) {
      const n = ev[k];
      if (typeof n !== 'number' || !Number.isInteger(n) || n < 0) return [];
      counts[k] = n;
      if (!Number.isSafeInteger(n)) inexact.push(k);
    }
    const listed = Array.isArray(c.kinds) ? c.kinds.filter((k): k is string => typeof k === 'string') : [];
    return [{ id: str(c.id), mission_id: str(c.mission_id), host, host_unicode: uni, payload_blake3: str(c.payload_blake3), counts, inexact, kinds: SOURCE_KINDS.filter((k) => listed.includes(k)), ...placedOf(c) }];
  });
}

/** What the window sends for a source card's answer; the bridge checks each field's shape (`answer::source_params`). */
export type SourceAnswerArg = { approval_id: string; mission_id: string; payload_blake3: string; choice: SourceChoice; kind?: SourceKind; nonce?: string };
/** The answer for `choice`, or `null` for a `trust` with no kind picked: Trust cannot be sent without one. A kind goes with Trust only. */
export function sourceAnswerArg(card: SourceCard, choice: SourceChoice, kind: SourceKind | null, nonce?: string | null): SourceAnswerArg | null {
  if (choice === 'trust' && (!kind || !card.kinds.includes(kind))) return null;
  const base: SourceAnswerArg = { approval_id: card.id, mission_id: card.mission_id, payload_blake3: card.payload_blake3, choice };
  if (choice === 'trust' && kind) base.kind = kind;
  if (nonce) base.nonce = nonce;
  return base;
}

export const sourceNonceItem = (card: SourceCard): NonceItem => ({ id: card.id, hash: card.payload_blake3, mission: card.mission_id });

/** The operator's answer as the card confirms it: the app's own words, the kind picked and the card's ASCII host. */
export function sourceConfirm(card: SourceCard, choice: SourceChoice, kind: SourceKind | null): string {
  if (choice === 'trust') return `${SOURCE_LABEL.trust}, as ${kind ?? '(no kind)'}: ${card.host}, ${SOURCE_SCOPE.trust}.`;
  if (choice === 'reject') return `Reject: ${card.host}, ${SOURCE_SCOPE.reject}.`;
  return `Not now: ${SOURCE_SCOPE.not_now}.`;
}

/** A source answer's outcome: an `Outcome`, or `recorded`: the card was interrupted after an earlier answer was recorded, and only
 * that answer finishes it. A result, not an error: the card stays, and the operator may send that answer again. */
export type SourceOutcome = Exclude<Outcome, { kind: 'sending' }> | { kind: 'sending' } | { kind: 'recorded'; words: string; choice: SourceChoice; recordedKind?: SourceKind };

/** The daemon's reply to a source answer, in the app's words; `changed: false` says the list already held it. */
export function sourceOutcomeOf(reply: unknown, card: SourceCard, choice: SourceChoice, kind: SourceKind | null): SourceOutcome {
  const r = (reply ?? {}) as Record<string, unknown>;
  const already = r.changed === false && choice !== 'not_now' ? ' The list already held it.' : '';
  if (choice === 'trust') return { kind: 'committed', words: `Trusted ${card.host} as ${kind ?? 'its kind'}: the exact host only.${already}` };
  if (choice === 'reject') return { kind: 'committed', words: `Rejected ${card.host} and its subdomains.${already}` };
  return { kind: 'committed', words: 'Put off: nothing was recorded about the host.' };
}

/** The daemon's refusals of a source answer, each matched whole (red-team read of #1047, P2 c): a refusal that only contains one of
 * these words, such as text an agent wrote, is not taken for it. */
const SOURCE_REFUSALS = {
  recorded: /^this card was already answered `(trust|reject|not_now)`(?: as `(standards|government|journal|encyclopedia|documentation|news)`)?; only that answer can finish it$/,
  gone: /^no outstanding decision `raised:[A-Za-z0-9_-]{1,64}`(?: in mission `[a-z0-9][a-z0-9-]{0,63}`)? \(a card is answered once\)$/,
  changed: /^the card changed since it was shown; open it again$/,
  shape: /^(?:`trust` needs a `kind`, one of [a-z, ]{1,120}|`kind` goes with `trust` only|a source card's `decision` is trust, reject or not_now|this answer is a source card's; the card is not one)$/,
};

/** A refusal of a source answer, in words. The daemon's text is data: only its whole shape decides which words are shown. An
 * interrupted card names the answer recorded, and for Trust its kind when the daemon says it (098 A1-S3 says the answer only). */
export function sourceRefusedOf(e: unknown): SourceOutcome {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  const text = raw.replace(/^the daemon refused \(-?\d+\): /, '');
  const was = SOURCE_REFUSALS.recorded.exec(text);
  if (was) {
    const choice = was[1] as SourceChoice;
    const kind = was[2] as SourceKind | undefined;
    const which = choice === 'trust' ? (kind ? `${SOURCE_LABEL.trust}, as ${kind},` : `${SOURCE_LABEL.trust} (the daemon did not say with which kind)`) : SOURCE_LABEL[choice];
    return { kind: 'recorded', choice, ...(kind ? { recordedKind: kind } : {}), words: `Already answered: ${which} was recorded before an interruption. Only that answer finishes this card; send it again to finish.` };
  }
  if (SOURCE_REFUSALS.gone.test(text)) return { kind: 'refused', words: 'Refused: the card is no longer waiting (it was answered).' };
  if (SOURCE_REFUSALS.changed.test(text)) return { kind: 'refused', words: "Refused: the source's counts changed since this card was drawn. Open it again." };
  if (SOURCE_REFUSALS.shape.test(text)) return { kind: 'refused', words: 'Refused: this card does not take that answer.' };
  return refusedOf(e);
}

// ── Spec 138b §14.2 K1b: a source card's claims ("Show claims"). ────────────────────────────────────────────────────────────────
//
// `sources.claims {host, cursor?}` (spec 098 §20.11 F1) lists the claims that cite an open card's exact host, newest first, at most 50 a
// page, each claim's text cut at 600 characters and the whole reply marked untrusted. They are drawn in a view of their own, never on
// the card or in its confirmation, as text: every string is escaped again here (`escapeHidden`), whatever the bridge did. Nothing on
// this view is bound: it is a read, with no nonce.

/** The derived statuses of a claim (spec 098 §7.6 ladder; `delphi_core::knowledge_status::Status::as_str`): a closed list. */
export const CLAIM_STATUSES = ['noted', 'corroborated', 'substantiated', 'vetted', 'checking', 'validated', 'contested', 'disproved', 'retired'] as const;
export type ClaimStatus = (typeof CLAIM_STATUSES)[number];
/** The most claims a page holds, and the most characters of a claim's text, as the daemon cuts them; held to again here. */
export const CLAIMS_PAGE_MAX = 50;
export const CLAIM_TEXT_MAX = 600;
/** The most claims the view keeps drawn, whatever the daemon's `total` says: past it "Load more" is not offered. */
export const CLAIMS_SHOWN_MAX = 1_000;

/** One claim as the view draws it. `url`: an address `open_url` takes; `urlText`: an address that is drawn as text only. */
export type SourceClaim = { id: string; text: string; cut: boolean; status: ClaimStatus | null; url: string | null; urlText: string | null };
/** One page of `sources.claims`. `total`: the daemon's count, `null` when it is not a whole number this window can show. */
export type ClaimsPage = { host: string; claims: SourceClaim[]; total: number | null; next: string | null };

/** An address the bridge's `open_url` opens (`lib.rs`, `web_address`): `http://` or `https://`, in lower case, at most 2,048
 * characters, no space, control or format character (a bidirectional mark), quote, backslash or angle bracket anywhere, and an
 * authority that is a host alone, with a port of at most 65535 and no userinfo (red-team read of #1069, P1: `https://trusted.gov@evil.example`
 * must not pass for `trusted.gov`). It must parse as a URL with that host, and have a host to show beside the link ([`hostShown`]).
 * Any other is drawn as text. */
export function webLink(url: string): boolean {
  if (url.length > 2048 || !/^https?:\/\//.test(url) || /[\s\p{Cc}\p{Cf}"'`\\<>]/u.test(url)) return false;
  const authority = url.replace(/^https?:\/\//, '').split(/[/?#]/)[0] ?? '';
  const parts = /^([A-Za-z0-9][\p{L}\p{N}.-]*)(?::(\d{1,5}))?$/u.exec(authority);
  if (!parts || (parts[2] !== undefined && Number(parts[2]) > 65535)) return false;
  try {
    const u = new URL(url);
    if (u.username || u.password || !u.hostname) return false;
  } catch { return false; }
  return hostShown(url) !== '';
}

const CURSOR = /^c\d{1,9}$/;
const cap = (s: string, n: number): [string, boolean] => { const c = Array.from(s); return c.length > n ? [c.slice(0, n).join(''), true] : [s, false]; };

/** A page of `sources.claims` for `host`, or `null` when the reply is not of the daemon's shape: another host, not marked untrusted,
 * or no list of claims. A claim with no id is left out; at most [`CLAIMS_PAGE_MAX`] are kept and each text is cut at
 * [`CLAIM_TEXT_MAX`]. A `source_url` is kept as a link only when `open_url` would take it ([`webLink`]); any other address, and every
 * `source_url_text`, is text. */
export function claimsOf(reply: unknown, host: string): ClaimsPage | null {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (r.host !== host || r.trust !== 'untrusted' || !Array.isArray(r.claims)) return null;
  const claims = r.claims.slice(0, CLAIMS_PAGE_MAX).flatMap((x): SourceClaim[] => {
    const c = (x ?? {}) as Record<string, unknown>;
    const id = escapeHidden(str(c.id)).slice(0, 128);
    if (!id) return [];
    const [text, cut] = cap(escapeHidden(str(c.text)), CLAIM_TEXT_MAX);
    const status = CLAIM_STATUSES.find((k) => k === c.status) ?? null;
    const given = typeof c.source_url === 'string' ? c.source_url : null;
    const url = given !== null && webLink(given) ? given : null;
    // One source row: a link, or else the address as text (red-team read of #1069, P2): never both.
    const textual = url !== null ? null : [given, typeof c.source_url_text === 'string' ? c.source_url_text : null].find((v) => v) ?? null;
    return [{ id, text, cut, status, url, urlText: textual === null ? null : cap(escapeHidden(textual), 2048)[0] }];
  });
  const total = typeof r.total === 'number' && Number.isSafeInteger(r.total) && r.total >= 0 ? r.total : null;
  const next = typeof r.next_cursor === 'string' && CURSOR.test(r.next_cursor) ? r.next_cursor : null;
  return { host, claims, total, next };
}

/** The daemon's refusal of a claims read once the card was answered (spec 098 §20.11 F1), matched whole: a host with no open card. */
const CLAIMS_ANSWERED = /^this card was answered(?: or is not open)?; its claims are not shown here$/;

/** A refused claims read, in words: the answered card as a plain notice in the app's words, anything else as the bridge said it. */
export function claimsRefusedOf(e: unknown): { kind: 'answered' | 'refused'; words: string } {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  const text = raw.replace(/^the daemon refused \(-?\d+\): /, '');
  if (CLAIMS_ANSWERED.test(text)) return { kind: 'answered', words: 'This card was answered, or is no longer open: its claims are not shown here.' };
  if (/unknown method|no such method|is listed under no grant/.test(text)) return { kind: 'refused', words: 'This daemon cannot list a source card\'s claims: update it (`delphi update`, then restart it).' };
  return { kind: 'refused', words: escapeHidden(raw) };
}

/** "the status ..." in the app's words; a status this app does not know is said so, never drawn from the daemon's text. */
export const claimStatusWords = (s: ClaimStatus | null): string => s ?? 'a status this app does not know';

/** Who answered a card elsewhere, from the event stream: the `by` of its `approval.resolved`, or `null` while it waits. */
export function answeredElsewhere(events: Envelope[], id: string): { by: string; resolution: string } | null {
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i]!;
    if (e.type === 'approval.resolved' && e.payload?.approval_id === id) return { by: str(e.payload.by) || 'someone', resolution: str(e.payload.resolution) || str(e.payload.decision) || 'answered' };
  }
  return null;
}

// ── Spec 138b §2.2 P2: the generic decision card. ────────────────────────────────────────────────────────────────────────────────
//
// Any open raised decision (`raised:<id>`: a spec, a question, a Council's choice, a release, a budget) or the digest's current pick
// (`digest:<pick id>`, the accept-all card among them) opens one card, read with `app.decision_get` under `private` (no brief is
// started). Everything on it but this file's words was written by an agent or the daemon: drawn as text with its hidden characters
// marked, labelled with who wrote it. An answer is the decision's id, its mission, the daemon's hash, a choice's id and, for a raised
// decision, one line the operator typed; never a label, a title or any text the card drew. The daemon says which method answers it and
// with which choices; the card offers those alone.

/** One choice as the daemon lists it. */
export type DecisionChoice = { id: string; label: string; reversible: boolean };
/** How the card is answered: `resolve` (`app.decision_resolve`, `answer`), `answer` (`app.digest_answer`, `answer`), `review`
 * (`app.digest_review`, `review`), or `source` (a source card, answered on its own card). */
export type DecideAct = 'resolve' | 'answer' | 'review' | 'source';
export type DecisionView = {
  id: string; mission_id: string; source: 'raised' | 'digest'; kind: string; tier: string; title: string; requester: string; raised_at: string;
  summary: string; changes: string[]; recommendation: { choice_id: string; why: string } | null; choices: DecisionChoice[];
  /** Fields the hash covers that the card draws as they came: a raised decision's `related`, a digest pick's items, a source's counts. */
  related: string; items: string; evidence: string;
  payload_blake3: string;
  act: DecideAct; grant: 'answer' | 'review'; offered: string[];
  /** Spec 138b §19.5 item 2 (V1's fields): "If you accept" and "If you don't", from code by the kind (`says` empty) or the raiser's own
   * (`says` is the daemon's "<role> says"); empty when there are none. */
  ifAccept: string; ifDecline: string; says: string;
  /** Spec 138b §19.5 item 6: the notice the item raises (`{kind, role}`), only for a Red item; `null` for none. */
  notify: Notice | null;
};

/** A system notification as the daemon names it (spec 138b §19.5 item 6): the kind and the role, never the item's text. */
export type Notice = { kind: string; role: string };
/** A notice of the daemon's shape: a kind and a role of the forms the bridge takes; anything else is none. */
export function noticeOf(v: unknown): Notice | null {
  const o = (v ?? null) as Record<string, unknown> | null;
  if (!o || typeof o !== 'object') return null;
  const kind = str(o.kind);
  const role = str(o.role);
  return /^[a-z_]{1,32}$/.test(kind) && /^[a-z][a-z-]{0,31}$/.test(role) ? { kind, role } : null;
}

const DECISION_ID = /^(raised:[A-Za-z0-9_-]{1,64}|digest:[A-Za-z0-9._-]{1,128})$/;
const ACTS: readonly DecideAct[] = ['resolve', 'answer', 'review', 'source'];
/** The kinds the daemon names, each drawn as this app's own words. Any other kind is drawn as "a decision". */
export const DECISION_KIND: Record<string, string> = {
  spec: 'a spec', question: 'a question', council: "a Council's choice", release: 'a release', budget: 'a budget', source: 'a source to trust',
  claim_review: 'a claim to review', staged_note: 'a staged learn note', acquisition: 'sources to acquire', provisional_note: 'a provisional memory note',
  consolidation: 'a consolidation proposal', accept_all: 'vetted claims to accept',
};
/** Whether `id` is a decision id this card opens and sends back. */
export const isDecisionId = (id: string): boolean => DECISION_ID.test(id);

const jsonText = (v: unknown): string => (v === null || v === undefined ? '' : typeof v === 'string' ? v : canonical(v));

/** The decision of an `app.decision_get` reply, checked for shape; `null` when it is not one this card can draw and answer. */
export function decisionOf(reply: unknown): DecisionView | null {
  const r = (reply ?? {}) as Record<string, unknown>;
  const d = (r.decision ?? {}) as Record<string, unknown>;
  const a = (r.answer ?? {}) as Record<string, unknown>;
  const act = ACTS.find((x) => x === a.act);
  if (!DECISION_ID.test(str(d.id)) || !/^[0-9a-f]{64}$/.test(str(d.payload_blake3)) || !MISSION_ID.test(str(r.mission_id)) || !act) return null;
  const choices = Array.isArray(d.choices) ? d.choices.flatMap((c): DecisionChoice[] => {
    const o = (c ?? {}) as Record<string, unknown>;
    return str(o.id) ? [{ id: str(o.id), label: str(o.label), reversible: o.reversible === true }] : [];
  }) : [];
  const rec = (d.recommendation ?? null) as Record<string, unknown> | null;
  const offered = Array.isArray(a.choices) ? a.choices.filter((c): c is string => typeof c === 'string' && choices.some((x) => x.id === c)) : [];
  return {
    id: str(d.id), mission_id: str(r.mission_id), source: str(d.id).startsWith('raised:') ? 'raised' : 'digest', kind: str(d.kind), tier: str(d.tier),
    title: str(d.title), requester: str(d.requester), raised_at: str(d.raised_at), summary: str(d.summary),
    changes: Array.isArray(d.changes) ? d.changes.filter((c): c is string => typeof c === 'string') : [],
    recommendation: rec && str(rec.choice_id) ? { choice_id: str(rec.choice_id), why: str(rec.why) } : null,
    choices, related: jsonText(d.related), items: jsonText(d.items), evidence: jsonText(d.evidence), payload_blake3: str(d.payload_blake3),
    act, grant: a.grant === 'review' ? 'review' : 'answer', offered,
    ifAccept: str(d.if_accept), ifDecline: str(d.if_decline), says: d.if_accept || d.if_decline ? str(d.says) : '', notify: noticeOf(d.notify),
  };
}

/** The longest typed note an answer to a raised decision carries (the daemon keeps 400 characters of a note). */
export const NOTE_MAX = 400;

/** What the window sends for an export (spec 138b P4a): a fixed word and the mission's id, with the export form's nonce. The daemon builds
 * the Markdown; the bridge names the file and writes it (`src-tauri/src/export.rs`). */
export type ExportArg = { scope: 'session' | 'mission'; mission?: string; nonce: string };
/** What the window sends for a pin (spec 138b P4a): a reply by its task id or a document by its pointer, each with the daemon's hash of
 * what was drawn, and the item's nonce. The bridge checks each field's form (`export::pin_params`). */
export type PinArg = ({ from: 'reply'; task_id: string } | { from: 'document'; pointer: string }) & { content_blake3: string; mission: string; nonce: string };
/** What the window sends to save to the knowledge base (spec 138b P4b): a reply by its task id with the daemon's hash of what was drawn and
 * its nonce, or a dropped file by the token the bridge gave for it (never a path: the bridge keeps the path, `src-tauri/src/drop.rs`). */
export type SaveArg = { from: 'reply'; task_id: string; content_blake3: string; mission: string; nonce: string } | { drop_token: string };

/** What the window sends for a decision's answer; the bridge checks each field's shape (`answer::decision_params`). */
export type DecideArg = { act: 'resolve' | 'answer' | 'review'; id: string; mission_id: string; choice_id: string; payload_blake3: string; conditions?: string; nonce?: string };
/** The answer for `choice`, or `null` when the card does not offer it (a choice the console keeps, or a source card). */
export function decideArg(d: DecisionView, choice: string, typed: string, nonce?: string | null): DecideArg | null {
  if (d.act === 'source' || !d.offered.includes(choice)) return null;
  const base: DecideArg = { act: d.act, id: d.id, mission_id: d.mission_id, choice_id: choice, payload_blake3: d.payload_blake3 };
  const note = d.act === 'resolve' ? typedLine(typed, NOTE_MAX) : '';
  if (note) base.conditions = note;
  if (nonce) base.nonce = nonce;
  return base;
}

/** The decision's nonce item: its id and the daemon's hash, read again with `app.decision_get` (`of`) in its mission. */
export const decisionNonceItem = (d: DecisionView): NonceItem => ({ id: d.id, hash: d.payload_blake3, of: 'decision', mission: d.mission_id });

// ── Spec 138b §19.5 item 4 (V2): the snooze. ─────────────────────────────────────────────────────────────────────────────────────
//
// A snooze hides an item until its time and changes nothing else (`app.decision_snooze`, under `answer`, recorded by the daemon so every
// client agrees). It goes through the decision's own path (`bridge.decide`, act `snooze`) with the decision's nonce, bound to its id and
// the daemon's hash of what was drawn. A Red item is never snoozed; a card (an approval, a source) is answered, not snoozed.

/** The three snoozes, in the order the menu lists them, with the key that picks each while the menu is open. */
export const SNOOZES = [['later_today', 'Later today', 'l'], ['tomorrow', 'Tomorrow', 't'], ['back', "Until I'm back", 'b']] as const;
export type Until = (typeof SNOOZES)[number][0];
/** What the window sends for a snooze; the bridge checks each field's shape (`answer::decision_params`). */
export type SnoozeArg = { act: 'snooze'; id: string; mission_id: string; payload_blake3: string; until: Until; nonce?: string };

/** What stands between this window and snoozing the decision: nothing (`''`), or why not. */
export function snoozeWords(d: DecisionView, conn: Conn, kind: 'app' | 'fixture' | undefined): string {
  if (d.tier === 'red') return 'A Red item is never snoozed: it waits for your answer.';
  if (d.act === 'source') return 'A source card is answered on its own card, not snoozed.';
  if (kind !== 'app' || !conn.connected || !conn.paired) return 'Snoozing needs a paired key and the daemon.';
  if (daemonLacks(conn, 'decision.snooze', 'answer')) return 'This daemon is older than the app and cannot snooze: `delphi update`, then restart it.';
  if (!(conn.grants ?? []).includes('answer')) return "Snoozing needs the `answer` grant, which this app's key does not hold.";
  return '';
}

/** The snooze for `until`, or `null` when the decision is Red or a source card. */
export function snoozeArg(d: DecisionView, until: Until, nonce?: string | null): SnoozeArg | null {
  if (d.tier === 'red' || d.act === 'source' || !SNOOZES.some(([u]) => u === until)) return null;
  const base: SnoozeArg = { act: 'snooze', id: d.id, mission_id: d.mission_id, payload_blake3: d.payload_blake3, until };
  if (nonce) base.nonce = nonce;
  return base;
}

/** What the window says after a snooze: this app's words only. */
export const snoozedWords = (until: Until): string => `Snoozed ${({ later_today: 'until later today', tomorrow: 'until tomorrow', back: "until you're back" } as const)[until]}. Nothing else changed; it comes back by itself.`;

/** The choice a key answers (spec 138b §19.5 item 1, one key per answer): `1` to `9` for the offered choices by their number on the
 * card. Never Enter, never a key with a modifier, never a repeat; `null` for any other key. */
export function choiceForKey(d: DecisionView, e: { key: string; metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean; repeat?: boolean }): string | null {
  if (e.metaKey || e.ctrlKey || e.altKey || e.repeat || !/^[1-9]$/.test(e.key)) return null;
  const c = d.choices[Number(e.key) - 1];
  return c && d.offered.includes(c.id) ? c.id : null;
}

/** The window's word for the method that answers the decision, as `daemonLacks` compares it. */
const ACT_METHOD: Record<'resolve' | 'answer' | 'review', string> = { resolve: 'decision.resolve', answer: 'digest.answer', review: 'digest.review' };

/** What stands between this window and answering the decision: nothing (`''`), or the words to show instead of the buttons. */
export function decideWords(d: DecisionView, conn: Conn, kind: 'app' | 'fixture' | undefined, keyName?: string | null): string {
  if (kind !== 'app') return 'Sample data: there is no daemon to answer.';
  if (!conn.connected) return 'Not connected to the daemon, so nothing can be answered from here.';
  if (!conn.paired) return 'This window only reads: it has no paired key. `delphi app` in a terminal pairs it; until then, answer in the console (`delphi chat`).';
  if (d.act === 'source') return 'This is a source asking for your trust: answer it on its own card, from "Sources asking for your trust" in the Work view.';
  if (daemonLacks(conn, ACT_METHOD[d.act], d.grant)) return 'This daemon is older than the app and cannot take this answer from it: update this daemon (`delphi update`, then restart it). Until then, answer it in the console\'s decisions pane.';
  if (!(conn.grants ?? []).includes(d.grant)) return `This answer needs the \`${d.grant}\` grant, which this app's key does not hold. ${grantCommand(keyName, d.grant)} Until then, answer it in the console's decisions pane.`;
  if (d.offered.length === 0) return 'The app offers none of this decision\'s choices: answer it in the console\'s decisions pane.';
  return '';
}

/** `delphi app grant '<name>' <grant>` when the key's name is of the daemon's form, single-quoted; otherwise where to find the name. */
export function grantCommand(name: string | null | undefined, grant: 'answer' | 'review' | 'control' | 'private' | 'ratify'): string {
  return name && /^app-[0-9a-f]{6}$/.test(name) ? `\`delphi app grant '${name}' ${grant}\` in a terminal gives it.` : `\`delphi app list\` in a terminal names this key, and \`delphi app grant <name> ${grant}\` gives it.`;
}

/** The daemon's refusals of a decision answer, each matched whole: text that only contains these words is not taken for them. */
const DECIDE_REFUSALS: [RegExp, string][] = [
  [/^(?:the (?:decision|digest item) changed since you looked at it; open it again|the accept-all card changed, or does not take that answer; open it again)$/, 'Refused: the decision changed since this card was drawn, or does not take that answer. Go back and open it again.'],
  [/^(?:no outstanding decision `(?:raised|digest):[A-Za-z0-9._:-]{1,140}`|no digest item is waiting|that digest item is not the one waiting now; open what is waiting again|that accept-all card is not open|that card was left for now; it is not waiting)$/, 'Refused: this decision is no longer waiting (it was answered, or the digest moved on).'],
  [/^(?:`choice_id` is not one of this decision's choices|from the app this digest item takes [a-z ]{1,40}; its other choices are the console's)$/, 'Refused: this decision does not take that answer from the app.'],
  [/^(?:this digest item acts when answered: it is answered with `app\.digest_review`, which needs the `review` grant(?: and the driver seat)?|this digest item only records a reading: it is answered with `app\.digest_answer`)$/, 'Refused: this digest item is answered by the other method; go back and open it again.'],
  [/^(?:`app\.digest_review` needs the `review` grant, which this key does not hold|this key no longer holds `review`|this app's key does not hold `review`: [^\n]{0,200})$/, "Refused: this app's key does not hold `review`."],
];

/** A refusal of a decision answer, in words. The daemon's text is data: only its whole shape decides which words are shown. */
export function decideRefusedOf(e: unknown): Outcome {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  const text = raw.replace(/^the daemon refused \(-?\d+\): /, '');
  for (const [re, words] of DECIDE_REFUSALS) if (re.test(text)) return { kind: 'refused', words };
  return refusedOf(e);
}

/** What the daemon's reply to a decision answer means, in this app's words: the choice sent, by its number and id. */
export function decidedWords(d: DecisionView, choice: string): string {
  const n = d.choices.findIndex((c) => c.id === choice) + 1;
  return n > 0 ? `Answered: choice ${n} was recorded.` : 'Answered.';
}

// ── Spec 138b §2.4 K2: the `fetch_request` card (pages to fetch, searches to run). ─────────────────────────────────────────────────────────────
//
// The daemon raises one at the end of a research run for the pages the run asked for and no search returned (spec 098 §20.10 D1b,
// A1-S6), and lists it on `sources.cards` as `fetch_requests`. Each item is a web address (https, the daemon's ASCII form, with its
// host's two forms, its registrable domain and its marks) or, from 098 A1-S6b, a recall query with its search provider. The list was
// put together by a model from the pages it read, so the card says that in this app's words, draws every item inert and in full, and
// ticks nothing. The answer is `approve` with the ticked items' indices, ascending, or `decline`; never a URL or any text of the card.

/** At most this many items on a card (098 §20.10 D1b; the daemon's `fetch_request::MAX_ITEMS`). A card with more is not drawn. */
export const FETCH_MAX = 10;
/** The marks a web address may carry, each in this app's words (the daemon's `fetch_request::MARKS`). */
export const FETCH_MARKS = ['query_string', 'fragment', 'long_path'] as const;
export type FetchMark = (typeof FETCH_MARKS)[number];
export const FETCH_MARK_WORDS: Record<FetchMark, string> = {
  query_string: 'has a query string (the part after ?)',
  fragment: 'has a fragment (the part after #)',
  long_path: 'has a path longer than 120 characters',
};
/** The longest path before an address is marked `long_path` (the daemon's own limit). */
const LONG_PATH = 120;
/** The longest recall query or provider name drawn: a longer one is not cut, the card is not drawn. */
const QUERY_MAX = 1_000;
/** A search provider's name, as the daemon names one: data, never prose (red-team read of #1076, P2). */
const PROVIDER = /^[a-z0-9_-]{1,64}$/;
/** The longest address drawn: a longer one is not cut, the card is not drawn. */
const URL_MAX = 2_048;

/** What each item is, in words (AC-15). */
export const FETCH_TYPE_WORDS = { url: 'web address', query: 'search query' } as const;

/** The card's summary, in this app's own words (the daemon's is not drawn): where the list came from and what a tick does. */
export const FETCH_SUMMARY =
  'Research proposed these: web addresses it could not reach through any search, and searches it would run. A model put this list together from the pages it read, so those pages may have steered what is here. Nothing is ticked for you: tick only what you want done. Each ticked web address is fetched once, with no redirect followed, and each ticked search is sent once; nothing unticked is fetched or sent.';

export type FetchItem =
  | { index: number; type: 'url'; url: string; host: string; host_unicode: string | null; registrable: string; marks: FetchMark[] }
  | { index: number; type: 'query'; query: string; provider: string };
/** One open `fetch_request` card as `sources.cards` gives it, checked for shape. */
export type FetchCard = { id: string; mission_id: string; payload_blake3: string; items: FetchItem[] } & Placed;

/** The marks this app finds in an address itself: a `?`, a `#`, a path over [`LONG_PATH`] characters. */
function marksOf(u: URL, url: string): FetchMark[] {
  const out: FetchMark[] = [];
  if (url.includes('?')) out.push('query_string');
  if (url.includes('#')) out.push('fragment');
  if (Array.from(u.pathname).length > LONG_PATH) out.push('long_path');
  return out;
}

/** One web address item, or `null` when it is not of the daemon's shape: an https address in printable ASCII whose authority is its
 * host alone (no userinfo, no port), that the system's own parser reads back unchanged with that host; a registrable domain the host
 * is or ends in; marks from the known list. The marks drawn are the daemon's and this app's own, together. */
function fetchUrlOf(o: Record<string, unknown>, index: number): FetchItem | null {
  const url = str(o.url);
  const host = str(o.host);
  const registrable = str(o.registrable);
  if (!url || url.length > URL_MAX || !/^[\x21-\x7e]+$/.test(url) || /["'`<>\\^{|}]/.test(url) || !url.startsWith('https://')) return null;
  if (!ASCII_HOST.test(host) || /^\d+(?:\.\d+){3}$/.test(host) || !ASCII_HOST.test(registrable) || !(host === registrable || host.endsWith(`.${registrable}`))) return null;
  if (url.slice('https://'.length).split(/[/?#]/)[0] !== host) return null;
  let u: URL;
  try { u = new URL(url); } catch { return null; }
  if (u.protocol !== 'https:' || u.username || u.password || u.port || u.hostname !== host || u.href !== url) return null;
  if (!Array.isArray(o.marks) || o.marks.some((m) => !FETCH_MARKS.includes(m as FetchMark))) return null;
  const mine = marksOf(u, url);
  const marks = FETCH_MARKS.filter((m) => mine.includes(m) || (o.marks as unknown[]).includes(m));
  return { index, type: 'url', url, host, host_unicode: unicodeOf(o.host_unicode, o.host_unicode, host), registrable, marks };
}

/** One recall query item (098 A1-S6b), or `null`: a query and a provider of text, neither cut, so neither too long to draw whole. */
function fetchQueryOf(o: Record<string, unknown>, index: number): FetchItem | null {
  const query = str(o.query);
  const provider = str(o.provider);
  if (!query || Array.from(query).length > QUERY_MAX || !PROVIDER.test(provider)) return null;
  return { index, type: 'query', query, provider };
}

/** A card of the daemon's shape, or `null`. Every item must be drawable whole and numbered by its place: an answer names items by
 * index over the one list the hash covers, so a card with any item this app cannot draw is not drawn at all (nothing is dropped). */
function fetchCardOf(x: unknown): FetchCard | null {
  const c = (x ?? {}) as Record<string, unknown>;
  if (!RAISED_ID.test(str(c.id)) || !MISSION_ID.test(str(c.mission_id)) || !/^[0-9a-f]{64}$/.test(str(c.payload_blake3))) return null;
  if (!Array.isArray(c.items) || c.items.length < 1 || c.items.length > FETCH_MAX) return null;
  const items: FetchItem[] = [];
  for (const [i, raw] of c.items.entries()) {
    const o = (raw ?? {}) as Record<string, unknown>;
    if (o.index !== i) return null;
    const item = o.type === 'url' ? fetchUrlOf(o, i) : o.type === 'query' ? fetchQueryOf(o, i) : null;
    if (!item) return null;
    items.push(item);
  }
  return { id: str(c.id), mission_id: str(c.mission_id), payload_blake3: str(c.payload_blake3), items, ...placedOf(c) };
}

/** The `fetch_request` cards of a `sources.cards` reply; a card not of the daemon's shape is left out, so it cannot be answered. */
export function fetchRequestsOf(reply: unknown): FetchCard[] {
  const list = (reply as { fetch_requests?: unknown } | null)?.fetch_requests;
  return Array.isArray(list) ? list.flatMap((x) => fetchCardOf(x) ?? []) : [];
}

/** Whether the reply lists `id` as a `fetch_request` card at all, drawable or not: one that is not drawable says so (it is declined
 * in the console) rather than being drawn as gone. */
export function fetchRequestListed(reply: unknown, at: CardAt): boolean {
  const list = (reply as { fetch_requests?: unknown } | null)?.fetch_requests;
  return Array.isArray(list) && list.some((x) => sameCard({ id: str((x as { id?: unknown } | null)?.id), ...missionOf(x) }, at));
}

export type FetchChoice = 'approve' | 'decline';
export const FETCH_CHOICES: readonly FetchChoice[] = ['approve', 'decline'];
export const FETCH_LABEL: Record<FetchChoice, string> = { approve: 'Fetch the ticked items once', decline: 'Fetch none' };

/** What the window sends for a fetch card's answer; the bridge checks each field's shape (`answer::fetch_params`). */
export type FetchAnswerArg = { approval_id: string; mission_id: string; payload_blake3: string; choice: FetchChoice; selected?: number[]; nonce?: string };

/** The ticks, as the answer sends them: each an item of the card, once, ascending. */
export const tickedOf = (card: FetchCard, ticked: readonly number[]): number[] =>
  [...new Set(ticked)].filter((i) => Number.isInteger(i) && card.items.some((it) => it.index === i)).sort((a, b) => a - b);

/** The answer for `choice`, built from the ticks alone, or `null` for an approve with nothing ticked (or a tick that is not an item of
 * the card): it cannot be sent. A decline sends no ticks. */
export function fetchAnswerArg(card: FetchCard, choice: FetchChoice, ticked: readonly number[], nonce?: string | null): FetchAnswerArg | null {
  const base: FetchAnswerArg = { approval_id: card.id, mission_id: card.mission_id, payload_blake3: card.payload_blake3, choice };
  if (choice === 'approve') {
    const selected = tickedOf(card, ticked);
    if (selected.length === 0 || selected.length !== new Set(ticked).size) return null;
    base.selected = selected;
  }
  if (nonce) base.nonce = nonce;
  return base;
}

/** The fetch card's nonce item: its id, the daemon's hash and the ticks as they stand (red-team read of #1076, P1 1). Each tick asks
 * for a nonce bound to the new ticks, and the bridge refuses an approve whose `selected` is not the set its nonce was issued for. */
export const fetchNonceItem = (card: FetchCard, ticked: readonly number[]): NonceItem => ({ id: card.id, hash: card.payload_blake3, mission: card.mission_id, selected: tickedOf(card, ticked) });

const itemWords = (n: number): string => `${n} ${n === 1 ? 'item' : 'items'}`;

/** The operator's answer as the card confirms it: this app's words and the items' numbers, never their text. */
export function fetchConfirm(choice: FetchChoice, selected: readonly number[]): string {
  return choice === 'approve' ? `Fetch once: ${itemWords(selected.length)} (number ${selected.map((i) => i + 1).join(', ')}).` : 'Fetch none: nothing is fetched.';
}

/** A fetch answer's outcome: an `Outcome`, or `busy` (a research run is going: nothing was answered, the card stays open to answer
 * again), or `spent` (the answer was recorded but nothing was fetched: the card is closed, a plain result). */
export type FetchOutcome = Exclude<Outcome, { kind: 'sending' }> | { kind: 'sending' } | { kind: 'busy'; words: string } | { kind: 'spent'; words: string };

/** The daemon's reply to a fetch answer, in this app's words. */
export function fetchOutcomeOf(choice: FetchChoice, selected: readonly number[]): FetchOutcome {
  return choice === 'approve'
    ? { kind: 'committed', words: `Approved: ${itemWords(selected.length)} will be fetched or sent once, by a new research run on this topic.` }
    : { kind: 'committed', words: 'Declined: nothing will be fetched.' };
}

/** The daemon's refusals of a fetch answer (098 A1-S6a, `fetch_request.rs`, `app_requests.rs`), each matched whole: text that only
 * contains them, such as words a page or a model wrote, is not taken for them. */
const FETCH_REFUSALS = {
  busy: /^a research run is going; answer this card again when it ends$/,
  spent: /^the answer was recorded but nothing was fetched: the continuation could not start; ask for these sources again$/,
  changed: /^this card changed since it was shown; read it again$/,
  gone: /^no outstanding decision `raised:[A-Za-z0-9_-]{1,64}`(?: in mission `[a-z0-9][a-z0-9-]{0,63}`)? \(a card is answered once\)$/,
  old: /^this card is more than 7 days old; it is no longer answered$/,
  shape: /^(?:a fetch_request card's answer takes `approval_id` \(raised:<id>\), `mission_id`, `payload_blake3` and `decision`|`approve` needs `selected`, the ticked items' indices|`decline` takes no `selected`|a fetch_request card's `decision` is approve or decline|this answer is a fetch_request card's; the card is not one|the card's items could not be read|`selected` is a list of the ticked items' indices|`selected` names at least one item; to fetch none, decline|each index in `selected` is a whole number|an index in `selected` is not an item of this card|`selected` lists each index once, in ascending order|`selected` goes with a fetch_request card only|every parameter is a string, but `selected`, a list of the ticked items' indices)$/,
};

/** A refusal of a fetch answer, in this app's words. The daemon's text is data: only its whole shape decides which words are shown. */
export function fetchRefusedOf(e: unknown): FetchOutcome {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  const text = raw.replace(/^the daemon refused \(-?\d+\): /, '');
  if (FETCH_REFUSALS.busy.test(text)) return { kind: 'busy', words: 'Not answered: a research run is going. Nothing was fetched and this card is still open; answer it again when the run ends.' };
  if (FETCH_REFUSALS.spent.test(text)) return { kind: 'spent', words: 'Your answer was recorded, but nothing was fetched: the research could not be continued. This card is closed; to fetch these, ask for them again in a new research run.' };
  if (FETCH_REFUSALS.changed.test(text)) return { kind: 'refused', words: 'Refused: the list changed since this card was drawn (a later research run updated it). Nothing was fetched. Go back and open it again.' };
  if (FETCH_REFUSALS.gone.test(text)) return { kind: 'refused', words: 'Refused: the card is no longer waiting (it was answered).' };
  if (FETCH_REFUSALS.old.test(text)) return { kind: 'refused', words: 'Refused: the card is more than 7 days old and is no longer answered. Nothing was fetched.' };
  if (FETCH_REFUSALS.shape.test(text)) return { kind: 'refused', words: 'Refused: this card does not take that answer. Nothing was fetched.' };
  return refusedOf(e);
}
