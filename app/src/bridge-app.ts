// The bridge inside the app (spec 111 §3.2): the Rust side's commands and the notifications it forwards.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Bridge, KbReply, Listener } from './bridge.ts';
import type { DaemonList } from './daemons.ts';
import type { Asked } from './requests.ts';
import type { Opened, ProjectList, Refused } from './projects.ts';
import { needsOf } from './work.ts';
import type { Conn, Envelope, Info, OState } from './types.ts';

/** A command the bridge refused says why in a sentence; the window shows it. */
const said = (e: unknown): never => { throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)); };

export function appBridge(): Bridge {
  return {
    kind: 'app',
    info: () => invoke<Info>('info'),
    // Spec 138a §14.2 item 4: the app cache's first draw (`src-tauri/src/lib.rs`, `cached`).
    cached: (mission) => invoke<unknown>('cached', { mission: mission ?? null }),
    // Spec 138b §21.2 item 1: `mission` is the one the window drew; the bridge checks its form, passes it on and fills in none.
    state: (mission) => invoke<OState>('state', { mission: mission ?? null }),
    snapshot: async (mission) => (await invoke<{ events?: Envelope[] }>('snapshot', { mission: mission ?? null })).events ?? [],
    session: (mission) => invoke<Record<string, unknown>>('session', { mission: mission ?? null }),
    // Specs/151 §11.7 OD-7: the mission's token use (`src-tauri/src/lib.rs`, `usage`).
    usage: (mission) => invoke<unknown>('usage', { mission: mission ?? null }).catch(said),
    needs: async () => needsOf(await invoke<unknown>('needs')),
    kb: (target: string) => invoke<KbReply>('kb', { target }),
    // The bridge names the daemon's method from `read` and builds its parameters from `arg` (`src-tauri/src/ency.rs`).
    ency: (read, arg) => invoke<unknown>('encyclopedia', { read, arg: arg ?? {} }).catch(said),
    // The bridge names the daemon's method from `what` and builds its parameters from `arg`'s known fields (`src-tauri/src/ask.rs`).
    request: (what, arg) => invoke<Asked>('request', { what, arg }).catch(said),
    approvals: () => invoke<unknown>('approvals').catch(said),
    // Spec 138b K1: the open source cards, a paired read (`src-tauri/src/lib.rs`, `source_cards`).
    sourceCards: () => invoke<unknown>('source_cards').catch(said),
    // Spec 138b K1b: an open source card's claims, a page at a time; the bridge checks the host and the cursor (`src-tauri/src/bridge.rs`, `claims_params`).
    sourceClaims: (host, cursor) => invoke<unknown>('source_claims', { host, cursor: cursor ?? null }).catch(said),
    // Spec 138b K3: the hosts the operator rejected, a paired read (`src-tauri/src/lib.rs`, `sources_blocked`).
    sourcesBlocked: () => invoke<unknown>('sources_blocked').catch(said),
    // Spec 138b P1: the owed list (`read`) and the private reads (`private`); the bridge names the daemon's method (`src-tauri/src/lib.rs`).
    owed: (mission) => invoke<unknown>('owed', { mission: mission ?? null }).catch(said),
    // The mission is the one the window shows; the bridge checks its form and sends nothing else (`src-tauri/src/bridge.rs`, `mission_param`).
    privy: (read, mission) => invoke<unknown>('private_read', { read, mission: mission || null }).catch(said),
    // The card's ids, the answer and a typed reason; the bridge checks each field's shape (`src-tauri/src/answer.rs`).
    answer: (arg) => invoke<unknown>('answer', { arg }).catch(said),
    // Spec 138b P2: one decision's body (a private read; the bridge checks the id's and the mission's form) and its answer, with the
    // decision's nonce (`src-tauri/src/lib.rs`, `decision` and `decide`; `src-tauri/src/answer.rs`, `decision_params`).
    decision: (id, mission) => invoke<unknown>('decision', { id, mission: mission || null }).catch(said),
    decide: (arg) => invoke<unknown>('decide', { arg }).catch(said),
    // Spec 138b §19.5 item 6: the kind and the role only; the Rust side checks their forms and writes the words (`answer::notice_words`).
    notify: (n) => invoke<void>('notify', { kind: n.kind, role: n.role }).catch(() => {}),
    // Spec 138b P4a: the export (the bridge asks the daemon for it and writes the file) and the pin, each with its nonce
    // (`src-tauri/src/lib.rs`, `export_mission` and `pin`; `src-tauri/src/export.rs`).
    exportMission: (arg) => invoke<string>('export_mission', { arg }).catch(said),
    pin: (arg) => invoke<unknown>('pin', { arg }).catch(said),
    // Spec 138b P4b: a reply's save with its nonce, or a dropped file's by its token; the bridge resolves the token to the path it kept
    // (`src-tauri/src/lib.rs`, `kb_save`; `src-tauri/src/drop.rs`).
    kbSave: (arg) => invoke<unknown>('kb_save', { arg }).catch(said),
    // Spec 138b P3: reads by a fixed word and acts by a fixed act; the bridge builds the daemon's parameters from the ids and hashes
    // alone and spends the act's nonce first (`src-tauri/src/work.rs`, `src-tauri/src/lib.rs`, `work_read` and `work_act`).
    workRead: (what, arg) => invoke<unknown>('work_read', { what, arg: arg ?? {} }).catch(said),
    workAct: (arg) => invoke<unknown>('work_act', { arg }).catch(said),
    // Spec 138b P7: `org.view` (`read`), by the fixed word `org` (`src-tauri/src/work.rs`, `read_params`).
    org: () => invoke<unknown>('work_read', { what: 'org', arg: {} }).catch(said),
    // Spec 138b §18.2 P8: `app.settings_get` (`read`), by the fixed word `settings` (`src-tauri/src/work.rs`, `read_params`).
    settings: (mission) => invoke<unknown>('work_read', { what: 'settings', arg: mission ? { mission } : {} }).catch(said),
    // Spec 138b §18.2 P9: `app.research_running` (`read`), by the fixed word `research_running`; no topic.
    researchRunning: (mission) => invoke<unknown>('work_read', { what: 'research_running', arg: mission ? { mission } : {} }).catch(said),
    // Spec 138b §19.6 (V3): `app.councils_list` and `app.council_estimate` (`read`), by the fixed words `councils` and `council_estimate`;
    // the estimate sends role ids only (`src-tauri/src/work.rs`, `read_params`).
    councils: (mission) => invoke<unknown>('work_read', { what: 'councils', arg: mission ? { mission } : {} }).catch(said),
    councilEstimate: (seats) => invoke<unknown>('work_read', { what: 'council_estimate', arg: seats ? { seats: [...seats] } : {} }).catch(said),
    // Spec 138b §19.9 (R2): a setting's preview, and its apply with the drawn preview's nonce (`src-tauri/src/ratify.rs`).
    ratifyPreview: (arg) => invoke<unknown>('ratify_preview', { arg }).catch(said),
    ratifyApply: (arg) => invoke<unknown>('ratify_apply', { arg }).catch(said),
    // Spec 152: what connecting or updating a host would do (`read`), and running it with its nonce (`control`), by a fixed word each
    // (`src-tauri/src/work.rs`).
    connectPlan: (host, action) => invoke<unknown>('work_read', { what: 'connect_plan', arg: { host, action } }).catch(said),
    connectRun: (arg) => invoke<unknown>('work_act', { arg: { act: 'connect_run', ...arg } }).catch(said),
    connectStatus: () => invoke<unknown>('work_read', { what: 'connect_status', arg: {} }).catch(said),
    // Spec 138b §2.5 H2: the nonce of a drawn item, kept and checked by the bridge (`src-tauri/src/nonce.rs`).
    nonce: (item) => invoke<string>('nonce', { item }).catch(said),
    guardRearm: (item) => invoke<string>('guard_rearm', { item }).catch(said),
    marks: () => invoke<unknown>('marks_load').catch(said),
    saveMarks: (marks) => invoke<void>('marks_save', { marks }).catch(said),
    // The Rust side reads the page again and acts on the daemon's decision (spec 141 §2.4; `src-tauri/src/sink.rs`).
    exportPage: (name, text, page, confirmed) => invoke<string>('export_page', { name, text, slug: page.slug, version: page.version ?? null, confirmed }).catch(said),
    print: (page, confirmed) => invoke<void>('print_page', { slug: page.slug, version: page.version ?? null, confirmed }).catch(said),
    reveal: (path: string) => invoke<void>('reveal', { path }),
    open: (path: string) => invoke<void>('open_file', { path }),
    // Spec 138b K3: with the token of the question when one was asked; a refusal that asks is passed on as its sentence (`blocked.ts`).
    openUrl: (url: string, token?: string | null) => invoke<void>('open_url', { url, token: token ?? null }).catch(said),
    openAsk: (url: string) => invoke<string>('open_ask', { url }).catch(said),
    // The bridge reads the run folder; nothing here picks one of them (`src-tauri/src/bridge.rs`).
    daemons: (summaries) => invoke<DaemonList>('daemons', { summaries }).catch(said),
    // Spec 151 §14.6: the list, a pick by its line's key alone (the folder, the workspace, the program and the key are the bridge's), and
    // showing what was opened (`src-tauri/src/projects.rs`, `opening.rs`).
    projects: (summaries, open) => invoke<ProjectList>('projects', { summaries, open: open ?? null }).catch(said),
    openProject: (key, start) => invoke<Opened | Refused>('open_project', { key, start }).catch(said),
    showProject: (key, name, pick) => invoke<boolean>('show_project', { key, name, pick }).catch(said),
    stopEverything: (key) => invoke<unknown>('stop_everything', { key }).catch(said),
    // Spec 138a-A1 §12.2 item 6: the framework emits `tauri://move` to the window on every move; the answer buttons wait again.
    onMove: (f) => {
      // A refused or failed listen is caught at once, so it never surfaces as an unhandled rejection (red-team read of #1128, P2-4).
      const p = listen('tauri://move', () => f()).catch(() => null);
      return () => void p.then((off) => off?.());
    },
    subscribe(l: Listener) {
      const offs = [
        // Each batch is tagged with the daemon it came from (spec 136 §3.4 item 7).
        listen<{ daemon: string; events: Envelope[] }>('delphi://events', (m) => m.payload.events.forEach((e) => l.event(e, m.payload.daemon))),
        // Spec 138b P7: a live text frame, tagged with its daemon as a batch of events is.
        listen<{ daemon: string; frame: unknown }>('delphi://frame', (m) => l.frame?.(m.payload.frame, m.payload.daemon)),
        listen<Conn>('delphi://conn', (m) => l.conn(m.payload)),
        listen('delphi://resync', () => l.resync()),
        // Spec 138a §2.4: the window came to the front; the 30-second needs-you total; the cards read while it was out of sight.
        listen('delphi://focus', () => l.focus?.()),
        listen<unknown>('delphi://needs', (m) => l.needs?.(needsOf(m.payload))),
        listen<{ daemon?: unknown; cards?: unknown } | null>('delphi://approvals', (m) => { if (typeof m.payload?.daemon === 'string') l.approvals?.(m.payload.cards, m.payload.daemon); }),
        // Spec 138b P4b: what the bridge took from a native drop (tokens, names, sizes; never a path).
        listen<unknown>('delphi://drop', (m) => l.drop?.(m.payload)),
      ];
      // The bridge may have attached before the window listened: ask where it stands.
      void invoke<Conn>('conn').then((c) => l.conn(c)).catch(() => {});
      return () => offs.forEach((p) => void p.then((off) => off()));
    },
  };
}
