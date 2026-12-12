// The pointers cited into the composer (spec 138b §2.2 P4b item 4, row 49), held by the window above the views: "Cite in prompt" adds
// one through `citeResult` and `addCite` (the pointer form checked, once each, at most `CITES_MAX`), a chip's × or a sent turn removes
// them, a workspace switch clears them. `onCite` answers what it did, so the button says it.
import { useState } from 'react';
import { addCite, citeResult, type CiteResult } from './compose.ts';

export function useCites(): { cites: string[]; onCite: (p: string) => CiteResult; uncite: (p: string | null) => void } {
  const [cites, setCites] = useState<string[]>([]);
  const onCite = (p: string): CiteResult => {
    const r = citeResult(cites, p);
    if (r === 'added') setCites((c) => addCite(c, p));
    return r;
  };
  const uncite = (p: string | null) => setCites((c) => (p === null ? [] : c.filter((x) => x !== p)));
  return { cites, onCite, uncite };
}
