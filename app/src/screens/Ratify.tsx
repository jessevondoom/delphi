import { useEffect, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { useArmed } from '../armed.ts';
import { diffLines, editable, grantLine, previewOf, RATIFY_ROWS, ratifyCannot, refusalOf, secretTarget, type RatifyPreview } from '../ratify.ts';
import type { Conn } from '../types.ts';

/**
 * Settings, edit and ratify in place (spec 138b §19.9 items 2 to 4, slice R2; the v2 prototype's Settings). A row's value is typed in
 * place and the daemon answers with the whole diff, "What changes if you apply this" and whether the change is Red; Apply sends the
 * preview's id and hash with its nonce. A Red change shows the banner and the whole diff, and the same single Apply: no dialog, no second
 * step, no default focus, and Apply counts only 500 ms after the diff is drawn (the nonce's own guard, `useArmed`). A secret has no Apply.
 * Without `ratify`, the terminal command that gives it stands where Apply would. Nothing here moves: no clock of its own, no animation.
 */
/**
 * What an apply's answer says (`specs/138b` §20.5, red-team #1297 P1-5). "Applied" only for an explicit `applied` answer; an answer the
 * daemon marks indeterminate (`ratify_indeterminate`) is not settled yet and is shown in the daemon's words; any other answer is not
 * read as applied.
 */
function appliedWords(r: unknown, target: string): string {
  const o = r && typeof r === 'object' ? (r as Record<string, unknown>) : {};
  if (o.indeterminate === true || o.reply === 'ratify_indeterminate') {
    const m = typeof o.message === 'string' && o.message ? ` ${o.message}` : '';
    return `Not settled yet: the daemon is still settling this change.${m}`;
  }
  if (o.applied === true || (typeof o.applied === 'string' && o.applied)) return `Applied: ${target}.`;
  return 'The daemon\'s answer does not say the change was applied: check these settings again.';
}

export function RatifySettings({ bridge, conn }: { bridge: Bridge | null; conn: Conn }) {
  const cannot = ratifyCannot(bridge ? bridge.kind : null, conn) || (bridge?.ratifyPreview && bridge.ratifyApply ? '' : 'This window cannot change settings: edit config.toml at a terminal, then `/ratify`.');
  const [editing, setEditing] = useState<string | null>(null);
  const [other, setOther] = useState('');
  const [value, setValue] = useState('');
  const [asked, setAsked] = useState<{ target: string; proposed: string } | null>(null);
  const [preview, setPreview] = useState<RatifyPreview | null>(null);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState(false);
  const item = preview?.apply ? { id: `ratify:${preview.id}`, hash: preview.hash } : null;
  const armed = useArmed(bridge, item, !!item && !cannot && !busy, JSON.stringify([preview?.id ?? '', preview?.hash ?? '', busy]));
  // No default focus (§19.9 item 3): a drawn preview takes focus from whatever held it, so no key press applies it.
  useEffect(() => {
    if (preview && typeof document !== 'undefined') (document.activeElement as { blur?: () => void } | null)?.blur?.();
  }, [preview?.id]);

  const ask = (target: string, proposed: string, note = '') => {
    if (!bridge?.ratifyPreview || !editable(target) || !proposed.trim()) return;
    setBusy(true);
    setPreview(null);
    setSaid(note);
    setAsked({ target, proposed });
    bridge.ratifyPreview({ kind: 'setting', target, proposed }).then(
      (r) => { const p = previewOf(r); setPreview(p); if (!p) setSaid('The daemon sent a preview this app does not read: nothing can be applied.'); setBusy(false); },
      (e: unknown) => { setSaid(refusalOf(e).words); setBusy(false); },
    );
  };
  const apply = () => {
    if (!preview || !bridge?.ratifyApply) return;
    const nonce = armed.take();
    if (!nonce) return;
    setBusy(true);
    bridge.ratifyApply({ preview_id: preview.id, hash: preview.hash, nonce }).then(
      (r: unknown) => { setSaid(appliedWords(r, preview.target)); setPreview(null); setEditing(null); setBusy(false); },
      (e: unknown) => {
        const r = refusalOf(e);
        setPreview(null);
        setBusy(false);
        // A preview that moved, expired or was used: the daemon's new one is shown in its place (§19.9 item 1).
        if (r.again && asked) ask(asked.target, asked.proposed, r.words);
        else setSaid(r.words);
      },
    );
  };
  const open = (target: string) => { setEditing(target); setValue(''); setPreview(null); setSaid(''); };
  const row = (target: string, label: string) => (
    <div key={target} className="setting-row">
      <span><code>{target}</code> <span className="rel-time">{label}</span></span>
      {editing === target ? (
        <span className="row" style={{ gap: 6 }}>
          <input className="field mono" type="text" aria-label={`New value for ${target}`} value={value} placeholder="one TOML value" onChange={(e) => setValue(e.target.value)} />
          <button type="button" className="btn small" disabled={busy || !value.trim()} onClick={() => ask(target, value)}>Preview</button>
          <button type="button" className="btn small" onClick={() => { setEditing(null); setPreview(null); }}>Cancel</button>
        </span>
      ) : <button type="button" className="btn small" disabled={busy} onClick={() => open(target)}>Edit</button>}
    </div>
  );

  return (
    <section className="stack" aria-label="Edit and ratify in place">
      <div className="head-row">
        <h2 className="caps">Edit and ratify in place ◆</h2>
        <span className="rel-time">The daemon shows the whole change before anything is written</span>
      </div>
      {cannot ? (
        <div className="card stack">
          <div className="rel-time" role="status">{cannot}</div>
          {conn.paired && !(conn.grants ?? []).includes('ratify') && <code className="mono copy-line">{grantLine(conn)}</code>}
        </div>
      ) : (
        <div className="card">
          {RATIFY_ROWS.map((r) => row(r.target, r.label))}
          <div className="setting-row">
            <span>Another key of config.toml's ratified blocks: <input className="field mono" type="text" aria-label="Key" value={other} placeholder="harness.claude.command" onChange={(e) => setOther(e.target.value.trim())} /></span>
            {other && secretTarget(other) ? <span className="rel-time">A secret is set at a terminal, never through the app.</span>
              : other && editable(other) && !RATIFY_ROWS.some((r) => r.target === other) && editing !== other ? <button type="button" className="btn small" disabled={busy} onClick={() => open(other)}>Edit</button> : null}
          </div>
          {editing && !RATIFY_ROWS.some((r) => r.target === editing) && row(editing, '')}
        </div>
      )}
      {said && <div className="daemon-line" role="status">{said}</div>}
      {preview && (
        <section className="card stack" aria-label="What changes if you apply this">
          {preview.red && <div className="red-banner" role="note">Widens what agents can reach</div>}
          <h3 className="caps">What changes if you apply this</h3>
          <ul className="ratify-lines">{preview.lines.map((l, i) => <li key={i}>{l}</li>)}</ul>
          <div className="diff-box" aria-label="The whole diff">
            {diffLines(preview.diff).map((l, i) => <div key={i} className={l.sign === '-' ? 'diff-del' : l.sign === '+' ? 'diff-add' : undefined}>{l.text}</div>)}
          </div>
          <div className="row" style={{ gap: 8, justifyContent: 'flex-end' }}>
            <button type="button" className="btn small" onClick={() => { setPreview(null); setEditing(null); }}>Discard</button>
            {preview.apply
              ? <button type="button" className={`btn small ${preview.red ? 'danger' : 'primary'}`} disabled={!armed.armed || busy} onClick={apply}>Apply</button>
              : <span className="rel-time" role="status">No Apply here: set it at a terminal (edit config.toml, then <span className="mono">/ratify</span>).</span>}
          </div>
        </section>
      )}
    </section>
  );
}
