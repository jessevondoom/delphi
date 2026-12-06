// A card waiting on the operator, as the app draws and answers it (spec 138a §2.2, slice A2). Pure: the daemon's fields in, what
// to draw and what to send out. The view is `screens/Card.tsx`, the only place that sends an answer.
//
// What the card shows is built from the daemon's fields (`approval.list`): role, task, tier, tool, the exact arguments the hash
// covers, the deadline, why it was raised, and for "Allow similar" the pattern the daemon built. The agent's own summary is drawn
// under that, as quoted text labelled "agent's description". An answer is the card's ids, one of the console's four answers, and
// for a denial what the operator typed; never a pattern, never any text of the card.
import { typedLine } from './requests.ts';
import type { Conn, Envelope, OState } from './types.ts';

/** One card as `approval.list` gives it (`Request::event_payload` in the engine). */
export type Card = {
  approval_id: string; task_id: string; role: string; tier: string; tool: string; pattern: string; summary: string;
  payload: unknown; payload_blake3: string; workspace: string; timeout_secs: number; similar_allowed: boolean; session_allowed: boolean;
  /** The arguments as the app's bridge wrote them from the daemon's JSON, one field each in the hash's order (`payload_fields`): a
   * number is the daemon's own digits, not what JavaScript makes of them. Absent from the sample bridge. */
  fields?: Field[];
};

/** One argument the hash covers. `approx`: a number JavaScript may have changed, drawn with a mark (no bridge text to draw it from). */
export type Field = { name: string; value: string; approx?: boolean };

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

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
      similar_allowed: c.similar_allowed === true, session_allowed: c.session_allowed === true,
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
export type AnswerArg = { approval_id: string; workspace: string; payload_blake3: string; decision: Decision; reason?: string; nonce?: string };
/** `nonce`: the card's nonce from the bridge (spec 138b §2.5 H2); the bridge checks it and takes it out before the daemon is asked. */
export function answerArg(card: Card, decision: Decision, typed: string, nonce?: string | null): AnswerArg {
  const base: AnswerArg = { approval_id: card.approval_id, workspace: card.workspace, payload_blake3: card.payload_blake3, decision };
  const reason = decision === 'deny' ? typedLine(typed, REASON_MAX) : '';
  if (reason) base.reason = reason;
  if (nonce) base.nonce = nonce;
  return base;
}

/** What a nonce is bound to (spec 138b §2.5 H2 item 1): a drawn item's id and the daemon's content hash, or an opened form. */
export type NonceItem = { id: string; hash: string } | { form: 'lesson' | 'settings' };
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
    case 'no-grant': return `This app's key does not hold \`answer\`. \`delphi app grant ${keyName || '<name>'} answer\` in a terminal gives it; until then, answer in the console (\`delphi chat\`).`;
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
  if (/^not connected to the daemon|closed the connection/.test(raw)) return { kind: 'not-connected', words: 'Not connected to the daemon: nothing was answered.' };
  const by = /already answered by ([^:\s]{1,80}): (\w+)/.exec(text);
  if (by) return by[1] === 'timeout' || by[2] === 'TimedOut' ? { kind: 'refused', words: 'Refused: the card expired.' } : { kind: 'refused', words: `Refused: it was answered elsewhere, by ${by[1]}.` };
  if (/no such pending approval/.test(text)) return { kind: 'refused', words: 'Refused: the card is no longer waiting (it expired or was answered).' };
  if (/does not match the payload shown/.test(text)) return { kind: 'refused', words: 'Refused: the action changed since this card was drawn.' };
  if (/another workspace/.test(text)) return { kind: 'refused', words: "Refused: the card belongs to another workspace." };
  if (/never covers a Red action|only where|allow_similar|allow_session/.test(text)) return { kind: 'refused', words: 'Refused: this card does not take that answer.' };
  if (/does not hold `answer`|needs the `answer` grant|no longer holds `answer`/.test(text)) return { kind: 'refused', words: "Refused: this app's key does not hold `answer` (`delphi app grant <name> answer` gives it)." };
  return { kind: 'refused', words: `Refused: ${text.slice(0, 300)}` };
}

/** Who answered a card elsewhere, from the event stream: the `by` of its `approval.resolved`, or `null` while it waits. */
export function answeredElsewhere(events: Envelope[], id: string): { by: string; resolution: string } | null {
  for (let i = events.length - 1; i >= 0; i--) {
    const e = events[i]!;
    if (e.type === 'approval.resolved' && e.payload?.approval_id === id) return { by: str(e.payload.by) || 'someone', resolution: str(e.payload.resolution) || str(e.payload.decision) || 'answered' };
  }
  return null;
}
