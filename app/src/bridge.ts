// The window's only way to the daemon (spec 111 §2.2): a handful of named reads and three kinds of notification. The window
// cannot name a daemon method; each function here is one of the bridge's commands. With no bridge present (a browser, a test)
// the same interface is served from a fixture, so every screen runs as a plain web page (§3.3).
import { rulingLine } from './councils.ts';
import { BUILT_IN } from './avatar.ts';
import type { Daemon, DaemonList } from './daemons.ts';
import type { EncyRead, PageRef } from './ency.ts';
import type { AnswerArg, DecideArg, ExportArg, FetchAnswerArg, NonceItem, Notice, PinArg, SaveArg, SnoozeArg, SourceAnswerArg } from './card.ts';
import { openChecked } from './blocked.ts';
import { escapeDeep } from './inert.ts';
import { withPlaceholders } from './cached.ts';
import { NEW_WORK, ofMission, type Asked, type AskArg, type AskWhat } from './requests.ts';
import type { WorkAct } from './sessions.ts';
import type { ReviewAct } from './lessons.ts';
import type { C3Act } from './review.ts';
import type { RestartAct } from './restart.ts';
import { readOnlyWords, type Line, type Opened, type ProjectList, type ReadOnly, type Refused } from './projects.ts';
import { needsFromDaemons, needsOf, type Needs } from './work.ts';
import type { Conn, Envelope, Info, OState } from './types.ts';

/**
 * `from`: the hash of the daemon the event came from, when the bridge tags it (spec 136 §3.4 item 7). `focus`: the window came to
 * the front, so the view is read again (spec 138a §2.4 item 2). `needs`: the needs-you total the bridge read on its 30-second
 * timer; `approvals`: the waiting cards it read while the window was out of sight (§2.4 item 6).
 */
export type Listener = {
  event(e: Envelope, from?: string): void; conn(c: Conn): void; resync(): void; focus?(): void; needs?(n: Needs): void; approvals?(list: unknown, from: string): void;
  /** Spec 138b P7: a `delta.frame` (text still being written), with the hash of the daemon it came from. Never persisted. Its text is
   * an agent's: `live.ts` keeps it and the Work view escapes it as it draws it, over the whole of what is shown. */
  frame?(params: unknown, from?: string): void;
  /** Spec 138b P4b: files dropped on the window, as the bridge took them from the native drop: a token, a name and a size for each it
   * would save, or a name and why not. Never a path. `drop.ts` reads it. */
  drop?(items: unknown): void;
};
export interface Bridge {
  /** `fixture` when no daemon is behind it. */
  readonly kind: 'app' | 'fixture';
  info(): Promise<Info>;
  /** The app cache's first draw (spec 138a §14.2 item 4, slice K2): what the bridge kept for this workspace, its forget epoch checked
   * first when the daemon answers; null when there is nothing to draw, or when what it kept is of another mission than the one named.
   * Absent: a bridge with no cache (a browser, a test). */
  cached?(mission?: string): Promise<unknown>;
  state(mission?: string): Promise<OState>;
  /** The newest persisted events of the kinds the daemon folds, oldest first. */
  snapshot(mission?: string): Promise<Envelope[]>;
  /** The needs-you total of every running workspace of the home (spec 138a §2.4 item 3); the app also puts it on the Dock badge and in the title. */
  needs(): Promise<Needs>;
  /** `session.snapshot`: the daemon's mode, budget and which agents are on. */
  session(mission?: string): Promise<Record<string, unknown>>;
  /** `usage.get` grouped by mission: the current mission's token use (specs/151 §11.7 OD-7). Optional: a bridge without it shows none. */
  usage?(mission?: string): Promise<unknown>;
  /** One knowledge base read: `/v1/search`, `/v1/documents`, `/v1/doc`, `/v1/image`, `/v1/kinds`, `/v1/collections` or `/v1/eval/history`, with its query. */
  kb(target: string): Promise<KbReply>;
  /**
   * One of the encyclopedia's eleven reads (spec 117 §3): the read's name and its few arguments. The app sends it only
   * when it proved a paired key (spec 120); otherwise, and for anything the daemon refuses, the promise is rejected with
   * the sentence to show. `quote` beside a `library.source` id names the cited passage, for a source shown only as that.
   */
  ency(read: EncyRead, arg?: Record<string, unknown>): Promise<unknown>;
  /**
   * One of the four requests of the daemon's `request` grant (spec 120 §4.2): ids and what the operator typed. The app
   * sends it only when its key holds the grant; otherwise, and for anything the daemon refuses, the promise is rejected
   * with the sentence to show. It is the window's only call that is not a read.
   */
  request(what: AskWhat, arg: AskArg): Promise<Asked>;
  /** `approval.list`: the cards waiting on the operator, with the daemon-built fields the card view draws (spec 138a §2.2). A read.
   * The Work view is rebuilt from it and `observe.state` (§2.4 item 2). */
  approvals(): Promise<unknown>;
  /** `sources.cards` (spec 138b K1): the open `source` cards, each with its host, its counts and the hash an answer binds. A read of
   * a paired key; the card view draws each hidden character as a mark of its own, as it does for `approvals`. Absent: no such read. */
  sourceCards?(): Promise<unknown>;
  /** `sources.blocked` (spec 138b K3, spec 098-A1 S3): the hosts the operator rejected, `{hosts, covers_subdomains}`, ASCII. A read of a
   * paired key; the window marks links to them and asks before opening one (`blocked.ts`). Absent: no such read, and nothing is marked. */
  sourcesBlocked?(): Promise<unknown>;
  /** `sources.claims` (spec 138b K1b, spec 098 §20.11 F1): one page of the claims citing an open source card's exact `host`, from
   * `cursor` (the `next_cursor` of an earlier page). A read of a paired key; the reply is marked untrusted and drawn inert, in a view
   * of its own (`screens/Card.tsx`). The bridge checks the host's and the cursor's shape before it asks. Absent: no such read. */
  sourceClaims?(host: string, cursor?: string | null): Promise<unknown>;
  /** `app.owed_list` (spec 138b §2.2 P1 item 1): what the operator owes besides the cards, as kinds, ids, fixed labels, ages and counts;
   * no body. A read of the `read` grant, on a paired key. */
  owed(mission?: string): Promise<unknown>;
  /** One of the `private` grant's reads (P1 items 4-6): the project history (`history`) or the mission notebook (`notes`) of the open
   * mission. Rejected with the sentence to show when the key does not hold `private`. Nothing here exports, copies, pins or saves. */
  privy(read: 'history' | 'notes', mission?: string): Promise<unknown>;
  /**
   * Answer one card (spec 138a §2.2): its ids, one of the console's four answers, and for a denial what the operator typed; or a
   * `source` card (spec 138b K1): its ids and trust with a kind, reject or not now. Sent
   * only when the app's key holds `answer`; otherwise, and for anything the daemon refuses, the promise is rejected with the
   * sentence to show. Called from the card view alone (`screens/Card.tsx`; `test/call-sites.test.ts`).
   */
  answer(arg: AnswerArg | SourceAnswerArg | FetchAnswerArg): Promise<unknown>;
  /**
   * One raised decision (`raised:<id>`) or digest pick (`digest:<pick id>`) of the mission the window shows (spec 138b §2.2 P2,
   * `app.decision_get` under `private`): its body as an agent or the daemon wrote it, the daemon's hash, and which method and choices
   * answer it. Drawn by the decision card's own marks, as the cards are (`screens/Decision.tsx`). Rejected with the sentence to show
   * when the key does not hold `private`.
   */
  decision(id: string, mission?: string): Promise<unknown>;
  /**
   * Answer a decision from the generic decision card (spec 138b §2.2 P2): its ids, the daemon's hash, a choice's id and, for a raised
   * decision, one typed line, with its nonce. Sent only when the key holds the grant the decision names; rejected with the sentence to
   * show otherwise. Called from the decision card alone (`screens/Decision.tsx`; `test/call-sites.test.ts`). Spec 138b §19.5 item 4
   * (V2): the same path snoozes the decision (`act: 'snooze'`, `app.decision_snooze` under `answer`), with the same nonce.
   */
  decide(arg: DecideArg | SnoozeArg): Promise<unknown>;
  /**
   * Spec 138b §19.5 item 6 (V2): a system notice for a Red item, by its kind and role only (the bridge checks both forms and writes the
   * words itself). The window calls it once per item, from `App.tsx` alone; the sample bridge has none.
   */
  notify?(n: Notice): Promise<void>;
  /**
   * Export the latest session or the whole mission (spec 138b §2.2 P4a item 1, `app.export` under `private`): the daemon builds the
   * Markdown, and the bridge writes it, unchanged, into Downloads under a name of its own and says where. Called from the export buttons
   * alone (`screens/Pin.tsx`; `test/call-sites.test.ts`).
   */
  exportMission(arg: ExportArg): Promise<string>;
  /**
   * Pin a finished reply or a document to the mission notebook (spec 138b §2.2 P4a item 2, `app.notes_pin` under `control`), bound by
   * the daemon's hash of what was drawn, with its nonce. Called from the pin buttons alone (`screens/Pin.tsx`).
   */
  pin(arg: PinArg): Promise<unknown>;
  /**
   * Save to the knowledge base (spec 138b §2.2 P4b, `app.kb_save` under `control`): a finished reply bound by the daemon's hash of what
   * was drawn, with its nonce, or a dropped file by its token. Called from the save buttons alone (`screens/Pin.tsx`).
   */
  kbSave(arg: SaveArg): Promise<unknown>;
  /**
   * Spec 138b §2.2 P3: the host handoffs waiting for the mission's project and the missions (`read`, lists with no body); one handoff's
   * body by its id, and the session's context, the text only with `full` (`private`, rejected with the sentence to show without it).
   * Handed over raw: the Handoff and Missions views draw every string with their own marks (`Inert`), as the decision card does.
   * Spec 138b §2.3 C2: `rules`, the proposed rules and the accepted lessons (`private`), drawn by `screens/Lessons.tsx`. C3: `held`, the
   * research held back from the knowledge base (`private`), drawn by `screens/Review.tsx`. Spec 138b §19.7 (V5): `timeline`, the History
   * timeline's milestones (`app.history_timeline`, `read`: a kind, a time, a chapter and a fixed title; no body), by a zoom word, an
   * optional time to page back from and an optional page size; drawn inert by History.
   */
  workRead(what: 'handoffs' | 'handoff' | 'missions' | 'context' | 'timeline' | 'rules' | 'held', arg?: { /** The project it shows, for those the daemon holds to it (`inMission` adds it). */ project_id?: string; /** The mission the window shows (§21.2 item 1); `inMission` adds it. */ mission?: string; id?: string; full?: boolean; project?: string; zoom?: 'day' | 'week' | 'month'; before?: string; limit?: number }): Promise<unknown>;
  /**
   * Spec 138b §2.2 P3: resume an opened handoff, start a new session, or reopen a mission: ids and the daemon's hash, with the item's
   * nonce; each needs `control` (no seat: spec 138a §13.2 item 3). Called from the Handoff and Missions views alone (`test/call-sites.test.ts`).
   * Spec 138b P6: the restart banner's Resume (its hash, with its nonce) and Leave paused (no nonce); called from
   * `screens/Restart.tsx` alone. Spec 138b §2.3 C2: `/retro`'s Keep, Keep all and Drop, Unteach and the typed lesson (`review`), each
   * bound act with its nonce; called from `screens/Lessons.tsx` alone. C3: a provisional decision's Keep and Revert and held research's
   * Ratify (each with its nonce), Discard and the validator's pass (`review`); called from `screens/Review.tsx` alone.
   */
  workAct(arg: WorkAct | RestartAct | ReviewAct | C3Act): Promise<unknown>;
  /**
   * Spec 152 and 151 §17.2 item 6: what connecting or updating a host would do (`app.connect_plan`, `read`; it writes nothing), and
   * running it by the plan's hash and the typed phrase, with the settings form's nonce (`app.connect_run`, `control`). Called from
   * `screens/Connect.tsx` alone; the sample bridge has neither.
   */
  connectPlan?(host: string, action: ConnectAction): Promise<unknown>;
  connectRun?(arg: ConnectRunArg): Promise<unknown>;
  /** Spec 151 §18.2: each host's tag with its missing and old parts (`app.connect_status`, `read`), reduced from the method's text by the
   * native side (`src-tauri/src/work.rs`), which passes none of it on. Called from `screens/Connectors.tsx` alone. */
  connectStatus?(): Promise<unknown>;
  /** Spec 138b P7: `org.view` (`read`; 026 §7.1): the added bundles, their goals and perspectives, and the open items. A read of a paired
   * key, escaped as every read is; the Org view draws it as text and offers no change (changes stay with `delphi bundle`). */
  org(): Promise<unknown>;
  /** Spec 138b §18.2 P8: `app.settings_get` (`read`): what `/settings` shows, each role's tiers, the pace, token use and a count of the
   * setting proposals waiting (never their text). A read of a paired key, escaped as every read is; Settings draws it as text and
   * changes nothing. */
  settings(mission?: string): Promise<unknown>;
  /** Spec 138b §18.2 P9: `app.research_running` (`read`): the mission's running research by id, age, state and a daemon-built label,
   * never its topic. A read of a paired key, escaped as every read is. */
  researchRunning(mission?: string): Promise<unknown>;
  /** Spec 138b §19.6 (V3): `app.councils_list` (`read`): every Council across the missions that are not held, newest first, with its
   * state, its ruling in one line and where it was first chosen. A read of a paired key, escaped as every read is. */
  councils(mission?: string): Promise<unknown>;
  /** Spec 138b §19.6 item 2 (V3): `app.council_estimate` (`read`): the input-token range a Council on `seats` (3 to 5 role ids; the
   * console's default when absent) would take. A read of a paired key; nothing is started. */
  councilEstimate(seats?: readonly string[] | null): Promise<unknown>;
  /**
   * Spec 138b §19.9 (R2): a setting edited in place. `ratifyPreview` asks the daemon for the change's whole diff, "What changes if you
   * apply this" and whether it is Red (`app.ratify_preview` under `ratify`; it writes nothing); `ratifyApply` applies it by the preview's
   * id and the daemon's hash, with the drawn preview's nonce (`app.ratify_apply`). Called from `screens/Ratify.tsx` alone (Settings, Decisions' Ratify tab); the
   * sample bridge has neither.
   */
  ratifyPreview?(arg: RatifyPreviewArg): Promise<unknown>;
  ratifyApply?(arg: RatifyApplyArg): Promise<unknown>;
  /**
   * A nonce for an item the window drew or a form it opened (spec 138b §2.5 H2): every bound act carries one, issued at least 500 ms
   * before. The bridge keeps it in memory, checks it on the act and takes it out before the daemon is asked. `guardRearm` voids the
   * item's nonce and gives a new one after a layout change. Neither proves a human acted (§1.1).
   */
  nonce(item: NonceItem): Promise<string>;
  guardRearm(item: NonceItem): Promise<string>;
  /** The operator's own marks (spec 117 §5), as kept in the app's folder; never sent to the daemon. */
  marks(): Promise<unknown>;
  saveMarks(marks: unknown): Promise<void>;
  /** Write a page out as a Markdown file by `name` and say where it went. The app asks the daemon about `page` again first and
   * writes only what its label allows (spec 141 §2.4); `confirmed`: the operator confirmed a labelled page in the window. */
  exportPage(name: string, text: string, page: PageRef, confirmed: boolean): Promise<string>;
  /** The system's print dialog for what the window shows, on the same terms as `exportPage`. */
  print(page: PageRef, confirmed: boolean): Promise<void>;
  /** Show a workspace document in the Finder. Only the app has it; a browser has no Finder to show. */
  reveal?(path: string): Promise<void>;
  /** Open a deck, a page, a picture or a recording of the workspace or a registered project in the system's browser or viewer. */
  open?(path: string): Promise<void>;
  /** Open an `http` or `https` address in the system's browser. */
  openUrl?(url: string, token?: string | null): Promise<void>;
  /** Spec 138b K3: the one-time token for the question the window draws before it opens `url`, which `openUrl` then carries; `open_url`
   * refuses a link to a rejected host without it. Absent: no such command (a browser), and nothing to carry. */
  openAsk?(url: string): Promise<string>;
  /**
   * The daemons on this machine (spec 130 §3): read from the Delphi home's run folder, probed, and, when `summaries` is
   * asked for (the start screen is showing), each running one with what `observe.state` says.
   */
  daemons(summaries: boolean): Promise<DaemonList>;
  /**
   * The list of projects (spec 151 §14.6), whichever workspace holds each and whether or not its Delphi runs, and the last pick. `open`: the
   * line the window shows, which a limit never leaves out. Read from the home's files; with `summaries`, with what waits in each.
   */
  projects(summaries: boolean, open?: string | null): Promise<ProjectList>;
  /**
   * Open the project a line names, up to showing it (§14.6 item 2): its Delphi is asked for the mission to draw, and is started first only
   * with `start`, which a pick, Try again and Open send and nothing else does. What the window shows, and is attached to, is unchanged.
   */
  openProject(key: string, start: boolean): Promise<Opened | Refused>;
  /** Show the project just opened, and remember it. `pick`: the window's number for it; false when a later one was shown already. */
  showProject(key: string, name: string, pick: number): Promise<boolean>;
  /** Stop everything a Delphi older than the app runs (spec 138b §22.1 item 4), after the window said so and asked. Only the app has it. */
  stopEverything?(key: string): Promise<unknown>;
  subscribe(l: Listener): () => void;
  /**
   * Call `f` each time the window moves (the framework's `tauri://move`, which the window may hear under `core:event:default`), so
   * the answer buttons wait again (spec 138a-A1 §12.2 item 6). Nothing of the event reaches `f`. Returns how to stop. Only the app has it.
   */
  onMove?(f: () => void): () => void;
}
/** What the daemon's retrieval service answered: its status and its body. */
export type KbReply = { status: number; body: unknown };

/** Role ids as names, the built-in avatar table: what `delphi daemon where` sends, without a daemon. */
export function fixtureInfo(): Info {
  const roles: Info['roles'] = {};
  for (const [id, r] of Object.entries(BUILT_IN.roles)) roles[id] = { name: id, chassis: r.chassis, face: r.badge.idle?.cells ?? '•_•' };
  return { workspace_name: 'default', version: 'fixture', roles, avatar: BUILT_IN, projects: [{ name: 'default', root: '~/.delphi/workspaces/default', home: true }] };
}

type Fixture = { info?: Info; state: OState; events: Envelope[] };

/** The fixture's knowledge base: the same reads, answered from a small file in the daemon's shapes. */
async function fixtureKb(target: string): Promise<KbReply> {
  const kb = (await import('./fixture/kb.json')).default as unknown as { search: unknown; documents: unknown; kinds: unknown; collections: unknown; eval_history: unknown; docs: Record<string, unknown> };
  const [path, query = ''] = target.split('?');
  if (path === '/v1/search') return { status: 200, body: kb.search };
  if (path === '/v1/documents') return { status: 200, body: kb.documents };
  if (path === '/v1/kinds') return { status: 200, body: kb.kinds };
  if (path === '/v1/collections') return { status: 200, body: kb.collections };
  if (path === '/v1/eval/history') return { status: 200, body: kb.eval_history };
  if (path === '/v1/image') return { status: 404, body: { error: 'the fixture holds no pictures' } };
  if (path === '/v1/doc') { const doc = kb.docs[new URLSearchParams(query).get('path') ?? '']; return doc ? { status: 200, body: doc } : { status: 404, body: { error: 'no such document' } }; }
  return { status: 404, body: { error: 'not a read the fixture knows' } };
}

/** `?data=./file.json` (same origin only): a dump from `cargo run --example probe -- --json`, to look at real data in a browser. */
async function fixtureData(): Promise<Fixture> {
  const named = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('data') : null;
  if (named && /^\.?\/[\w./-]+\.json$/.test(named)) {
    const got = await fetch(named);
    if (got.ok) return (await got.json()) as Fixture;
  }
  const sample = (await import('./fixture/sim.json')).default as unknown as Fixture;
  // Every event a daemon sends names its mission; the sample's are all of the mission its state names (spec 138b §21.2 item 1).
  return { ...sample, events: sample.events.map((e) => ({ mission_id: sample.state.mission_id, ...e })) };
}

/** The fixture's encyclopedia: the eleven reads, answered from a small file in the daemon's shapes (`fixture/ency.json`). */
async function fixtureEncy(read: EncyRead, arg: Record<string, unknown> = {}): Promise<unknown> {
  const all = (await import('./fixture/ency.json')).default as unknown as Record<string, unknown>;
  const one = (key: unknown, what: string): unknown => {
    const found = (all[read] as Record<string, unknown> | undefined)?.[String(key)];
    if (found === undefined) throw new Error(`the daemon refused (-32000): no ${what} \`${String(key)}\``);
    return found;
  };
  switch (read) {
    case 'pages.list': case 'topics.list': case 'memory.roles': return all[read];
    case 'pages.get': return one(arg.version ? `${String(arg.slug)}@${String(arg.version)}` : arg.slug, 'topic');
    case 'pages.versions': case 'pages.links': return one(arg.slug, 'topic');
    case 'topics.get': return one(arg.id, 'research topic');
    case 'library.source': return one(String(arg.id).replace(/^s-/, ''), 'source');
    case 'library.claim': return one(arg.id, 'claim');
    case 'memory.role': return one(arg.role, 'role');
    case 'changes.since': {
      // What the fixture holds that is dated after `time`, as the daemon filters it.
      const c = all['changes.since'] as { pages: { built: number }[]; research: { updated: string }[]; findings: { timestamp: string }[]; notes: { created: string }[] };
      const since = Number(arg.time) || 0;
      const after = (iso: string) => Date.parse(iso) / 1000 > since;
      return { since, pages: c.pages.filter((p) => p.built > since), research: c.research.filter((r) => after(r.updated)), findings: c.findings.filter((f) => after(f.timestamp)), notes: c.notes.filter((n) => n.created >= new Date(since * 1000).toISOString().slice(0, 10)) };
    }
    default: throw new Error('that is not an encyclopedia read this app makes');
  }
}

const MARKS_KEY = 'delphi.marks.v1';
/** With no app there is no folder to keep marks in: a browser keeps them in its own storage, a test in memory. */
function fixtureMarks(): Pick<Bridge, 'marks' | 'saveMarks'> {
  let held: unknown = {};
  return {
    marks: async () => { try { const raw = globalThis.localStorage?.getItem(MARKS_KEY); if (raw) held = JSON.parse(raw); } catch { /* what is in memory */ } return held; },
    saveMarks: async (m) => { held = m; try { globalThis.localStorage?.setItem(MARKS_KEY, JSON.stringify(m)); } catch { /* nowhere to keep it */ } },
  };
}

/** A browser's way to hand over a file: a download of the text. */
async function download(name: string, text: string): Promise<string> {
  if (typeof document === 'undefined') throw new Error('there is nowhere to export to');
  const url = URL.createObjectURL(new Blob([text], { type: 'text/markdown' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = `${name}.md`;
  a.click();
  URL.revokeObjectURL(url);
  return `${name}.md, in your downloads`;
}

/**
 * Sample daemons for a browser (spec 130 §4): one that needs you, one working, one idle, one stopped and one older daemon.
 * `now` makes the oldest approval four minutes old.
 */
export function fixtureDaemons(now = Date.now()): Daemon[] {
  const sample = (hash: string, name: string, state: Daemon['state'], summary: Daemon['summary'], version = '0.6.5'): Daemon => ({ hash, state, answers: state === 'running', workspace_name: name, workspace: `~/.delphi/workspaces/${name}`, home: '~/.delphi', version, pid: 4100, started: '2026-11-19T10:00:00Z', summary });
  return [
    sample('1a2b3c4d5e6f', 'research', 'running', { running: 2, waiting: 1, escalated: 0, approvals: 1, oldest_approval_ms: now - 4 * 60_000, mission: 'm-tides', session: 's-2', tokens: 482_100 }),
    sample('2b3c4d5e6f7a', 'default', 'running', { running: 3, waiting: 0, escalated: 0, approvals: 0, oldest_approval_ms: null, mission: 'm-docs', session: 's-1', tokens: 12_300 }, '0.6.4'),
    sample('3c4d5e6f7a8b', 'scratch', 'running', { running: 0, waiting: 0, escalated: 0, approvals: 0, oldest_approval_ms: null, mission: null, session: null, tokens: 0 }),
    sample('4d5e6f7a8b9c', 'client-work', 'stopped', null),
    { hash: '5e6f7a8b9c0d', state: 'older', answers: true, workspace_name: '', workspace: '', home: '', version: '0.6.1', pid: 3900, started: '', summary: null },
  ];
}

/**
 * Sample projects for a browser (spec 151 §14.6). `?projects=` picks the list: `1`, `3`, `40`, `300` (past the limit), `none`, or `odd` (an
 * 80-character name, two of one name, 128 waiting, and one of each status). The first opens by itself unless `&start=1`, which begins on the
 * start screen, as the app does when it has no last pick. `?slow=<ms>` makes a pick take that long; `?refuse=<word>` refuses each but the
 * first. `?daemons=none|one` are the older names of `none` and `1`.
 */
export function fixtureProjects(which: string): Line[] {
  const line = (n: number, name: string, extra: Partial<Line> = {}): Line => {
    const hash = extra.hash ?? '1a2b3c4d5e6f';
    const project = n.toString(16).padStart(32, '0');
    return { key: `${hash}/${project}`, hash, project, kind: 'project', name, under: null, waiting: 0, status: null, reason: null, running: true, ...extra };
  };
  const few = [line(1, 'atlas'), line(2, 'delphi', { waiting: 2 }), line(3, 'harbour', { hash: '2b3c4d5e6f7a', running: false, waiting: null })];
  if (which === 'none') return [];
  if (which === '3') return few;
  if (which === '40' || which === '300') return Array.from({ length: which === '40' ? 40 : 200 }, (_, i) => line(i + 1, `project-${String(i + 1).padStart(3, '0')}`, i === 37 ? { waiting: 3 } : {}));
  if (which === 'odd') {
    return [
      line(1, 'atlas'), line(2, 'crashed-one', { status: 'stopped unexpectedly', running: false, waiting: null }), line(3, 'held-project', { status: 'on hold', reason: 'on_hold' }), line(4, 'moved-away', { status: 'folder not found', reason: 'folder_missing' }),
      { ...line(5, 'notes', { hash: '3c4d5e6f7a8b', running: false, waiting: null, project: null, kind: 'plain' }), key: '3c4d5e6f7a8b/' },
      line(6, 'site', { under: 'clients', waiting: 1 }), line(7, 'site', { under: 'home', hash: '2b3c4d5e6f7a', running: false, waiting: null }),
      line(8, 'the-tide-tables-of-every-harbour-on-the-northern-coast-with-corrections-for-2026', { waiting: 128 }), line(9, 'unpaired', { status: 'not paired', reason: 'not_paired', running: false, waiting: null }),
      { ...line(10, 'wrecked', { hash: '4d5e6f7a8b9c', running: false, waiting: null, project: null, kind: 'unread', status: "can't be read", reason: 'list_unreadable' }), key: '4d5e6f7a8b9c/' },
    ];
  }
  return [line(2, 'delphi')];
}

/** The page's own words for the sample list; a test, which has no page, gets one project. */
function fixtureAsked(): { which: string; start: boolean; slow: number; refuse: string } {
  const q = new URLSearchParams(typeof location === 'undefined' ? '' : location.search);
  const old = q.get('daemons');
  return { which: q.get('projects') ?? (old === 'none' ? 'none' : '1'), start: q.get('start') === '1', slow: Number(q.get('slow')) || 0, refuse: q.get('refuse') ?? '' };
}

/**
 * `?state=zero|offline|readonly|many|long` (a browser only) draws the sample in one of the states the visual check compares (spec 151):
 * no card waiting, no daemon, connected read-only, 50 cards, or a card with a 120-character summary. Absent, the sample as it is.
 */
function fixtureVariant(sim: Fixture): 'offline' | 'readonly' | null {
  const named = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('state') : null;
  const first = Object.values(sim.state.approvals ?? {})[0];
  if (named === 'zero') sim.state = { ...sim.state, approvals: {} };
  if (named === 'many' && first) sim.state = { ...sim.state, approvals: Object.fromEntries(Array.from({ length: 50 }, (_, i) => [`ap_${i + 1}`, { ...first, summary: `${first.summary} (${i + 1})` }])) };
  if (named === 'long' && first) sim.state = { ...sim.state, approvals: { ap_1: { ...first, summary: `run cargo test --workspace --locked and then ${'check every crate again '.repeat(4)}`.slice(0, 120) } } };
  return named === 'offline' || named === 'readonly' ? named : null;
}

export async function fixtureBridge(): Promise<Bridge> {
  const sim = await fixtureData();
  const variant = fixtureVariant(sim);
  const asked = fixtureAsked();
  const lines = fixtureProjects(asked.which);
  const listed = fixtureDaemons().slice(0, 1);
  let held = true;
  let current: string | null = null;
  let shown = 0;
  const listeners = new Set<Listener>();
  const says = (c: Conn) => listeners.forEach((l) => l.conn(c));
  return {
    kind: 'fixture',
    info: async () => (sim.info?.roles && Object.keys(sim.info.roles).length ? sim.info : fixtureInfo()),
    state: async () => sim.state,
    snapshot: async () => sim.events,
    needs: async () => (lines.length > 1 ? { cards: lines.reduce((n, l) => n + (l.waiting ?? 0), 0), not_checked: 0 } : needsFromDaemons({ held, current, app_version: '0.6.5', daemons: listed })),
    session: async () => ({ mission_id: sim.state.mission_id, mode: 'default', budget: { cap_usd: 25, spent_usd: 3.4, reserved_usd: 0.5, available_usd: 21.1 }, solo_mode: false, running_tasks: [{}], pending_approvals: [{}], interactive_agents: ['orchestrator'], forbidden_agents: [] }),
    usage: async () => ({ mission_id: sim.state.mission_id, rows: [{ key: sim.state.mission_id, calls: 14, input_tokens: 8000, cache_read_tokens: 4000, cache_write_tokens: 0, output_tokens: 2200, thinking_tokens: 0, cost_usd: 0 }] }),
    kb: fixtureKb,
    ency: fixtureEncy,
    // Sample data has no daemon behind it, so there is nothing to ask; the window offers the clipboard commands.
    request: async () => { throw new Error('sample data: there is no daemon to ask'); },
    // The waiting cards of the sample state, each with an action of the daemon's shape; there is no daemon to answer them.
    approvals: async () => Object.entries(sim.state.approvals ?? {}).map(([id, w], i) => ({
      approval_id: id, task_id: w.task_id ?? `t_${i + 1}`, span_id: `n${i + 1}`, role: w.role, tier: i % 2 ? 'red' : 'amber', tool: 'shell', pattern: 'shell cargo test *',
      summary: w.summary, payload: { command: w.summary, cwd: '.' }, payload_blake3: '0'.repeat(64), workspace: 'ws_0000000000000000', timeout_secs: 600,
      similar_allowed: i % 2 === 0, session_allowed: i % 2 === 0, project: i % 2 ? null : { id: 'a'.repeat(32), name: 'Harbour', under: null },
    })),
    // One sample source card (spec 138b K1), an IDN with its two forms; there is no daemon to answer it.
    sourceCards: async () => ({ cards: [{
      id: 'raised:rd_001', mission_id: 'm-tides', host: 'xn--mnchen-3ya.example', host_unicode: 'münchen.example', payload_blake3: '0'.repeat(64),
      evidence: { host: 'xn--mnchen-3ya.example', host_unicode: 'münchen.example', runs: 2, pages: 2, claims: 4, quotes_found: 4, contested: 1, disproved: 0 },
      choices: ['trust', 'reject', 'not_now'], kinds: ['standards', 'government', 'journal', 'encyclopedia', 'documentation', 'news'], raised: '2026-12-05T10:00:00Z',
    }],
    // One sample fetch card (spec 138b K2): two web addresses, one marked, and a recall query; none ticked.
    fetch_requests: [{
      id: 'raised:rd_002', mission_id: 'm-tides', topic_id: 'tp_tides', payload_blake3: '0'.repeat(64), raised_at: 1765000000,
      items: [
        { index: 0, type: 'url', url: 'https://www.tides.example/tables/2026', host: 'www.tides.example', host_unicode: 'www.tides.example', registrable: 'tides.example', marks: [] },
        { index: 1, type: 'url', url: 'https://xn--mnchen-3ya.example/pegel?station=12', host: 'xn--mnchen-3ya.example', host_unicode: 'münchen.example', registrable: 'xn--mnchen-3ya.example', marks: ['query_string'] },
        { index: 2, type: 'query', query: '"Harbour tide tables 2026" site:tides.example', provider: 'brave' },
      ],
    }] }),
    // One sample rejected host (spec 138b K3), so a link to it, or to a subdomain of it, is drawn marked.
    sourcesBlocked: async () => ({ hosts: ['content-farm.example'], covers_subdomains: true }),
    // The sample card's claims (spec 138b K1b), one page; any other host is refused as the daemon refuses it.
    sourceClaims: async (host) => {
      if (host !== 'xn--mnchen-3ya.example') throw new Error('the daemon refused (-32004): this card was answered or is not open; its claims are not shown here');
      return { host, trust: 'untrusted', total: 2, next_cursor: null, claims: [
        { id: 'cl_001', text: 'The tide tables for the harbour are published each autumn.', status: 'corroborated', source_url: 'https://xn--mnchen-3ya.example/tides', source_url_text: null },
        { id: 'cl_002', text: 'Spring tides reach 4.2 m.', status: 'noted', source_url: null, source_url_text: 'ftp://xn--mnchen-3ya.example/tides.txt' },
      ] };
    },
    answer: async () => { throw new Error('sample data: there is no daemon to answer'); },
    decision: async () => { throw new Error('sample data: there is no daemon to read your private records from'); },
    decide: async () => { throw new Error('sample data: there is no daemon to answer'); },
    exportMission: async () => { throw new Error('sample data: there is no daemon to export from'); },
    pin: async () => { throw new Error('sample data: there is no daemon to pin to'); },
    kbSave: async () => { throw new Error('sample data: there is no daemon to save to'); },
    // Spec 138b §19.7 (V5): sample milestones in `app.history_timeline`'s shape, so History draws its timeline from sample data; every
    // other work read has no daemon to answer it.
    workRead: async (what, arg) => {
      if (what !== 'timeline') throw new Error('sample data: there is no daemon to read handoffs, missions or sessions from');
      const at = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();
      const m = sim.state.mission_id;
      return {
        zoom: 'day', more: false, next_before: null,
        chapters: [{ id: m, kind: 'mission', started: at(80), last: at(1), current: true, open: true, project_id: arg?.project_id }, { id: 'host-abcdef0123456789', kind: 'host_session', started: at(30), last: at(26), current: false, open: false, project_id: arg?.project_id }],
        milestones: [
          { kind: 'decision_answered', at: at(1), chapter: m, title: 'Decision answered', seq: 41, task_id: null },
          { kind: 'merge', at: at(3), chapter: m, title: 'Merge approved', seq: 37, task_id: 't_0007' },
          { kind: 'council_ruling', at: at(26), chapter: 'host-abcdef0123456789', title: 'Council ruled', seq: 12, task_id: 't_0002' },
          { kind: 'research_completed', at: at(50), chapter: m, title: 'Research completed', seq: 19, task_id: null },
          { kind: 'lesson_accepted', at: at(75), chapter: m, title: 'Lesson accepted', seq: 6, task_id: null },
        ],
      };
    },
    workAct: async () => { throw new Error('sample data: there is no daemon to act on'); },
    // Spec 138b P7: one sample bundle, in `org.view`'s shape (026 §7.1); nothing here changes it.
    org: async () => ({
      bundles: [{ id: 'acme/platform', title: 'Platform engineering', version: '1.4.0', tier: 'org_published', raised_by: null, source_trust: null, origin: 'git', provenance: 'signed by acme', order: 10, review_by: '2027-03-01', stale: false, matched: true, source: { kind: 'git', path: 'https://git.example/acme/platform-bundle' }, update_available: null, update_note: null, vectors: 'ready' }],
      goals: [{ bundle: 'acme/platform', id: 'G-acme-01', title: 'Cut p99 checkout latency', horizon: '2026-Q4 to 2027-Q2', measure: 'p99 weekly', status: 'active' }],
      perspectives: [{ bundle: 'acme/platform', id: 'P-acme-01', title: 'Reliability first', statement: 'A release that is late is better than one that pages someone.' }],
      open: [],
      slice: { bytes: 812, cap: 4096, bundles: ['acme/platform'], trimmed: [] },
      unavailable: ['map connector'],
    }),
    // Spec 138b §18.2 P8: sample settings in `app.settings_get`'s shape; nothing here changes them.
    settings: async () => ({
      mission_id: sim.state.mission_id,
      roles: [{ role: 'architect', shipped: 'frontier', override: null, effective: 'frontier' }, { role: 'builder', shipped: 'workhorse', override: 'frontier', effective: 'frontier' }, { role: 'scout', shipped: 'fast', override: null, effective: 'fast' }],
      pace: 'balanced',
      tokens: { used: 184000, input: 120000, output: 60000, cache_read: 4000, cache_write: 0, thinking: 0, calls: 14, council_cap: 400000 },
      proposals: { waiting: 1 },
    }),
    // Spec 138b §18.2 P9: no research runs in the sample.
    researchRunning: async () => ({ mission_id: sim.state.mission_id, runs: [] }),
    // Spec 138b §19.6 (V3): the sample's Councils as the daemon lists them, and a fixed estimate (three seats on one carrier).
    councils: async () => ({ mission_id: sim.state.mission_id, councils: sim.state.councils.map((c) => ({ mission_id: sim.state.mission_id, current: true, task_id: c.task_id, proposition: c.proposition, state: c.phase === 'round 1' || c.phase === 'round 2' ? 'running' : c.phase === 'escalated' ? 'awaiting' : 'ruled', phase: c.phase, seats: c.seats.map((x) => x.role), started_ms: 0, ruling: rulingLine(c), minority: c.unresolved.length, options: c.options.length, chosen: null })).reverse() }),
    councilEstimate: async (seats) => ({ low: (seats?.length ?? 3) * 24_000, high: (seats?.length ?? 3) * 48_000, rounds: 2, cap: null, source: 'sample data' }),
    // Sample data owes nothing beyond its cards, and holds no private records.
    owed: async () => ({ mission_id: sim.state.mission_id, items: [] }),
    privy: async () => { throw new Error('sample data: there is no daemon to read your private records from'); },
    nonce: async () => { throw new Error('sample data: there is no daemon to answer'); },
    guardRearm: async () => { throw new Error('sample data: there is no daemon to answer'); },
    ...fixtureMarks(),
    exportPage: download,
    print: async () => { globalThis.print?.(); },
    // A browser has no Finder; an address opens in a tab of its own.
    openUrl: async (url: string) => { if (/^https?:\/\//i.test(url)) globalThis.open?.(url, '_blank', 'noopener'); },
    daemons: async (summaries) => ({ held, current, app_version: '0.6.5', daemons: listed.map((d) => (summaries || d.state !== 'running' ? d : { ...d, summary: null })) }),
    projects: async () => ({ lines, more: asked.which === '300' ? 100 : 0, last: !asked.start && lines[0] ? { key: lines[0].key, name: lines[0].name } : null, held, current, program: { installed: true, bundled: null } }),
    openProject: async (key, start) => {
      const l = lines.find((x) => x.key === key);
      if (asked.slow && start) await new Promise((r) => setTimeout(r, asked.slow));
      if (!l) return { refused: 'unregistered', detail: '' };
      if (l.reason) return { refused: l.reason, detail: '' };
      if (asked.refuse && l !== lines[0]) return { refused: asked.refuse, detail: 'sample data: what the program said' };
      return { hash: l.hash, project: l.project, mission: l.project ? sim.state.mission_id ?? null : null, cards_only: false, unpaired: false };
    },
    showProject: async (key, _name, pick) => {
      if (pick <= shown) return false;
      [shown, held, current] = [pick, false, key.split('/')[0]!];
      if (variant !== 'offline') says({ connected: true, detail: variant === 'readonly' ? 'sample data, no daemon, read-only' : 'sample data, no daemon' });
      return true;
    },
    subscribe(l) {
      listeners.add(l);
      // A browser has no bridge to say the window came to the front: its own focus event does.
      const focus = () => l.focus?.();
      globalThis.addEventListener?.('focus', focus);
      l.conn({ connected: false, detail: variant === 'offline' ? 'Reconnecting to Delphi…' : 'No project is open' });
      return () => { listeners.delete(l); globalThis.removeEventListener?.('focus', focus); };
    },
  };
}

type TauriWindow = { __TAURI_INTERNALS__?: unknown };

/** Spec 138b R2: a setting's preview, `kind` `setting` and the value as the operator typed it (one TOML value). */
export type RatifyPreviewArg = { kind: 'setting'; target: string; proposed: string };
/** Spec 152: what the app offers for a host; removing one stays at a terminal. */
export type ConnectAction = 'connect' | 'update';
export type ConnectRunArg = { host: string; action: ConnectAction; plan_blake3: string; phrase: string; nonce: string };
/** Spec 138b R2: an apply, the preview's id and the daemon's hash, with the drawn preview's nonce. */
export type RatifyApplyArg = { preview_id: string; hash: string; nonce: string };

/**
 * The bridge as every screen sees it (spec 138a §2.2 item 7, AC-5): every string of what the daemon sends (its state, events,
 * reads, the encyclopedia, the knowledge base, the lists of daemons and workspaces) has its bidirectional and control characters
 * escaped before any view draws it. The cards are the exception: the card view draws each hidden character as a mark of its own
 * (`inert.ts`, `visible`), from the text the hash covers. Calls the window makes are passed on unchanged.
 */
export function inertBridge(b: Bridge): Bridge {
  // A row the app cache holds only as a placeholder gets the private words where its title and body would be (spec 138a §14.2 item 4).
  const clean = <T,>(p: Promise<T>): Promise<T> => p.then(escapeDeep).then(withPlaceholders);
  return {
    ...b,
    info: () => clean(b.info()),
    ...(b.cached ? { cached: (m?: string) => clean(b.cached!(m)) } : {}),
    state: (m) => clean(b.state(m)),
    snapshot: (m) => clean(b.snapshot(m)),
    session: (m) => clean(b.session(m)),
    ...(b.usage ? { usage: (m?: string) => clean(b.usage!(m)) } : {}),
    kb: (t) => clean(b.kb(t)),
    ency: (r, a) => clean(b.ency(r, a)),
    request: (w, a) => clean(b.request(w, a)),
    owed: (m) => clean(b.owed(m)),
    org: () => clean(b.org()),
    settings: (m) => clean(b.settings(m)),
    researchRunning: (m) => clean(b.researchRunning(m)),
    councils: (m) => clean(b.councils(m)),
    councilEstimate: (seats) => clean(b.councilEstimate(seats)),
    // Spec 138b R2: a preview's diff and lines are config text, escaped as every read is; its id and hash are hex and pass unchanged.
    ...(b.connectPlan ? { connectPlan: (h: string, a: ConnectAction) => clean(b.connectPlan!(h, a)) } : {}),
    ...(b.connectRun ? { connectRun: (a: ConnectRunArg) => clean(b.connectRun!(a)) } : {}),
    ...(b.connectStatus ? { connectStatus: () => clean(b.connectStatus!()) } : {}),
    ...(b.ratifyPreview ? { ratifyPreview: (a: RatifyPreviewArg) => clean(b.ratifyPreview!(a)) } : {}),
    // Spec 138b K1b: a source card's claims, untrusted text, escaped as every other read is (the claims view escapes them again).
    ...(b.sourceClaims ? { sourceClaims: (h: string, c?: string | null) => clean(b.sourceClaims!(h, c)) } : {}),
    privy: (r, m) => clean(b.privy(r, m)),
    // Spec 138b K3: an address whose host the operator rejected is opened only once the operator said so in the window's one
    // confirmation (`blocked.ts`, `openChecked`); any other goes to `open_url` as before, which keeps its own checks.
    ...(b.openUrl ? { openUrl: (url: string) => openChecked(url, (u, t) => b.openUrl!(u, t), b.openAsk ? (u) => b.openAsk!(u) : undefined) } : {}),
    // Spec 138a-A1: a window move carries nothing to the view, only that it happened.
    ...(b.onMove ? { onMove: (f: () => void) => b.onMove!(() => f()) } : {}),
    daemons: (s) => clean(b.daemons(s)),
    projects: (s, o) => clean(b.projects(s, o)),
    openProject: (k, s) => clean(b.openProject(k, s)),
    ...(b.stopEverything ? { stopEverything: (k: string) => clean(b.stopEverything!(k)) } : {}),
    needs: () => b.needs().then(needsOf),
    // Spec 138a §2.4: focus, the 30-second needs-you total (counts only, read again as counts) and the cards read while the window
    // was out of sight (the same read as `approvals`, the cards' exception above) reach the window too.
    subscribe: (l) => b.subscribe({
      event: (e, from) => l.event(escapeDeep(e), from), conn: (c) => l.conn(escapeDeep(c)), resync: () => l.resync(),
      focus: () => l.focus?.(), needs: (n) => l.needs?.(needsOf(n)), approvals: (list, from) => l.approvals?.(list, from),
      // Spec 138b P7: live text is escaped where it is drawn, over everything shown at once (`live.ts`, `LiveReply`), so a mark split
      // across two frames is still caught.
      frame: (f, from) => l.frame?.(f, from),
    }),
  };
}

/** The reads of `workRead` that answer for a mission; `rules` and `held` are the workspace's. */
const READS_OF_MISSION: ReadonlySet<string> = new Set(['handoffs', 'handoff', 'missions', 'context', 'timeline']);
/** The drawn items whose ids name no mission, and that the bridge reads again in one before it issues their nonce. */
const ITEM_OF_MISSION = /^(?:council|handoff|provisional):/;

/** The acts of `workAct` that start work. */
const WORK_ACTS: ReadonlySet<string> = new Set(['resume', 'new_session', 'recovery_resume']);
/** The reads the daemon also holds to the project named (`src-tauri/src/work.rs`, `OF_PROJECT`). */
const READS_OF_PROJECT: ReadonlySet<string> = new Set(['handoffs', 'handoff', 'context', 'missions', 'timeline']);
/** Those whose answer is the project's in every conversation: History, the missions, and the handoffs (spec 138b §21.2 item 6). */
const LISTS_OF_PROJECT: ReadonlySet<string> = new Set(['missions', 'timeline']);
const HANDOFF_READS: ReadonlySet<string> = new Set(['handoffs', 'handoff']);

/** Where a screen was drawn: the project that is open, and why nothing new is started there, if so (spec 138b §21.2 items 2, 4 and 7). A
 * conversation of `no_project` is read beside the open project, which it does not belong to. `key`: this app's own name, for `no_control`. */
export type Place = { project?: string | null; readOnly?: ReadOnly | null; key?: string | null };

/**
 * `b` in `mission`, the mission drawn on the screen that holds it (spec 138b §21.2 item 1): every read and act that concerns a mission
 * names it, and an act that starts work names its project too. Both are fixed when the screen is drawn, so an act sent after another was
 * opened still goes where it was drawn, or is refused; and another mission is another bridge, so what a screen read of the last one is read
 * again. An argument that names its own mission (a card's, a mission's row) keeps it. With nothing drawn there is nothing to name.
 */
export function inMission(b: Bridge, mission: string, { project, readOnly, key }: Place = {}): Bridge {
  if (!mission && !readOnly) return b;
  const item = (i: NonceItem): NonceItem => ('id' in i && ITEM_OF_MISSION.test(i.id) ? { mission, ...i } : i);
  const of = project ? { project_id: project } : {};
  const no = <T,>(): Promise<T> => Promise.reject(new Error(readOnlyWords(readOnly!, key)));
  // The handoffs are the open project's, whatever conversation is read: named alone where the conversation is not one of its own.
  const own = !!mission && readOnly !== 'no_project';
  const place = (what: string) => (HANDOFF_READS.has(what) ? { ...(mission && (own || !project) ? { mission } : {}), ...of } : { ...(mission ? { mission } : {}), ...(LISTS_OF_PROJECT.has(what) || (own && READS_OF_PROJECT.has(what)) ? of : {}) });
  const workRead: Bridge['workRead'] = (what, arg) => b.workRead(what, READS_OF_MISSION.has(what) ? { ...place(what), ...arg } : arg);
  const acts = {
    request: (what: AskWhat, arg: AskArg) => (readOnly && NEW_WORK.has(what) ? no<Asked>() : b.request(what, mission && ofMission(what, arg) ? { mission, ...(NEW_WORK.has(what) ? of : {}), ...arg } : arg)),
    workAct: (arg: Parameters<Bridge['workAct']>[0]) => (readOnly && WORK_ACTS.has(arg.act) ? no<unknown>() : b.workAct(mission ? { ...(arg.act === 'resume' || arg.act === 'decisions_review' ? { mission_id: mission } : {}), ...(WORK_ACTS.has(arg.act) ? of : {}), ...arg } : arg)),
  };
  if (!mission) return { ...b, ...acts, workRead };
  return {
    ...b,
    ...acts,
    state: () => b.state(mission),
    snapshot: () => b.snapshot(mission),
    session: () => b.session(mission),
    ...(b.usage ? { usage: () => b.usage!(mission) } : {}),
    owed: () => b.owed(mission),
    settings: () => b.settings(mission),
    researchRunning: () => b.researchRunning(mission),
    councils: () => b.councils(mission),
    workRead,
    privy: (read, m) => b.privy(read, m || mission),
    nonce: (i) => b.nonce(item(i)),
    guardRearm: (i) => b.guardRearm(item(i)),
  };
}

export async function openBridge(): Promise<Bridge> {
  if (typeof window !== 'undefined' && (window as TauriWindow).__TAURI_INTERNALS__) {
    const { appBridge } = await import('./bridge-app.ts');
    return inertBridge(appBridge());
  }
  return inertBridge(await fixtureBridge());
}
