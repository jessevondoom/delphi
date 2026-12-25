// What stands between the screens and the bridge while projects are switched (spec 151 §14.6, spec 138b §21.2): an act is sent only while
// the open project is open at its Delphi, and one that was sent is known until it is answered, so the window does not leave that Delphi
// before it arrived. A read needs none of this: what it brings for a project left behind is dropped where it is taken.
import type { Bridge } from './bridge.ts';
import { NEW_WORK } from './requests.ts';

/** Said when an act is not sent. The views know its first words (`card.ts`). */
export const NOT_SENT = 'not connected to Delphi: nothing was sent';

const ACTS = ['request', 'answer', 'decide', 'exportMission', 'pin', 'kbSave', 'workAct', 'ratifyApply', 'connectRun'] as const;
/** One that is this computer's, not a project's, and may take minutes: the window does not wait for it before it opens another project. */
const UNWAITED: ReadonlySet<string> = new Set(['connectRun']);

export type Guard = {
  ready(): boolean;
  /** The acts sent and not answered yet. */
  inFlight: Set<Promise<unknown>>;
  /** Asked when an act that starts work was refused: rejects, with the project's own words when the project is why. */
  why(e: unknown): Promise<never>;
  /** What waits, each with its project's name as the list has it. */
  named<T>(got: T): T;
};

export function guarded(b: Bridge, g: Guard): Bridge {
  const out = { ...b, approvals: () => b.approvals().then(g.named), owed: (m) => b.owed(m).then(g.named), ...(b.sourceCards ? { sourceCards: () => b.sourceCards!().then(g.named) } : {}) } as Bridge;
  for (const k of ACTS) {
    const send = b[k] as ((...a: unknown[]) => Promise<unknown>) | undefined;
    if (!send) continue;
    const act = (...a: unknown[]): Promise<unknown> => {
      if (!g.ready()) return Promise.reject(new Error(NOT_SENT));
      const starts = k === 'request' ? NEW_WORK.has(a[0] as never) : k === 'workAct' && 'project_id' in (a[0] as object);
      const sent = starts ? send(...a).catch(g.why) : send(...a);
      if (UNWAITED.has(k)) return sent;
      const known: Promise<unknown> = sent.then(() => {}, () => {}).finally(() => { g.inFlight.delete(known); });
      g.inFlight.add(known);
      return sent;
    };
    Object.assign(out, { [k]: act });
  }
  return out;
}

/**
 * `b` for the screens of one pick: once another project is shown, nothing a screen of the last one still held (a card's nonce it was
 * waiting for, a click half way) is sent, whichever Delphi now answers.
 */
export function heldTo(b: Bridge, shown: () => boolean): Bridge {
  const out = { ...b };
  for (const k of ACTS) {
    const send = b[k] as ((...a: unknown[]) => Promise<unknown>) | undefined;
    if (send) Object.assign(out, { [k]: (...a: unknown[]) => (shown() ? send(...a) : Promise.reject(new Error(NOT_SENT))) });
  }
  return out;
}
