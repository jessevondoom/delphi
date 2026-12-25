import { useEffect, useRef, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { CONNECTOR_FIELDS, editable, unsureApply } from '../ratify.ts';
import { STATUS_WORDS, UNKNOWN, statusHint, statusOf, unsureRun, type Status } from '../connect.ts';
import type { Conn } from '../types.ts';
import { ConnectCard, type RunState } from './Connect.tsx';
import { PLAIN, RatifyCard, useRatify } from './Ratify.tsx';

/**
 * What each CLI or endpoint can do in Delphi, as Delphi documents it (spec 151 §2.5 item 1, §17.2): it is about Delphi, not this
 * computer; the Status column is about this computer, and the line under the table tells the two apart. In the prototype's order, with the entries it leaves out after the CLIs and beside the
 * APIs. `quota`: the block whose `quota_source` the config reader takes; `connect`: the host's name in `delphi connect`.
 */
const TOOLS: { id: string; host: Sign; seat: Sign; bridged: Sign; quota?: string; connect?: string }[] = [
  { id: 'claude', host: '✓', seat: '✓', bridged: '✓', quota: 'claude', connect: 'claude-code' },
  { id: 'agy', host: '✓', seat: '✓', bridged: '—', connect: 'agy' },
  { id: 'codex', host: '✓', seat: '✓', bridged: '—', connect: 'codex' },
  { id: 'copilot', host: '✓', seat: '✓', bridged: '✓', quota: 'copilot', connect: 'copilot' },
  { id: 'gemini', host: '~', seat: '—', bridged: '—', connect: 'gemini' },
  { id: 'anthropic-api', host: '—', seat: '✓', bridged: '✓' },
  { id: 'gemini-api', host: '—', seat: '✓', bridged: '✓' },
  { id: 'local-ollama', host: '—', seat: '~', bridged: '—' },
];
type Sign = '✓' | '~' | '—';
const SIGN: Record<Sign, string> = { '✓': 'yes', '~': 'in part', '—': 'no' };
const sign = (v: Sign) => <td><span aria-hidden="true">{v}</span><span className="sr-only">{SIGN[v]}</span></td>;
const none = <span className="rel-time" aria-hidden="true">—</span>;

/** Green for Connected and grey for the rest, as the prototype's tags; amber where something set up needs a hand. */
const TONE: Partial<Record<Status['tag'], string>> = { connected: ' green', old: ' amber', partly: ' amber', incompatible: ' amber' };
const StatusTag = ({ s }: { s: Status }) => <><span className={`tag${TONE[s.tag] ?? ''}`} title={statusHint(s)}>{STATUS_WORDS[s.tag]}</span><span className="sr-only">. {statusHint(s)}</span></>;

/** How long a read of the status may take (spec 151 §18.2 item 1). */
const STATUS_LIMIT_MS = 10_000;

/**
 * The tools' status (spec 151 §18.2 item 5): read when the page opens and after a new connection, when the window gets the focus, and
 * when asked; never on a timer. `reply` is `undefined` during the first read and `null` when nothing is known. Only the newest read is
 * drawn. `again` starts no second read beside one that runs: however often it is called, one more follows. `anew` starts one at once,
 * for when the read that runs may be older than what has just changed.
 */
function useStatus(bridge: Bridge | null, can: boolean, epoch: number | undefined): { reply: unknown; again: () => void; anew: () => void } {
  const [reply, setReply] = useState<unknown>(undefined);
  const now = useRef({ bridge, can });
  now.current = { bridge, can };
  const at = useRef<{ asked: number; next: boolean; limit?: ReturnType<typeof setTimeout> }>({ asked: 0, next: false });
  const stop = () => { const s = at.current; s.asked += 1; s.next = false; clearTimeout(s.limit); s.limit = undefined; };
  const anew = () => {
    stop();
    const s = at.current, mine = s.asked;
    if (!now.current.can) { setReply(null); return; }
    const end = (r: unknown, late = false) => {
      if (mine !== s.asked) return;
      const next = s.next && !late;
      stop();
      setReply(r);
      if (next) anew();
    };
    s.limit = setTimeout(() => end(null, true), STATUS_LIMIT_MS);
    now.current.bridge!.connectStatus!().then((r) => end(r ?? null), () => end(null));
  };
  const again = () => { if (at.current.limit !== undefined) at.current.next = true; else anew(); };
  useEffect(() => {
    setReply(undefined);
    anew();
    return stop;
  }, [bridge, can, epoch]);
  useEffect(() => {
    window.addEventListener('focus', again);
    return () => window.removeEventListener('focus', again);
  }, []);
  return { reply, again, anew };
}

/** What the one card at the top of the column holds. */
type Open = { what: 'setting' } | { what: 'connect'; host: string; name: string; n: number } | null;

/**
 * Settings' first page, Connectors & CLIs (spec 151 §17.2, exceptions 10 and 11 of §14.3): the prototype's table and its two cards, with
 * one card at the top of the column where a ◆ setting is previewed and applied or a tool's plan is read and run. `off`: the ◆ buttons
 * are off, and the line under the page title says why. No value or connector is drawn: nothing reports them. Status (§18.2) is.
 */
export function Connectors({ bridge, conn, off }: { bridge: Bridge | null; conn: Conn; off: boolean }) {
  const [open, setOpen] = useState<Open>(null);
  const [target, setTarget] = useState('');
  const [value, setValue] = useState('');
  const [name, setName] = useState('');
  const [field, setField] = useState<string>(CONNECTOR_FIELDS[0]);
  const [typed, setTyped] = useState('');
  const [run, setRun] = useState<RunState>('');
  const [lost, setLost] = useState('');
  const r = useRatify(bridge, !off, () => setValue(''));
  const top = useRef<HTMLDivElement | null>(null);
  const from = useRef<HTMLElement | null>(null);
  const opened = useRef(0);
  const locked = run === 'running' || r.busy === 'applying';
  const canPlan = !!conn.connected && !!conn.paired && !!bridge?.connectPlan;

  const status = useStatus(bridge, !!conn.connected && !!conn.paired && !!bridge?.connectStatus, conn.epoch);
  const ranNow = useRef(false);
  const onRun = (state: RunState) => {
    setRun(state);
    if (ranNow.current && state !== 'running') status.anew();
    ranNow.current = state === 'running';
  };

  const shut = () => { r.clear(); setOpen(null); setTarget(''); setValue(''); setRun(''); setLost(''); };
  // Another connection may be another project, and a permission taken away closes the card: nothing typed for the first is kept.
  // An apply or a run that it cut off may have been done, so one line about it stays until something else is opened.
  useEffect(() => {
    const cut = r.unsure ? unsureApply(r.unsure) : open?.what === 'connect' && run ? unsureRun(open.host) : lost;
    shut();
    setTyped('');
    setLost(cut);
  }, [conn.epoch, conn.connected, off]);
  // The card opens above the button that was pressed: bring it into view and move the reading place to it, to no control in it.
  useEffect(() => {
    if (!open) return;
    top.current?.scrollIntoView?.({ block: 'nearest' });
    top.current?.focus?.({ preventScroll: true });
  }, [open]);

  const show = (next: Open, el: unknown) => { from.current = el as HTMLElement; r.clear(); setLost(''); setRun(''); setTarget(''); setValue(''); setOpen(next); };
  const close = () => { shut(); from.current?.focus?.(); };
  const edit = (key: string, el: unknown) => { show({ what: 'setting' }, el); setTarget(key); };
  const connector = `connectors.${name}.${field}`;
  const previewConnector = (el: unknown) => {
    const v = typed;
    show({ what: 'setting' }, el);
    setTarget(connector);
    setTyped('');
    if (!r.ask(connector, v)) setValue(v);
  };
  const editButton = (key: string, label = 'Edit ◆') => <button type="button" className="btn small" aria-label={`Edit ${key} ◆`} disabled={off || locked} onClick={(e) => edit(key, e.currentTarget)}>{label}</button>;

  return (
    <div className="settings-first">
      <div ref={top} tabIndex={-1} className="settings-open">
        {!open && lost && <section className="card settings-top" aria-label="The last change"><div className="rel-time" role="status">{lost}</div></section>}
        {open?.what === 'setting' && !off && <RatifyCard target={target} value={value} setTarget={setTarget} setValue={setValue} r={r} onClose={close} />}
        {open?.what === 'connect' && bridge && canPlan && <ConnectCard key={open.n} bridge={bridge} conn={conn} host={open.host} name={open.name} onClose={close} onRun={onRun} />}
      </div>

      <table className="cap-table">
        <thead>
          <tr><th>CLI / Endpoint</th><th>Host</th><th>Seat</th><th>Bridged</th><th>Quota source ◆</th><th>Status <button type="button" className="th-btn" aria-label="Refresh status" onClick={status.again}>Refresh</button></th><th>Connect</th></tr>
        </thead>
        <tbody>
          {TOOLS.map((t) => (
            <tr key={t.id}>
              <td><strong>{t.id}</strong></td>
              {sign(t.host)}
              {sign(t.seat)}
              {sign(t.bridged)}
              <td>{t.quota ? <button type="button" className="btn small" aria-label={`Edit quota_source of ${t.id} ◆`} disabled={off || locked} onClick={(e) => edit(`harness.${t.quota}.quota_source`, e.currentTarget)}>Edit <code>quota_source</code> ◆</button> : none}</td>
              <td>{!t.connect ? none : status.reply === undefined ? <span className="rel-time">Checking…</span> : <StatusTag s={status.reply === null ? UNKNOWN : statusOf(status.reply, t.connect)} />}</td>
              <td>{t.connect ? <button type="button" className="btn small" aria-label={`Connect ${t.id}…`} disabled={!canPlan || locked} onClick={(e) => show({ what: 'connect', host: t.connect!, name: t.id, n: ++opened.current }, e.currentTarget)}>Connect…</button> : none}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="rel-time settings-note-line">The ticks show what Delphi supports. Status shows whether Delphi's tools are set up in that program on this computer, not whether it is signed in or has quota left. ~ means in part: Gemini works as a host through MCP only, and a local model takes a seat only as a stop-gap when the others are out.</div>

      <section className="card" aria-label="MCP Connectors">
        <div className="settings-card-head">
          <h2 className="settings-card-title">MCP Connectors <code>[connectors.&lt;name&gt;.*]</code> ◆</h2>
          <span className="rel-time">Connector list not wired yet</span>
        </div>
        <div className="rel-time">Enter a connector name and field to preview a ratified change in place.</div>
        <div className="settings-line">
          <input {...PLAIN} className="settings-field name" aria-label="Connector name" value={name} disabled={off || locked} placeholder="connector name" onChange={(e) => setName(e.target.value.trim())} />
          <select className="settings-field pick" aria-label="Connector field" value={field} disabled={off || locked} onChange={(e) => setField(e.target.value)}>
            {CONNECTOR_FIELDS.map((f) => <option key={f} value={f}>{f}</option>)}
          </select>
          <input {...PLAIN} className="settings-field" aria-label="Proposed value of the connector field" value={typed} disabled={off || locked} placeholder="proposed TOML value" onChange={(e) => setTyped(e.target.value)} />
          <button type="button" className="btn small danger" disabled={off || locked || !typed.trim() || !name || name.includes('.') || !editable(connector)} onClick={(e) => previewConnector(e.currentTarget)}>Preview (Red) ◆</button>
        </div>
      </section>

      <section className="card" aria-label="Web Search Providers">
        <div className="settings-card-head">
          <h2 className="settings-card-title">Web Search Providers <code>[search]</code> ◆</h2>
          <span className="tag red">◆ Ratified</span>
        </div>
        <div className="settings-kv">
          <span><code>search.providers</code> ◆</span>
          <div><span className="rel-time">Fallback order (e.g. <code>["parallel", "brave"]</code>)</span>{editButton('search.providers')}</div>
          <span><code>search.&lt;engine&gt;.credential</code> ◆</span>
          <div><span className="rel-time">Key reference (<code>keychain:…</code> or <code>env:…</code>)</span>{editButton('search.brave.credential')}</div>
        </div>
      </section>
    </div>
  );
}
