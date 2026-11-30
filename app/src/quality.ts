// The golden set's retrieval-quality history (spec 140 §2.6 item 6, slice H), as the daemon's ledger holds it, and what the
// knowledge view's "Retrieval quality" panel makes of it. Pure: the screen draws, the tests are here.

/** The read: one `kb.get` of the daemon's retrieval service, served to the operator's view only. */
export const EVAL_HISTORY = '/v1/eval/history';

/** One run of a series: numbers and its stamp, never a question. `change` is nDCG@10 against the run before it. */
export type EvalRun = {
  run: string; at: string; trigger: string;
  recall10: number | null; recall20: number | null; ndcg10: number | null; change: number | null; mrr: number | null;
  p50_ms: number | null; p95_ms: number | null; vector_leg: number | null;
};
/** One series: a set version on one path in one view (spec 140 §2.6 item 2, §10). `runs` is oldest first. */
export type EvalSeries = { set: number; path: string; view: string; name: string; trend: string; runs_total: number; runs: EvalRun[] };
export type EvalHistory = { series: EvalSeries[]; unreadable: number };

/** The two views of every run (spec 140 §10): what an acting role's default search finds, and what a reading role's finds. */
export const VIEWS = ['default', 'reading'] as const;
export type View = (typeof VIEWS)[number];
/** What each view is, in a line for the screen. */
export const VIEW_WORDS: Record<View, string> = {
  default: 'an acting role’s default search: held text is left out',
  reading: 'a reading role’s search: held text is admitted',
};

const num = (x: unknown): number | null => (typeof x === 'number' && Number.isFinite(x) ? x : null);
const str = (x: unknown): string => (typeof x === 'string' ? x : '');

/** The daemon's body, read defensively: anything that is not a series of the right shape is left out, never guessed at. */
export function parseHistory(body: unknown): EvalHistory {
  const b = (body ?? {}) as { series?: unknown; unreadable?: unknown };
  const series: EvalSeries[] = [];
  for (const raw of Array.isArray(b.series) ? b.series : []) {
    const s = raw as Record<string, unknown>;
    const set = num(s.set);
    if (set === null || !str(s.path)) continue;
    const runs: EvalRun[] = (Array.isArray(s.runs) ? s.runs : []).map((r) => {
      const x = r as Record<string, unknown>;
      return {
        run: str(x.run), at: str(x.at), trigger: str(x.trigger),
        recall10: num(x.recall10), recall20: num(x.recall20), ndcg10: num(x.ndcg10), change: num(x.change), mrr: num(x.mrr),
        p50_ms: num(x.p50_ms), p95_ms: num(x.p95_ms), vector_leg: num(x.vector_leg),
      };
    });
    series.push({ set, path: str(s.path), view: str(s.view) || 'default', name: str(s.name), trend: str(s.trend), runs_total: num(s.runs_total) ?? runs.length, runs });
  }
  return { series, unreadable: num(b.unreadable) ?? 0 };
}

/** One row of the panel: a set version on one path, with both views beside each other. */
export type QualityRow = { set: number; path: string; views: Record<View, EvalSeries | null>; gap: number | null };

/** The order the paths are shown in: the service path the agents use first. */
const PATH_ORDER = ['service', 'hybrid', 'lexical'];

/**
 * The panel's rows: the newest set version first, then the service, hybrid and lexical paths, each with its `default` and `reading`
 * series (either may be missing: a run before spec 140 §10 had only `default`). `gap` is the newest reading run's nDCG@10 less the
 * newest default run's: what the reading view finds that the default view leaves out.
 */
export function qualityRows(h: EvalHistory): QualityRow[] {
  const rows = new Map<string, QualityRow>();
  for (const s of h.series) {
    const key = `${s.set}\u0000${s.path}`;
    const row = rows.get(key) ?? { set: s.set, path: s.path, views: { default: null, reading: null }, gap: null };
    if (s.view === 'default' || s.view === 'reading') row.views[s.view] = s;
    rows.set(key, row);
  }
  const rank = (p: string) => { const i = PATH_ORDER.indexOf(p); return i < 0 ? PATH_ORDER.length : i; };
  return [...rows.values()]
    .map((r) => {
      const d = latest(r.views.default)?.ndcg10 ?? null;
      const g = latest(r.views.reading)?.ndcg10 ?? null;
      return { ...r, gap: d !== null && g !== null ? g - d : null };
    })
    .sort((a, b) => b.set - a.set || rank(a.path) - rank(b.path) || a.path.localeCompare(b.path));
}

/** The newest run of a series. */
export const latest = (s: EvalSeries | null): EvalRun | undefined => s?.runs[s.runs.length - 1];

/** A metric as the ledger and `delphi kb eval history` print it: four places, or a dash. */
export const metric = (x: number | null | undefined): string => (x === null || x === undefined ? '-' : x.toFixed(4));
/** A change with its sign, four places, or a dash. */
export const signed = (x: number | null | undefined): string => (x === null || x === undefined ? '-' : `${x >= 0 ? '+' : ''}${x.toFixed(4)}`);
/** Milliseconds, whole. */
export const millis = (x: number | null | undefined): string => (x === null || x === undefined ? '-' : `${Math.round(x)}`);

/** The gap between the views in words, or nothing when one view has no run. */
export function gapWords(gap: number | null): string {
  if (gap === null) return '';
  if (Math.abs(gap) < 0.0005) return 'Both views find the same: no held text changes what is found.';
  return gap > 0
    ? `The reading view scores ${gap.toFixed(4)} higher in nDCG@10: that is what held text adds, and what an acting role’s default search leaves out.`
    : `The default view scores ${(-gap).toFixed(4)} higher in nDCG@10 than the reading view.`;
}

/** The runs of a series, newest first, at most `most` of them. */
export const newestFirst = (s: EvalSeries, most: number): EvalRun[] => s.runs.slice(-most).reverse();
