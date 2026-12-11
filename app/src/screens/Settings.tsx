import { useEffect, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import type { Prefs } from '../prefs.ts';
import { daemonFacts } from '../team.ts';
import type { Conn, Info } from '../types.ts';
import { tilde } from '../view.ts';

type Props = { bridge: Bridge | null; info: Info | null; conn: Conn; prefs: Prefs; update: (patch: Partial<Prefs>) => void };
type Tab = 'connectors' | 'routing' | 'workspace' | 'toml';
const THEMES: { key: Prefs['theme']; label: string }[] = [{ key: 'system', label: 'Follow the system' }, { key: 'dark', label: 'Dark' }, { key: 'light', label: 'Light' }];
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

/** Screen 5b (spec 111 §5.5, specs/151 §2.5): central config.toml interface, capability matrix, and window preferences. */
export function Settings({ bridge, info, conn, prefs, update }: Props) {
  const [tab, setTab] = useState<Tab>('workspace');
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
    <main className="main" style={{ maxWidth: 920 }}>
      <div className="head-row">
        <div className="stack" style={{ gap: 4 }}>
          <h1 className="title">Settings</h1>
          <div className="sub">Central interface to config.toml · ◆ sections require /ratify</div>
        </div>
        <div className="pills" role="tablist" aria-label="Settings sections">
          <button type="button" role="tab" aria-selected={tab === 'connectors'} className="pill" aria-pressed={tab === 'connectors'} onClick={() => setTab('connectors')}>Connectors &amp; CLIs</button>
          <button type="button" role="tab" aria-selected={tab === 'routing'} className="pill" aria-pressed={tab === 'routing'} onClick={() => setTab('routing')}>Routing &amp; Quotas</button>
          <button type="button" role="tab" aria-selected={tab === 'workspace'} className="pill" aria-pressed={tab === 'workspace'} onClick={() => setTab('workspace')}>Workspace &amp; Theme</button>
          <button type="button" role="tab" aria-selected={tab === 'toml'} className="pill" aria-pressed={tab === 'toml'} onClick={() => setTab('toml')}>config.toml</button>
        </div>
      </div>

      {tab === 'connectors' && (
        <section className="stack">
          <h2 className="caps">Model &amp; Host Capability Matrix ◆</h2>
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr><th>CLI / Endpoint</th><th>Host</th><th>Seat</th><th>Bridged</th><th>Notes</th><th>Host Connect</th></tr>
              </thead>
              <tbody>
                {CAPABILITIES.map((c) => (
                  <tr key={c.id}>
                    <td><strong>{c.id}</strong> <span className="muted">{c.kind}</span></td>
                    <td>{c.host}</td>
                    <td>{c.seat}</td>
                    <td>{c.bridged}</td>
                    <td className="mono" style={{ fontSize: 12 }}>{c.notes}</td>
                    <td>
                      {c.connectHost ? (
                        <div className="row" style={{ gap: 6 }}>
                          <button type="button" className="btn small" disabled={connectBusy} onClick={() => openPlan(c.connectHost!, 'connect')}>Connect…</button>
                          <button type="button" className="btn small" disabled={connectBusy} onClick={() => openPlan(c.connectHost!, 'update')}>Update…</button>
                        </div>
                      ) : <span className="muted">—</span>}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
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
        </section>
      )}

      {tab === 'toml' && (
        <section className="stack">
          <h2 className="caps">Source of truth (config.toml)</h2>
          <div className="code">{`[workspace]\nname = "${info?.workspace_name || 'delphi'}"\n\n[routing]\nassignment = "static"\nenable_dynamic_scaling = true\nsingle_call_harness = "auto"\n\n# ◆ Ratified sections require /ratify in delphi chat`}</div>
        </section>
      )}
    </main>
  );
}
