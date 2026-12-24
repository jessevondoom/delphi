import { useEffect, useState } from 'react';
import { Narrow, PageHead } from '../components/Page.tsx';
import { NotLive, NotWired } from '../components/NotLive.tsx';
import type { Bridge } from '../bridge.ts';
import { permissionsOf } from '../permissions.ts';
import type { Prefs } from '../prefs.ts';
import { CANONICAL_ROLES, councilShown, readRefusedWords, settingsCannot, settingsOf, tokensShown, waitingWords, type SettingsRead } from '../settings.ts';
import { daemonFacts, usageFacts } from '../team.ts';
import type { Conn, Info } from '../types.ts';
import { escapeHidden } from '../inert.ts';
import { RatifySettings } from './Ratify.tsx';
import { tilde } from '../view.ts';

/** `tab`: the tab to open on (Connectors & CLIs unless said; tests draw the others). */
/** `still`: whether this window draws no motion, as App computed it (the environment's flag, the workspace's `/reduce-motion`, the
 * system's setting); absent, the row says it was not read. */
type Props = { bridge: Bridge | null; info: Info | null; conn: Conn; prefs: Prefs; update: (patch: Partial<Prefs>) => void; tab?: Tab; still?: boolean };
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
/**
 * The `[routing]` and `[budget]` keys of §2.5 item 2: named, never valued, until a read serves this workspace's own (§9.3). Settings
 * shows and never changes (§11.3 item 2): each row says it is set at a terminal, and with what where a command exists. The budget cap
 * is named without its dollar key (§11.7 OD-7: limits are tokens, never money).
 */
const ROUTING: { key: string; how: string }[] = [
  { key: 'assignment', how: 'config.toml' },
  { key: 'enable_dynamic_scaling', how: 'config.toml' },
  { key: 'cross_provider_builder_critic', how: 'config.toml' },
  { key: 'max_cost_class ◆', how: 'config.toml, then /ratify' },
  { key: 'single_call_harness', how: 'config.toml' },
  { key: 'emergency_endpoint', how: 'config.toml' },
  { key: 'budget cap', how: 'delphi chat, /budget or /settings' },
];

/** A row's value until a config read serves it (specs/151 §11.3 item 2): set at a terminal, naming the command where one exists. */
export function SetAt({ how }: { how: string }) {
  return <span className="rel-time push">set at a terminal{how && <>: <span className="mono">{how}</span></>}</span>;
}

/**
 * Screen 5b (spec 111 §5.5, specs/151 §2.5): the four tabs, opening on Connectors & CLIs. It shows no configuration of its own: the
 * capability table is reference, and what no daemon read or method serves says `Not wired` or `Not live yet` (§9.3). It shows and never
 * changes (§11.3 item 2): a setting is set at a terminal.
 */
export function Settings({ bridge, info, conn, prefs, update, tab: first = 'connectors', still }: Props) {
  const [tab, setTab] = useState<Tab>(first);
  const [session, setSession] = useState<Record<string, unknown>>({});
  const [usage, setUsage] = useState<unknown>(null);
  const [plan, setPlan] = useState<ConnectPlanState | null>(null);
  const [phrase, setPhrase] = useState('');
  const [connectBusy, setConnectBusy] = useState(false);
  const [connectOut, setConnectOut] = useState('');
  // Spec 138b §18.2 P8: what `/settings` shows, from `app.settings_get`. A refresh keeps the rows drawn until the new reply is in.
  const [read, setRead] = useState<SettingsRead | null>(null);
  const [readSaid, setReadSaid] = useState('');
  // A refusal of the read itself (the key may not read, or the bridge would not ask): nothing it showed before still stands.
  const [refused, setRefused] = useState('');
  const blocked = settingsCannot(bridge ? bridge.kind : null, conn);
  const cannot = blocked || refused;
  useEffect(() => {
    if (!bridge || blocked) return;
    let gone = false;
    // A reply not of the daemon's shape is said, and the last good values stay. A refusal (FORBIDDEN, or any failure of the read)
    // clears them: the view shows the unavailable state, with the reason, until a later read is answered (red-team t_0016 (a)).
    bridge.settings().then(
      (r) => { if (gone) return; const v = settingsOf(r); if (v) { setRead(v); setReadSaid(''); setRefused(''); } else setReadSaid('The daemon sent settings this app does not read: the values shown are the last it read.'); },
      (e: unknown) => { if (!gone) { setRead(null); setReadSaid(''); setRefused(readRefusedWords(e)); } },
    );
    return () => { gone = true; };
    // A refresh is a new attachment (`conn.epoch`, as the restart banner reads it), not a new bridge object.
  }, [bridge, blocked, conn.connected, conn.epoch]);
  useEffect(() => {
    if (!bridge || !conn.connected) return;
    let gone = false;
    bridge.session().then((s) => { if (!gone) setSession(s); }).catch(() => {});
    bridge.usage?.().then((u) => { if (!gone) setUsage(u); }).catch(() => {});
    return () => { gone = true; };
  }, [bridge, conn.connected]);
  const facts = daemonFacts(session);
  const tokens = usageFacts(usage);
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
        <div className="segmented" role="tablist" aria-label="Settings sections">
          <button type="button" role="tab" aria-selected={tab === 'connectors'} className="seg-btn" aria-pressed={tab === 'connectors'} onClick={() => setTab('connectors')}>Connectors &amp; CLIs</button>
          <button type="button" role="tab" aria-selected={tab === 'routing'} className="seg-btn" aria-pressed={tab === 'routing'} onClick={() => setTab('routing')}>Routing &amp; Quotas</button>
          <button type="button" role="tab" aria-selected={tab === 'workspace'} className="seg-btn" aria-pressed={tab === 'workspace'} onClick={() => setTab('workspace')}>Workspace &amp; Theme</button>
          <button type="button" role="tab" aria-selected={tab === 'toml'} className="seg-btn" aria-pressed={tab === 'toml'} onClick={() => setTab('toml')}>config.toml</button>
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
            {tokens.length > 0 ? <dl className="facts" aria-label="Token use this mission">{tokens.map((f) => <div key={f.label}><dt>{f.label}</dt><dd>{f.value}</dd></div>)}</dl>
              : <div className="empty">{conn.connected ? 'No token use is recorded for this mission yet.' : 'Token use is shown when a daemon is connected.'}</div>}
            <div className="rel-time">Token use of this mission, from the daemon's usage ledger. The budget cap is set at a terminal (<span className="mono">delphi chat</span>, <span className="mono">/budget</span>).</div>
            <NotWired what="Quota meters (spec 149: oauth and gh quota sources, the [bridge.limits] ledger) are not served to the app yet." />
          </section>
          <RoleSettings read={cannot ? null : read} unavailable={!!cannot} said={cannot || readSaid} />
          {/* Spec 138b §19.9 (R2): the keys of config.toml's ratified blocks, edited in place under `ratify`. */}
          <RatifySettings bridge={bridge} conn={conn} />
          <section className="stack" aria-label="Routing and budget">
            <h2 className="caps">[routing] and [budget]</h2>
            <div className="card">
              {ROUTING.map((r) => <div key={r.key} className="setting-row"><code>{r.key}</code><SetAt how={r.how} /></div>)}
            </div>
            <div className="rel-time">No value is shown: this workspace's own settings are not served to the app yet. The app shows settings and never changes them; ◆ sections change through /ratify.</div>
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
            <div style={{ fontSize: 13, color: 'var(--text2)' }}>To change these, use <span className="mono">delphi chat</span> in a terminal: <span className="mono">/permissions</span>, <span className="mono">/budget</span>.</div>
          </section>
        </>
      )}

      {tab === 'workspace' && (
        <section className="stack">
          <h2 className="caps">This window</h2>
          <div className="card">
            <div className="row">
              <span style={{ fontWeight: 600 }}>Theme</span>
              <div className="segmented push" role="group" aria-label="Theme">
                {THEMES.map((t) => <button key={t.key} type="button" className="seg-btn" aria-pressed={prefs.theme === t.key} onClick={() => update({ theme: t.key })}>{t.label}</button>)}
              </div>
            </div>
            <div className="row">
              <span style={{ fontWeight: 600 }}>Menu</span>
              <div className="segmented push" role="group" aria-label="Menu">
                <button type="button" className="seg-btn" aria-pressed={prefs.menu} onClick={() => update({ menu: true })}>Shown</button>
                <button type="button" className="seg-btn" aria-pressed={!prefs.menu} onClick={() => update({ menu: false })}>Hidden</button>
              </div>
            </div>
            <div className="muted" style={{ fontSize: 12 }}>Kept by this window only. Nothing here is written to Delphi's files.</div>
          </div>
          <AppPermissions conn={conn} />
          <h2 className="caps">This workspace</h2>
          <div className="card">
            <div className="setting-row"><span><code>[theme] name</code></span><SetAt how="config.toml" /></div>
            <div className="setting-row"><span>Reduce motion: {still === undefined ? <span className="rel-time">not read</span> : <><strong>{still ? 'on' : 'off'}</strong> <span className="rel-time">(in this window: <span className="mono">DELPHI_REDUCE_MOTION</span>, <span className="mono">/reduce-motion</span> or the system setting)</span></>}</span><SetAt how="delphi chat, /reduce-motion" /></div>
            <div className="setting-row"><span><code>[privacy] default_mode</code></span><SetAt how="config.toml" /></div>
            <div className="setting-row"><span>Daemon guardrails (narrowing only)</span><SetAt how="delphi chat, /permissions" /></div>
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

/**
 * Spec 151 §14.7 item 1 and §16.1 (S13a): "What this app may do", the same list whichever project is open. The nine lines keep their
 * places in every state; the line above them says what the window can tell. The key's name shows only behind Details.
 */
export function AppPermissions({ conn }: { conn: Conn }) {
  const { state, lines } = permissionsOf(conn);
  return (
    <section className="stack" aria-label="What this app may do">
      <h2 className="caps">What this app may do</h2>
      <div role="status" style={{ fontSize: 13, lineHeight: '20px', color: 'var(--text2)' }}>
        {state === 'paired' ? 'The same in every project. You change these at a terminal; one you add shows here the next time this window connects.'
          : state === 'read-only' ? <>This window can only read. To pair it, run <span className="mono" style={{ lineHeight: 1 }}>delphi app</span> in a terminal.</>
          : "This window can't tell until Delphi answers."}
      </div>
      <div className="card" role="list" aria-label="Permissions">
        {lines.map((l) => (
          <div key={l.words} className="setting-row" role="listitem">
            <span>{l.words}</span>
            {l.on === null ? <span className="tag" style={{ borderColor: 'transparent' }} aria-hidden="true">—</span> : <span className={l.on ? 'tag green' : 'tag'}>{l.on ? 'on' : 'off'}</span>}
          </div>
        ))}
      </div>
      {state === 'paired' && <details className="details"><summary>Details</summary><div className="rel-time">Paired as <span className="mono">{escapeHidden(conn.paired ?? '')}</span></div></details>}
    </section>
  );
}

/**
 * Spec 138b §18.2 P8 (row 40): each role's tiers, the pace, the mission's tokens and the proposals waiting, read-only, under Routing &
 * Quotas (spec 151 §2.5 item 2; the prototype's card layout). One layout in every state (AC-18, H3): a status line, then one table row
 * for each of the daemon's canonical roles in its order, then the card of rows. Loading draws `…` in each cell; a role the reply lacks,
 * and every cell when the values cannot be read here (`unavailable`: no key, no `read`, or a daemon without `app.settings_get`), draws
 * `—`; the status line says why. `read` is the last good reply: a refresh or a malformed reply keeps it. Settings changes nothing: each
 * row names the terminal command that does. Every daemon string is a text node.
 */
export function RoleSettings({ read, said, unavailable }: { read: SettingsRead | null; said: string; unavailable: boolean }) {
  const blank = unavailable ? '—' : '…';
  const cell = (v: string | undefined) => (unavailable ? '—' : read ? v ?? '—' : '…');
  const byRole = new Map((read?.roles ?? []).map((r) => [r.role, r]));
  return (
    <>
      <section className="stack" aria-label="Role tiers">
        <div className="head-row">
          <h2 className="caps">Role tiers ([roles] · /settings)</h2>
          <span className="rel-time">set at a terminal: <span className="mono">/settings set role_tier.&lt;role&gt; &lt;tier&gt;</span>, <span className="mono">/settings reset &lt;role&gt;</span></span>
        </div>
        <div className="rel-time settings-note" role="status" title={said ? escapeHidden(said) : undefined}>{said ? escapeHidden(said) : '\u00a0'}</div>
        <table className="cap-table settings-tiers" aria-busy={read || unavailable ? 'false' : 'true'}>
          <thead><tr><th>Role</th><th>Shipped tier</th><th>Override</th><th>In force</th></tr></thead>
          <tbody>
            {CANONICAL_ROLES.map((role) => {
              const r = byRole.get(role);
              return (
                <tr key={role}>
                  <td><strong>{role}</strong></td>
                  <td className="mono">{read && !unavailable ? (r ? r.shipped : '—') : blank}</td>
                  <td className="mono">{read && !unavailable ? (r ? r.override ?? 'none' : '—') : blank}</td>
                  <td className="mono">{read && !unavailable ? (r ? r.effective : '—') : blank}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </section>
      <section className="stack" aria-label="Pace, tokens and proposals">
        <h2 className="caps">Pace, tokens and proposals</h2>
        <div className="card settings-values">
          <div className="setting-row"><span>Pace: <strong>{cell(read?.pace)}</strong></span><SetAt how="delphi chat, /pace" /></div>
          <div className="setting-row"><span>Tokens used this mission: <strong>{cell(read ? tokensShown(read.tokens.used) : undefined)}</strong> <span className="rel-time">({cell(read ? String(read.tokens.calls) : undefined)} model calls)</span></span><span className="rel-time push">a count, not a setting; the mission's ceiling: <span className="mono">delphi chat, /budget</span></span></div>
          <div className="setting-row"><span>Council token ceiling: <strong>{cell(read ? councilShown(read.tokens.councilCap) : undefined)}</strong></span><SetAt how="config.toml [budget] council_budget_tokens, read when the daemon starts" /></div>
          <div className="setting-row"><span>Setting proposals: <strong>{cell(read ? waitingWords(read.waiting) : undefined)}</strong></span><SetAt how="delphi chat, /settings accept <n> or /settings dismiss <n>; ◆ through /ratify" /></div>
        </div>
      </section>
    </>
  );
}
