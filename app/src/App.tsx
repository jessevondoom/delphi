import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Asking, type Asker } from './EncyParts.tsx';
import { PairCode, pairCodeOf } from './PairCode.tsx';
import { inMission, openBridge, type Bridge } from './bridge.ts';
import { heldEvents, missionGone, showsEvent } from './mission.ts';
import { forgetBlocked, isSourceEvent, readBlocked } from './blocked.ts';
import { OpenAsk } from './BlockedMark.tsx';
import type { DaemonList } from './daemons.ts';
import { guarded, heldTo } from './guard.ts';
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
import { CopyButton, Start } from './screens/Start.tsx';
import { RanSays } from './screens/Connect.tsx';
import { watchedRuns, type Ended } from './ended.ts';
import { UpdateBanner } from './UpdateBanner.tsx';
import { Notices, noticesOf, ReadOnlyNote } from './components/ReadOnly.tsx';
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
import { Composer, Work, type Draft } from './screens/Work.tsx';
import { useCites } from './cites.ts';
import { StillProvider } from './still.ts';
import { dropsOf, withDrop, type DropItem } from './drop.ts';
import { Decisions } from './screens/Decisions.tsx';
import { councilAt, inboxCount, inboxRows, noticesFor } from './decisions.ts';
import { owedRows, owedSnoozed, type OwedRow } from './owed.ts';
import { heldOf, heldWords, stagedOf, type HeldEntry, type StagedEntry } from './review.ts';
import { cardsOf, fetchRefsOf, needsLine, sourceRefsOf, titleFor, type CardRef, type FetchRef, type Needs, type SourceRef } from './work.ts';
import { SwitcherPanel } from './screens/Projects.tsx';
import { OpenStrip, stripText, type Strip } from './components/OpenStrip.tsx';
import { isMac, stopDoubleClick } from './titlebar.ts';
import { accepts, dotClass, inPlace, isRefused, landing, lineName, namedCards, NO_PROJECT_WORDS, PROJECT_REASONS, readOnlyOf, refusedWords, shortcutNumber, shortcutTarget, shownName, type Opened, type ProjectList, type Refused } from './projects.ts';
import type { Conn, Envelope, Info, OState } from './types.ts';
import { defaultCouncil, isDecided, waiting } from './view.ts';
import type { ReactNode } from 'react';

const MAX_EVENTS = 4000;
/** The approvals of other missions kept for an open card. */
const MAX_CARD_EVENTS = 200;
const REFETCH_MS = 300;
/** macOS: the title bar leaves room for the traffic lights (spec 138a-A1 §12.2 item 5). */
const MAC = typeof navigator !== 'undefined' && isMac(navigator.userAgent ?? '');

/** The project the window shows (spec 151 §14.6): what was picked, and what `openProject` said of it. `pick`: the window's number for it. */
type Open = { key: string; name: string; pick: number; hash: string; project: string | null; mission: string | null; cardsOnly: boolean; unpaired: boolean;
  /** This app's own name there, when it may only read the project: no conversation of it is open (spec 138b §21.2 item 2). */ noControl: string | null };
/** Whether no conversation is drawn, so there is no state of one to read. */
const bare = (o: Open): boolean => o.cardsOnly || o.noControl !== null;
const NOT_CONNECTED: Conn = { connected: false, detail: 'Looking for Delphi' };
/** What Decisions draws where only the approvals of no project are open: no mission's state, since the daemon's belongs to a project. */
const NO_STATE = { mission_id: '', tasks: {}, agents: {}, nodes: {}, approvals: {}, councils: [], changes: [], lines: [] } as unknown as OState;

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
  const [conn, setConn] = useState<Conn>(NOT_CONNECTED);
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
  // The daemons on this machine (spec 130): what the update banner is made of. Nobody picks one.
  const [list, setList] = useState<DaemonList | null>(null);
  // The projects (spec 151 §14.6), the one that is open, the pick that is opening, and the last one that could not be. Each pick has a number
  // that only grows: whatever comes back for an earlier one changes nothing.
  const [projects, setProjects] = useState<ProjectList | null>(null);
  const projectsNow = useRef<ProjectList | null>(null);
  // The list as it is drawn. While it is showing, a later read moves none of its lines under the pointer, the keys or the number a person is
  // about to press (`inPlace`): on the start screen while the pointer or the keys are on it, in the menu from its first read until it closes.
  const drawnList = useRef<ProjectList | null>(null);
  const lineHeld = useRef(false);
  const menuRead = useRef<'' | 'opened' | 'read'>('');
  const [open, setOpenState] = useState<Open | null>(null);
  const openNow = useRef<Open | null>(null);
  const setOpen = (o: Open | null) => { openNow.current = o; setOpenState(o); };
  const [opening, setOpeningState] = useState<{ key: string; name: string } | null>(null);
  const openingNow = useRef(false);
  const setOpening = (o: { key: string; name: string } | null) => { openingNow.current = !!o; setOpeningState(o); };
  const [failed, setFailed] = useState<{ key: string; name: string; why: Refused; n: number; also?: string } | null>(null);
  // The connect runs that ended after their project was left: their cards went with it (spec 151 §17.2 item 6).
  const [ended, setEnded] = useState<Ended[]>([]);
  const [land, setLand] = useState<{ focus?: string; say?: string }>({});
  const picks = useRef(0);
  // The shortcuts pressed and not opened yet, in the order they were pressed: each waits for a read of the list, and for the newer ones
  // (`key`: the line it names, `null` when it names none). A pick a person makes drops them; one the window makes itself does not.
  const presses = useRef<{ key?: string | null }[]>([]);
  // What was typed in each project and not sent: in this window's memory only, and gone when it closes.
  const drafts = useRef(new Map<string, string>());
  // The box that is drawn for a project, told of a turn that comes back refused.
  const boxes = useRef(new Map<string, (text: string, why: string) => void>());
  // Grows whenever the window shows another project, or none: a read begun before is of the one left behind, and is dropped.
  const shown = useRef(0);
  // Whether the open project may be read and worked in: not before its Delphi said it is open, nor after a lost connection until it says so again.
  const ready = useRef(false);
  // The project was just shown and nothing of it was read yet (`waiting`: the bridge has not said that it shows it).
  const fresh = useRef<'' | 'waiting' | 'shown'>('');
  const connNow = useRef<Conn>(NOT_CONNECTED);
  const acts = useRef<{ pick(key: string, start: boolean, by?: 'boot' | 'paired'): Promise<void>; opened(mission: string): void }>({ pick: () => Promise.resolve(), opened: () => {} });
  const [switcher, setSwitcher] = useState(false);
  const whereRef = useRef<HTMLButtonElement>(null);
  // The connection's popover (spec 138b-A8 §19.3 item 2), opened by a click on the dot and its word, drawn outside the bar.
  const [connOpen, setConnOpen] = useState(false);
  const connRef = useRef<HTMLButtonElement>(null);
  // The popover's Refresh (spec 151 §15.1); a refresh of a workspace the window has since left says nothing here.
  const [refreshing, setRefreshing] = useState<Refreshing>('');
  // Spec 138b §21.2 item 1: the mission the window shows, from its last live read of the state (`null`: none drawn yet), named in the
  // next read. `bridge` is the bridge in the mission on the screen, so a screen's reads and acts name what the operator saw.
  const drawn = useRef<string | null>(null);
  // The last mission that was really drawn: where the window stays when one it was asked to show belongs to another project.
  const before = useRef<string | null>(null);
  const readOnly = !open ? null : open.noControl !== null ? 'no_control' : open.cardsOnly ? 'no_project' : readOnlyOf(state, open.project);
  // A conversation that is only read: picking the project that is open leaves it for the project's own.
  const reading = useRef(false);
  reading.current = !!readOnly && !open?.cardsOnly;
  const bridge = useMemo(() => raw && inMission(heldTo(raw, () => openNow.current?.pick === open?.pick), state?.mission_id ?? '', { project: open?.project, readOnly, key: open?.noControl }), [raw, state?.mission_id, open?.pick, readOnly]); // eslint-disable-line react-hooks/exhaustive-deps
  // The approvals of other missions, for the card that is open: cards are the workspace's, the mission's events are not.
  const [cardEvents, setCardEvents] = useState<Envelope[]>([]);
  const reread = useRef<() => Promise<boolean>>(() => Promise.resolve(false));
  // The daemon the window chose: a batch of events tagged with any other is dropped (spec 136 §3.4 item 7).
  const chosen = useRef<string | null>(null);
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
  // The daemon's notices, and that a newer conversation of the project could not be opened (spec 138b §23): of the Delphi and the pick shown.
  const [notices, setNotices] = useState<string[]>([]);
  const [passedOver, setPassedOver] = useState(false);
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
  const takeList = (l: ProjectList) => {
    projectsNow.current = l;
    const d = drawnList.current;
    // The menu's first read is drawn as it is, also under the pointer.
    drawnList.current = d && (menuRead.current ? menuRead.current === 'read' : lineHeld.current) ? inPlace(d, l) : l;
    setProjects(drawnList.current);
  };
  const holdLines = (busy: boolean) => { lineHeld.current = busy; };
  const draftOf = (key: string): Draft => ({ read: () => drafts.current.get(key) ?? '', keep: (text) => { if (text) drafts.current.set(key, text); else drafts.current.delete(key); },
    back: (text, why) => { if (drafts.current.get(key)) return; drafts.current.set(key, text); boxes.current.get(key)?.(text, why); },
    box: (put) => { boxes.current.set(key, put); return () => { if (boxes.current.get(key) === put) boxes.current.delete(key); }; } });

  const update = useCallback((patch: Partial<Prefs>) => setPrefs((p) => { const n = { ...p, ...patch }; save(n); return n; }), []);

  useEffect(() => {
    let off = () => {};
    let gone = false;
    void openBridge().then((inner) => {
      if (gone) return;
      const inFlight = new Set<Promise<unknown>>();
      /** The name a sentence gives a project: the list's, or what it was called. */
      const nameOf = (key: string): string => { const l = projectsNow.current; const line = l?.lines.find((x) => x.key === key) ?? drawnList.current?.lines.find((x) => x.key === key); return line ? lineName(line) : openNow.current?.key === key ? openNow.current.name : l?.last?.key === key && l.last.name ? l.last.name : 'The project'; };
      const fail = (key: string, name: string, why: Refused) => setFailed({ key, name, why, n: Date.now() });
      // An act that starts work and was refused: when the project itself is why, it says so in the same words as a pick, and the list is
      // offered (§14.6 item 7). The daemon is asked again rather than its sentence read.
      const why = async (e: unknown): Promise<never> => {
        const [o, at] = [openNow.current, shown.current];
        if (o?.project && ready.current) {
          const r = await inner.openProject(o.key, false).catch(() => null);
          if (r && isRefused(r) && PROJECT_REASONS.includes(r.refused) && shown.current === at) { fail(o.key, o.name, r); throw new Error(`${o.name}: ${refusedWords(r)} Nothing was started.`); }
        }
        throw e;
      };
      const b = guarded(inner, { ready: () => ready.current, inFlight, why, named: (l) => namedCards(l, projectsNow.current?.lines ?? [], chosen.current) });
      setBridge(watchedRuns(b, () => { const at = openNow.current?.pick; return () => openNow.current?.pick !== at || openingNow.current; }, (e) => { if (!gone) setEnded((old) => [...old, e]); }));
      /** Everything the window holds of the project it shows is dropped, and whatever is still being read of it is not taken. */
      const leave = () => {
        shown.current += 1;
        ready.current = false;
        fresh.current = '';
        drawn.current = null;
        setRefreshing('');
        // A read queued for the last project does not run for the new one.
        if (timer.current) { clearTimeout(timer.current); timer.current = null; }
        setCard(null); setDecision(null); setFetchCard(null); setSources([]); setFetches([]); setCards([]); setOldDaemon(false); setDone(null); setSnoozed(0); setOwed(null); setRatifyWaiting(null);
        setHandoffOpen(null); setCouncilOpened(null); setCouncilView('front'); setCouncilSheet(false);
        forgetBlocked();
        // Spec 138b P7: nothing of the last project's live text is kept or drawn again.
        liveText.current.clear(); gate.current.stop(); setLiveShown(new Map());
        setNotices([]); setPassedOver(false);
        setState(null); setEvents([]); setCardEvents([]); setInfo(null); setStale(false); readLive.current = false;
      };
      // The daemon folds the state; the window asks for it again, at most every 300 ms, when something happened (spec 111 §3.3).
      // It names the mission the window shows; a reply for a mission or a project the window has since left is dropped.
      const refetch = (): Promise<boolean> => {
        const [asked, at, o] = [drawn.current, shown.current, openNow.current];
        if (!ready.current || !o || bare(o)) return Promise.resolve(false);
        return b.state(asked ?? undefined).then((s) => {
          if (gone || shown.current !== at || drawn.current !== asked) return false;
          if (!fromCache(s) && s.mission_id) {
            if (asked && asked !== s.mission_id) return false;
            // A conversation of another project is not drawn under this one's name.
            const of = s.stop_all?.project_id;
            if (o.project && of && of !== o.project) {
              drawn.current = before.current;
              fail(o.key, o.name, { refused: 'other_project', detail: '' });
              return false;
            }
            drawn.current = before.current = s.mission_id;
            setEvents((old) => heldEvents([], old, drawn.current));
          }
          const kept = fromCache(s); readLive.current ||= !kept; setStale(kept); setState(s); setReadAt(Date.now()); return !kept;
        }).catch((e: unknown): boolean | Promise<boolean> => {
          // The mission is gone from the daemon (a folder removed): the project is opened again, which names its mission; in a workspace with
          // no project, draw what the daemon has open instead.
          if (gone || !asked || drawn.current !== asked || shown.current !== at || !missionGone(e)) return false;
          if (o.project) return reopen(true);
          drawn.current = null;
          return refetch();
        });
      };
      const cardsNow = () => {
        if (!ready.current) return;
        // A reply read for a project the window has since left is dropped (red-team read of #1076, P2).
        const at = shown.current;
        const mine = () => !gone && shown.current === at;
        void b.approvals().then((l) => { if (mine()) setCards(cardsOf(l)); }).catch(() => {});
        void b.sourceCards?.().then((r) => { if (mine()) { setSources(sourceRefsOf(r)); setFetches(fetchRefsOf(r)); } }).catch(() => { if (mine()) { setSources([]); setFetches([]); } });
      };
      refreshCards.current = cardsNow;
      // Spec 138b K3: the hosts the operator rejected, read once per attach and again on a source event; a failed read marks nothing
      // and is said in the views' footers (`blocked.ts`).
      const blockedRead = () => { void readBlocked(b.sourcesBlocked ? () => b.sourcesBlocked!() : undefined); };
      // The workspace's `/reduce-motion` (a window started from the Dock never sees the shell's environment): read on each attach, on
      // focus and resync, and when the daemon says it changed (spec 138a AC-9). Only the newest read's reply counts.
      let motionRead = 0;
      const motionNow = () => { const [n, at] = [++motionRead, shown.current]; void b.session(drawn.current ?? undefined).then((s) => { if (!gone && n === motionRead && shown.current === at) { setWorkspaceStill(sessionStill(s)); setNotices(noticesOf(s)); } }).catch(() => {}); };
      const needsNow = () => { void b.needs().then((n) => { if (!gone) setNeeds(n); }).catch(() => {}); };
      // A reconnect, a resync and focus rebuild the view from `observe.state` and `approval.list`, never from the old fold alone
      // (spec 138a §2.4 item 2).
      const all = (): Promise<boolean> => {
        if (!ready.current) return Promise.resolve(false);
        const now = shown.current;
        void b.info().then((i) => { if (!gone && shown.current === now) setInfo(i); }).catch(() => {});
        // The state first: it says which mission the events are read for.
        const read = refetch().then((ok) => {
          const [asked, at] = [drawn.current, shown.current];
          if (!ready.current || at !== now || !openNow.current || bare(openNow.current)) return false;
          return b.snapshot(asked ?? undefined).then((ev) => { if (!gone && drawn.current === asked && shown.current === at) setEvents((old) => heldEvents(old, ev, asked).slice(-MAX_EVENTS)); return ok; });
        }).catch(() => false);
        if (!openNow.current?.cardsOnly) motionNow();
        cardsNow();
        // Spec 138b K3: the rejected hosts too, on an attach, a resync and focus (red-team read of #1073, P1).
        blockedRead();
        return read;
      };
      reread.current = all;
      const readList = async (summaries: boolean): Promise<ProjectList> => { const l = await b.projects(summaries, openNow.current?.key); if (!gone) takeList(l); return l; };
      /** The open project is shown no more, and the start screen is, with the focus on `at` when the list has it. */
      const toStart = (focus?: string) => { leave(); chosen.current = null; setOpen(null); setLand({ focus }); };
      // After a lost connection the project is opened again before anything of it is drawn or sent (spec 138b §21.2 item 2), and then the
      // mission that was on the screen is read. It starts nothing. `forget`: that mission is gone, so the project's own is drawn.
      let again = 0;
      // The open project was refused when it was opened again, while another was opening: said if that one fails too.
      let pickFails = 0;
      let unsaid: { at: number; o: Open; r: Refused } | null = null;
      // The open project whose permission changed meanwhile: it is opened again if that one fails.
      let regranted: Open | null = null;
      /** The open project could not be opened again. `beside`: a pick failed meanwhile, and keeps its own words and Try again. */
      const lost = (o: Open, r: Refused, beside: boolean) => {
        if (r.refused !== 'not_running' && r.refused !== 'unreachable') toStart(o.key);
        setFailed((f) => (!beside || !f ? { key: o.key, name: o.name, why: r, n: Date.now() }
          : f.key === o.key ? f : { ...f, why: { ...f.why, detail: [f.why.detail, r.detail].filter(Boolean).join('\n') }, also: `${shownName(o.name)} couldn't be opened again. ${refusedWords(r)}` }));
      };
      let lastGone: string | null = null;
      const reopen = async (forget = false): Promise<boolean> => {
        const o = openNow.current;
        if (!o) return false;
        // Once for each mission: one that is named again and is still not there is not asked for for ever.
        if (forget && lastGone === drawn.current) return false;
        if (forget) lastGone = drawn.current;
        ready.current = false;
        unsaid = null;
        regranted = null;
        const [at, n, failedThen] = [shown.current, ++again, pickFails];
        const r: Opened | Refused = await b.openProject(o.key, false).catch((e: unknown) => ({ refused: 'refused', detail: refusalWords(e) }));
        if (gone || shown.current !== at || again !== n || !connNow.current.connected) return false;
        if (isRefused(r)) {
          if (openingNow.current) unsaid = { at, o, r }; else lost(o, r, pickFails !== failedThen);
          return false;
        }
        if (r.cards_only && !o.cardsOnly) {
          // The workspace had no project and has some now (§14.6 item 7).
          toStart();
          setLand(await readList(false).then((l) => ({ focus: landing({ ...l, last: { key: o.key, name: o.name } }).focus })).catch(() => ({})));
          return false;
        }
        // The permission was given or taken away meanwhile: the project is opened as one that may be worked in, or only read.
        // While another is opening that one goes first, and this is done if it fails.
        if ((r.no_control ?? null) !== o.noControl) { if (openingNow.current) regranted = o; else void pick(o.key, false, 'paired'); return false; }
        if (r.passed_over) setPassedOver(true);
        if (forget || !drawn.current) drawn.current = before.current = r.mission;
        ready.current = true;
        return all();
      };
      // A project shown without a key is opened again when the connection has one: once for each connection, since an open that still says
      // it has none would ask for ever.
      let pairedAt: number | null = null;
      const whenPaired = (o: Open) => { const [c, e] = [connNow.current, connNow.current.epoch ?? 0]; if (c.paired && pairedAt !== e && !openingNow.current) { pairedAt = e; void pick(o.key, false, 'paired'); } };
      /** The project is shown and its Delphi answers: read it for the first time. */
      const begin = () => {
        const o = openNow.current;
        fresh.current = '';
        if (!o) return;
        if (o.unpaired) { whenPaired(o); return; }
        ready.current = true;
        if (bare(o)) { setState(NO_STATE); update({ screen: o.cardsOnly ? 'work' : 'history' }); }
        void all();
      };
      const pick = async (key: string, start: boolean, by?: 'boot' | 'paired'): Promise<void> => {
        const n = picks.current = Math.max(picks.current + 1, Date.now());
        const mine = () => !gone && picks.current === n;
        const name = nameOf(key);
        setSwitcher(false); setConnOpen(false);
        // Opening the project again now that the app is paired takes away no word about another one.
        setFailed((f) => (by === 'paired' && f && f.key !== key ? f : null));
        // The one that is open: a pick that was opening another is dropped, and nothing else changes.
        if (openNow.current?.key === key && ready.current && !reading.current) { setOpening(null); return; }
        setOpening({ key, name });
        const r: Opened | Refused = await b.openProject(key, start).catch((e: unknown) => ({ refused: 'refused', detail: refusalWords(e) }));
        if (!mine()) return;
        if (isRefused(r)) {
          setOpening(null);
          // The app opened, and the last project's Delphi has stopped meanwhile: the start screen, with the focus on its line.
          if (by === 'boot' && r.refused === 'not_running') setLand({ focus: key }); else fail(key, name, r);
          pickFails += 1;
          const [o, u, held] = [openNow.current, unsaid, regranted];
          unsaid = regranted = null;
          if (u && u.at === shown.current) lost(u.o, u.r, true);
          // The app was paired while this one was opening: the project the window stays on is opened with the key now.
          else if (o?.unpaired && fresh.current === '') whenPaired(o);
          else if (o && o === held) void pick(o.key, false, 'paired');
          return;
        }
        // An act sent just before this pick reaches the Delphi it was drawn for before the bridge leaves it.
        if (openNow.current && openNow.current.hash !== r.hash) { await Promise.allSettled([...inFlight]); if (!mine()) return; }
        leave();
        const at = shown.current;
        chosen.current = r.hash;
        drawn.current = before.current = r.mission;
        fresh.current = 'waiting';
        lastGone = null;
        setOpen({ key, name, pick: n, hash: r.hash, project: r.project, mission: r.mission, cardsOnly: r.cards_only, unpaired: r.unpaired, noControl: r.no_control ?? null });
        setPassedOver(!!r.passed_over);
        setLand({});
        let refused = '';
        const ok = await b.showProject(key, name, n).catch((e: unknown) => { refused = refusalWords(e); return false; });
        if (mine()) setOpening(null);
        if (gone || shown.current !== at) return;
        if (!ok) { toStart(key); if (mine()) fail(key, name, { refused: /^[a-z_]+$/.test(refused) ? refused : 'refused', detail: refused }); return; }
        fresh.current = 'shown';
        // Spec 138a §14.2 item 4 (slice K2): each screen draws from the app cache at once, unless a read of the daemon came first. Only a view
        // of the mission that was opened.
        if (!r.cards_only && !r.unpaired && !r.no_control) {
          void b.cached?.(r.mission ?? undefined).then((v) => {
            const d = firstDrawOf(v);
            if (gone || !d || readLive.current || shown.current !== at || (r.mission && d.state.mission_id !== r.mission)) return;
            setState(d.state); setStale(d.cached);
            // The cache keeps one log for a workspace, of whichever conversation was read last.
            setEvents((old) => (old.length ? old : heldEvents([], d.events, d.state.mission_id || null).slice(-MAX_EVENTS)));
            if (d.approvals) setCards((old) => (old.length ? old : cardsOf(namedCards(d.approvals, projectsNow.current?.lines ?? [], chosen.current))));
          }).catch(() => {});
        }
        if (connNow.current.connected) begin();
      };
      acts.current = {
        pick,
        // A mission was reopened here: the window shows it from now on, and reads everything of it again.
        opened: (mission) => { drawn.current = mission; void all(); },
      };
      // A card raised or answered reads `approval.list` again too, so a task is never left waiting on a card that is gone.
      let cardsToo = false;
      const soon = () => { if (!timer.current) timer.current = setTimeout(() => { timer.current = null; void refetch(); if (cardsToo) { cardsToo = false; cardsNow(); } }, REFETCH_MS); };
      off = b.subscribe({
        event: (e, from) => { if (!openNow.current || !accepts(chosen.current, from)) return;
          // Cards, rejected hosts and settings are the workspace's, whatever mission's log they are in; everything else drawn is the shown mission's.
          const card = e.type.startsWith('approval.') || e.type.startsWith('decision.');
          if (card) cardsToo = true;
          if (isSourceEvent(e)) blockedRead();
          // A notice, or a timer that ended its wait: what the daemon says now is read with the settings (spec 138b §23.1 item 3).
          if ((e.type === 'setting.changed' && e.payload?.key === 'reduce_motion') || e.type === 'daemon.notice' || e.type.startsWith('timer.')) motionNow();
          if (bare(openNow.current) || !showsEvent(e, drawn.current)) { if (card) { setCardEvents((old) => [...old.slice(-MAX_CARD_EVENTS + 1), e]); soon(); } return; }
          if (liveText.current.event(e)) gate.current.request();
          setEvents((old) => (old.length >= MAX_EVENTS ? [...old.slice(-MAX_EVENTS + 1), e] : [...old, e]));
          soon();
        },
        conn: (c) => {
          const was = connNow.current;
          connNow.current = c;
          setConn(c);
          if (!c.connected) { ready.current = false; setCards([]); setSources([]); setFetches([]); forgetBlocked(); return; }
          const o = openNow.current;
          if (!o || fresh.current === 'waiting') return;
          if (fresh.current === 'shown') begin();
          else if (o.unpaired) whenPaired(o);
          else if (ready.current && was.connected && was.epoch === c.epoch) void all();
          else void reopen();
        },
        resync: () => { void all(); },
        // Spec 138b P7: a frame of another workspace than the one chosen is dropped, as its events are.
        frame: (f, from) => { if (openNow.current && !bare(openNow.current) && accepts(chosen.current, from) && liveText.current.frame(f)) gate.current.request(); },
        focus: () => { void all(); needsNow(); },
        needs: (n) => { if (!gone) setNeeds(n); },
        // The cards are a workspace's, read by the bridge on its own beat: only those of the Delphi this window shows.
        approvals: (l, from) => { if (!gone && ready.current && from === chosen.current) setCards(cardsOf(namedCards(l, projectsNow.current?.lines ?? [], chosen.current))); },
        // A drop shows its files in Knowledge, where each is saved on the operator's click; nothing is saved by the drop itself.
        // The Knowledge view is opened if it is not open, never drawn again from scratch: rows already listed keep their places.
        drop: (p) => { if (gone || !openNow.current) return; const got = dropsOf(p, Date.now()); if (got.length) { setDrops((old) => withDrop(old, got)); update({ screen: 'knowledge' }); } },
      });
      needsNow();
      // Where the window begins (§14.6 item 7): the last project, when its Delphi runs; else the start screen. Nothing is started.
      void readList(false).then((l) => {
        if (gone || picks.current) return;
        const { open: first, ...rest } = landing(l);
        if (first) void pick(first.key, false, 'boot'); else setLand(rest);
      }).catch((e: unknown) => { if (!gone) { setProjects({ lines: [], more: 0, last: null, held: true, current: null }); setLand({ say: refusalWords(e) }); } });
    });
    return () => { gone = true; off(); gate.current.stop(); if (timer.current) clearTimeout(timer.current); };
  }, []);

  // Spec 138b P4b: another workspace starts with no dropped file and no cite of the last one.
  useEffect(() => { setDrops([]); cite.uncite(null); }, [open?.pick]); // eslint-disable-line react-hooks/exhaustive-deps
  // Spec 138b P7: a read of the state ends the live text of a task that ended (the finished reply replaces it) and clears it all when the
  // state names another mission. The app cache's first draw is not a read: its mission may not be the one the window will show (§22.1 item 1).
  useEffect(() => { if ((state?.mission_id || null) === drawn.current && liveText.current.sync(state)) gate.current.request(); }, [state]);

  // The list is read when the connection or the project changes and, every five seconds, while it is showing (spec 130 §3.3). It starts
  // nothing, and only the newest read is drawn.
  const startShown = !open;
  const listing = startShown || switcher;
  const listRead = useRef(0);
  useEffect(() => { menuRead.current = switcher ? 'opened' : ''; }, [switcher]);
  useEffect(() => {
    if (!raw) return;
    let gone = false;
    const read = () => {
      const n = ++listRead.current;
      void raw.projects(true, openNow.current?.key).then((l) => { if (gone || n !== listRead.current) return; takeList(l); if (switcher) menuRead.current = 'read'; }).catch(() => {});
      void raw.daemons(false).then((l) => { if (!gone) setList(l); }).catch(() => {});
    };
    read();
    if (!listing) return () => { gone = true; };
    const every = setInterval(read, 5000);
    return () => { gone = true; clearInterval(every); };
  }, [raw, listing, switcher, conn.connected, open?.pick]);
  // A line of the start screen and the strip's own buttons go away once the project opens: the focus they had goes to the title's button.
  const pick = (key: string, start = true) => {
    presses.current = [];
    const had = document.activeElement;
    const opened = acts.current.pick(key, start);
    const n = picks.current;
    void opened.then(() => { if (picks.current === n && had && had !== document.body && document.activeElement === document.body) whereRef.current?.focus(); });
  };

  // In a browser the page's own title carries the count the app puts in the window's title (§2.4 item 4): a number only.
  useEffect(() => { if (bridge?.kind === 'fixture' && typeof document !== 'undefined') document.title = titleFor(needs); }, [bridge, needs]);
  useEffect(() => {
    if (!bridge || !open || open.unpaired || !conn.connected || (bridge.kind === 'app' && !conn.paired)) { setOwed(null); setSnoozed(0); return; }
    // What is owed belongs to a mission's project; where only the approvals of no project are open there is none.
    if (open.cardsOnly) { setOwed([]); return; }
    if (open.noControl !== null) { setOwed(null); return; }
    if (!state) return;
    let gone = false;
    bridge.owed().then((v) => { if (!gone) { setOwed(owedRows(v)); setSnoozed(owedSnoozed(v)); } }, () => { if (!gone) setOwed(null); });
    return () => { gone = true; };
  }, [bridge, conn.connected, conn.paired, cards, sources, done?.n]);
  const heldBlocked = heldWords(conn, bridge?.kind === 'fixture' ? 'fixture' : bridge?.kind === 'app' ? 'app' : null);
  useEffect(() => {
    if (!bridge || !open || heldBlocked) { setRatifyWaiting(null); return; }
    let gone = false;
    bridge.workRead('held').then((v) => { if (!gone) setRatifyWaiting({ held: heldOf(v), staged: stagedOf(v) }); }, () => { if (!gone) setRatifyWaiting(null); });
    return () => { gone = true; };
    // Read again on the owed list's beat, as the Decisions screen does.
  }, [bridge, heldBlocked, owed]);
  // A card opened from Chat (its stream entry, or the Work view) is answered in the Decisions list.
  useEffect(() => { if ((card || fetchCard || decision) && prefs.screen !== 'work') update({ screen: 'work' }); }, [card, fetchCard, decision]);
  // A daemon that went away may come back updated: whether it answers cards is learned again from its reply.
  useEffect(() => { if (!conn.connected) setOldDaemon(false); }, [conn.connected]);

  // ⌘1 to ⌘9 (Ctrl elsewhere) pick the first nine lines (spec 151 §14.6 item 1). While the list is showing, a number opens the line drawn with
  // it. Else the list is read again at the press, in an order no summary changes; of several presses the last one that names a line counts. A
  // number that names no line does nothing, and one whose list could not be read says so.
  useEffect(() => {
    if (!raw || typeof window === 'undefined') return;
    const on = (e: KeyboardEvent) => {
      const n = shortcutNumber(e, MAC);
      if (n === null) return;
      e.preventDefault();
      if (listing && drawnList.current) {
        const line = shortcutTarget(drawnList.current.lines, n);
        if (line) { if (switcher) whereRef.current?.focus(); pick(line.key); }
        return;
      }
      const mine: { key?: string | null } = {};
      presses.current.push(mine);
      const found = (key: string | null) => {
        mine.key = key;
        // From the newest: one that names no line gives way to the one before it, and one still being read is waited for.
        for (let last = presses.current.at(-1); last && last.key !== undefined; last = presses.current.at(-1)) {
          if (last.key) { pick(last.key); return; }
          presses.current.pop();
        }
      };
      raw.projects(false, openNow.current?.key).then((l) => {
        if (!presses.current.includes(mine)) return;
        const line = shortcutTarget(l.lines, n);
        if (line) takeList(l);
        found(line?.key ?? null);
      }, (e: unknown) => {
        if (!presses.current.includes(mine)) return;
        setFailed({ key: '', name: '', why: { refused: 'list_unreadable', detail: refusalWords(e) }, n: Date.now() });
        found(null);
      });
    };
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  }, [raw, listing, switcher]); // eslint-disable-line react-hooks/exhaustive-deps

  const waits = state ? waiting(state).length : 0;
  const fixture = bridge?.kind === 'fixture';
  // What a page needs in order to ask (spec 120 §6): only a window whose key holds `request` asks; the rest copy commands.
  const asker: Asker = useMemo(() => ({
    can: !!bridge && bridge.kind === 'app' && canAsk(conn),
    send: (r) => (bridge ? bridge.request(r.what, r.arg) : Promise.reject(new Error('not connected to Delphi'))),
    states: requestStates(events),
    waits,
  }), [bridge, conn, events, waits]);
  const attachedDaemon = list?.daemons.find((d) => d.hash === open?.hash && d.state === 'running') ?? null;
  // What a screen is drawn for: another one is another key, so nothing it held or was still reading of the last is drawn (§14.6 item 2).
  const where = open?.hash ?? '';
  // The one text of the open project, as the list has it now.
  const openLine = projects?.lines.find((l) => l.key === open?.key);
  const openName = shownName(openLine ? lineName(openLine) : open?.name ?? '');
  const strip: Strip | null = opening ? { kind: 'opening', name: shownName(opening.name) }
    : failed ? { kind: 'failed', name: shownName(failed.name), key: failed.key, why: failed.why, n: failed.n, also: failed.also }
      : open && conn.gone ? { kind: 'gone', name: openName, key: open.key, crashed: conn.gone === 'crashed' } : null;
  // What a menu is drawn under: it is placed again when this changes.
  const stripAt = [stripText(strip), failed?.also, ended.length].join();
  const stripView = strip && <OpenStrip strip={strip} onOpen={(key) => pick(key)} onDismiss={() => setFailed(null)} onList={open ? () => { setFailed(null); setSwitcher(true); } : undefined} onStopAll={raw?.stopEverything ? (key) => raw.stopEverything!(key) : undefined} />;
  const shownNow = opening ? shownName(opening.name) : openName;
  const total = needsLine(needs);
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
    <DecisionCard key={`${openIn ?? ''}:${decision}:${where}`} bridge={bridge} conn={conn} id={decision} mission={openIn ?? state?.mission_id ?? ''} onClose={() => setDecision(null)}
      onDone={(id, words) => setDone((d) => ({ id, mission: openIn, words, n: (d?.n ?? 0) + 1 }))} />
  ) : fetchCard ? (
    <FetchRequestView key={`${openIn ?? ''}:${fetchCard}:${where}`} bridge={bridge} conn={conn} id={fetchCard} mission={openIn} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => { setFetchCard(null); refreshCards.current(); }} />
  ) : card?.startsWith('raised:') ? (
    <SourceCardView key={`${openIn ?? ''}:${card}:${where}`} bridge={bridge} conn={conn} id={card} mission={openIn} where={where} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => { setCard(null); refreshCards.current(); }} />
  ) : card ? (
    <CardView key={card} bridge={bridge} info={info} conn={conn} state={state} events={cardEvents.length ? [...events, ...cardEvents] : events} light={light} id={card} oldDaemon={oldDaemon} onOldDaemon={() => setOldDaemon(true)} onClose={() => setCard(null)} />
  ) : null;
  const send = bridge?.kind === 'app' ? asker.send : undefined;
  // A turn, a stop, a batch or a reopened conversation answered after another pick is not this project's: it draws nothing here, and takes away no cite chosen since.
  const here = () => openNow.current?.pick === open?.pick;
  const uncite = (p: string | null) => { if (here()) cite.uncite(p); };
  const onStopped = () => { if (!here()) return; const at = shown.current; void bridge?.state().then((s) => { if (shown.current !== at || (drawn.current && s.mission_id && s.mission_id !== drawn.current)) return; setState(s); setReadAt(Date.now()); }).catch(() => {}); };
  const onOpened = (mission: string) => { if (here()) acts.current.opened(mission); };
  const readOnlyNote = readOnly && open ? <ReadOnlyNote why={readOnly} keyName={open.noControl} onOpen={open.project ? () => pick(open.key, false) : undefined}
    onHistory={open.noControl !== null && navKeyOf(prefs.screen) !== 'history' ? () => openScreen('history') : undefined} /> : null;
  // The popover's Refresh: the reads of a reconnect, naming the mission on the screen. It asks for nothing else.
  const refresh = () => {
    const at = shown.current;
    setRefreshing('reading');
    void reread.current().then((ok) => { if (shown.current === at) setRefreshing(ok || (openNow.current && bare(openNow.current)) ? '' : 'failed'); });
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
          {/* The switcher (spec 151 §14.6): the open project's name, and the number waiting in every project. */}
          <span className="where">
          <button type="button" ref={whereRef} className="where-btn" aria-haspopup="dialog" aria-expanded={switcher} aria-label={`${shownNow || 'No project is open'}${total ? `, ${total}` : ''}: show the projects`} onClick={() => { setConnOpen(false); setSwitcher((o) => !o); }}>
            {/* Grey while another project opens: the connection is still the last one's. */}
            <span className={opening ? 'live-dot wait' : `live-${dotClass(conn)}`} aria-hidden="true" />
            <span className="where-name">{shownNow || 'Projects'}</span>
            <span className="where-right">
              {/* Spec 138a §2.4 item 3: cards waiting everywhere in the home; one that was not summarized is `not checked`, never 0. */}
              {total && (
                <span className="needs" title={total}>
                  {needs && needs.cards > 0 && <span className="badge warn" aria-hidden="true">{needs.cards}</span>}
                  {needs && needs.not_checked > 0 && <span className="badge" aria-hidden="true">?</span>}
                </span>
              )}
              <Chevron />
            </span>
          </button>
          </span>
          {/* A dot and "Connected"; the version and the project are one click away, in the popover. */}
          <ConnButton conn={conn} fixture={fixture} stale={stale || refreshing === 'reading'} open={connOpen} anchor={connRef} onToggle={() => { setSwitcher(false); setRefreshing((r) => (r === 'failed' ? '' : r)); setConnOpen((o) => !o); }} />
        </div>
      </header>
      {/* The switcher's menu is drawn outside the title bar (spec 138a-A1): inside it, a press on the menu's padding, scrollbar or
          text would drag the window. It stays anchored under the button (`anchorUnder`). */}
      {switcher && (
        <SwitcherPanel anchor={whereRef} strip={stripAt} list={projects} open={open?.key ?? null} connected={conn.connected} mac={MAC} onPick={(key) => pick(key)} onClose={() => setSwitcher(false)} held={holdLines} />
      )}
      {connOpen && <ConnPopover anchor={connRef} strip={stripAt} conn={conn} info={info} project={openName} fixture={fixture} stale={stale} refreshing={refreshing} onRefresh={refresh} onClose={() => setConnOpen(false)} />}
      {!startShown && stripView}
      {ended.map((e) => (
        <div key={e.n} className="open-strip" aria-label={`The setup of ${e.host}`}>
          <b>{e.action === 'update' ? 'Update' : 'Connect'} {e.host}:</b>
          <RanSays ran={e.ran} />
          <button type="button" className="btn small" onClick={() => setEnded((old) => old.filter((x) => x !== e))}>Dismiss</button>
        </div>
      ))}
      {bridge?.kind === 'fixture' && <div className="fixture-banner" role="note">FIXTURE DATA · sample data in a browser, no daemon</div>}
      {/* Spec 138b K3: the one question before a link to a rejected host opens. */}
      <OpenAsk />
      {pairCodeOf(conn) && <PairCode code={pairCodeOf(conn) as string} />}
      {/* Spec 120 §13.2 item 12: the attached daemon's presence file says whether a newer release exists or a restart is due. */}
      {!startShown && attachedDaemon && <UpdateBanner d={attachedDaemon} attached={conn.connected} grants={conn.grants} paired={!!conn.paired} send={bridge?.kind === 'app' ? asker.send : undefined} events={events} />}
      {!startShown && <Notices key={`notices:${where}`} notices={notices} passedOver={passedOver} />}
      {/* While another project opens, this one is not drawn, and takes no key and no click (§14.6 item 2); if the pick fails it is back as it was. */}
      <div className={opening && !startShown ? 'body opening' : 'body'} inert={opening && !startShown ? true : undefined}>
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
        <Fragment key={open?.pick ?? 'start'}>
        {startShown ? (
          <Start list={projects} strip={stripView} say={land.say ?? ''} focus={land.focus ?? null} open={null} mac={MAC} update={list?.daemons.find((d) => d.state === 'running' && d.update_available)?.update_available ?? null} onPick={(key) => pick(key)} held={holdLines} />
        ) : open.unpaired ? (
          <main className="main">
            <h1 className="title">{openName}</h1>
            <div className="empty stack">
              <span>This app is not paired with Delphi, so it shows nothing of {openName} yet.{conn.unpaired_because ? ` ${conn.unpaired_because}.` : ''}</span>
              <span>To pair it, run this in a terminal:</span>
              <CopyButton command={pairCodeOf(conn) ? 'delphi app approve' : 'delphi app'} />
            </div>
          </main>
        ) : open.cardsOnly && prefs.screen !== 'work' && prefs.screen !== 'settings' ? (
          <main className="main">
            <h1 className="title">{openName}</h1>
            <div className="empty">{NO_PROJECT_WORDS}</div>
          </main>
        ) : open.noControl !== null && navKeyOf(prefs.screen) !== 'history' && prefs.screen !== 'work' && prefs.screen !== 'settings' ? (
          <main className="main">
            <h1 className="title">{openName}</h1>
            {readOnlyNote}
          </main>
        ) : !conn.connected && !state ? (
          <main className="main">
            <h1 className="title">{openName}</h1>
            <div className="empty">{openName} is drawn here once Delphi answers.</div>
          </main>
        ) : prefs.screen === 'activity' ? (
          <Activity bridge={bridge} info={info} state={state} events={events} light={light} still={still.current} openCard={openCard} conn={conn} cards={cards} now={readAt} send={send} onStopped={onStopped}
            work={<Work embedded bridge={bridge} state={state} cards={cards} sources={sources} fetches={fetches} openCard={openCard} openFetch={openFetch} openDecision={openDecision} conn={conn} now={readAt} send={send} events={events} live={liveShown} onStopped={onStopped} />}
            composer={readOnlyNote ?? <Composer draft={draftOf(open.key)} bridge={bridge} conn={conn} send={send} onSent={onStopped} info={info} cites={cite.cites} uncite={uncite} onCouncil={() => { setCouncilSheet(true); setCouncilView('front'); setCouncilOpened(null); update({ screen: 'council' }); }} />} />
        ) : prefs.screen === 'work' ? (
          <Decisions state={state} info={info} light={light} cards={cards} sources={sources} fetches={fetches} owed={owedNow} owedNote={owedNote} opened={{ card, fetchCard, decision, mission: openIn }} detail={opened}
            openCard={openCard} openFetch={openFetch} openDecision={openDecision}
            onClear={() => { setCard(null); setFetchCard(null); setDecision(null); }} onOpenCouncil={(id) => { setCouncilOpened(id); setCouncilView('detail'); update({ screen: 'council' }); }}
            bridge={bridge} conn={conn} send={send} fixture={bridge?.kind === 'fixture'} snoozed={snoozed} done={done} />
        ) : prefs.screen === 'council' ? (
          <Council key={`${council}:${where}:${councilView}`} info={info} state={state} events={events} light={light} pick={council} view={councilView} bridge={bridge} conn={conn} send={send} fixture={bridge?.kind === 'fixture'} sheet={councilSheet} onSheetShown={() => setCouncilSheet(false)} still={still.current} />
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
            <History key={`${visit}:${where}`} bridge={bridge} conn={conn} where={where} project={open.project} why={readOnly} note={open.noControl !== null ? readOnlyNote : undefined}
              onMission={() => openScreen('missions')} onHandoff={(id) => { openScreen('handoffs'); setHandoffOpen(id); }} />
          ) : (
            <div className="history-area">
              <div className="history-tabs">
                <button type="button" className="crumb-btn" onClick={() => openScreen('history')}>‹ History</button>
              </div>
              {prefs.screen === 'missions' ? (
                <Missions key={`${visit}:${where}`} bridge={bridge} conn={conn} state={state} where={where} project={open.project} why={readOnly} events={events} onOpened={onOpened} onChat={() => openScreen('activity')} />
              ) : (
                <Handoffs key={`${visit}:${where}`} bridge={bridge} conn={conn} where={where} project={open.project} why={readOnly} initial={handoffOpen} />
              )}
            </div>
          )
        ) : prefs.screen === 'org' ? (
          <Org key={`${visit}:${where}`} bridge={bridge} conn={conn} />
        ) : prefs.screen === 'notes' ? (
          <Notes key={`${visit}:${where}`} bridge={bridge} conn={conn} where={where} mission={state?.mission_id ?? ''} />
        ) : (
          <Settings bridge={bridge} info={info} conn={conn} prefs={prefs} update={update} still={still.current} />
        )}
        </Fragment>
      </div>
    </div>
    </StillProvider>
  );
}
