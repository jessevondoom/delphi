import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Asking, type Asker } from './EncyParts.tsx';
import { PairCode, pairCodeOf } from './PairCode.tsx';
import { MARK_ROLES, fillOf } from './avatar.ts';
import { openBridge, type Bridge } from './bridge.ts';
import { forgetBlocked, isSourceEvent, readBlocked } from './blocked.ts';
import { OpenAsk } from './BlockedMark.tsx';
import { showStart, type DaemonList } from './daemons.ts';
import { load, save, type Prefs, type Screen } from './prefs.ts';
import { canAsk, connWords, refusalWords, requestStates } from './requests.ts';
import { canRunJobs } from './jobs.ts';
import { Activity } from './screens/Activity.tsx';
import { CardView, FetchRequestView, SourceCardView } from './screens/Card.tsx';
import { DecisionCard } from './screens/Decision.tsx';
import { Council } from './screens/Council.tsx';
import { Encyclopedia } from './screens/Encyclopedia.tsx';
import { Knowledge } from './screens/Knowledge.tsx';
import { Memory } from './screens/Memory.tsx';
import { Output } from './screens/Output.tsx';
import { Settings } from './screens/Settings.tsx';
import { Start } from './screens/Start.tsx';
import { UpdateBanner } from './UpdateBanner.tsx';
import { Team } from './screens/Team.tsx';
import { History } from './screens/History.tsx';
import { Handoffs } from './screens/Handoff.tsx';
import { Missions } from './screens/Missions.tsx';
import { Notes } from './screens/Notes.tsx';
import { Org } from './screens/Org.tsx';
import { LiveText, drawGate, type LiveEntry } from './live.ts';
import { FOOTER_ITEM, NAV_GROUPS } from './components/Chrome.tsx';
import { sessionStill, stillMotion } from './card.ts';
import { Work } from './screens/Work.tsx';
import { cardsOf, fetchRefsOf, needsLine, sourceRefsOf, titleFor, type CardRef, type FetchRef, type Needs, type SourceRef } from './work.ts';
import { Workspaces } from './screens/Workspaces.tsx';
import { accepts, dotClass, type WorkspaceList } from './workspaces.ts';
import type { Conn, Envelope, Info, OState } from './types.ts';
import { defaultCouncil, isDecided, phaseNote, tilde, waiting } from './view.ts';

const MAX_EVENTS = 4000;
const REFETCH_MS = 300;

function useLight(theme: Prefs['theme']): boolean {
  const query = typeof window !== 'undefined' && window.matchMedia ? window.matchMedia('(prefers-color-scheme: light)') : null;
  const [system, setSystem] = useState(query?.matches ?? false);
  useEffect(() => {
    if (!query) return;
    const on = (e: MediaQueryListEvent) => setSystem(e.matches);
    query.addEventListener('change', on);
    return () => query.removeEventListener('change', on);
  }, [query]);
  useEffect(() => {
    if (theme === 'system') document.documentElement.removeAttribute('data-theme');
    else document.documentElement.setAttribute('data-theme', theme);
  }, [theme]);
  return theme === 'system' ? system : theme === 'light';
}

export function App() {
  const [prefs, setPrefs] = useState<Prefs>(load);
  const [bridge, setBridge] = useState<Bridge | null>(null);
  const [info, setInfo] = useState<Info | null>(null);
  const [state, setState] = useState<OState | null>(null);
  const [events, setEvents] = useState<Envelope[]>([]);
  const [conn, setConn] = useState<Conn>({ connected: false, detail: 'looking for the daemon' });
  // The attached daemon's waiting cards (`approval.list`) and the needs-you total of every workspace (spec 138a §2.4).
  const [cards, setCards] = useState<CardRef[]>([]);
  // The open `source` cards (spec 138b K1, `sources.cards`): a host and an id each, listed in the Work view.
  const [sources, setSources] = useState<SourceRef[]>([]);
  // The open `fetch_request` cards (spec 138b K2, the same read): an id and a count of items each, listed in the Work view.
  const [fetches, setFetches] = useState<FetchRef[]>([]);
  // Reads the cards and the source cards again: on a card's close, so an answered source card leaves the Work view at once.
  const refreshCards = useRef<() => void>(() => {});
  const [needs, setNeeds] = useState<Needs | null>(null);
  // When the state was last read: the Work view's elapsed times count to it. Set by a read, never by a clock of its own.
  const [readAt, setReadAt] = useState(() => Date.now());
  const [councilPick, setCouncilPick] = useState<number | null>(null);
  // Counts the times a menu item was chosen: a screen showing a document goes back to its start when its item is chosen again.
  const [visit, setVisit] = useState(0);
  // A search the encyclopedia handed to the knowledge base (spec 117 §4 item 1): the words, until the screen is left.
  const [ask, setAsk] = useState('');
  // The daemons on this machine (spec 130): the start screen and the switcher are drawn from this list.
  const [list, setList] = useState<DaemonList | null>(null);
  const [switcher, setSwitcher] = useState(false);
  // The workspaces of the home (spec 136 §3.4), read while the list under the title row is open.
  const [wsList, setWsList] = useState<WorkspaceList | null>(null);
  // The daemon the window chose: a batch of events tagged with any other is dropped (spec 136 §3.4 item 7).
  const chosen = useRef<string | null>(null);
  const [chooseError, setChooseError] = useState('');
  // The card the operator opened (spec 138a §2.2): set by a click on a waiting card only, never by an event. And whether the daemon
  // answered an answer as one without `app.approval_resolve` would, so every card says it must be updated.
  const [card, setCard] = useState<string | null>(null);
  // The decision the operator opened from what they owe (spec 138b P2): set by a click on its row only, cleared on a workspace switch.
  const [decision, setDecision] = useState<string | null>(null);
  // The fetch card the operator opened (spec 138b K2): set by a click on its row only, cleared on a workspace switch.
  const [fetchCard, setFetchCard] = useState<string | null>(null);
  const [oldDaemon, setOldDaemon] = useState(false);
  const light = useLight(prefs.theme);
  // Spec 138b P7: each task's reply as it is written, kept from the daemon's `delta.frame`s (`live.ts`) and drawn at most once per
  // animation frame, or once every 100 ms under reduce motion (the bridge's word, the workspace's `/reduce-motion`, the system's
  // setting); what the Work view is given is a copy made at the draw.
  const liveText = useRef(new LiveText());
  const [liveShown, setLiveShown] = useState<ReadonlyMap<string, LiveEntry>>(() => new Map());
  const still = useRef(false);
  const [workspaceStill, setWorkspaceStill] = useState(false);
  still.current = stillMotion(info?.reduce_motion || workspaceStill, typeof window !== 'undefined' && window.matchMedia ? (q) => window.matchMedia(q) : undefined);
  const gate = useRef(drawGate(() => setLiveShown(liveText.current.shown()), () => still.current, {
    frame: typeof requestAnimationFrame === 'function' ? (cb) => { requestAnimationFrame(cb); } : undefined,
    later: (cb, ms) => { setTimeout(cb, ms); },
    now: () => Date.now(),
  }));
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const update = useCallback((patch: Partial<Prefs>) => setPrefs((p) => { const n = { ...p, ...patch }; save(n); return n; }), []);

  useEffect(() => {
    let off = () => {};
    let gone = false;
    void openBridge().then((b) => {
      if (gone) return;
      setBridge(b);
      // The daemon folds the state; the window asks for it again, at most every 300 ms, when something happened (spec 111 §3.3).
      const refetch = () => { void b.state().then((s) => { if (!gone) { setState(s); setReadAt(Date.now()); } }).catch(() => {}); };
      const cardsNow = () => {
        void b.approvals().then((l) => { if (!gone) setCards(cardsOf(l)); }).catch(() => {});
        // A reply read for a workspace the window has since left is dropped (red-team read of #1076, P2).
        const at = chosen.current;
        void b.sourceCards?.().then((r) => { if (!gone && chosen.current === at) { setSources(sourceRefsOf(r)); setFetches(fetchRefsOf(r)); } }).catch(() => { if (!gone && chosen.current === at) { setSources([]); setFetches([]); } });
      };
      refreshCards.current = cardsNow;
      // Spec 138b K3: the hosts the operator rejected, read once per attach and again on a source event; a failed read marks nothing
      // and is said in the views' footers (`blocked.ts`).
      const blockedRead = () => { void readBlocked(b.sourcesBlocked ? () => b.sourcesBlocked!() : undefined); };
      const needsNow = () => { void b.needs().then((n) => { if (!gone) setNeeds(n); }).catch(() => {}); };
      // A reconnect, a resync and focus rebuild the view from `observe.state` and `approval.list`, never from the old fold alone
      // (spec 138a §2.4 item 2).
      const all = () => {
        void b.info().then((i) => { if (!gone) setInfo(i); }).catch(() => {});
        void b.snapshot().then((ev) => { if (!gone) setEvents(ev.slice(-MAX_EVENTS)); }).catch(() => {});
        refetch();
        cardsNow();
        // Spec 138b K3: the rejected hosts too, on an attach, a resync and focus (red-team read of #1073, P1).
        blockedRead();
      };
      // A card raised or answered reads `approval.list` again too, so a task is never left waiting on a card that is gone.
      let cardsToo = false;
      const soon = () => { if (!timer.current) timer.current = setTimeout(() => { timer.current = null; refetch(); if (cardsToo) { cardsToo = false; cardsNow(); } }, REFETCH_MS); };
      off = b.subscribe({
        event: (e, from) => { if (!accepts(chosen.current, from)) return; if (liveText.current.event(e)) gate.current.request(); if (e.type.startsWith('approval.') || e.type.startsWith('decision.')) cardsToo = true; if (isSourceEvent(e)) blockedRead(); setEvents((old) => (old.length >= MAX_EVENTS ? [...old.slice(-MAX_EVENTS + 1), e] : [...old, e])); soon(); },
        conn: (c) => { setConn(c); if (c.connected) all(); else { setCards([]); setSources([]); setFetches([]); forgetBlocked(); } },
        resync: all,
        // Spec 138b P7: a frame of another workspace than the one chosen is dropped, as its events are.
        frame: (f, from) => { if (accepts(chosen.current, from) && liveText.current.frame(f)) gate.current.request(); },
        focus: () => { all(); needsNow(); },
        needs: (n) => { if (!gone) setNeeds(n); },
        approvals: (l) => { if (!gone) setCards(cardsOf(l)); },
      });
      needsNow();
    });
    return () => { gone = true; off(); gate.current.stop(); if (timer.current) clearTimeout(timer.current); };
  }, []);

  // Spec 138b P7: a read of the state ends the live text of a task that ended (the finished reply replaces it) and clears it all when the
  // state names another mission.
  useEffect(() => { if (liveText.current.sync(state)) gate.current.request(); }, [state]);
  // The workspace's `/reduce-motion` (a window started from the Dock never sees the shell's environment), read on each attach.
  useEffect(() => {
    if (!bridge || !conn.connected) return;
    let gone = false;
    void bridge.session().then((s) => { if (!gone) setWorkspaceStill(sessionStill(s)); }).catch(() => {});
    return () => { gone = true; };
  }, [bridge, conn.connected]);

  // The list is read when the connection changes, and, with summaries, every five seconds while the start screen or the
  // switcher is showing (spec 130 §3.3). A state word that changes is not animated.
  const startShown = showStart(list, conn.connected, !!state);
  const listing = startShown || switcher;
  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    const read = () => { void bridge.daemons(listing).then((l) => { if (!gone) setList(l); }).catch(() => {}); };
    read();
    if (!listing) return () => { gone = true; };
    const every = setInterval(read, 5000);
    return () => { gone = true; clearInterval(every); };
  }, [bridge, listing, conn.connected]);

  useEffect(() => {
    if (!bridge || !switcher) return;
    let gone = false;
    const read = () => { void bridge.workspaces(true).then((l) => { if (!gone) setWsList(l); }).catch(() => {}); };
    read();
    const every = setInterval(read, 5000);
    return () => { gone = true; clearInterval(every); };
  }, [bridge, switcher]);

  // Choosing a daemon points the bridge at it; what the window held of the last one is dropped, and the connection's own
  // notice (it says `connected` again) fetches the new one. A refusal leaves everything as it was.
  const choose = (hash: string) => {
    if (!bridge) return;
    const kept = { state, events, info, chosen: chosen.current, sources, fetches };
    chosen.current = hash;
    setChooseError('');
    // A read queued for the last workspace does not run for the new one.
    if (timer.current) { clearTimeout(timer.current); timer.current = null; }
    setCard(null); setDecision(null); setFetchCard(null); setSources([]); setFetches([]); setOldDaemon(false);
    forgetBlocked();
    // Spec 138b P7: nothing of the last workspace's live text is kept or drawn again.
    liveText.current.clear(); gate.current.stop(); setLiveShown(new Map());
    setState(null); setEvents([]); setInfo(null);
    bridge.attach(hash).then(
      () => { setSwitcher(false); setList((l) => (l ? { ...l, held: false, current: hash } : l)); },
      (e: unknown) => { chosen.current = kept.chosen; setState(kept.state); setEvents(kept.events); setInfo(kept.info); setSources(kept.sources); setFetches(kept.fetches); setChooseError(refusalWords(e)); },
    );
  };

  // In a browser the page's own title carries the count the app puts in the window's title (§2.4 item 4): a number only.
  useEffect(() => { if (bridge?.kind === 'fixture' && typeof document !== 'undefined') document.title = titleFor(needs); }, [bridge, needs]);
  // A daemon that went away may come back updated: whether it answers cards is learned again from its reply.
  useEffect(() => { if (!conn.connected) setOldDaemon(false); }, [conn.connected]);

  const waits = state ? waiting(state).length : 0;
  const said = connWords(conn, bridge?.kind === 'fixture');
  // What a page needs in order to ask (spec 120 §6): only a window whose key holds `request` asks; the rest copy commands.
  const asker: Asker = useMemo(() => ({
    can: !!bridge && bridge.kind === 'app' && canAsk(conn),
    send: (r) => (bridge ? bridge.request(r.what, r.arg) : Promise.reject(new Error('not connected to the daemon'))),
    states: requestStates(events),
    waits,
  }), [bridge, conn, events, waits]);
  const attachedDaemon = list?.daemons.find((d) => d.hash === list.current && d.state === 'running') ?? null;
  const live = state?.councils.filter((c) => !isDecided(c)).length ?? 0;
  const counts: Partial<Record<Screen, number>> = {
    work: waits || undefined,
    council: live || undefined,
    encyclopedia: state?.pending_proposals || undefined,
  };
  const openScreen = (key: Screen) => {
    setVisit((v) => v + 1);
    setAsk('');
    setCard(null);
    setDecision(null);
    setFetchCard(null);
    update({ screen: key });
  };
  const fold = (key: string) => update({ folded: { ...prefs.folded, [key]: !prefs.folded[key] } });
  const council = state && state.councils.length ? Math.min(councilPick ?? defaultCouncil(state), state.councils.length - 1) : 0;
  const clipped = (t: string) => (t.length > 64 ? t.slice(0, 63) + '…' : t);
  const sections: { key: string; title: string; rows: { label: string; note?: string; on?: boolean; pick?: () => void }[] }[] = [
    { key: 'councils', title: 'Councils', rows: (state?.councils ?? []).map((c, i) => ({ label: clipped(c.proposition), note: phaseNote(c), on: prefs.screen === 'council' && i === council, pick: () => { setCouncilPick(i); update({ screen: 'council' }); } })).reverse() },
  ].filter((s) => s.rows.length > 0);

  return (
    <div className="app">
      <header className="titlebar">
        <button type="button" className="icon-btn" aria-label="Show or hide the menu" aria-expanded={prefs.menu} onClick={() => update({ menu: !prefs.menu })}>
          <svg aria-hidden="true" width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M3 5h14M3 10h14M3 15h14" /></svg>
        </button>
        <span className="brand">
          <span className="mark" role="img" aria-label="Delphi">{MARK_ROLES.map((r) => <span key={r} style={{ background: fillOf(info, r, light) }} />)}</span>
          delphi
        </span>
        <span className="spacer" />
        {/* Spec 138a §2.4 item 3: cards waiting in every running workspace of the home; a workspace not summarized is `not checked`. */}
        {needsLine(needs) && <span className="needs" role="status">{needsLine(needs)}</span>}
        {/* Spec 120 §6 item 2: read-only or paired, and the grants held; a key that was not accepted says why. */}
        <span className="conn" role="status">{said.text}{said.why && <span className="conn-why">{said.why}</span>}</span>
        {/* Option B top-right workspace switcher + single live indicator (specs/151 §2.1, specs/136 §3.6). */}
        <span className="where">
          {info?.workspace && <span className="where-path">{tilde(info.workspace)}</span>}
          <button type="button" className="where-btn" aria-haspopup="dialog" aria-expanded={switcher} onClick={() => { setChooseError(''); setSwitcher((o) => !o); }}>
            <span className="where-name"><b>{info?.workspace_name || 'Workspaces'}</b></span>
            <span className="where-right"><span className={dotClass(conn)} aria-hidden="true" /><span aria-hidden="true">▾</span></span>
            <span className="sr-only"> list the workspaces</span>
          </button>
        </span>
      </header>
      {switcher && (
        <div className="switcher" role="dialog" aria-label="Workspaces" onKeyDown={(e) => { if (e.key === 'Escape') setSwitcher(false); }}>
          {wsList ? <Workspaces list={wsList} current={chosen.current ?? list?.current ?? null} conn={conn} onChoose={choose} bridge={bridge} /> : <div className="daemon-line" role="status">Reading the workspaces.</div>}
          {chooseError && <div className="empty" role="alert">{chooseError}</div>}
          <button type="button" className="btn small" onClick={() => setSwitcher(false)}>Close</button>
        </div>
      )}
      {/* Spec 138b K3: the one question before a link to a rejected host opens. */}
      <OpenAsk />
      {pairCodeOf(conn) && <PairCode code={pairCodeOf(conn) as string} />}
      {/* Spec 120 §13.2 item 12: the attached daemon's presence file says whether a newer release exists or a restart is due. */}
      {!startShown && attachedDaemon && <UpdateBanner d={attachedDaemon} attached={conn.connected} grants={conn.grants} paired={!!conn.paired} send={bridge?.kind === 'app' ? asker.send : undefined} events={events} />}
      <div className="body">
        {prefs.menu && (
          <nav className="menu" aria-label="Sections">
            <div className="menu-groups">
              {NAV_GROUPS.map((g) => (
                <div key={g.id} className="menu-group">
                  <div className="menu-group-label caps">{g.title}</div>
                  <div className="menu-items">
                    {g.items.map((it) => (
                      <button key={it.key} type="button" className="menu-item" aria-current={prefs.screen === it.key ? 'page' : undefined} onClick={() => openScreen(it.key)}>
                        <span>{it.label}</span>
                        {counts[it.key] !== undefined && <span className="menu-badge">{counts[it.key]}</span>}
                      </button>
                    ))}
                  </div>
                </div>
              ))}
            </div>
            {sections.map((s) => (
              <div key={s.key} className="menu-rows">
                <button type="button" className="menu-head caps" aria-expanded={!prefs.folded[s.key]} onClick={() => fold(s.key)}>
                  <span>{s.title}</span><span aria-hidden="true">{prefs.folded[s.key] ? '▸' : '▾'}</span>
                </button>
                {!prefs.folded[s.key] && s.rows.map((r) => (r.pick ? (
                  <button key={r.label} type="button" className={r.on ? 'menu-row on' : 'menu-row'} aria-current={r.on ? 'true' : undefined} onClick={r.pick}><span>{r.label}{r.note && <small>{r.note}</small>}</span></button>
                ) : (
                  <div key={r.label} className={r.on ? 'menu-row on' : 'menu-row'}><span>{r.label}{r.note && <small>{r.note}</small>}</span></div>
                )))}
              </div>
            ))}
            <div className="menu-footer">
              <button type="button" className="menu-item" aria-current={prefs.screen === FOOTER_ITEM.key ? 'page' : undefined} onClick={() => openScreen(FOOTER_ITEM.key)}>
                <span>{FOOTER_ITEM.label}</span>
              </button>
            </div>
          </nav>
        )}
        {startShown ? (
          <Start list={list} now={Date.now()} conn={conn} onChoose={choose} error={chooseError} />
        ) : !conn.connected && !state ? (
          <main className="main">
            <h1 className="title">No daemon to show</h1>
            <div className="empty">{conn.detail}. Start Delphi in a terminal with <span className="mono">delphi chat</span>, and this window attaches by itself. Without a key paired from a terminal it only reads.</div>
          </main>
        ) : decision ? (
          <DecisionCard key={`${decision}:${list?.current ?? ''}`} bridge={bridge} conn={conn} id={decision} mission={state?.mission_id ?? ''} onClose={() => setDecision(null)} />
        ) : fetchCard ? (
          <FetchRequestView key={`${fetchCard}:${list?.current ?? ''}`} bridge={bridge} conn={conn} id={fetchCard} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => { setFetchCard(null); refreshCards.current(); }} />
        ) : card?.startsWith('raised:') ? (
          <SourceCardView key={`${card}:${list?.current ?? ''}`} bridge={bridge} conn={conn} id={card} where={list?.current ?? ''} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => { setCard(null); refreshCards.current(); }} />
        ) : card ? (
          <CardView key={card} bridge={bridge} info={info} conn={conn} state={state} events={events} light={light} id={card} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => setCard(null)} />
        ) : prefs.screen === 'activity' ? (
          <Activity bridge={bridge} info={info} state={state} events={events} light={light} openCard={(id) => setCard(id)} />
        ) : prefs.screen === 'work' ? (
          <Work bridge={bridge} state={state} cards={cards} sources={sources} fetches={fetches} openFetch={(id) => setFetchCard(id)} conn={conn} now={readAt} send={bridge?.kind === 'app' ? asker.send : undefined} events={events} openCard={(id) => setCard(id)} openDecision={(id) => setDecision(id)} live={liveShown} onStopped={() => { void bridge?.state().then((s) => { setState(s); setReadAt(Date.now()); }).catch(() => {}); }} />
        ) : prefs.screen === 'council' ? (
          <Council key={`${council}:${list?.current ?? ''}`} info={info} state={state} events={events} light={light} pick={council} bridge={bridge} conn={conn} send={bridge?.kind === 'app' ? asker.send : undefined} fixture={bridge?.kind === 'fixture'} />
        ) : prefs.screen === 'knowledge' ? (
          <Knowledge key={visit} bridge={bridge} info={info} state={state} light={light} conn={conn} ask={ask} jobs={{ can: !!bridge && bridge.kind === 'app' && canRunJobs(conn), send: asker.send }} />
        ) : prefs.screen === 'encyclopedia' ? (
          <Asking.Provider value={asker}>
            <Encyclopedia key={visit} bridge={bridge} info={info} light={light} searchKb={(q) => { setAsk(q); setVisit((v) => v + 1); update({ screen: 'knowledge' }); }} />
          </Asking.Provider>
        ) : prefs.screen === 'memory' ? (
          <Memory key={visit} bridge={bridge} info={info} light={light} />
        ) : prefs.screen === 'output' ? (
          <Output key={visit} bridge={bridge} info={info} state={state} light={light} />
        ) : prefs.screen === 'agents' ? (
          <Team key={visit} bridge={bridge} info={info} light={light} />
        ) : prefs.screen === 'history' ? (
          <History key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''} />
        ) : prefs.screen === 'missions' ? (
          <Missions key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''} events={events} onOpened={() => { void bridge?.state().then((s) => { setState(s); setReadAt(Date.now()); }).catch(() => {}); }} />
        ) : prefs.screen === 'handoffs' ? (
          <Handoffs key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''} />
        ) : prefs.screen === 'org' ? (
          <Org key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} />
        ) : prefs.screen === 'notes' ? (
          <Notes key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''} mission={state?.mission_id ?? ''} />
        ) : (
          <Settings bridge={bridge} info={info} conn={conn} prefs={prefs} update={update} />
        )}
      </div>
    </div>
  );
}
