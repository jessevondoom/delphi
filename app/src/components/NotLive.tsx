/**
 * A control the daemon has no method for yet (specs/151 §9.3): drawn disabled, with `Not live yet` beside it, never as an enabled
 * button that does nothing. It sends nothing and reads nothing.
 */
export function NotLive({ label, tone }: { label: string; tone?: 'primary' | 'danger' }) {
  return (
    <span className="not-live-ctl">
      <button type="button" className={tone ? `btn ${tone}` : 'btn'} disabled title="Not live yet: no daemon method serves this">{label}</button>
      <span className="tag not-live">Not live yet</span>
    </span>
  );
}

/** A panel or section no daemon read serves yet (specs/151 §9.3 `not wired`): it says so in place and shows no data. */
export function NotWired({ what }: { what: string }) {
  return <div className="not-wired" role="note"><span className="tag not-live">Not wired</span> {what}</div>;
}
