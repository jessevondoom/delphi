import { useEffect, useRef, useState, type CSSProperties } from 'react';
import { Crumbs, Narrow, PageHead } from '../components/Page.tsx';
import { Agent } from '../Badge.tsx';
import { Rich } from '../Rich.tsx';
import { colorOf, fillOf } from '../avatar.ts';
import type { Bridge } from '../bridge.ts';
import { ClickGuard, GUARD_MS, NonceQueue } from '../card.ts';
import { typedLine, type Asked, type Request } from '../requests.ts';
import { noEnter } from './Card.tsx';
import { escapeHidden } from '../inert.ts';
import type { Conn, Envelope, Info, OState } from '../types.ts';
import { clock, councilEntries, isBlind, isDecided, seatsOf } from '../view.ts';
import { canControl, noControlWords } from '../work.ts';

/** `conn` and `send` (spec 138b P2 items 3-4): start a Council and follow its verdict from here, through the frame's `send`; absent in a
 * window that cannot (the sample data), which then says so. */
type Props = { info: Info | null; state: OState | null; events: Envelope[]; light: boolean; pick: number; bridge?: Bridge | null; conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean;
  /** Spec 151 §2.2 item 3: the front page by default; `detail` opens on `pick` (a Council opened from its Decisions row). */
  view?: 'front' | 'detail' };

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

export function councilStart(typed: string, tier: Tier): Request | null {
  if (!typed.trim() || Array.from(typed).length > PROPOSITION_MAX) return null;
  return { what: START, arg: tier ? { proposition: typed, tier } : { proposition: typed } };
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
  if (conn.seat?.state !== 'driving') return 'Starting or following a Council starts work, so it needs the driver seat: press Drive here in the Work view, then come back.';
  return '';
}

/** A refusal of a start or a follow, in this app's words. The daemon's text can name a ruling's options (an agent's words), so only
 * fixed shapes are recognised and nothing of the text is shown. */
export function councilRefused(e: unknown): { words: string; again: boolean } {
  const raw = typeof e === 'string' ? e : e instanceof Error ? e.message : String(e);
  if (/those steps were already started/.test(raw)) return { words: 'Those steps were already started (see the Work view). "Start them again" starts them a second time.', again: true };
  if (/no Council has given a verdict|recorded no next steps/.test(raw)) return { words: 'This Council recorded no next steps to follow. Read its record and say what to do.', again: false };
  if (/this Council needs your choice/.test(raw)) return { words: 'This Council escalated: follow one of its options by its number.', again: false };
  if (/driver seat/.test(raw)) return { words: 'Refused: this needs the driver seat. Press Drive here in the Work view, then try again.', again: false };
  if (/is never lowered|--tier|`tier`/.test(raw)) return { words: 'Refused: a Council is raised on demand, never lowered; that tier would lower a seat. Choose a higher tier, or the default.', again: false };
  if (/the bridge refused|not a request this app makes|not of the shape/.test(raw)) return { words: 'Not sent: the proposition is empty or longer than 4,000 characters, or the choice is not one this app sends.', again: false };
  if (/does not hold `control`|needs the `control` grant/.test(raw)) return { words: "Refused: this app's key does not hold `control`.", again: false };
  return { words: 'Refused by the daemon. Try it in `delphi chat` to see why.', again: false };
}

/** The start form (spec 138b §2.2 P2 item 3): a typed proposition and the console's tier choice; the button needs the seat. */
export function CouncilStart({ conn, send, fixture }: { conn?: Conn; send?: (r: Request) => Promise<Asked>; fixture?: boolean }) {
  const [typed, setTyped] = useState('');
  const [tier, setTier] = useState<Tier>('');
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const cannot = councilWords(conn, !!send, fixture);
  const req = councilStart(typed, tier);
  const start = () => {
    if (!send || !req || busy || cannot) return;
    setBusy(true);
    setSaid('');
    send(req).then(() => { setBusy(false); setTyped(''); setSaid('Started a Council. Its seats and stages appear in the list once it begins.'); }, (e: unknown) => { setBusy(false); setSaid(councilRefused(e).words); });
  };
  return (
    <section className="card stack" aria-label="Start a Council">
      <h2 className="caps">Start a Council</h2>
      <div className="stack">
        <label className="reason">
          <span className="caps">The proposition (typed by you; at most {PROPOSITION_MAX.toLocaleString('en')} characters)</span>
          <textarea value={typed} maxLength={PROPOSITION_MAX} rows={3} onChange={(e) => setTyped(e.target.value)} disabled={busy || !!cannot} />
        </label>
        <label className="reason">
          <span className="caps">Tier</span>
          <select value={tier} onChange={(e) => setTier(e.target.value as Tier)} disabled={busy || !!cannot}>
            {TIERS.map((t) => <option key={t} value={t}>{t || "the roles' own (default)"}</option>)}
          </select>
        </label>
        <button type="button" className="btn" disabled={busy || !!cannot || !req} onClick={start}>Start a Council</button>
      </div>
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
          ? Array.from({ length: Math.min(options, 5) }, (_, i) => <button key={i} type="button" className="btn" {...g} disabled={busy} onKeyDown={noEnter} onClick={() => follow(i + 1, false)}>Follow option {i + 1}</button>)
          : <button type="button" className="btn" {...g} disabled={busy} onKeyDown={noEnter} onClick={() => follow(null, false)}>Follow the next steps</button>}
        {again !== false && <button type="button" className="btn small" {...g} disabled={busy} onKeyDown={noEnter} onClick={() => follow(again, true)}>Start them again</button>}
      </div>
      {said && <div className="daemon-line" role="status">{said}</div>}
    </div>
  );
}

const SHOWN = 7;
const KIND = { said: 'said', read: 'tool', council: 'council' } as Record<string, string>;

/** Screen 2 (spec 111 §5.2): a council's question, stages and seats; its activity while it runs; its verdict once it is in. */
export function Council({ info, state, events, light, pick, bridge, conn, send, fixture, view = 'front' }: Props) {
  const [who, setWho] = useState('all');
  const [open, setOpen] = useState(false);
  const [more, setMore] = useState(false);
  const [selected, setSelected] = useState(pick);
  const [viewMode, setViewMode] = useState<'detail' | 'front'>(view);
  const [filter, setFilter] = useState<'all' | 'live' | 'decided'>('all');
  const [query, setQuery] = useState('');
  const [starting, setStarting] = useState(false);
  const c = state?.councils[selected] ?? state?.councils[pick];
  if (!state || !c) {
    return (
      <main className="main">
        <PageHead title="Councils" />
        <div className="empty">No council has been held in this mission. When agents convene one, its seats, its deliberation and its verdict appear here.</div>
        <CouncilStart conn={conn} send={send} fixture={fixture} />
      </main>
    );
  }
  if (viewMode === 'front') {
    const q = query.trim().toLowerCase();
    const all = state.councils.map((item, idx) => ({ item, idx })).reverse();
    const liveN = all.filter(({ item }) => !isDecided(item)).length;
    const match = ({ item }: { item: typeof c }) => !q || item.proposition.toLowerCase().includes(q) || item.synthesis.toLowerCase().includes(q);
    const live = filter === 'decided' ? [] : all.filter((x) => !isDecided(x.item) && match(x));
    const saved = filter === 'live' ? [] : all.filter((x) => isDecided(x.item) && match(x));
    const row = ({ item, idx }: { item: typeof c; idx: number }) => {
      const dec = isDecided(item);
      return (
        <button key={item.task_id} type="button" className="related-card" onClick={() => { setSelected(idx); setViewMode('detail'); }}>
          <span className="stack" style={{ gap: 4 }}>
            <span className="row">
              <span className={dec ? (item.phase === 'escalated' ? 'tag amber' : 'tag green') : 'tag amber'}>{dec ? roundTag(item.phase) : `LIVE · ${roundTag(item.phase)}`}</span>
              {item.unresolved.length > 0 && <span className="tag red">{item.unresolved.length} Dissent (Minority Report)</span>}
              <span className="rel-time">{item.seats.length} seats</span>
            </span>
            <strong>{item.proposition}</strong>
            <span className="rel-time">{item.seats.map((s) => info?.roles[s.role]?.name || s.role).join(', ')}</span>
          </span>
          <span className={dec ? 'tag' : 'tag blue'}>{dec ? 'Open record →' : 'Watch live →'}</span>
        </button>
      );
    };
    return (
      <main className="main">
        <PageHead title="Councils" sub="Blind Round 1, cross-examination in Round 2, then a verdict with its minority report" right={<button type="button" className="btn primary" aria-expanded={starting} onClick={() => setStarting((o) => !o)}>New Council</button>} />
        <Narrow width={920}>
          {starting && <CouncilStart conn={conn} send={send} fixture={fixture} />}
          <div className="row">
            <div className="search-wrap grow">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="M10.5 10.5L14 14" strokeLinecap="round" /></svg>
              <input className="search-input" type="search" aria-label="Search councils" placeholder="Search council questions or verdicts…" value={query} onChange={(e) => setQuery(e.target.value)} />
            </div>
            <div className="pills" role="group" aria-label="Filter councils">
              <button type="button" className="pill" aria-pressed={filter === 'all'} onClick={() => setFilter('all')}>All ({all.length})</button>
              <button type="button" className="pill" aria-pressed={filter === 'live'} onClick={() => setFilter('live')}>Active ({liveN})</button>
              <button type="button" className="pill" aria-pressed={filter === 'decided'} onClick={() => setFilter('decided')}>Decided ({all.length - liveN})</button>
            </div>
          </div>
          {filter !== 'decided' && <div className="section-label amber">ONGOING COUNCIL (LIVE EPHEMERAL STATE)</div>}
          {filter !== 'decided' && (live.length ? <div className="stack" style={{ gap: 8 }}>{live.map(row)}</div> : <div className="empty">No Council is in session.</div>)}
          {filter !== 'live' && <div className="section-label">SAVED COUNCIL RECORDS</div>}
          {filter !== 'live' && (saved.length ? <div className="stack" style={{ gap: 8 }}>{saved.map(row)}</div> : <div className="empty">{q ? 'No matching councils.' : 'No Council has reached a verdict yet.'}</div>)}
        </Narrow>
      </main>
    );
  }
  const blind = isBlind(c);
  const decided = isDecided(c);
  const seats = seatsOf(c);
  const all = councilEntries(events, c);
  const matching = all.filter((e) => who === 'all' || e.role === who);
  const shown = more ? matching : matching.slice(0, SHOWN);
  const tint = (role: string) => ({ '--c': fillOf(info, role, light) }) as CSSProperties;
  const showStream = !decided || open;

  return (
    <main className="main">
      <PageHead title="Councils" sub={`${c.seats.length} seats${c.homogeneous ? ' · one model family' : ''}`} right={!decided ? <span className="tag amber">EPHEMERAL LIVE VIEW</span> : undefined} />
      {/* specs/151 §11.5 row 3: the record's path beside the crumbs, as the prototype's head. */}
      <div className="head-row">
        <Crumbs trail={[{ label: 'Councils', go: () => setViewMode('front') }, { label: c.proposition.length > 60 ? `${c.proposition.slice(0, 59)}…` : c.proposition }]} />
        {c.path && <span className="rel-time mono" title="Where the Council's record is kept">{c.path}</span>}
      </div>
      <div className="stack" style={{ gap: 8 }}>
        <span className={decided ? (c.phase === 'escalated' ? 'tag amber' : 'tag green') : 'tag amber'} style={{ alignSelf: 'flex-start' }}>{decided ? roundTag(c.phase) : `${roundTag(c.phase)} IN PROGRESS`}</span>
        <h1 className="question">{c.proposition}</h1>
      </div>

      {/* specs/151 §11.5 row 2: one stance line a seat, from its Round 2 critique's recommendation (the prototype's `.seat-grid`). */}
      {seats.some((s) => s.critique) && (
        <div className="seat-grid" aria-label="Where each seat stands">
          {seats.map((s) => (
            <div key={s.role} className="card" style={{ gap: 6 }}>
              <Agent info={info} role={s.role} light={light} />
              <div className="rel-time">{stanceLine(s.critique)}</div>
            </div>
          ))}
        </div>
      )}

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
            {!blind && !s.critique && !decided && <div style={{ fontSize: 12, color: 'var(--muted)' }}>Critique not in yet.</div>}
          </section>
        ))}
      </div>

      {decided && (
        <section className="verdicts">
          <div className="verdict card tint" style={tint('orchestrator')}>
            <div className="row">
              <strong>{c.phase === 'escalated' ? 'The seats did not settle it' : 'Verdict'}</strong>
              <Agent info={info} role="orchestrator" light={light} />
              <span className={c.phase === 'escalated' ? 'chip warn push' : 'chip ok push'}>{c.phase === 'escalated' ? 'needs your decision' : 'verdict in'}</span>
            </div>
            {c.synthesis && <div className="said" style={{ fontSize: 15 }}><Rich text={c.synthesis} /></div>}
            {c.escalation && <div className="said">{c.escalation}</div>}
            {c.options.length > 0 && (
              <div className="stack" style={{ gap: 6 }}>
                {c.options.map(([label, backers]) => <div key={label} className="row" style={{ fontSize: 13 }}><span className="chip line">{label}</span><span className="muted">{backers.map((r) => info?.roles[r]?.name || r).join(', ')}</span></div>)}
              </div>
            )}
            <CouncilFollow key={c.task_id} council={c.task_id} verdict={c.verdict_blake3 ?? ''} options={c.phase === 'escalated' ? c.options.length : 0} bridge={bridge} conn={conn} send={send} fixture={fixture} />
          </div>
          <div className="dissent card">
            <div className="caps">Verbatim Minority Report &amp; Objections</div>
            {c.unresolved.length === 0 && <div style={{ fontSize: 13, color: 'var(--text2)' }}>Nothing was left unresolved.</div>}
            {c.unresolved.map(([severity, seat, title], k) => (
              <div key={k} style={{ fontSize: 13, lineHeight: 1.55 }}>
                <div className="row"><Agent info={info} role={seat} light={light} /><span className="chip">{severity}</span></div>{title}
              </div>
            ))}
          </div>
        </section>
      )}

      <section className="stack" aria-label="Council activity" style={{ gap: 12 }}>
        <div className="row">
          {decided ? (
            <button type="button" className="btn" aria-expanded={open} onClick={() => setOpen(!open)}>
              <span aria-hidden="true">{open ? '▾' : '▸'}</span> Activity during this council <span className="time">{all.length} events</span>
            </button>
          ) : (
            <>
              <h2 className="caps">Live activity</h2>
              <span className="conn"><span className="dot on" />following</span>
            </>
          )}
          {showStream && (
            <div className="pills push" role="group" aria-label="Show activity from">
              <button type="button" className="pill" aria-pressed={who === 'all'} onClick={() => setWho('all')}>Everyone</button>
              {c.seats.map((s) => <button key={s.role} type="button" className="pill" aria-pressed={who === s.role} style={who === s.role ? undefined : { color: colorOf(info, s.role, light) }} onClick={() => setWho(s.role)}>{info?.roles[s.role]?.name || s.role}</button>)}
            </div>
          )}
        </div>
        {blind && <div className="empty" style={{ padding: '10px 12px', fontSize: 12 }}>Round 1 is blind. You can follow that each seat is working and what it reads; its words stay sealed until every seat has answered.</div>}
        {showStream && (
          <div className="stack" style={{ gap: 8 }}>
            {shown.length === 0 && <div className="empty">Nothing from this council has reached the window yet.</div>}
            {shown.map((e) => (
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
            {!more && matching.length > shown.length && <button type="button" className="btn small" onClick={() => setMore(true)}>Show {matching.length - shown.length} earlier</button>}
          </div>
        )}
      </section>
    </main>
  );
}
