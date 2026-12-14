// Plain words for the codes the daemon records (spec 138b-A8 §19.3 item 4): no raw error code is shown where a sentence should be.
// `kb_empty` reads "The knowledge base had nothing on this yet". A code this list does not know is left as it is, so nothing is hidden.
// Pure: it maps whole words only, and what it returns is drawn as a text node like the line it came from.

/** The research run's reasons (`crates/delphi-engine/src/research_run.rs`), in this app's words. */
export const PLAIN_CODES: Readonly<Record<string, string>> = {
  kb_empty: 'The knowledge base had nothing on this yet',
  no_results: 'The search found nothing',
  no_search_provider: 'No web search is set up',
  credential_unresolved: "The search's key could not be found",
  search_failed: 'The search failed',
  no_more_queries: 'It ran out of new searches to try',
  no_new_claims: 'The last searches found nothing new',
  no_claims_on_pages: 'The pages read held nothing to cite',
  no_model_seat: 'No model was free to read the pages',
};

/** The rung names a gap line starts with (`kb: kb_empty`), in this app's words. */
const RUNGS: Readonly<Record<string, string>> = { kb: 'Knowledge base', trusted: 'Trusted sources', web: 'The web', close: 'Close sources', chain: 'Search' };

/** A line with each known code replaced by its words; a `rung: code` line reads "<Rung>: <words>". */
export function plainLine(line: string): string {
  const m = /^\s*([a-z_]+):\s*([a-z_]+)\s*$/.exec(line);
  if (m && PLAIN_CODES[m[2]!]) return `${RUNGS[m[1]!] ?? m[1]}: ${PLAIN_CODES[m[2]!]}`;
  return line.replace(/\b[a-z]+(?:_[a-z]+)+\b/g, (w) => PLAIN_CODES[w] ?? w);
}
