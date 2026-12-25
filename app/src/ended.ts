// A connect run that ends after its project was left (spec 151 §17.2 item 6): the card that would say how it ended is gone, so the window
// says it in the card's words. Only watches: it sends nothing of its own and changes no answer.
import type { Bridge, ConnectAction } from './bridge.ts';
import { plainError, planOf, ranOf, type ConnectPlan, type Ran } from './connect.ts';

export type Ended = { host: string; action: ConnectAction; ran: Ran; n: number };

/** What is said of a run whose answer never came. */
export const unanswered = (e: unknown, host: string): Ran => ({ ok: false, words: `Delphi did not say that it ran: ${plainError(e)}. Check at a terminal:`, output: '', command: `delphi connect ${host} --status`, left: [], unsure: true });

/** `b`, telling `say` how each run ended whose card is gone by then. `here`: asked as a run is sent; what it returns says whether it was left. */
export function watchedRuns(b: Bridge, here: () => () => boolean, say: (e: Ended) => void): Bridge {
  if (!b.connectPlan || !b.connectRun) return b;
  // The last plan of each choice, by its phrase: what a run printed is read against it.
  const plans = new Map<string, ConnectPlan>();
  let n = 0;
  return {
    ...b,
    connectPlan: (host, action) => b.connectPlan!(host, action).then((r) => { const p = planOf(r, host, action); if (p) plans.set(p.phrase, p); return r; }),
    connectRun: (arg) => {
      const [p, left, sent] = [plans.get(arg.phrase), here(), b.connectRun!(arg)];
      if (p?.plan_blake3 === arg.plan_blake3) void sent.then((r) => ranOf(r, p), (e: unknown) => unanswered(e, p.host)).then((ran) => { if (left()) say({ host: p.host, action: p.action, ran, n: ++n }); });
      return sent;
    },
  };
}
