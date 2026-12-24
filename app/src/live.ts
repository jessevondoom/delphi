// A reply as it is written (spec 138b §2.2 P7, row 3, AC-4): the text of a running task's `delta.frame`s from `events.subscribe`,
// shown under its row in the Work view. Pure, but for the draw gate, which is given its clock by the caller (`App.tsx`); the Work
// view and `work.ts` keep no clock of their own.
//
// The text is an agent's, never the operator's: it is kept as it came and drawn as one text node, with its bidirectional, control
// and hidden characters escaped over the whole of what is shown at the time it is drawn (`escapeHidden`), never as markup or a
// link, and nothing here calls a command. It is appended only, its head dropped past `LIVE_MAX` characters with a count of what
// was dropped, and given up for the finished reply when the task ends. Reasoning (`thinking`) is never kept.
import type { Envelope, OState } from './types.ts';

/** The most a reply as it is written keeps, in characters (UTF-16 code units, never splitting a pair): its last ones. */
export const LIVE_MAX = 20_000;
/** Under reduce motion, at most one draw in this many milliseconds; otherwise at most one per animation frame. */
export const STILL_MS = 100;
/** Text held for a span whose task is not known yet is bounded the same way; at most this many such spans are held. */
const HELD_SPANS = 64;

/** What is shown of a reply: its last characters, and how many came before them. */
export type Live = { text: string; dropped: number };
/** A task's live text and whether the task has ended (its text then gives way to the finished reply). */
export type LiveEntry = Live & { ended: boolean };

/** `live` with `add` appended: what is kept never changes but by losing its head past [`LIVE_MAX`]; the count of what was lost grows. */
export function appended(live: Live | undefined, add: string): Live {
  const all = (live?.text ?? '') + add;
  const before = live?.dropped ?? 0;
  if (all.length <= LIVE_MAX) return { text: all, dropped: before };
  let cut = all.length - LIVE_MAX;
  // Never start on the second half of a surrogate pair.
  const c = all.charCodeAt(cut);
  if (c >= 0xdc00 && c <= 0xdfff) cut += 1;
  return { text: all.slice(cut), dropped: before + cut };
}

/** The marker over text whose head was dropped. */
export const droppedWords = (n: number): string => `${n.toLocaleString('en')} earlier character${n === 1 ? '' : 's'} not shown`;

/** The written text of each span of a `delta.frame`'s parameters, in the daemon's key order as the console folds it; reasoning and
 * anything not of the daemon's shape are left out. */
export function frameTexts(params: unknown): [string, string][] {
  const spans = (params as { spans?: unknown } | null)?.spans;
  if (!spans || typeof spans !== 'object' || Array.isArray(spans)) return [];
  const all = spans as Record<string, unknown>;
  return Object.keys(all).sort().flatMap((k): [string, string][] => {
    const t = (all[k] as { text?: unknown } | null)?.text;
    return typeof t === 'string' && t ? [[k, t]] : [];
  });
}

/** The mission a frame's text is of (spec 138b §22.1 item 1), or `''` from an older daemon, which names none. */
const missionOf = (params: unknown): string => {
  const m = (params as { mission_id?: unknown } | null)?.mission_id;
  return typeof m === 'string' ? m : '';
};
/** Span ids are counted per mission and repeat, so what is kept of a span is kept under both. */
const keyOf = (mission: string, span: string): string => `${mission}\0${span}`;

const ENDED = new Set(['done', 'failed', 'cancelled', 'escalated']);

/**
 * The live text of the tasks of the mission the window shows. A frame names spans; a span's task is learned from `dag.node.added`
 * and from the state's nodes, and text of a span not yet known is held (bounded) until it is. A task the state reports ended keeps
 * its entry, marked ended, and takes no more text: late frames are dropped. `clear` forgets everything: on a workspace switch, and
 * when the state names another mission.
 *
 * A frame names its mission, and only the shown mission's is kept. Until the first read of the state says which that is, each
 * mission's text is held apart and none is drawn; that read drops the others'. A frame that names none is from an older daemon and is
 * drawn as it comes.
 */
export class LiveText {
  private tasks = new Map<string, LiveEntry>();
  private spans = new Map<string, string>();
  private held = new Map<string, Live>();
  private mission: string | undefined = undefined;

  clear(): void {
    this.tasks.clear();
    this.spans.clear();
    this.held.clear();
    this.mission = undefined;
  }

  /** A span of `mission` belongs to a task. Text held for it moves to the task, once its mission is the one shown. Returns whether
   * anything shown changed. */
  learn(span: string, task: string, mission = ''): boolean {
    if (!span || !task || !this.mayBeShown(mission)) return false;
    let changed = false;
    // Under no mission too, for the frames of an older daemon, whose events and state name one.
    for (const m of new Set([mission, ''])) {
      const key = keyOf(m, span);
      this.spans.set(key, task);
      const held = this.held.get(key);
      if (!held || !this.isShown(m)) continue;
      this.held.delete(key);
      changed = this.add(task, held.text, held.dropped) || changed;
    }
    return changed;
  }

  /** One `delta.frame`: its text appended to each span's task, or left out if it is another mission's. Returns whether anything shown
   * changed. */
  frame(params: unknown): boolean {
    const mission = missionOf(params);
    if (!this.mayBeShown(mission)) return false;
    let changed = false;
    for (const [span, text] of frameTexts(params)) {
      const key = keyOf(mission, span);
      const task = this.isShown(mission) ? this.spans.get(key) : undefined;
      if (task) changed = this.add(task, text, 0) || changed;
      else if (this.held.has(key) || this.held.size < HELD_SPANS) this.held.set(key, appended(this.held.get(key), text));
    }
    return changed;
  }

  /** A persisted event: a node added names its span's task. */
  event(e: Envelope): boolean {
    if (e.type !== 'dag.node.added' || typeof e.task_id !== 'string') return false;
    const node = e.payload?.node_id;
    return typeof node === 'string' ? this.learn(node, e.task_id, e.mission_id) : false;
  }

  /** A read of the state: another mission clears everything; nodes name their tasks; a task that ended takes no more text. */
  sync(state: OState | null): boolean {
    if (!state) return false;
    let changed = false;
    // The first read after a clear learns the mission: of the text that came before it, only that mission's is kept (and an older
    // daemon's, which names none and is of the mission just attached).
    if (this.mission !== undefined && state.mission_id !== this.mission) {
      changed = this.tasks.size > 0;
      this.clear();
    }
    if (this.mission === undefined) {
      this.mission = state.mission_id;
      changed = this.settle() || changed;
    }
    for (const [id, n] of Object.entries(state.nodes ?? {})) changed = this.learn(id, n.task_id, state.mission_id) || changed;
    for (const t of Object.values(state.tasks ?? {})) {
      const e = this.tasks.get(t.id);
      if (e && !e.ended && (ENDED.has(t.status) || !!t.ended_ms)) {
        this.tasks.set(t.id, { ...e, ended: true });
        changed = true;
      }
    }
    return changed;
  }

  /** What each task shows now: a copy, so a view drawn from it never changes under it. */
  shown(): Map<string, LiveEntry> {
    return new Map(this.tasks);
  }

  /** Whether text of `mission` is drawn: it is the mission shown, or an older daemon's that names none. */
  private isShown(mission: string): boolean {
    return !mission || mission === this.mission;
  }

  /** Whether it is, or may turn out to be: before the first read any mission may. */
  private mayBeShown(mission: string): boolean {
    return this.mission === undefined || this.isShown(mission);
  }

  /** The mission has just been learned: what is another's is dropped, and text held for a span whose task is known moves to it. */
  private settle(): boolean {
    let changed = false;
    const shown = (key: string) => this.isShown(key.slice(0, key.indexOf('\0')));
    for (const key of [...this.spans.keys()]) if (!shown(key)) this.spans.delete(key);
    for (const [key, held] of [...this.held]) {
      const task = this.spans.get(key);
      if (shown(key) && !task) continue;
      this.held.delete(key);
      if (shown(key) && task) changed = this.add(task, held.text, held.dropped) || changed;
    }
    return changed;
  }

  private add(task: string, text: string, dropped: number): boolean {
    const e = this.tasks.get(task);
    if (e?.ended) return false;
    const next = appended(e, text);
    this.tasks.set(task, { ...next, dropped: next.dropped + dropped, ended: false });
    return true;
  }
}

/** The clock the draw gate is given: the window's animation frame (absent: none) and a timer, and the time now. */
export type DrawClock = { frame?: (cb: () => void) => void; later: (cb: () => void, ms: number) => void; now: () => number };

/**
 * At most one draw per animation frame, and under reduce motion (`still()`, read at each request) at most one every [`STILL_MS`]:
 * requests made while a draw is waiting are folded into it. Nothing moves between draws: there is no caret and no animation.
 * `stop` drops a waiting draw (a workspace switch, the window closing).
 */
export function drawGate(draw: () => void, still: () => boolean, clock: DrawClock) {
  let waiting = false;
  let last = Number.NEGATIVE_INFINITY;
  let gen = 0;
  const run = (g: number) => () => {
    if (g !== gen) return;
    waiting = false;
    last = clock.now();
    draw();
  };
  return {
    request(): void {
      if (waiting) return;
      waiting = true;
      if (still() || !clock.frame) clock.later(run(gen), Math.max(0, last + STILL_MS - clock.now()));
      else clock.frame(run(gen));
    },
    stop(): void {
      gen += 1;
      waiting = false;
    },
  };
}
