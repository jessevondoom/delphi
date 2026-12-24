import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Asking, type Asker } from './EncyParts.tsx';
import { PairCode, pairCodeOf } from './PairCode.tsx';
import { inMission, openBridge, type Bridge } from './bridge.ts';
import { heldEvents, missionGone, showsEvent } from './mission.ts';
import { forgetBlocked, isSourceEvent, readBlocked } from './blocked.ts';
import { OpenAsk } from './BlockedMark.tsx';
import { showStart, type DaemonList } from './daemons.ts';
import { load, save, type Prefs, type Screen } from './prefs.ts';
import { canAsk, refusalWords, requestStates } from './requests.ts';
import { firstDrawOf, fromCache } from './cached.ts';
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
import { Chevron, FOOTER_ITEM, Lockup, NAV_GROUPS, NavButton, PanelIcon, navKeyOf } from './components/Chrome.tsx';
import { ConnButton, ConnPopover, type Refreshing } from './components/Conn.tsx';
import { daemonLacks, sessionStill, stillMotion, watchMotion } from './card.ts';
import { Composer, Work } from './screens/Work.tsx';
import { useCites } from './cites.ts';
import { StillProvider } from './still.ts';
import { dropsOf, withDrop, type DropItem } from './drop.ts';
import { Decisions } from './screens/Decisions.tsx';
import { councilAt, inboxCount, inboxRows, noticesFor } from './decisions.ts';
import { owedRows, owedSnoozed, type OwedRow } from './owed.ts';
import { heldOf, heldWords, stagedOf, type HeldEntry, type StagedEntry } from './review.ts';
import { cardsOf, fetchRefsOf, needsLine, sourceRefsOf, titleFor, type CardRef, type FetchRef, type Needs, type SourceRef } from './work.ts';
import { Workspaces } from './screens/Workspaces.tsx';
import { anchorUnder, isMac, stopDoubleClick } from './titlebar.ts';
import { accepts, dotClass, shortcutNumber, shortcutTarget, type WorkspaceList } from './workspaces.ts';
import type { Conn, Envelope, Info, OState } from './types.ts';
import { defaultCouncil, isDecided, tilde, waiting } from './view.ts';
import type { ReactNode } from 'react';

const MAX_EVENTS = 4000;
/** The approvals of other missions kept for an open card. */
const MAX_CARD_EVENTS = 200;
const REFETCH_MS = 300;
/** macOS: the title bar leaves room for the traffic lights (spec 138a-A1 §12.2 item 5). */
const MAC = typeof navigator !== 'undefined' && isMac(navigator.userAgent ?? '');

/** Whether the window is light: the system's setting, unless Settings pinned one (`data-theme` on <html>). Exported for its test. */
export function useLight(theme: Prefs['theme']): boolean {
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
  const [raw, setBridge] = useState<Bridge | null>(null);
  const [info, setInfo] = useState<Info | null>(null);
  const [state, setState] = useState<OState | null>(null);
  // Spec 138a §14.2 item 4: the drawn state is the app cache's and no read of the daemon has replaced it yet ("Updating…").
  const [stale, setStale] = useState(false);
  const readLive = useRef(false);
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
  // What else waits on the operator (`app.owed_list`, spec 138b P1), for the Decisions list and its count (spec 151 §9.2 item 2): read
  // again whenever the cards are; `null` while it cannot be read, so the count says `?` rather than leave it out.
  const [owed, setOwed] = useState<OwedRow[] | null>(null);
  // The research held back and the changes staged for `/ratify` (138b §2.3 C3, §19.9 item 6): counted in the Decisions badge as they
  // are listed in its Ratify tab. Read only when the key may (`private`); otherwise not counted.
  const [ratifyWaiting, setRatifyWaiting] = useState<{ held: HeldEntry[]; staged: StagedEntry[] } | null>(null);
  // Spec 138b §19.5 (V2): how many items a snooze hides, the last item this window answered or snoozed (the inbox opens the next), and
  // the items already noticed (a Red item raises one notice per window, its kind and role only).
  const [snoozed, setSnoozed] = useState(0);
  const [done, setDone] = useState<{ id: string; mission?: string; words: string; n: number } | null>(null);
  const noticed = useRef<Set<string>>(new Set());
  // Councils opened from a Decisions row land on that Council's detail rather than the front page.
  const [councilView, setCouncilView] = useState<'front' | 'detail'>('front');
  // The Council a Decisions row opened (its task id), so `Open in Councils` opens that one, not the default (red-team P1 on #1126).
  const [councilOpened, setCouncilOpened] = useState<string | null>(null);
  // Spec 138b §19.6 item 2 (V3): Chat's "New Council" opens Councils with the start sheet showing.
  const [councilSheet, setCouncilSheet] = useState(false);
  // When the state was last read: the Work view's elapsed times count to it. Set by a read, never by a clock of its own.
  const [readAt, setReadAt] = useState(() => Date.now());
  // Counts the times a menu item was chosen: a screen showing a document goes back to its start when its item is chosen again.
  const [visit, setVisit] = useState(0);
  // A search the encyclopedia handed to the knowledge base (spec 117 §4 item 1): the words, until the screen is left.
  const [ask, setAsk] = useState('');
  // Spec 138b P4b: files dropped on the window (the bridge's tokens and names, never a path) and the pointers cited into the composer.
  const [drops, setDrops] = useState<DropItem[]>([]);
  const cite = useCites();
  // The daemons on this machine (spec 130): the start screen and the switcher are drawn from this list.
  const [list, setList] = useState<DaemonList | null>(null);
  const [switcher, setSwitcher] = useState(false);
  const whereRef = useRef<HTMLSpanElement>(null);
  // The connection's popover (spec 138b-A8 §19.3 item 2), opened by a click on the dot and its word, drawn outside the bar.
  const [connOpen, setConnOpen] = useState(false);
  const connRef = useRef<HTMLButtonElement>(null);
  // The popover's Refresh (spec 151 §15.1); a refresh of a workspace the window has since left says nothing here.
  const [refreshing, setRefreshing] = useState<Refreshing>('');
  // The workspaces of the home (spec 136 §3.4), read while the list under the title row is open.
  const [wsList, setWsList] = useState<WorkspaceList | null>(null);
  // Spec 138b §21.2 item 1: the mission the window shows, from its last live read of the state (`null`: none drawn yet), named in the
  // next read. `bridge` is the bridge in the mission on the screen, so a screen's reads and acts name what the operator saw.
  const drawn = useRef<string | null>(null);
  const bridge = useMemo(() => raw && inMission(raw, state?.mission_id ?? ''), [raw, state?.mission_id]);
  // The approvals of other missions, for the card that is open: cards are the workspace's, the mission's events are not.
  const [cardEvents, setCardEvents] = useState<Envelope[]>([]);
  const reread = useRef<() => Promise<boolean>>(() => Promise.resolve(false));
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
  // The mission of the raised card or decision that is open (spec 138b §21.2 item 5): its id is one of that mission's.
  const [openIn, setOpenIn] = useState<string | undefined>(undefined);
  const openCard = (id: string, mission?: string) => { setOpenIn(mission); setCard(id); };
  const openFetch = (id: string, mission?: string) => { setOpenIn(mission); setFetchCard(id); };
  const openDecision = (id: string, mission?: string) => { setOpenIn(mission); setDecision(id); };
  // Spec 138b §19.7 item 4 (V5): the handoff History opened the Handoffs view on, to be read there before it is resumed.
  const [handoffOpen, setHandoffOpen] = useState<string | null>(null);
  const [oldDaemon, setOldDaemon] = useState(false);
  const light = useLight(prefs.theme);
  // Spec 138b P7: each task's reply as it is written, kept from the daemon's `delta.frame`s (`live.ts`) and drawn at most once per
  // animation frame, or once every 100 ms under reduce motion (the bridge's word, the workspace's `/reduce-motion`, the system's
  // setting); what the Work view is given is a copy made at the draw.
  const liveText = useRef(new LiveText());
  const [liveShown, setLiveShown] = useState<ReadonlyMap<string, LiveEntry>>(() => new Map());
  const still = useRef(false);
  const [workspaceStill, setWorkspaceStill] = useState(false);
  // A change of the system's reduce-motion setting draws the window again, so the root's `still` class follows it.
  const [, setMotionTick] = useState(0);
  useEffect(() => watchMotion(typeof window !== 'undefined' && window.matchMedia ? (q) => window.matchMedia(q) : undefined, () => setMotionTick((n) => n + 1)), []);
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
      // It names the mission the window shows; a reply for a mission or a workspace the window has since left is dropped.
      const refetch = (): Promise<boolean> => {
        const [asked, at] = [drawn.current, chosen.current];
        return b.state(asked ?? undefined).then((s) => {
          if (gone || chosen.current !== at) return false;
          if (!fromCache(s) && s.mission_id) {
            if (drawn.current && drawn.current !== s.mission_id) return false;
            drawn.current = s.mission_id;
            setEvents((old) => heldEvents([], old, drawn.current));
          }
          const kept = fromCache(s); readLive.current ||= !kept; setStale(kept); setState(s); setReadAt(Date.now()); return !kept;
        }).catch((e: unknown): boolean | Promise<boolean> => {
          // The mission is gone from the daemon (another home, a folder removed): draw what the daemon has open instead.
          if (gone || !asked || drawn.current !== asked || chosen.current !== at || !missionGone(e)) return false;
          drawn.current = null;
          return refetch();
        });
      };
      // Spec 138a §14.2 item 4 (slice K2): each screen draws from the app cache at once, unless a read of the daemon came first.
      void b.cached?.().then((v) => {
        const d = firstDrawOf(v);
        if (gone || !d || readLive.current) return;
        setState(d.state); setStale(d.cached);
        setEvents((old) => (old.length ? old : d.events.slice(-MAX_EVENTS)));
        if (d.approvals) setCards((old) => (old.length ? old : cardsOf(d.approvals)));
      }).catch(() => {});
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
      // The workspace's `/reduce-motion` (a window started from the Dock never sees the shell's environment): read on each attach, on
      // focus and resync, and when the daemon says it changed (spec 138a AC-9). Only the newest read's reply counts.
      let motionRead = 0;
      const motionNow = () => { const n = ++motionRead; void b.session(drawn.current ?? undefined).then((s) => { if (!gone && n === motionRead) setWorkspaceStill(sessionStill(s)); }).catch(() => {}); };
      const needsNow = () => { void b.needs().then((n) => { if (!gone) setNeeds(n); }).catch(() => {}); };
      // A reconnect, a resync and focus rebuild the view from `observe.state` and `approval.list`, never from the old fold alone
      // (spec 138a §2.4 item 2).
      const all = () => {
        void b.info().then((i) => { if (!gone) setInfo(i); }).catch(() => {});
        // The state first: it says which mission the events are read for.
        const read = refetch().then((ok) => {
          const [asked, at] = [drawn.current, chosen.current];
          return b.snapshot(asked ?? undefined).then((ev) => { if (!gone && drawn.current === asked && chosen.current === at) setEvents((old) => heldEvents(old, ev, asked).slice(-MAX_EVENTS)); return ok; });
        }).catch(() => false);
        motionNow();
        cardsNow();
        // Spec 138b K3: the rejected hosts too, on an attach, a resync and focus (red-team read of #1073, P1).
        blockedRead();
        return read;
      };
      reread.current = all;
      // A card raised or answered reads `approval.list` again too, so a task is never left waiting on a card that is gone.
      let cardsToo = false;
      const soon = () => { if (!timer.current) timer.current = setTimeout(() => { timer.current = null; void refetch(); if (cardsToo) { cardsToo = false; cardsNow(); } }, REFETCH_MS); };
      off = b.subscribe({
        event: (e, from) => { if (!accepts(chosen.current, from)) return;
          // Cards, rejected hosts and settings are the workspace's, whatever mission's log they are in; everything else drawn is the shown mission's.
          const card = e.type.startsWith('approval.') || e.type.startsWith('decision.');
          if (card) cardsToo = true;
          if (isSourceEvent(e)) blockedRead();
          if (e.type === 'setting.changed' && e.payload?.key === 'reduce_motion') motionNow();
          if (!showsEvent(e, drawn.current)) { if (card) { setCardEvents((old) => [...old.slice(-MAX_CARD_EVENTS + 1), e]); soon(); } return; }
          if (liveText.current.event(e)) gate.current.request();
          setEvents((old) => (old.length >= MAX_EVENTS ? [...old.slice(-MAX_EVENTS + 1), e] : [...old, e]));
          soon();
        },
        conn: (c) => { setConn(c); if (c.connected) all(); else { setCards([]); setSources([]); setFetches([]); forgetBlocked(); } },
        resync: all,
        // Spec 138b P7: a frame of another workspace than the one chosen is dropped, as its events are.
        frame: (f, from) => { if (accepts(chosen.current, from) && liveText.current.frame(f)) gate.current.request(); },
        focus: () => { all(); needsNow(); },
        needs: (n) => { if (!gone) setNeeds(n); },
        approvals: (l) => { if (!gone) setCards(cardsOf(l)); },
        // A drop shows its files in Knowledge, where each is saved on the operator's click; nothing is saved by the drop itself.
        // The Knowledge view is opened if it is not open, never drawn again from scratch: rows already listed keep their places.
        drop: (p) => { if (gone) return; const got = dropsOf(p, Date.now()); if (got.length) { setDrops((old) => withDrop(old, got)); update({ screen: 'knowledge' }); } },
      });
      needsNow();
    });
    return () => { gone = true; off(); gate.current.stop(); if (timer.current) clearTimeout(timer.current); };
  }, []);

  // Spec 138b P4b: another workspace starts with no dropped file and no cite of the last one.
  useEffect(() => { setDrops([]); cite.uncite(null); }, [list?.current]); // eslint-disable-line react-hooks/exhaustive-deps
  // Spec 138b P7: a read of the state ends the live text of a task that ended (the finished reply replaces it) and clears it all when the
  // state names another mission. The app cache's first draw is not a read: its mission may not be the one the window will show (§22.1 item 1).
  useEffect(() => { if ((state?.mission_id || null) === drawn.current && liveText.current.sync(state)) gate.current.request(); }, [state]);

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
    const shown = drawn.current;
    chosen.current = hash;
    drawn.current = null;
    setChooseError(''); setRefreshing('');
    // A read queued for the last workspace does not run for the new one.
    if (timer.current) { clearTimeout(timer.current); timer.current = null; }
    setCard(null); setDecision(null); setFetchCard(null); setSources([]); setFetches([]); setOldDaemon(false);
    forgetBlocked();
    // Spec 138b P7: nothing of the last workspace's live text is kept or drawn again.
    liveText.current.clear(); gate.current.stop(); setLiveShown(new Map());
    setState(null); setEvents([]); setCardEvents([]); setInfo(null); setStale(false); readLive.current = false;
    bridge.attach(hash).then(
      () => { setSwitcher(false); setList((l) => (l ? { ...l, held: false, current: hash } : l)); },
      (e: unknown) => { chosen.current = kept.chosen; drawn.current = shown; setState(kept.state); setEvents(kept.events); setInfo(kept.info); setSources(kept.sources); setFetches(kept.fetches); setChooseError(refusalWords(e)); },
    );
  };

  // In a browser the page's own title carries the count the app puts in the window's title (§2.4 item 4): a number only.
  useEffect(() => { if (bridge?.kind === 'fixture' && typeof document !== 'undefined') document.title = titleFor(needs); }, [bridge, needs]);
  useEffect(() => {
    if (!bridge || !conn.connected || (bridge.kind === 'app' && !conn.paired)) { setOwed(null); setSnoozed(0); return; }
    let gone = false;
    bridge.owed().then((v) => { if (!gone) { setOwed(owedRows(v)); setSnoozed(owedSnoozed(v)); } }, () => { if (!gone) setOwed(null); });
    return () => { gone = true; };
  }, [bridge, conn.connected, conn.paired, cards, sources, done?.n]);
  const heldBlocked = heldWords(conn, bridge?.kind === 'fixture' ? 'fixture' : bridge?.kind === 'app' ? 'app' : null);
  useEffect(() => {
    if (!bridge || heldBlocked) { setRatifyWaiting(null); return; }
    let gone = false;
    bridge.workRead('held').then((v) => { if (!gone) setRatifyWaiting({ held: heldOf(v), staged: stagedOf(v) }); }, () => { if (!gone) setRatifyWaiting(null); });
    return () => { gone = true; };
    // Read again on the owed list's beat, as the Decisions screen does.
  }, [bridge, heldBlocked, owed]);
  // A card opened from Chat (its stream entry, or the Work view) is answered in the Decisions list.
  useEffect(() => { if ((card || fetchCard || decision) && prefs.screen !== 'work') update({ screen: 'work' }); }, [card, fetchCard, decision]);
  // A daemon that went away may come back updated: whether it answers cards is learned again from its reply.
  useEffect(() => { if (!conn.connected) setOldDaemon(false); }, [conn.connected]);

  // Spec 138b-A8 §19.3 item 2: ⌘1 to ⌘9 (Ctrl elsewhere) attach to the switcher's numbered workspaces. The list is read again at the
  // press (`shortcuts` numbers it in an order no summary changes), and a number that names no running workspace, or this one, does nothing.
  const chooseRef = useRef<(hash: string) => void>(() => {});
  chooseRef.current = choose;
  useEffect(() => {
    if (!bridge || typeof window === 'undefined') return;
    const on = (e: KeyboardEvent) => {
      const n = shortcutNumber(e, MAC);
      if (n === null) return;
      e.preventDefault();
      void bridge.workspaces(false).then((l) => {
        const hash = shortcutTarget(l, n);
        if (hash && hash !== (chosen.current ?? list?.current ?? null)) chooseRef.current(hash);
      }).catch(() => {});
    };
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  }, [bridge, list?.current]);

  const waits = state ? waiting(state).length : 0;
  const fixture = bridge?.kind === 'fixture';
  // What a page needs in order to ask (spec 120 §6): only a window whose key holds `request` asks; the rest copy commands.
  const asker: Asker = useMemo(() => ({
    can: !!bridge && bridge.kind === 'app' && canAsk(conn),
    send: (r) => (bridge ? bridge.request(r.what, r.arg) : Promise.reject(new Error('not connected to the daemon'))),
    states: requestStates(events),
    waits,
  }), [bridge, conn, events, waits]);
  const attachedDaemon = list?.daemons.find((d) => d.hash === list.current && d.state === 'running') ?? null;
  // Spec 151 §9.6 (OD-3): Councils shows a live dot while any is in round 1 or 2, never a count; Decisions is the only count badge.
  const live = state?.councils.filter((c) => !isDecided(c)).length ?? 0;
  const owedNote = bridge?.kind === 'app' && daemonLacks(conn, 'owed.list', 'read') ? 'This daemon must be updated to list what else waits on you: `delphi update`, then restart it.'
    : bridge?.kind === 'app' && !conn.paired ? 'Lessons and decisions owed are listed only to a paired window: `delphi app` in a terminal pairs it.' : '';
  const owedNow = owedNote ? null : owed;
  const inbox = inboxRows({ state, cards, sources, fetches, owed: owedNow, held: ratifyWaiting?.held, staged: ratifyWaiting?.staged });
  const decisionsCount = inboxCount(inbox, !state || owedNow === null);
  // Spec 138b §19.5 item 6: a Red card or an item the daemon marks raises one system notice, its kind and role only (the bridge writes
  // the words and asks for attention only while the window is out of sight).
  useEffect(() => {
    if (!bridge?.notify) return;
    for (const { key, notice } of noticesFor(inbox, noticed.current)) { noticed.current.add(key); void bridge.notify(notice); }
  });
  const counts: Partial<Record<Screen, number | string>> = { work: decisionsCount };
  const openScreen = (key: Screen) => {
    setVisit((v) => v + 1);
    setHandoffOpen(null);
    setAsk('');
    setCard(null);
    setDecision(null);
    setFetchCard(null);
    update({ screen: key });
  };
  const council = councilAt(state, councilOpened, state && state.councils.length ? Math.min(defaultCouncil(state), state.councils.length - 1) : 0);
  // The card views answer from inside the Decisions list (spec 151 §9.2 item 2): the same views, keyed as before, in its detail.
  const opened: ReactNode = decision ? (
    <DecisionCard key={`${openIn ?? ''}:${decision}:${list?.current ?? ''}`} bridge={bridge} conn={conn} id={decision} mission={openIn ?? state?.mission_id ?? ''} onClose={() => setDecision(null)}
      onDone={(id, words) => setDone((d) => ({ id, mission: openIn, words, n: (d?.n ?? 0) + 1 }))} />
  ) : fetchCard ? (
    <FetchRequestView key={`${openIn ?? ''}:${fetchCard}:${list?.current ?? ''}`} bridge={bridge} conn={conn} id={fetchCard} mission={openIn} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => { setFetchCard(null); refreshCards.current(); }} />
  ) : card?.startsWith('raised:') ? (
    <SourceCardView key={`${openIn ?? ''}:${card}:${list?.current ?? ''}`} bridge={bridge} conn={conn} id={card} mission={openIn} where={list?.current ?? ''} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => { setCard(null); refreshCards.current(); }} />
  ) : card ? (
    <CardView key={card} bridge={bridge} info={info} conn={conn} state={state} events={cardEvents.length ? [...events, ...cardEvents] : events} light={light} id={card} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => setCard(null)} />
  ) : null;
  const send = bridge?.kind === 'app' ? asker.send : undefined;
  const onStopped = () => { void bridge?.state().then((s) => { if (drawn.current && s.mission_id && s.mission_id !== drawn.current) return; setState(s); setReadAt(Date.now()); }).catch(() => {}); };
  // A mission was reopened here: the window shows it from now on, and reads everything of it again.
  const onOpened = (mission: string) => { drawn.current = mission; void reread.current(); };
  // The popover's Refresh: the reads of a reconnect, naming the mission on the screen. It asks for nothing else.
  const refresh = () => {
    const at = chosen.current;
    setRefreshing('reading');
    void reread.current().then((ok) => { if (chosen.current === at) setRefreshing(ok ? '' : 'failed'); });
  };

  return (
    // `still` on the root (every source `stillMotion` reads: the bridge's word, the workspace's `/reduce-motion`, the system's) stops
    // every transition and animation in the window; the media query alone would miss the first two. `StillProvider` hands the same value
    // to whatever keeps a clock of its own (the badges, a card's countdown, a diagram).
    <StillProvider value={still.current}>
    <div className={still.current ? 'app still' : 'app'}>
      {/* Option B 52px bar (specs/151 §2.1, prototype `.topbar`). On macOS it is the window's only bar (spec 138a-A1): the system's
          is hidden under it, the bar drags the window (its buttons still click) and leaves room on the left for the traffic lights.
          A double click does nothing (`stopDoubleClick`). Linux and Windows keep their system bar above it. */}
      <header className={MAC ? 'titlebar mac' : 'titlebar'} data-tauri-drag-region="deep" onMouseDown={stopDoubleClick} onMouseUp={stopDoubleClick}>
        <div className="titlebar-left">
          <button type="button" className="icon-btn" title="Toggle sidebar" aria-label="Show or hide the menu" aria-expanded={prefs.menu} onClick={() => update({ menu: !prefs.menu })}>
            <PanelIcon />
            {/* Spec 151 §9.2 item 2: while the sidebar is hidden the toggle carries the Decisions count, so a waiting card stays in sight. */}
            {!prefs.menu && decisionsCount !== undefined && <span className="menu-badge toggle-badge" aria-label={`${decisionsCount} waiting for you`}>{decisionsCount}</span>}
          </button>
          <span className="brand"><Lockup light={light} /></span>
        </div>
        <div className="titlebar-right">
          {/* The workspace switcher (spec 138b-A8 §19.3 item 2): as wide as the name, with the cross-workspace total on it. */}
          <span className="where" ref={whereRef}>
          <button type="button" className="where-btn" aria-haspopup="dialog" aria-expanded={switcher} title={info?.workspace ? tilde(info.workspace) : undefined} onClick={() => { setChooseError(''); setConnOpen(false); setSwitcher((o) => !o); }}>
            <span className={`live-${dotClass(conn)}`} aria-hidden="true" />
            <span className="where-name">{info?.workspace_name || 'Workspaces'}</span>
            <span className="where-right">
              {/* Spec 138a §2.4 item 3: cards waiting in every running workspace of the home; a workspace not summarized is `not checked`, never 0. */}
              {needsLine(needs) && (
                <span className="needs" role="status" aria-label={needsLine(needs)} title={needsLine(needs)}>
                  {needs && needs.cards > 0 && <span className="badge warn" aria-hidden="true">{needs.cards}</span>}
                  {needs && needs.not_checked > 0 && <span className="badge" aria-hidden="true">?</span>}
                </span>
              )}
              <Chevron />
            </span>
            <span className="sr-only"> list the workspaces</span>
          </button>
          </span>
          {/* A dot and "Connected"; the pairing id, the daemon's version and the workspace are one click away, in the popover. */}
          <ConnButton conn={conn} fixture={fixture} stale={stale || refreshing === 'reading'} open={connOpen} anchor={connRef} onToggle={() => { setSwitcher(false); setRefreshing((r) => (r === 'failed' ? '' : r)); setConnOpen((o) => !o); }} />
        </div>
      </header>
      {/* The switcher's menu is drawn outside the title bar (spec 138a-A1): inside it, a press on the menu's padding, scrollbar or
          text would drag the window. It stays anchored under the button (`anchorUnder`). */}
      {switcher && (
        <SwitcherPanel anchor={whereRef} list={wsList} current={chosen.current ?? list?.current ?? null} conn={conn} onChoose={choose} bridge={bridge} error={chooseError} onClose={() => setSwitcher(false)} />
      )}
      {connOpen && <ConnPopover anchor={connRef} conn={conn} info={info} fixture={fixture} stale={stale} refreshing={refreshing} onRefresh={refresh} onClose={() => setConnOpen(false)} />}
      {bridge?.kind === 'fixture' && <div className="fixture-banner" role="note">FIXTURE DATA · sample data in a browser, no daemon</div>}
      {/* Spec 138b K3: the one question before a link to a rejected host opens. */}
      <OpenAsk />
      {pairCodeOf(conn) && <PairCode code={pairCodeOf(conn) as string} />}
      {/* Spec 120 §13.2 item 12: the attached daemon's presence file says whether a newer release exists or a restart is due. */}
      {!startShown && attachedDaemon && <UpdateBanner d={attachedDaemon} attached={conn.connected} grants={conn.grants} paired={!!conn.paired} send={bridge?.kind === 'app' ? asker.send : undefined} events={events} />}
      <div className="body">
        {/* The sidebar stays drawn when hidden so its width can close to 0; it slides only when motion is allowed (the root's `still`). */}
        <nav className={prefs.menu ? 'menu' : 'menu collapsed'} aria-label="Sections" aria-hidden={prefs.menu ? undefined : true} inert={prefs.menu ? undefined : true}>
          <div className="menu-groups">
            {NAV_GROUPS.map((g) => (
              <div key={g.id} className="menu-group">
                <div className="menu-group-label">{g.title}</div>
                <div className="menu-items">
                  {g.items.map((it) => <NavButton key={it.key} item={it} current={navKeyOf(prefs.screen) === it.key} count={counts[it.key]} live={it.key === 'council' ? live : undefined} onOpen={() => { setCouncilView('front'); setCouncilOpened(null); openScreen(it.key); }} />)}
                </div>
              </div>
            ))}
          </div>
          <div className="menu-footer">
            <NavButton item={FOOTER_ITEM} current={prefs.screen === FOOTER_ITEM.key} onOpen={() => openScreen(FOOTER_ITEM.key)} />
          </div>
        </nav>
        {startShown ? (
          <Start list={list} now={Date.now()} conn={conn} onChoose={choose} error={chooseError} />
        ) : !conn.connected && !state ? (
          <main className="main">
            <h1 className="title">No daemon to show</h1>
            <div className="empty">{conn.detail}. Start Delphi in a terminal with <span className="mono">delphi chat</span>, and this window attaches by itself. Without a key paired from a terminal it only reads.</div>
          </main>
        ) : prefs.screen === 'activity' ? (
          <Activity bridge={bridge} info={info} state={state} events={events} light={light} still={still.current} openCard={openCard} conn={conn} cards={cards} now={readAt} send={send} onStopped={onStopped}
            work={<Work embedded bridge={bridge} state={state} cards={cards} sources={sources} fetches={fetches} openCard={openCard} openFetch={openFetch} openDecision={openDecision} conn={conn} now={readAt} send={send} events={events} live={liveShown} onStopped={onStopped} />}
            composer={<Composer bridge={bridge} conn={conn} send={send} onSent={onStopped} info={info} cites={cite.cites} uncite={cite.uncite} onCouncil={() => { setCouncilSheet(true); setCouncilView('front'); setCouncilOpened(null); update({ screen: 'council' }); }} />} />
        ) : prefs.screen === 'work' ? (
          <Decisions state={state} info={info} light={light} cards={cards} sources={sources} fetches={fetches} owed={owedNow} owedNote={owedNote} opened={{ card, fetchCard, decision, mission: openIn }} detail={opened}
            openCard={openCard} openFetch={openFetch} openDecision={openDecision}
            onClear={() => { setCard(null); setFetchCard(null); setDecision(null); }} onOpenCouncil={(id) => { setCouncilOpened(id); setCouncilView('detail'); update({ screen: 'council' }); }}
            bridge={bridge} conn={conn} send={send} fixture={bridge?.kind === 'fixture'} snoozed={snoozed} done={done} />
        ) : prefs.screen === 'council' ? (
          <Council key={`${council}:${list?.current ?? ''}:${councilView}`} info={info} state={state} events={events} light={light} pick={council} view={councilView} bridge={bridge} conn={conn} send={send} fixture={bridge?.kind === 'fixture'} sheet={councilSheet} onSheetShown={() => setCouncilSheet(false)} still={still.current} />
        ) : prefs.screen === 'knowledge' ? (
          <Knowledge key={visit} bridge={bridge} info={info} state={state} light={light} conn={conn} ask={ask} jobs={{ can: !!bridge && bridge.kind === 'app' && canRunJobs(conn), send: asker.send }}
            drops={drops} clearDrops={() => setDrops([])} onCite={cite.onCite} />
        ) : prefs.screen === 'encyclopedia' ? (
          <Asking.Provider value={asker}>
            <Encyclopedia key={visit} bridge={bridge} info={info} light={light} conn={conn} send={send} searchKb={(q) => { setAsk(q); setVisit((v) => v + 1); update({ screen: 'knowledge' }); }} />
          </Asking.Provider>
        ) : prefs.screen === 'memory' ? (
          <Memory key={visit} bridge={bridge} info={info} light={light} />
        ) : prefs.screen === 'output' ? (
          <Output key={visit} bridge={bridge} info={info} state={state} light={light} />
        ) : prefs.screen === 'agents' ? (
          <Team key={visit} bridge={bridge} info={info} state={state} light={light} connected={conn.connected} at={readAt} conn={conn} send={send} onChat={() => openScreen('activity')} />
        ) : navKeyOf(prefs.screen) === 'history' ? (
          // Spec 138b §19.7 (V5): History is the timeline. Missions are its chapters and handoffs its moments; a chapter's "Mission details"
          // and a handoff's "Open to resume" open the Missions and Handoffs views here, under History, with a way back to the timeline.
          prefs.screen === 'history' ? (
            <History key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''}
              onMission={() => openScreen('missions')} onHandoff={(id) => { openScreen('handoffs'); setHandoffOpen(id); }} />
          ) : (
            <div className="history-area">
              <div className="history-tabs">
                <button type="button" className="crumb-btn" onClick={() => openScreen('history')}>‹ History</button>
              </div>
              {prefs.screen === 'missions' ? (
                <Missions key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} state={state} where={list?.current ?? ''} events={events} onOpened={onOpened} onChat={() => openScreen('activity')} />
              ) : (
                <Handoffs key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''} initial={handoffOpen} />
              )}
            </div>
          )
        ) : prefs.screen === 'org' ? (
          <Org key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} />
        ) : prefs.screen === 'notes' ? (
          <Notes key={`${visit}:${list?.current ?? ''}`} bridge={bridge} conn={conn} where={list?.current ?? ''} mission={state?.mission_id ?? ''} />
        ) : (
          <Settings bridge={bridge} info={info} conn={conn} prefs={prefs} update={update} still={still.current} />
        )}
      </div>
    </div>
    </StillProvider>
  );
}

/**
 * The workspace switcher's menu (specs/151 §2.1, specs/136 §3.6), drawn as a sibling of the title bar, never inside it: the bar is the
 * window's drag region (spec 138a-A1), so a press anywhere in a menu inside it (its padding, its scrollbar, a row's text) would move
 * the window. Fixed under the switcher's button, at the button's right edge, and placed again when the window resizes.
 */
export function SwitcherPanel({ anchor, list, current, conn, onChoose, bridge, error, onClose }: {
  anchor: { current: Element | null }; list: WorkspaceList | null; current: string | null; conn: Conn | null; onChoose: (hash: string) => void;
  bridge: Bridge | null; error: string; onClose: () => void;
}) {
  const [at, setAt] = useState(() => anchorUnder(anchor.current, typeof window === 'undefined' ? 0 : window.innerWidth));
  useEffect(() => {
    const place = () => setAt(anchorUnder(anchor.current, window.innerWidth));
    place();
    window.addEventListener('resize', place);
    return () => window.removeEventListener('resize', place);
  }, []);
  return (
    <div className="switcher" role="dialog" aria-label="Workspaces" style={at} onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
      {list ? <Workspaces list={list} current={current} conn={conn} onChoose={onChoose} bridge={bridge} mac={MAC} /> : <div className="daemon-line" role="status">Reading the workspaces.</div>}
      {error && <div className="empty" role="alert">{error}</div>}
      <button type="button" className="btn small" onClick={onClose}>Close</button>
    </div>
  );
}
