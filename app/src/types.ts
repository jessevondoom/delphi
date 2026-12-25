// What the daemon and its CLI send (spec 111 §3). Every field the app does not use is left out; nothing here is the app's own table.

/** One role's look, from the avatar library (`avatar::ui_spec`), by way of `delphi daemon where`. */
export type AvatarRole = {
  chassis: string;
  chassis_light?: string;
  /** The fill on a light surface: chips, bars. Absent from a `delphi` that predates it. */
  chassis_light_fill?: string;
  /** Per activity: the three cells between the brackets, and which of them is the mouth (the rest are eyes). */
  badge: Record<string, { cells: string; mouth: number | null }>;
  blink_steps?: string[];
  /** The console's mascot (crown, its colour, a seven-cell face row per activity): sent for `ui/` until spec 146 R1; the app is badge-only and draws none. */
  crown?: string;
  crown_rgb?: string;
  mascot?: Record<string, string>;
  alert_eye?: { dark: string; light: string };
};
export type AvatarSpec = { version: number; eye: { dark: string; light: string }; roles: Record<string, AvatarRole> };

/** `delphi daemon where`: where the sockets are and how roles look. No token is in it. */
export type Info = {
  narrator_socket?: string;
  workspace?: string;
  workspace_name?: string;
  version?: string;
  home?: string;
  roles: Record<string, { name: string; chassis: string; face: string }>;
  avatar?: AvatarSpec;
  /** The active theme's name pool: slot to the name and face a one-off agent wears. */
  pool?: Record<string, { name: string; face: string }>;
  projects?: { name: string; root: string; home: boolean }[];
  /** The operator asked for still motion where the window cannot see it (`DELPHI_REDUCE_MOTION=1`, `NO_COLOR`); the app's bridge says. */
  reduce_motion?: boolean;
};

export type Tokens = { input: number; cache_read: number; cache_write: number; output: number; thinking: number };
export type AgentRow = { role: string; state: string; task_id: string; endpoint: string; tier: string; model: string; tokens: Tokens; cost_usd: number; calls: number };
export type Node = {
  id: string; role: string; parent: string | null; depth: number; task_id: string; state: string; waiting?: string;
  endpoint?: string; model?: string; pool_slot?: string; label?: string; started_ms: number; ended_ms: number | null; after: string[];
};
/** `started_ms`, `ended_ms` and `tokens` come from a daemon with spec 138a L1's fields; an older one leaves them out. */
/** `output_blake3`: the daemon's hash of `output` as sent, what a pin of the reply is bound to (spec 138b P4a); absent from an older daemon. */
export type Task = { id: string; flow: string; prompt: string; status: string; output?: string; output_blake3?: string; session?: string; tokens?: Tokens; started_ms?: number; ended_ms?: number | null };
export type Change = { session: string; at_ms: number; role: string; task: string; summary: string; files: string[] };
export type Council = {
  task_id: string; proposition: string; seats: { role: string; family: string }[]; homogeneous: boolean; phase: string;
  stances: { role: string; answered: boolean; text: string }[];
  critiques: { role: string; recommendation: string; concur: boolean | null; findings: [string, string][]; text: string }[];
  escalation: string | null; path: string; unresolved: [string, string, string][]; options: [string, string[]][];
  synthesis: string; lenses: [string, string][]; lens_note: string;
  /** The daemon's hash of the verdict (spec 138b P2): what a follow is bound to. Absent from an older daemon, and before the verdict. */
  verdict_blake3?: string;
  /** Spec 138b §19.6 (V3), absent from an older daemon: when it was convened, the ruling's one-line decision, its recorded next steps as
   * (option or "", role, objective), and the first choice recorded for it and where. */
  started_ms?: number; decision?: string; next?: [string, string, string][];
  chosen?: { by: 'console' | 'app' | 'host'; option: string; at_ms: number } | null;
};

/** `observe.state`: the daemon's folded picture of a mission. */
export type OState = {
  mission_id?: string;
  agents: Record<string, AgentRow>;
  nodes: Record<string, Node>;
  tasks: Record<string, Task>;
  councils: Council[];
  builds?: { task_id: string; branch: string; sha: string; merge: string }[];
  changes?: Change[];
  approvals?: Record<string, { role: string; summary: string; since_ms: number; task_id?: string }>;
  since_you?: { since_ms: number; changes: number; done: number; failed: number; approvals: number };
  sessions?: { id: string; reason: string; started_ms: number; turns: number }[];
  providers?: { endpoint: string; family: string; models: number; cooling: number; out: number; back_ms: number | null }[];
  pending_proposals?: number;
  /** Why the app starts no work here (spec 138b §21.2 items 4 and 7; `readOnlyOf`): null where it does, absent from an older daemon. */
  read_only?: 'no_project' | 'outside_app' | null;
  /** What Stop all stops from here (spec 138b §22.1 item 4; `stopAllOf`): null where it is not offered, absent from an older daemon. */
  stop_all?: { project_id: string | null; tasks: number; unplaced?: number } | null;
};

/** The project a waiting card is of (spec 138b §21.2 item 5): null for none, absent from a daemon that does not say. `name` is null for one
 * Delphi has no record of now; `under` is what tells it from another of the same name. */
export type CardProject = { name: string | null; under: string | null; /** The mission's own record of its project cannot be read. */ unread?: true };
export type Placed = { project?: CardProject | null };

/** A persisted event, as `observe.snapshot` lists them and as an `event` notification carries one. */
export type Envelope = {
  type: string; timestamp: string; seq?: number; mission_id?: string; task_id?: string; span_id?: string; agent?: string;
  pool_slot?: string; round?: number; payload: Record<string, unknown>;
};

/**
 * `paired`: the short name of the key this window proved (spec 120), when it is attached on the app socket; `grants`: what
 * that key holds; `unpaired_because`: why a window that has a key, or was handed a ticket, is reading without one;
 * `pair_code`: the code this window asked its operator to type at a terminal (spec 120 §13.1), while the request waits;
 * `methods`: the `app.*` methods the key's grants reach on this daemon, as its `app.hello` named them, in the window's words (`answer`, `task.cancel`; spec 138b §2.5 H3 item 1),
 * absent from a daemon that predates the list; `epoch`: which attachment this is, a new number each time the bridge attaches (so a
 * reconnect is seen even when `connected` is drawn true both before and after it).
 */
export type Conn = { connected: boolean; detail: string; paired?: string | null; grants?: string[]; methods?: string[]; unpaired_because?: string; pair_code?: string; epoch?: number; /** The Delphi this window was attached to is not there any more, and the bridge no longer looks for it (spec 151 §14.6 item 6). */ gone?: 'stopped' | 'crashed'; /** What went wrong, in the program's own words: for Details only. */ technical?: string };
