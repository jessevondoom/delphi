import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { Crumbs, Narrow, PageHead } from '../components/Page.tsx';
import { Agent } from '../Badge.tsx';
import { Rich } from '../Rich.tsx';
import { colorOf, fillOf } from '../avatar.ts';
import type { Bridge } from '../bridge.ts';
import { ClickGuard, GUARD_MS, NonceQueue } from '../card.ts';
import { typedLine, type Asked, type Request } from '../requests.ts';
import { escapeHidden } from '../inert.ts';
import type { Conn, Envelope, Info, OState } from '../types.ts';
import { clock, councilEntries, isBlind, isDecided, seatsOf } from '../view.ts';
import { canControl, noControlWords } from '../work.ts';
import { Segmented } from '../components/Segmented.tsx';
import { Inert, noEnter } from './Card.tsx';
import {
  DEFAULT_SEATS, DEPTHS, SEATS_MAX, SEATS_MIN, STATE_WORDS, addable, chosenLine, councilsOf, estimateLine, estimateOf, ifYouChoose, isDefaultSeats,
  nextSteps, roundsOf, rowsFromState, rulingLine, seatDone, seatForm, seatProgress, tierOf, type CouncilRow, type Depth, type Estimate,
} from '../councils.ts';
import { DOTS, workingLabel } from '../motion.ts';
import { nameOf } from '../avatar.ts';

/** `conn` and `send` (spec 138b P2 items 3-4): start a Council and follow its verdict from here, through the frame's `send`; absent in a
 * window that cannot (the sample data), which then says so. */
type Props = { info: Info | null; state: OState | null; events: Envelope[]; light: boolean; pick: number; bridge?: Bridge | null; conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean;
  /** Spec 151 §2.2 item 3: the front page by default; `detail` opens on `pick` (a Council opened from its Decisions row). */
  view?: 'front' | 'detail';
  /** Spec 138b §19.6 item 2 (V3): open with the start sheet showing (Chat's "New Council"); `still`: reduce motion, as the frame read it. */
  sheet?: boolean; onSheetShown?: () => void; still?: boolean };

/** A live Council's one round tag (spec 151 §2.2 item 3, the prototype's single amber tag in place of the five stage pills). */
/** A seat's stance line (§11.5 row 2): its Round 2 recommendation as the daemon recorded it, or that none is in. */
export const stanceLine = (critique: { recommendation: string } | null): string => (critique?.recommendation ? `Recommends ${stanceWords(critique.recommendation)}` : 'No Round 2 recommendation yet');

/** The longest recommendation a stance line or chip draws, in characters, before it is cut with an ellipsis. */
export const STANCE_MAX = 80;
/** A seat's recommendation as a line draws it (red-team read of #1142, P2-4): cut at `STANCE_MAX` characters, then hidden characters escaped. */
export function stanceWords(rec: string): string {
  const chars = Array.from(rec.replace(/[ \t\n\r]+/g, ' ').trim());
  return escapeHidden(chars.length > STANCE_MAX ? `${chars.slice(0, STANCE_MAX - 1).join('')}…` : chars.join(''));
}

export const roundTag = (phase: string): string => (phase === 'round 1' ? 'ROUND 1 OF 3 · BLIND STANCES' : phase === 'round 2' ? 'ROUND 2 OF 3 · CROSS-EXAMINATION' : phase === 'escalated' ? 'NEEDS YOUR DECISION' : 'VERDICT READY');

const clockNow = (): number => (typeof performance !== 'undefined' ? performance.now() : Date.now());

/** The most a proposition holds from the app, in characters (spec 138b §2.2 P2 item 3). */
export const PROPOSITION_MAX = 4000;
/** The console's tiers (`--tier`), and the default: the roles' own. */
export const TIERS = ['', 'fast', 'workhorse', 'frontier'] as const;
export type Tier = (typeof TIERS)[number];

/** "Start a Council": the proposition exactly as the operator typed it (1 to 4,000 characters, never cut) and a tier, or `null`. */
/** The window's word for starting a Council: the request's name, and the method `app.hello` lists when the daemon serves it. */
const START = 'council.start' as const;

/** `seats` (spec 138b §19.6 item 2, V3): the sheet's seats, sent only when they are not the console's default set, so a daemon from before
 * V3 still takes a default Council; fewer than 3 or more than 5, or a repeated or malformed role, and nothing is sent. */
export function councilStart(typed: string, tier: Tier, seats?: readonly string[]): Request | null {
  if (!typed.trim() || Array.from(typed).length > PROPOSITION_MAX) return null;
  if (seats && (seats.length < SEATS_MIN || seats.length > SEATS_MAX || new Set(seats).size !== seats.length || !seats.every(seatForm))) return null;
  const chosen = seats && !isDefaultSeats(seats) ? { seats: [...seats] } : {};
  return { what: START, arg: { proposition: typed, ...(tier ? { tier } : {}), ...chosen } };
}

/** "Follow": the last verdict's next steps, an option by its number only (never its label), and `again` to start them a second time. */
export function councilFollow(council: string, verdict: string, option: number | null, again: boolean, nonce?: string | null): Request {
  return { what: 'council.follow', arg: { council_id: council, verdict_blake3: verdict, ...(option ? { option } : {}), ...(again ? { again: true as const } : {}), ...(nonce ? { nonce } : {}) } };
}

/** What stands between this window and starting or following a Council: `''`, or the words to show instead of the buttons. */
export function councilWords(conn: Conn | undefined, canSend: boolean, fixture: boolean | undefined): string {
  if (fixture) return 'Sample data: there is no daemon to start a Council on.';
  if (!conn || !canSend) return 'This window cannot start or follow a Council.';
  if (!canControl(conn)) return noControlWords(conn);
  if (!(conn.methods ?? []).includes(START)) return 'This daemon must be updated to start a Council from the app: `delphi update`, then restart it. Until then, use /council in `delphi chat`.';
  return '';
}

/** A refusal of a start or a follow, in this app's words. The daemon's text can name a ruling's options (an agent's words), so only
 * fixed shapes are recognised and nothing of the text is shown. */
export function councilRefused(e: unknown): { words: string; again: boolean } {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  if (/those steps were already started/.test(raw)) return { words: 'Those steps were already started (see the Work view). "Start them again" starts them a second time.', again: true };
  if (/no Council has given a verdict|recorded no next steps/.test(raw)) return { words: 'This Council recorded no next steps to follow. Read its record and say what to do.', again: false };
  if (/this Council needs your choice/.test(raw)) return { words: 'This Council escalated: follow one of its options by its number.', again: false };
  if (/is never lowered|--tier|`tier`/.test(raw)) return { words: 'Refused: a Council is raised on demand, never lowered; that tier would lower a seat. Choose a higher tier, or the default.', again: false };
  if (/the bridge refused|not a request this app makes|not of the shape/.test(raw)) return { words: 'Not sent: the proposition is empty or longer than 4,000 characters, or the choice is not one this app sends.', again: false };
  if (/does not hold `control`|needs the `control` grant/.test(raw)) return { words: "Refused: this app's key does not hold `control`.", again: false };
  // Spec 138b §19.6 (V3): the sheet's seats, and a ruling that is no longer the mission's latest; fixed words, no role named back.
  if (/cannot take a Council seat|3 to 5 distinct seats|`seats` is a list/.test(raw)) return { words: 'Refused: a Council needs 3 to 5 different seats, each a role that is working now (not the orchestrator, which rules).', again: false };
  if (/is not the latest one|verdict changed since it was drawn/.test(raw)) return { words: 'This ruling is no longer the latest in its mission, or it changed since it was drawn: open it again. An earlier ruling is chosen from `delphi chat`.', again: false };
  return { words: 'Refused by the daemon. Try it in `delphi chat` to see why.', again: false };
}

/**
 * The start sheet (spec 138b §19.6 item 2, V3; the prototype v2's New Council sheet): a question box, the seats as badges (the console's
 * default three; add or remove, 3 to 5), Council or Panel, the depth in plain words, the daemon's token estimate, and Start, disabled
 * until there is a question. Start is the one confirmation; it sends `council.start` (`app.council_start`, `control`, no seat). A Panel
 * runs on a host's own seats, so the app cannot start one: the choice is shown and says where to ask for one. Exported as `CouncilStart`
 * (the name the start form had), so the inert suite draws it.
 */
export function CouncilStart({ conn, send, fixture, info, bridge, light = false, onClose, onStarted }: {
  conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean; info?: Info | null; bridge?: Bridge | null; light?: boolean;
  onClose?: () => void; onStarted?: () => void;
}) {
  const [typed, setTyped] = useState('');
  const [depth, setDepth] = useState<Depth>('usual');
  const [seats, setSeats] = useState<string[]>([...DEFAULT_SEATS]);
  const [adding, setAdding] = useState(false);
  const [estimate, setEstimate] = useState<Estimate | null | 'none'>(null);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const cannot = councilWords(conn, !!send, fixture);
  const req = councilStart(typed, tierOf(depth), seats);
  const seatKey = seats.join(',');
  // The daemon's estimate for the seats shown: a read, asked again when the seats change; nothing is started.
  useEffect(() => {
    if (!bridge?.councilEstimate) { setEstimate('none'); return; }
    let gone = false;
    setEstimate(null);
    bridge.councilEstimate(isDefaultSeats(seats) ? null : seats).then((r) => { if (!gone) setEstimate(estimateOf(r) ?? 'none'); }, () => { if (!gone) setEstimate('none'); });
    return () => { gone = true; };
  }, [bridge, seatKey]);
  const roles = addable(Object.keys(info?.roles ?? {}), seats);
  const start = () => {
    if (!send || !req || busy || cannot) return;
    setBusy(true);
    setSaid('');
    send(req).then(() => { setBusy(false); setTyped(''); setSaid('Started a Council. It appears on the front page as running.'); onStarted?.(); }, (e: unknown) => { setBusy(false); setSaid(councilRefused(e).words); });
  };
  const name = (r: string) => nameOf(info ?? null, r);
  return (
    <section className="sheet stack" aria-label="New Council" onKeyDown={(e) => { if (e.key === 'Escape') onClose?.(); }}>
      <div className="row">
        <h2 className="sheet-title">New Council</h2>
        {onClose && <button type="button" className="btn small push" onClick={onClose}>Close</button>}
      </div>
      <label className="reason">
        <span className="caps">The question (typed by you; at most {PROPOSITION_MAX.toLocaleString('en')} characters)</span>
        <textarea className="field note-field" value={typed} maxLength={PROPOSITION_MAX} rows={4} placeholder="Ask a question for the Council to deliberate…" onChange={(e) => setTyped(e.target.value)} disabled={busy || !!cannot} />
      </label>
      <div className="stack" style={{ gap: 6 }}>
        <span className="caps">Seats</span>
        <div className="row wrap" aria-label="Seats">
          {seats.map((r) => (
            <span key={r} className="chip line seat-chip">
              {info ? <Agent info={info} role={r} light={light} /> : <span>{escapeHidden(r)}</span>}
              <button type="button" className="chip-x" aria-label={`Remove the ${escapeHidden(name(r))} seat`} disabled={busy || seats.length <= SEATS_MIN} onClick={() => setSeats(seats.filter((s) => s !== r))}>×</button>
            </span>
          ))}
          {seats.length < SEATS_MAX && roles.length > 0 && <button type="button" className="btn small" aria-expanded={adding} onClick={() => setAdding((a) => !a)} disabled={busy}>+ Add seat</button>}
        </div>
        {adding && (
          <div className="row wrap" role="group" aria-label="Add a seat">
            {roles.map((r) => <button key={r} type="button" className="btn small" onClick={() => { setSeats([...seats, r]); setAdding(false); }}>{escapeHidden(name(r))}</button>)}
          </div>
        )}
        <span className="rel-time">{SEATS_MIN} to {SEATS_MAX} seats; the orchestrator rules and takes none.</span>
      </div>
      <div className="kv sheet-kv">
        <span>Format</span>
        <Segmented label="Format" value="council" onChange={() => {}} segments={[
          { key: 'council', label: 'Council' },
          { key: 'panel', label: 'Panel', disabled: true, title: "A Panel runs on a host's own seats: ask for one in a Claude Code session." },
        ]} />
        <span>Depth</span>
        <Segmented label="Depth" value={depth} onChange={setDepth} segments={DEPTHS.map((d) => ({ key: d.key, label: d.label }))} />
      </div>
      <div className="row">
        <span className="rel-time" role="status">{estimate === null ? 'Estimating…' : estimate === 'none' ? 'No estimate: the daemon could not be asked for one.' : estimateLine(estimate)}</span>
        <button type="button" className="btn primary push" disabled={busy || !!cannot || !req} onClick={start}>Start</button>
      </div>
      {depth === 'quicker' && <div className="rel-time">Quicker runs every seat on the fast tier; a seat whose own tier is higher is never lowered, and the start is refused.</div>}
      {cannot && <div className="empty cannot" role="note">{cannot}</div>}
      {said && <div className="daemon-line" role="status">{typedLine(said, 400)}</div>}
    </section>
  );
}

/** Follow (spec 138b §2.2 P2 item 4): after a verdict, its next steps; after an escalation, one option by its number. The buttons carry
 * numbers only: the options' labels are drawn above them as the ruling wrote them. A follow is bound to the Council drawn and the daemon's
 * hash of its verdict, carries the bridge's nonce for them, and a click counts only 500 ms after the buttons last changed (red-team read
 * of #1068). Keyed by the Council by its parent, so `again` never carries over to another. */
export function CouncilFollow({ council, verdict, options, bridge, conn, send, fixture }: { council: string; verdict: string; options: number; bridge?: Bridge | null; conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean }) {
  const [said, setSaid] = useState('');
  const [again, setAgain] = useState<number | null | false>(false);
  const [busy, setBusy] = useState(false);
  const [nonce, setNonce] = useState<string | null>(null);
  const [, tick] = useState(0);
  const guard = useRef<ClickGuard | null>(null);
  guard.current ??= new ClickGuard(clockNow);
  const queue = useRef<NonceQueue | null>(null);
  queue.current ??= new NonceQueue();
  const issued = useRef(false);
  const bound = /^t_\d{1,22}$/.test(council) && /^[0-9a-f]{64}$/.test(verdict);
  const cannot = councilWords(conn, !!send, fixture) || (bound ? '' : 'This daemon must be updated to follow a Council from the app (its state names no verdict hash): `delphi update`, then restart it.');
  const layout = JSON.stringify([council, verdict, options, again !== false, busy, cannot]);
  guard.current.relayout(layout);
  useEffect(() => {
    const q = queue.current;
    if (!bridge || cannot || busy || !q) return;
    const item = { id: `council:${council}`, hash: verdict };
    setNonce(null);
    q.ask(() => (issued.current ? bridge.guardRearm(item).catch(() => bridge.nonce(item)) : bridge.nonce(item)), (n) => { if (n) { issued.current = true; guard.current?.moved(); } setNonce(n); });
    return () => q.cancel();
  }, [layout]);
  const armed = guard.current.accepts() && !!nonce;
  useEffect(() => {
    if (armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current?.wait() ?? GUARD_MS));
    return () => clearTimeout(t);
  }, [layout, armed, nonce]);
  const follow = (option: number | null, twice: boolean) => {
    if (!send || busy || cannot || !nonce || !guard.current?.accepts()) return;
    const req = councilFollow(council, verdict, option, twice, nonce);
    setBusy(true);
    setNonce(null);
    setSaid('');
    send(req).then(
      (r) => { setBusy(false); setAgain(false); const n = (r as { started?: unknown }).started; setSaid(typeof n === 'number' ? `Started ${n} ${n === 1 ? 'step' : 'steps'}; they appear in the Work view.` : 'Started.'); },
      (e: unknown) => { setBusy(false); const o = councilRefused(e); setAgain(o.again ? option : false); setSaid(o.words); },
    );
  };
  if (cannot) return <div className="empty cannot" role="note">{cannot}</div>;
  const g = { 'aria-disabled': !armed || busy ? true : undefined, 'data-guard': armed ? undefined : 'wait' } as const;
  return (
    <div className="stack" role="group" aria-label="Follow">
      <div className="row">
        {options > 0
          ? Array.from({ length: Math.min(options, 5) }, (_, i) => <button key={i} type="button" className="btn" {...g} disabled={busy} onKeyDown={noEnter} onClick={() => follow(i + 1, false)}>Choose option {i + 1}</button>)
          : <button type="button" className="btn" {...g} disabled={busy} onKeyDown={noEnter} onClick={() => follow(null, false)}>Follow the next steps</button>}
        {again !== false && <button type="button" className="btn small" {...g} disabled={busy} onKeyDown={noEnter} onClick={() => follow(again, true)}>Start them again</button>}
      </div>
      {said && <div className="daemon-line" role="status">{said}</div>}
    </div>
  );
}

const SHOWN = 7;
const KIND = { said: 'said', read: 'tool', council: 'council' } as Record<string, string>;
type Filter = 'all' | CouncilRow['state'];

/** A front-page row's tag (§19.6 item 1): its state in plain words, with the round while it runs and where it was chosen once it was. */
export function rowTag(r: CouncilRow): { text: string; tone: string } {
  if (r.state === 'running') return { text: `running · ${r.phase === 'round 2' ? 'Round 2' : 'Round 1'}`, tone: 'tag green' };
  if (r.state === 'awaiting') return { text: STATE_WORDS.awaiting, tone: 'tag amber' };
  if (r.state === 'stopped') return { text: STATE_WORDS.stopped, tone: 'tag' };
  return { text: r.chosen ? `ruled · ${chosenLine(r.chosen)}` : STATE_WORDS.ruled, tone: 'tag' };
}

/** "<n> minority report(s)" when objections were left unresolved. */
const minorityWords = (n: number): string => (n ? ` · ${n} minority ${n === 1 ? 'report' : 'reports'}` : '');

/** One row of the front page: its state, its mission, its question and its ruling in one line (or its seats while it runs). */
export function CouncilRowCard({ row, info, onOpen }: { row: CouncilRow; info: Info | null; onOpen?: () => void }) {
  const tag = rowTag(row);
  const when = row.started_ms ? ` · ${new Date(row.started_ms).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })} ${clock(row.started_ms)}` : '';
  const body = (
    <span className="stack" style={{ gap: 4 }}>
      <span className="row">
        <span className={tag.tone}><Inert s={tag.text} /></span>
        <span className="rel-time push">Mission: <Inert s={row.mission_id} />{when}</span>
      </span>
      <strong className="council-q"><Inert s={row.proposition} /></strong>
      {row.state === 'running'
        ? <span className="rel-time">Seats: <Inert s={row.seats.map((s) => nameOf(info, s)).join(', ')} />{row.current ? ' · Click to watch live' : ''}</span>
        : <span className="rel-time">{row.ruling ? <>Ruling: <Inert s={row.ruling} /></> : 'No ruling recorded'}{minorityWords(row.minority)}</span>}
    </span>
  );
  return onOpen ? <button type="button" className="related-card council-row" onClick={onOpen}>{body}</button> : <div className="card council-row">{body}</div>;
}

/** A Council of another mission, opened from the front page: what the list knows of it. It is chosen in its own mission. */
function OtherCouncil({ row, info, back }: { row: CouncilRow; info: Info | null; back: () => void }) {
  return (
    <main className="main">
      <PageHead title="Councils" />
      <Narrow width={920}>
        <Crumbs trail={[{ label: 'Councils', go: back }, { label: <Inert s={Array.from(row.proposition).length > 60 ? `${Array.from(row.proposition).slice(0, 59).join('')}…` : row.proposition} /> }]} />
        <CouncilRowCard row={row} info={info} />
        <div className="empty">This Council is in mission <Inert s={row.mission_id} />, not the one this window shows. Its record and its choice are in that mission (`delphi chat`, `/follow`).</div>
      </Narrow>
    </main>
  );
}

/** A seat while the Council runs (§19.6 item 3): its badge, working dots until it hands the round in, and a one-line progress note. */
function LiveSeat({ c, role, info, light, events, still }: { c: OState['councils'][number]; role: string; info: Info | null; light: boolean; events: Envelope[]; still: boolean }) {
  const done = seatDone(c, role);
  const name = nameOf(info, role);
  return (
    <div className="card live-seat" style={{ gap: 8 }}>
      <div className="row">
        <Agent info={info} role={role} light={light} />
        {done
          ? <span className="tag green push">{c.phase === 'round 2' ? 'Round 2 in' : 'Round 1 in'}</span>
          : <span className={still ? 'wdots push' : 'wdots moving push'} role="status" aria-label={workingLabel(name)}>{still ? DOTS : Array.from(DOTS, (d, i) => <span key={i}>{d}</span>)}</span>}
      </div>
      <div className="rel-time"><Inert s={seatProgress(events, c, role)} /></div>
    </div>
  );
}

/** Screen 2 (spec 111 §5.2; spec 138b §19.6, V3): the front page of every Council, the start sheet, a running Council's live seats and
 * rounds, and a ruled one's ruling card with its choose buttons. */
export function Council({ info, state, events, light, pick, bridge, conn, send, fixture, view = 'front', sheet = false, onSheetShown, still = false }: Props) {
  const [who, setWho] = useState('all');
  const [more, setMore] = useState(false);
  const [selected, setSelected] = useState(pick);
  const [viewMode, setViewMode] = useState<'detail' | 'front'>(view);
  const [other, setOther] = useState<CouncilRow | null>(null);
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const [starting, setStarting] = useState(sheet);
  const [listed, setListed] = useState<CouncilRow[] | null>(null);
  // The frame's request to open the sheet is used once, here.
  useEffect(() => { if (sheet) onSheetShown?.(); }, []);
  // The daemon's list across missions: read again whenever a Council of this mission moves (a start, a round, a ruling, a choice).
  const moved = (state?.councils ?? []).map((c) => `${c.task_id}:${c.phase}:${c.chosen ? 1 : 0}`).join(',');
  useEffect(() => {
    if (!bridge?.councils) return;
    let gone = false;
    bridge.councils().then((r) => { if (!gone) setListed(councilsOf(r)); }, () => { if (!gone) setListed(null); });
    return () => { gone = true; };
  }, [bridge, moved]);
  const sheetEl = starting && (
    <div className="sheet-backdrop" role="dialog" aria-modal="true" aria-label="New Council" onClick={(e) => { if (e.target === e.currentTarget) setStarting(false); }}>
      <CouncilStart conn={conn} send={send} fixture={fixture} info={info} bridge={bridge} light={light} onClose={() => setStarting(false)} onStarted={() => { setStarting(false); setViewMode('front'); }} />
    </div>
  );
  const newButton = <button type="button" className="btn primary" aria-expanded={starting} onClick={() => setStarting((o) => !o)}>New Council</button>;
  const c = state?.councils[selected] ?? state?.councils[pick];
  if (other) return <OtherCouncil row={other} info={info} back={() => setOther(null)} />;
  if (viewMode === 'front' || !state || !c) {
    const rows = listed ?? rowsFromState(state);
    const q = query.trim().toLowerCase();
    const count = (k: CouncilRow['state']) => rows.filter((r) => r.state === k).length;
    const shown = rows.filter((r) => (filter === 'all' || r.state === filter) && (!q || r.proposition.toLowerCase().includes(q) || (r.ruling ?? '').toLowerCase().includes(q)));
    const open = (r: CouncilRow) => {
      const idx = r.current ? state?.councils.findIndex((x) => x.task_id === r.task_id) ?? -1 : -1;
      if (idx >= 0) { setSelected(idx); setViewMode('detail'); } else setOther(r);
    };
    return (
      <main className="main">
        <PageHead title="Councils" sub="Every Council across missions · Blind Round 1, Cross-Examination Round 2, Ruling" right={newButton} />
        <Narrow width={920}>
          <div className="row wrap">
            <div className="search-wrap grow">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="M10.5 10.5L14 14" strokeLinecap="round" /></svg>
              <input className="search-input" type="search" aria-label="Search councils" placeholder="Search council questions or rulings…" value={query} onChange={(e) => setQuery(e.target.value)} />
            </div>
            <Segmented label="Filter councils" value={filter} onChange={setFilter} segments={[
              { key: 'all', label: `All (${rows.length})` },
              { key: 'running', label: `Running (${count('running')})` },
              { key: 'awaiting', label: `Awaiting your choice (${count('awaiting')})` },
              { key: 'ruled', label: `Ruled (${count('ruled')})` },
            ]} />
          </div>
          {listed === null && bridge?.kind === 'app' && rows.length > 0 && <div className="rel-time">Showing this mission's Councils: the list across missions could not be read.</div>}
          {shown.length
            ? <div className="stack" style={{ gap: 10 }}>{shown.map((r) => <CouncilRowCard key={`${r.mission_id}/${r.task_id}`} row={r} info={info} onOpen={() => open(r)} />)}</div>
            : <div className="empty">{rows.length === 0 ? 'No Council has been held yet. When agents convene one, or you start one with New Council, it appears here.' : q ? 'No matching councils.' : 'No Council in this state.'}</div>}
        </Narrow>
        {sheetEl}
      </main>
    );
  }
  const blind = isBlind(c);
  const decided = isDecided(c);
  const seats = seatsOf(c);
  const all = councilEntries(events, c);
  const matching = all.filter((e) => who === 'all' || e.role === who);
  const visible = more ? matching : matching.slice(0, SHOWN);
  const tint = (role: string) => ({ '--c': fillOf(info, role, light) }) as CSSProperties;
  const rounds = roundsOf(c);
  const crumbs = (
    <div className="head-row">
      <Crumbs trail={[{ label: 'Councils', go: () => setViewMode('front') }, { label: c.proposition.length > 60 ? `${c.proposition.slice(0, 59)}…` : c.proposition }]} />
      {c.path && <span className="rel-time mono" title="Where the Council's record is kept">{c.path}</span>}
    </div>
  );
  const activity = (
    <section className="stack" aria-label="Council activity" style={{ gap: 12 }}>
      <div className="row">
        <h2 className="caps">{decided ? 'Activity during this council' : 'Live activity'}</h2>
        {!decided && <span className="conn"><span className="dot on" />following</span>}
        <span className="time">{all.length} events</span>
        <Segmented className="push" label="Show activity from" value={who} onChange={setWho} segments={[{ key: 'all', label: 'Everyone' }, ...c.seats.map((s) => ({ key: s.role, label: <span style={who === s.role ? undefined : { color: colorOf(info, s.role, light) }}>{nameOf(info, s.role)}</span> }))]} />
      </div>
      {blind && <div className="empty" style={{ padding: '10px 12px', fontSize: 12 }}>Round 1 is blind. You can follow that each seat is working and what it reads; its words stay sealed until every seat has answered.</div>}
      <div className="stack" style={{ gap: 8 }}>
        {visible.length === 0 && <div className="empty">Nothing from this council has reached the window yet.</div>}
        {visible.map((e) => (
          <article key={e.key} className="card tint" style={{ ...tint(e.role), padding: '10px 14px', gap: 6 }}>
            <div className="row">
              <Agent info={info} role={e.role} light={light} />
              <span className={e.kind === 'said' ? 'chip strong' : e.kind === 'read' ? 'chip line' : 'chip'}>{KIND[e.kind] ?? e.kind}</span>
              <span className="time push">{clock(e.at_ms)}</span>
            </div>
            {e.sealed ? <div className="sealed" style={{ fontSize: 13 }}>Answered. Sealed until every seat has answered.</div> : e.text && <div className="said"><Rich text={e.text} /></div>}
            {e.code && <div className="code">{e.code}</div>}
          </article>
        ))}
        {!more && matching.length > visible.length && <button type="button" className="btn small" onClick={() => setMore(true)}>Show {matching.length - visible.length} earlier</button>}
      </div>
    </section>
  );
  const seatColumns = (
    <div className="seats">
      {seats.map((s) => (
        <section key={s.role} className="seat" style={tint(s.role)}>
          <div className="row">
            <Agent info={info} role={s.role} light={light} />
            {s.family && <span className="src push">{s.family}</span>}
          </div>
          {s.lens && <div style={{ fontSize: 12, color: 'var(--text2)' }}>Lens: {s.lens}</div>}
          {s.position.state === 'shown' ? (
            <div className="card tint">
              <div className="caps">Round 1 · position</div>
              <div className="said"><Rich text={s.position.text} /></div>
            </div>
          ) : (
            <div className="sealed-box">
              <div className="caps">Round 1 · sealed</div>
              <div style={{ fontSize: 13, color: 'var(--text2)', marginTop: 6 }}>{s.position.state === 'writing' ? 'Writing. Hidden from the other seats until every seat has answered.' : 'Submitted. Sealed until every seat has answered.'}</div>
            </div>
          )}
          {s.critique && (
            <div className="card">
              <div className="row">
                <span className="caps">Round 2 · critique</span>
                {s.critique.recommendation && <span className="chip line push">recommends {stanceWords(s.critique.recommendation)}</span>}
              </div>
              <div className="said" style={{ fontSize: 13 }}><Rich text={s.critique.text} /></div>
              {s.critique.findings.map(([severity, title], k) => <div key={k} className="row" style={{ fontSize: 12 }}><span className={severity === 'major' || severity === 'critical' ? 'chip warn' : 'chip'}>{severity}</span><span>{title}</span></div>)}
            </div>
          )}
        </section>
      ))}
    </div>
  );

  if (!decided) {
    // §19.6 item 3: each seat's badge with working dots and a progress note built from its step events, then the rounds.
    return (
      <main className="main">
        <PageHead title="Councils" sub={`${c.seats.length} seats${c.homogeneous ? ' · one model family' : ''}`} right={<><span className="tag amber">EPHEMERAL LIVE VIEW</span>{newButton}</>} />
        {crumbs}
        <div className="stack" style={{ gap: 8 }}>
          <span className="tag amber" style={{ alignSelf: 'flex-start' }}>{`${roundTag(c.phase)} IN PROGRESS`}</span>
          <h1 className="question">{c.proposition}</h1>
        </div>
        <div className="seat-grid" aria-label="The seats at work">
          {c.seats.map((s) => <LiveSeat key={s.role} c={c} role={s.role} info={info} light={light} events={events} still={still} />)}
        </div>
        <section className="card" aria-label="Rounds">
          <div className="caps">Rounds</div>
          <div className={rounds.on === 1 ? 'round-line on' : 'round-line'}>{rounds.on === 1 ? '●' : '✓'} Round 1 (Blind stances) · {rounds.r1} of {rounds.of} submitted</div>
          <div className={rounds.on === 2 ? 'round-line on' : 'round-line'}>{rounds.on === 2 ? '●' : '○'} Round 2 (Cross-examination) · {rounds.r2} of {rounds.of} submitted</div>
        </section>
        {!blind && seatColumns}
        {activity}
        {sheetEl}
      </main>
    );
  }

  // §19.6 item 4: the ruling card.
  const escalated = c.phase === 'escalated';
  const rec = rulingLine(c);
  const choices = ifYouChoose(c);
  const steps = nextSteps(c);
  const dissenters = new Set(c.unresolved.map(([, seat]) => seat));
  return (
    <main className="main">
      <PageHead title="Councils" sub={`${c.seats.length} seats${c.homogeneous ? ' · one model family' : ''}`} right={newButton} />
      {crumbs}
      <div className="stack" style={{ gap: 8 }}>
        <span className={escalated && !c.chosen ? 'tag amber' : 'tag green'} style={{ alignSelf: 'flex-start' }}>{escalated ? (c.chosen ? 'CHOSEN' : 'AWAITING YOUR CHOICE') : roundTag(c.phase)}</span>
        <h1 className="question">{c.proposition}</h1>
      </div>
      <section className="card ruling" aria-label="The ruling" style={tint('orchestrator')}>
        <div className="caps">Recommendation</div>
        <strong className="ruling-line">{rec ? <Inert s={rec} /> : escalated ? 'The seats did not settle it: the choice is yours.' : 'The ruling recorded no one-line decision; read the deliberation.'}</strong>
        {seats.some((s) => s.critique) && (
          <div className="stack" style={{ gap: 6 }} aria-label="Where each seat stands">
            {seats.map((s) => (
              <div key={s.role} className="row seat-line">
                <Agent info={info} role={s.role} light={light} />
                <span className="rel-time">{stanceLine(s.critique)}{dissenters.has(s.role) ? ' · dissents (see the minority report)' : ''}</span>
              </div>
            ))}
          </div>
        )}
      </section>
      <section className="dissent card">
        <div className="caps">Verbatim Minority Report &amp; Objections</div>
        {c.unresolved.length === 0 && <div style={{ fontSize: 13, color: 'var(--text2)' }}>Nothing was left unresolved.</div>}
        {c.unresolved.map(([severity, seat, title], k) => (
          <div key={k} style={{ fontSize: 13, lineHeight: 1.55 }}>
            <div className="row"><Agent info={info} role={seat} light={light} /><span className="chip">{severity}</span></div><Inert s={title} />
          </div>
        ))}
      </section>
      {(escalated || steps.length > 0 || c.chosen) && <section className="card" aria-label="Choose">
        {escalated && choices.map((o, i) => <div key={i} className="if-line"><strong>If you choose option {i + 1} (<Inert s={o.label} />):</strong> <Inert s={o.then} /></div>)}
        {!escalated && steps.length > 0 && <div className="if-line"><strong>If you follow the ruling:</strong> <Inert s={steps.join('; ')} /></div>}
        {c.escalation && <div className="rel-time">Why it is yours: <Inert s={c.escalation} /></div>}
        {c.chosen
          ? <div className="daemon-line" role="status"><Inert s={chosenLine(c.chosen)} /></div>
          : (escalated || steps.length > 0) && <CouncilFollow key={c.task_id} council={c.task_id} verdict={c.verdict_blake3 ?? ''} options={escalated ? c.options.length : 0} bridge={bridge} conn={conn} send={send} fixture={fixture} />}
      </section>}
      <details className="card deliberation">
        <summary>Read the deliberation (Round 1 &amp; Round 2)</summary>
        {c.synthesis && <div className="said"><Rich text={c.synthesis} /></div>}
        {seatColumns}
        {activity}
      </details>
      {sheetEl}
    </main>
  );
}

