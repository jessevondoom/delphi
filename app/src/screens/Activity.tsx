import { useEffect, useRef, useState, type ReactNode } from 'react';
import { PageHead } from '../components/Page.tsx';
import { Plate } from '../Badge.tsx';
import { Rich } from '../Rich.tsx';
import { escapeHidden } from '../inert.ts';
import { colorOf, faceOf, nameOf, spec } from '../avatar.ts';
import { relayLine } from '../relay.ts';
import type { Bridge } from '../bridge.ts';
import type { Asked, Request } from '../requests.ts';
import type { Conn, Envelope, Info, OState } from '../types.ts';
import { clock, roster, stream, type Entry } from '../view.ts';
import type { CardRef } from '../work.ts';
import { deliveredTasks, engagement, pendingTurns, type EngageItem } from '../engage.ts';
import { DOTS, engageDelay, nextRedraw, workingLabel } from '../motion.ts';
import { ReplyPin } from './Pin.tsx';
import { RunStrip } from './Work.tsx';
import { RestartBanner } from './Restart.tsx';
import { NOTHING_YET } from '../cached.ts';

/** `openCard`: the operator opened a waiting card (spec 138a §2.2). Called from a click only: a card never opens by itself.
 * `work`: the Work view (spec 138a §2.4), drawn by the frame, one click from the strip. `composer`: the composer, under the stream. */
type Props = {
  bridge: Bridge | null; info: Info | null; state: OState | null; events: Envelope[]; light: boolean; openCard?: (id: string) => void;
  conn?: Conn; cards?: CardRef[]; now?: number; send?: (r: Request) => Promise<Asked>; onStopped?: () => void; work?: ReactNode; composer?: ReactNode;
  /** Reduce motion, as the frame read it (`stillMotion`): no delay before a working bubble, and its dots do not pulse (spec 138a AC-9). */
  still?: boolean;
};

const FILTERS: { key: string; label: string; kinds: Entry['kind'][] | null }[] = [
  { key: 'said', label: 'Replies only', kinds: ['said', 'asked', 'relayed', 'waiting', 'answered'] },
  { key: 'all', label: 'All activity', kinds: null },
  { key: 'read', label: 'Tool calls', kinds: ['read'] },
  { key: 'recorded', label: 'Recorded changes', kinds: ['recorded'] },
];
const FOLD_AT = 600;

/** An agent's words, drawn as Markdown. A long reply shows its start, with a button for the rest. */
function Said({ text, bridge }: { text: string; bridge: Bridge | null }) {
  const [open, setOpen] = useState(false);
  // Counted and cut by code point, as a card's field is (spec 138b H1): a cut never splits a character in two.
  const chars = Array.from(text);
  if (chars.length <= FOLD_AT) return <div className="said"><Rich text={text} ctx={{ bridge }} /></div>;
  return (
    <>
      <div className="said"><Rich text={open ? text : chars.slice(0, FOLD_AT).join('').trimEnd() + '…'} ctx={{ bridge }} /></div>
      <button type="button" className="btn small" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? 'Show less' : `Show all (${chars.length.toLocaleString('en')} characters)`}</button>
    </>
  );
}

/** Collapsible tool/code details pill under a bubble (specs/151 AC-3), counted from what the entry holds. */
function ToolFold({ text, label }: { text: string; label: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className="tool-fold" aria-expanded={open} onClick={() => setOpen(!open)}>{label} · {open ? 'Hide details ▾' : 'Show details ▸'}</button>
      {open && <div className="code">{text}</div>}
    </>
  );
}

const foldLabel = (e: Entry): string => {
  if (e.kind === 'read') return 'Ran 1 tool call';
  const n = (e.code ?? '').split('  ').filter(Boolean).length;
  return `${n} ${n === 1 ? 'file' : 'files'}`;
};

/**
 * A routed turn's bubble (spec 138a §13.4 items 2-3) under the target's badge: the working dots, labelled "<name> is working" and still
 * under reduce motion, or the completed progress line, which `engage.ts` built from step events only and is drawn as one text node.
 * Exported so the inert suite draws it.
 */
export function EngageBubble({ item, info, light, still }: { item: EngageItem; info: Info | null; light: boolean; still: boolean }) {
  const name = nameOf(info, item.role);
  return (
    <article className="msg engage" data-engage={item.kind}>
      <div className="msg-head">
        <Plate info={info} role={item.role} light={light} activity="working" />
        <span className="msg-who" style={{ color: colorOf(info, item.role, light) }}>{name}</span>
      </div>
      <div className="msg-bubble">
        {item.kind === 'dots'
          ? <span className={still ? 'wdots' : 'wdots moving'} role="status" aria-label={workingLabel(name)}>{still ? DOTS : Array.from(DOTS, (d, i) => <span key={i}>{d}</span>)}</span>
          : <div className="said progress-line">{escapeHidden(item.text)}</div>}
      </div>
    </article>
  );
}

/**
 * The working bubbles at the window's clock. Each task's delay is chosen once (`engageDelay`); the clock moves only by a timer set for the
 * next moment a bubble changes (`nextRedraw`), never a running clock, and that timer schedules no work (§13.4 item 5).
 */
function useEngagement(events: Envelope[], state: OState | null, still: boolean): EngageItem[] {
  const delays = useRef(new Map<string, number>());
  const [now, setNow] = useState(() => Date.now());
  const delayOf = (task: string): number => {
    if (still) return 0;
    let d = delays.current.get(task);
    if (d === undefined) { d = engageDelay(false); delays.current.set(task, d); }
    return d;
  };
  const pending = pendingTurns(events, state, delayOf);
  const at = nextRedraw(now, pending);
  useEffect(() => {
    if (at === null) return;
    const t = setTimeout(() => setNow(Date.now()), Math.max(0, at - Date.now()));
    return () => clearTimeout(t);
  }, [at]);
  // New events redraw at the time they arrive, so a turn routed a moment ago is measured from now.
  useEffect(() => { setNow(Date.now()); }, [events]);
  return engagement(events, state, now, delayOf);
}

/** The row of acts under a finished reply (spec 138b P4a/P4b seam, spec 151 §9.2 item 2): Pin today; Save to knowledge base comes in
 * its own slice. Drawn for every finished reply, empty when there is nothing to offer, so the stream does not shift when one is added. */
export function ReplyActions({ bridge, conn, state, task }: { bridge: Bridge | null; conn?: Conn; state: OState; task?: string }) {
  const t = task ? state.tasks[task] : undefined;
  const pin = bridge?.kind === 'app' && conn && t && (t.status === 'done' || t.status === 'blocked') && !!t.output;
  return <div className="reply-actions" data-slot="reply-actions">{pin && <ReplyPin bridge={bridge} conn={conn} mission={state.mission_id ?? ''} task={t.id} output={t.output!} hash={t.output_blake3 ?? ''} />}</div>;
}

/** Screen 1 (spec 111 §5.1, specs/151 §2.2): the group-text stream, the running-tasks strip with Stop all, and the composer. */
export function Activity({ bridge, info, state, events, light, openCard, conn, cards = [], now = 0, send, onStopped, work, composer, still = false }: Props) {
  const [filter, setFilter] = useState('said');
  const [view, setView] = useState<'chat' | 'work'>('chat');
  const engaged = useEngagement(events, state, still);
  if (!state) return <main className="main"><PageHead title="Chat" /><div className="empty">{NOTHING_YET}</div></main>;
  const kinds = FILTERS.find((f) => f.key === filter)?.kinds ?? null;
  const known = spec(info).roles;
  const entries = stream(events, state, 200, (r) => r in known).filter((e) => !kinds || kinds.includes(e.kind)).reverse();
  const families = new Map(roster(state).map((a) => [a.role, a.family]));
  const delivered = deliveredTasks(events);
  // The working bubbles join the stream by time, where replies are shown; an approval card is an entry of its own and never waits on them.
  const shownEngaged = !kinds || kinds.includes('said') ? engaged : [];
  const rows: ({ entry: Entry } | { engage: EngageItem })[] = [...entries.map((entry) => ({ entry })), ...shownEngaged.map((engage) => ({ engage }))]
    .sort((a, b) => ('entry' in a ? a.entry.at_ms : a.engage.at_ms) - ('entry' in b ? b.entry.at_ms : b.engage.at_ms));
  const pool = (slot?: string) => (slot ? info?.pool?.[slot] : undefined);

  return (
    <main className="main chat">
      <PageHead title="Chat" sub={state.mission_id ? `mission ${state.mission_id}` : 'no mission open'} right={view === 'chat' ? (
        <div className="pills" role="group" aria-label="Show">
          {FILTERS.map((f) => <button key={f.key} type="button" className="pill" aria-pressed={filter === f.key} onClick={() => setFilter(f.key)}>{f.label}</button>)}
        </div>
      ) : undefined} />
      {/* The "daemon restarted" banner (spec 138b P6): it never acts on its own. */}
      <RestartBanner bridge={bridge} conn={conn ?? { connected: false, detail: '' }} events={events} mission={state.mission_id ?? ''} workspace={info?.workspace ?? ''} />
      {view === 'work' ? (
        <div className="chat-stream">{work}</div>
      ) : (
        <div className="chat-stream">
          {rows.length === 0 && <div className="empty">Nothing to show yet. Messages appear here as agents work.</div>}
          {rows.map((row) => {
            if ('engage' in row) return <EngageBubble key={row.engage.key} item={row.engage} info={info} light={light} still={still} />;
            const e = row.entry;
            const one = pool(e.slot);
            // Spec 001 §6E.4 (A6-S3): the relay line, drawn by code from the envelope's fields and this window's theme names, then
            // the relayed words as plain text, set apart; never under the receiver's name, never as Markdown.
            if (e.kind === 'relayed' && e.relay) return (
              <article key={e.key} className="msg">
                <div className="msg-head">
                  <span className="relay-line">{relayLine(e.relay, (r) => info?.roles[r]?.name, (r) => faceOf(info, r, 'idle').cells.join(''))}</span>
                  <span className="rel-time">{clock(e.at_ms)}</span>
                </div>
                {e.text && <div className="msg-bubble"><div className="relayed">{e.text}</div></div>}
              </article>
            );
            const isMe = e.kind === 'asked' && e.role === 'operator';
            const family = families.get(e.role);
            // Spec 138a §13.3 item 4: nothing on screen says where a turn went (the reply's badge does), so a turn's subline is who sent it.
            const sub = `${e.role}${family ? ` · via ${family}` : ''}`;
            return (
              <article key={e.key} className={isMe ? 'msg me' : 'msg'}>
                <div className="msg-head">
                  {isMe ? <span className="msg-role">You</span> : (
                    <>
                      <Plate info={info} role={e.role} light={light} face={one?.face} activity={e.kind === 'waiting' ? 'waiting_approval' : 'idle'} />
                      <span className="msg-who" style={{ color: colorOf(info, e.role, light) }}>{one?.name ?? nameOf(info, e.role)}</span>
                      <span className="msg-role">{sub}</span>
                      {e.kind === 'waiting' && (e.card && state.approvals?.[e.card] ? <span className="tag amber">waiting on you</span> : <span className="tag">answered</span>)}
                    </>
                  )}
                  <span className="rel-time">{clock(e.at_ms)}</span>
                </div>
                {e.text && <div className="msg-bubble"><Said text={e.text} bridge={bridge} /></div>}
                {isMe && e.task && delivered.has(e.task) && <div className="delivered time">Delivered</div>}
                {e.code && <ToolFold label={foldLabel(e)} text={escapeHidden(e.code)} />}
                {e.kind === 'waiting' && e.card && openCard && state.approvals?.[e.card] && <button type="button" className="tool-fold" onClick={() => openCard(e.card!)}>Open the card</button>}
                {e.kind === 'said' && <ReplyActions bridge={bridge} conn={conn} state={state} task={e.task} />}
              </article>
            );
          })}
        </div>
      )}
      <div className="composer-wrap">
        <RunStrip bridge={bridge} state={state} cards={cards} conn={conn} now={now} send={send} onStopped={onStopped} workOpen={view === 'work'} onWork={() => setView(view === 'work' ? 'chat' : 'work')} />
        {composer}
      </div>
    </main>
  );
}
