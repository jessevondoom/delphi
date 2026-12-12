import { useState, type ReactNode } from 'react';
import { PageHead } from '../components/Page.tsx';
import { Agent, Plate } from '../Badge.tsx';
import { Rich } from '../Rich.tsx';
import { escapeHidden } from '../inert.ts';
import { colorOf, faceOf, nameOf, spec } from '../avatar.ts';
import { relayLine } from '../relay.ts';
import type { Bridge } from '../bridge.ts';
import type { Asked, Request } from '../requests.ts';
import type { Conn, Envelope, Info, OState } from '../types.ts';
import { clock, roster, stream, type Entry } from '../view.ts';
import type { CardRef } from '../work.ts';
import { ReplyPin } from './Pin.tsx';
import { RunStrip } from './Work.tsx';
import { RestartBanner } from './Restart.tsx';

/** `openCard`: the operator opened a waiting card (spec 138a §2.2). Called from a click only: a card never opens by itself.
 * `work`: the Work view (spec 138a §2.4), drawn by the frame, one click from the strip. `composer`: the composer, under the stream. */
type Props = {
  bridge: Bridge | null; info: Info | null; state: OState | null; events: Envelope[]; light: boolean; openCard?: (id: string) => void;
  conn?: Conn; cards?: CardRef[]; now?: number; send?: (r: Request) => Promise<Asked>; onStopped?: () => void; work?: ReactNode; composer?: ReactNode;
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

/** The row of acts under a finished reply (spec 138b P4a/P4b seam, spec 151 §9.2 item 2): Pin today; Save to knowledge base comes in
 * its own slice. Drawn for every finished reply, empty when there is nothing to offer, so the stream does not shift when one is added. */
export function ReplyActions({ bridge, conn, state, task }: { bridge: Bridge | null; conn?: Conn; state: OState; task?: string }) {
  const t = task ? state.tasks[task] : undefined;
  const pin = bridge?.kind === 'app' && conn && t && (t.status === 'done' || t.status === 'blocked') && !!t.output;
  return <div className="reply-actions" data-slot="reply-actions">{pin && <ReplyPin bridge={bridge} conn={conn} mission={state.mission_id ?? ''} task={t.id} output={t.output!} hash={t.output_blake3 ?? ''} />}</div>;
}

/**
 * The agents of the mission and what each is doing (spec 146 row 44). Spec 151 §9.2 item 2 moves it to Agents & Skills; until that
 * screen's slice draws it there, Chat draws it under the Work view. Exported for that hand-off.
 */
export function Roster({ info, state, light }: { info: Info | null; state: OState; light: boolean }) {
  const agents = roster(state);
  return (
    <section className="stack" aria-label="Agents">
      <h2 className="caps">Agents</h2>
      {agents.length === 0 && <div className="empty">No agent is at work in this mission.</div>}
      {agents.map((a) => (
        <div key={a.role} className="agent">
          <div className="grow stack" style={{ gap: 5 }}>
            <Agent info={info} role={a.role} light={light} activity={a.activity} />
            <div className="row" style={{ flexWrap: 'nowrap', gap: 8 }}><span className="doing grow">{a.doing}</span>{a.family && <span className="time">{a.family}</span>}</div>
          </div>
        </div>
      ))}
    </section>
  );
}

/** Screen 1 (spec 111 §5.1, specs/151 §2.2): the group-text stream, the running-tasks strip with Stop all, and the composer. */
export function Activity({ bridge, info, state, events, light, openCard, conn, cards = [], now = 0, send, onStopped, work, composer }: Props) {
  const [filter, setFilter] = useState('said');
  const [view, setView] = useState<'chat' | 'work'>('chat');
  if (!state) return <main className="main"><PageHead title="Chat" /><div className="empty">Waiting for the daemon's state.</div></main>;
  const kinds = FILTERS.find((f) => f.key === filter)?.kinds ?? null;
  const known = spec(info).roles;
  const entries = stream(events, state, 200, (r) => r in known).filter((e) => !kinds || kinds.includes(e.kind)).reverse();
  const families = new Map(roster(state).map((a) => [a.role, a.family]));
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
        <div className="chat-stream">{work}<Roster info={info} state={state} light={light} /></div>
      ) : (
        <div className="chat-stream">
          {entries.length === 0 && <div className="empty">Nothing to show yet. Messages appear here as agents work.</div>}
          {entries.map((e) => {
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
            const sub = e.kind === 'asked' && e.to ? `asked ${info?.roles[e.to]?.name || e.to}` : `${e.role}${family ? ` · via ${family}` : ''}`;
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
