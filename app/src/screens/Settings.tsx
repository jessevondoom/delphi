import { useEffect, useState } from 'react';
import { Narrow, PageHead } from '../components/Page.tsx';
import { NotLive, NotWired } from '../components/NotLive.tsx';
import type { Bridge } from '../bridge.ts';
import type { Prefs } from '../prefs.ts';
import { daemonFacts } from '../team.ts';
import type { Conn, Info } from '../types.ts';
import { tilde } from '../view.ts';

/** `tab`: the tab to open on (Connectors & CLIs unless said; tests draw the others). */
type Props = { bridge: Bridge | null; info: Info | null; conn: Conn; prefs: Prefs; update: (patch: Partial<Prefs>) => void; tab?: Tab };
type Tab = 'connectors' | 'routing' | 'workspace' | 'toml';
const THEMES: { key: Prefs['theme']; label: string }[] = [{ key: 'system', label: 'Follow the system' }, { key: 'dark', label: 'Dark' }, { key: 'light', label: 'Light' }];
/**
 * Reference (specs/151 §9.3): what each CLI or endpoint can do in Delphi, as Delphi documents it. It is about Delphi, not this machine:
 * it carries no status and no count, and is labelled so where it is drawn.
 */
const CAPABILITIES: { id: string; connectHost?: string; kind: string; host: string; seat: string; bridged: string; notes: string }[] = [
  { id: 'claude', connectHost: 'claude-code', kind: 'CLI', host: '✓', seat: '✓', bridged: '✓', notes: 'keychain:bridge-claude · quota_source: oauth' },
  { id: 'agy', connectHost: 'agy', kind: 'CLI', host: '✓', seat: '✓', bridged: '—', notes: 'Antigravity plugin · tools always on (no bridge)' },
  { id: 'copilot', connectHost: 'copilot', kind: 'CLI', host: '✓', seat: '✓', bridged: '✓', notes: 'keychain:bridge-copilot · quota_source: gh' },
  { id: 'codex', connectHost: 'codex', kind: 'CLI', host: '✓', seat: '✓', bridged: '—', notes: 'Host + Seat only (tools always on)' },
  { id: 'gemini', connectHost: 'gemini', kind: 'CLI', host: '~', seat: '—', bridged: '—', notes: 'MCP-only host (settings.json)' },
  { id: 'anthropic-api', kind: 'API', host: '—', seat: '✓', bridged: '✓', notes: 'Direct API (separate from CLI limits)' },
  { id: 'gemini-api', kind: 'API', host: '—', seat: '✓', bridged: '✓', notes: 'Direct API · cross-provider critic pool' },
  { id: 'local-ollama', kind: 'Local', host: '—', seat: '~', bridged: '—', notes: 'Emergency handoff stop-gap only' },
];

type ConnectPlanState = { host: string; action: string; command: string; plan: string; plan_blake3: string; phrase: string };

const cap = (v: string) => <span className={`cap-check ${v === '✓' ? 'yes' : v === '~' ? 'part' : 'no'}`} aria-label={v === '✓' ? 'yes' : v === '~' ? 'partly' : 'no'}>{v}</span>;
/** The `[routing]` and `[budget]` keys of §2.5 item 2: named, never valued, until a read serves this workspace's own (§9.3). */
const ROUTING = ['assignment', 'enable_dynamic_scaling', 'cross_provider_builder_critic', 'max_cost_class ◆', 'single_call_harness', 'mission_budget_usd', 'emergency_endpoint'];

/**
 * Screen 5b (spec 111 §5.5, specs/151 §2.5): the four tabs, opening on Connectors & CLIs. It shows no configuration of its own: the
 * capability table is reference, and what no daemon read or method serves says `Not wired` or `Not live yet` (§9.3). It only narrows.
 */
export function Settings({ bridge, info, conn, prefs, update, tab: first = 'connectors' }: Props) {
  const [tab, setTab] = useState<Tab>(first);
  const [session, setSession] = useState<Record<string, unknown>>({});
  const [plan, setPlan] = useState<ConnectPlanState | null>(null);
  const [phrase, setPhrase] = useState('');
  const [connectBusy, setConnectBusy] = useState(false);
  const [connectOut, setConnectOut] = useState('');
  useEffect(() => {
    if (!bridge || !conn.connected) return;
    let gone = false;
    bridge.session().then((s) => { if (!gone) setSession(s); }).catch(() => {});
    return () => { gone = true; };
  }, [bridge, conn.connected]);
  const facts = daemonFacts(session);
  const canControl = !!conn.grants?.includes('control');

  const openPlan = (host: string, action: 'connect' | 'update' | 'remove') => {
    setConnectOut('');
    setPhrase('');
    if (bridge?.connectPlan) {
      setConnectBusy(true);
      void bridge.connectPlan(host, action)
        .then((p) => { setPlan(p); setConnectBusy(false); })
        .catch((e: unknown) => { setConnectOut(e instanceof Error ? e.message : String(e)); setConnectBusy(false); });
    } else {
      const cmd = action === 'connect' ? `delphi connect ${host}` : `delphi connect ${host} --${action}`;
      setPlan({ host, action, command: cmd, plan: `Run in a terminal: ${cmd} --dry-run`, plan_blake3: 'preview', phrase: `${action} ${host}` });
    }
  };
  const runConnect = () => {
    if (!plan || !bridge?.connectRun || phrase.trim() !== plan.phrase) return;
    setConnectBusy(true);
    void bridge.connectRun({ host: plan.host, action: plan.action, plan_blake3: plan.plan_blake3, phrase: phrase.trim() })
      .then((r) => { setConnectOut(r.output || (r.ok ? 'Connected.' : r.command)); setConnectBusy(false); })
      .catch((e: unknown) => { setConnectOut(e instanceof Error ? e.message : String(e)); setConnectBusy(false); });
  };

  return (
    <main className="main">
      <PageHead title="Settings" sub="Central interface to config.toml · ◆ sections require /ratify" right={(
        <div className="pills" role="tablist" aria-label="Settings sections">
          <button type="button" role="tab" aria-selected={tab === 'connectors'} className="pill" aria-pressed={tab === 'connectors'} onClick={() => setTab('connectors')}>Connectors &amp; CLIs</button>
          <button type="button" role="tab" aria-selected={tab === 'routing'} className="pill" aria-pressed={tab === 'routing'} onClick={() => setTab('routing')}>Routing &amp; Quotas</button>
          <button type="button" role="tab" aria-selected={tab === 'workspace'} className="pill" aria-pressed={tab === 'workspace'} onClick={() => setTab('workspace')}>Workspace &amp; Theme</button>
          <button type="button" role="tab" aria-selected={tab === 'toml'} className="pill" aria-pressed={tab === 'toml'} onClick={() => setTab('toml')}>config.toml</button>
        </div>
      )} />

      <Narrow width={920}>
      {tab === 'connectors' && (
        <section className="stack">
          <div className="head-row">
            <h2 className="caps">Model &amp; Host Capability Matrix ◆ <span className="tag">reference</span></h2>
            <span className="rel-time">What each CLI or endpoint can serve in Delphi, not this machine's status · credentials stay in the Keychain</span>
          </div>
          <table className="cap-table">
            <thead>
              <tr><th>CLI / Endpoint</th><th className="c" title="Interactive host where you @-address Delphi">Host</th><th className="c" title="Isolated Council, Panel, or agent span">Seat</th><th className="c" title="Tool-less single-turn background bridge">Bridged</th><th>Credential &amp; Notes</th><th>Host Connect</th></tr>
            </thead>
            <tbody>
              {CAPABILITIES.map((c) => (
                <tr key={c.id}>
                  <td><strong>{c.id}</strong> <span className="rel-time">{c.kind}</span></td>
                  <td className="c">{cap(c.host)}</td>
                  <td className="c">{cap(c.seat)}</td>
                  <td className="c">{cap(c.bridged)}</td>
                  <td className="rel-time mono">{c.notes}</td>
                  <td>
                    {c.connectHost ? (
                      <div className="row" style={{ gap: 6 }}>
                        <button type="button" className="btn small" disabled={connectBusy} onClick={() => openPlan(c.connectHost!, 'connect')}>Dry-run connect…</button>
                        <button type="button" className="btn small" disabled={connectBusy} onClick={() => openPlan(c.connectHost!, 'update')}>Dry-run update…</button>
                      </div>
                    ) : <span className="muted">—</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <h2 className="caps">MCP connectors [connectors.*] ◆</h2>
          <NotWired what="No daemon read serves this workspace's [connectors.*] table to the app yet; `delphi connectors status` in a terminal lists them." />
          {plan && (
            <section className="card stack" aria-label="Dry-Run Plan & Consent">
              <div className="row">
                <strong>{plan.command}</strong>
                <span className="chip line push">Dry-run plan</span>
              </div>
              <div className="code" style={{ whiteSpace: 'pre-wrap' }}>{plan.plan}</div>
              <div className="row" style={{ gap: 8 }}>
                <input className="field" style={{ flex: '1 1 220px' }} type="text" value={phrase} placeholder={`Type "${plan.phrase}" to confirm…`} onChange={(e) => setPhrase(e.target.value)} />
                <button type="button" className="btn small" onClick={() => setPlan(null)}>Cancel</button>
                <button type="button" className="btn" disabled={connectBusy || !canControl || !bridge?.connectRun || phrase.trim() !== plan.phrase} onClick={runConnect}>Confirm &amp; Run</button>
              </div>
              {!canControl && <div className="muted" style={{ fontSize: 12 }}>Requires <code>control</code> grant; run <code>{plan.command}</code> in a terminal.</div>}
              {connectOut && <div className="daemon-line" role="status">{connectOut}</div>}
            </section>
          )}
        </section>
      )}

      {tab === 'routing' && (
        <>
          <section className="stack">
            <h2 className="caps">Consumption and remaining allowance</h2>
            <NotWired what="Quota meters (spec 149: oauth and gh quota sources, the [bridge.limits] ledger, API spend) are not served to the app yet." />
          </section>
          <section className="stack" aria-label="Routing and budget">
            <h2 className="caps">[routing] and [budget]</h2>
            <div className="card">
              {ROUTING.map((k) => <div key={k} className="setting-row"><code>{k}</code><NotLive label="Change" /></div>)}
            </div>
            <div className="rel-time">No value is shown: this workspace's own settings are not served to the app yet. Settings only narrows; ◆ sections change through /ratify.</div>
          </section>
          <section className="stack">
            <h2 className="caps">Connection</h2>
            <dl className="facts">
              <div><dt>Daemon</dt><dd>{conn.connected ? 'connected' : 'not connected'}</dd></div>
              <div><dt>Access</dt><dd>read-only (narrator scope)</dd></div>
              {info?.version && <div><dt>Delphi</dt><dd>{info.version}</dd></div>}
              {info?.workspace_name && <div><dt>Workspace</dt><dd>{info.workspace_name}</dd></div>}
            </dl>
            {info?.narrator_socket && <div className="time" style={{ overflowWrap: 'anywhere' }}>{tilde(info.narrator_socket)}</div>}
            {!conn.connected && <div className="empty">{conn.detail}</div>}
          </section>
          <section className="stack">
            <h2 className="caps">The daemon's settings</h2>
            {facts.length === 0 ? <div className="empty">{conn.connected ? 'The daemon has not answered yet.' : 'Shown when a daemon is connected.'}</div> : (
              <dl className="facts">{facts.map((f) => <div key={f.label}><dt>{f.label}</dt><dd>{f.value}</dd></div>)}</dl>
            )}
            <div style={{ fontSize: 13, color: 'var(--text2)' }}>To change these, use the console: <span className="mono">/permissions</span>, <span className="mono">/budget</span>.</div>
          </section>
        </>
      )}

      {tab === 'workspace' && (
        <section className="stack">
          <h2 className="caps">This window</h2>
          <div className="card">
            <div className="row">
              <span style={{ fontWeight: 600 }}>Theme</span>
              <div className="pills push" role="group" aria-label="Theme">
                {THEMES.map((t) => <button key={t.key} type="button" className="pill" aria-pressed={prefs.theme === t.key} onClick={() => update({ theme: t.key })}>{t.label}</button>)}
              </div>
            </div>
            <div className="row">
              <span style={{ fontWeight: 600 }}>Menu</span>
              <div className="pills push" role="group" aria-label="Menu">
                <button type="button" className="pill" aria-pressed={prefs.menu} onClick={() => update({ menu: true })}>Shown</button>
                <button type="button" className="pill" aria-pressed={!prefs.menu} onClick={() => update({ menu: false })}>Hidden</button>
              </div>
            </div>
            <div className="muted" style={{ fontSize: 12 }}>Kept by this window only. Nothing here is written to Delphi's files.</div>
          </div>
          <h2 className="caps">This workspace</h2>
          <div className="card">
            <div className="setting-row"><span><code>[theme] name</code></span><NotLive label="Change" /></div>
            <div className="setting-row"><span>Reduce motion <span className="rel-time">(/reduce-motion in the console)</span></span><NotLive label="Change" /></div>
            <div className="setting-row"><span><code>[privacy] default_mode</code></span><NotLive label="Change" /></div>
            <div className="setting-row"><span>Daemon guardrails (narrowing only)</span><NotLive label="Narrow" /></div>
          </div>
        </section>
      )}

      {tab === 'toml' && (
        <section className="stack">
          <h2 className="caps">config.toml</h2>
          <NotWired what="No daemon read serves this workspace's config.toml to the app yet (spec 151 §7), so no preview is drawn. It is the file config.toml in this workspace's folder under your Delphi home." />
          <div className="row"><NotLive label="Run delphi doctor" /><NotLive label="Propose Ratified Changes (◆)" tone="primary" /></div>
        </section>
      )}
      </Narrow>
    </main>
  );
}
