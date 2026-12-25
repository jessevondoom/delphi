import { useEffect, useRef, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { useArmed, type Armed } from '../armed.ts';
import { credentialTarget, diffLines, editable, grantLine, previewOf, proposedOf, RATIFY_ROWS, ratifyCannot, REFUSED_WORDS, refusalOf, secretTarget, unsureApply, valueRefused, type Refused, type RatifyPreview } from '../ratify.ts';
import { withoutDaemon } from '../connect.ts';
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

/** What a credential's field says beside it (spec 151 §17.2 item 4): the check cannot tell a key from a name. */
const CREDENTIAL_HINT = 'the name of the key, never the key itself';
/** A field that takes a setting's value: no spelling service is asked about it and nothing remembers it. */
export const PLAIN = { type: 'text', autoComplete: 'off', autoCorrect: 'off', autoCapitalize: 'off', spellCheck: false } as const;

export type Ratifying = {
  preview: RatifyPreview | null;
  said: string;
  busy: '' | 'asking' | 'applying';
  armed: Armed;
  /** The setting whose apply was sent and has no answer that says how it ended, else `''`: what to keep a line about when the card closes. */
  unsure: string;
  /** Ask for a preview. A reason: it was refused here and nothing was sent; the caller empties the value's field, and the name's for `name`. */
  ask(target: string, typed: string): Refused | null;
  apply(): void;
  /** Drop the preview, the words and any answer still on its way. */
  clear(): void;
};

/**
 * One preview and its apply (§19.9 items 2 to 4), for whichever card draws it. A value that may be a pasted key is refused before the
 * bridge is called (spec 151 §17.2 item 4), and no word here repeats it. An answer to an earlier question is not drawn. `applied`: the
 * daemon answered an apply.
 */
export function useRatify(bridge: Bridge | null, can: boolean, applied: () => void): Ratifying {
  const [asked, setAsked] = useState<{ target: string; proposed: string } | null>(null);
  const [preview, setPreview] = useState<RatifyPreview | null>(null);
  const [said, setSaid] = useState('');
  const [busy, setBusy] = useState<Ratifying['busy']>('');
  const [doubt, setDoubt] = useState('');
  const turn = useRef(0);
  const item = preview?.apply ? { id: `ratify:${preview.id}`, hash: preview.hash } : null;
  const armed = useArmed(bridge, item, !!item && can && !busy, JSON.stringify([preview?.id ?? '', preview?.hash ?? '', !!busy]));
  // No default focus (§19.9 item 3): a drawn preview takes focus from whatever held it, so no key press applies it.
  useEffect(() => {
    if (preview && typeof document !== 'undefined') (document.activeElement as { blur?: () => void } | null)?.blur?.();
  }, [preview?.id]);
  useEffect(() => () => { turn.current += 1; }, []);

  const ask = (target: string, typed: string, note = ''): Refused | null => {
    if (!can || !bridge?.ratifyPreview || !typed.trim()) return null;
    const mine = ++turn.current;
    setPreview(null);
    setAsked(null);
    setBusy('');
    setDoubt('');
    const proposed = proposedOf(target, typed);
    const bad = valueRefused(target, proposed);
    if (bad) { setSaid(REFUSED_WORDS[bad]); return bad; }
    setBusy('asking');
    setSaid(note);
    setAsked({ target, proposed });
    bridge.ratifyPreview({ kind: 'setting', target, proposed }).then(
      (r) => { if (mine !== turn.current) return; const p = previewOf(r); setPreview(p); if (!p) setSaid('The daemon sent a preview this app does not read: nothing can be applied.'); setBusy(''); },
      (e: unknown) => { if (mine !== turn.current) return; setSaid(refusalOf(e, 'preview').words); setBusy(''); },
    );
    return null;
  };
  const apply = () => {
    if (!preview || !bridge?.ratifyApply) return;
    const nonce = armed.take();
    if (!nonce) return;
    const mine = ++turn.current;
    setBusy('applying');
    bridge.ratifyApply({ preview_id: preview.id, hash: preview.hash, nonce }).then(
      (r: unknown) => { if (mine !== turn.current) return; setSaid(appliedWords(r, preview.target)); setPreview(null); setAsked(null); setBusy(''); applied(); },
      (e: unknown) => {
        if (mine !== turn.current) return;
        const r = refusalOf(e);
        setPreview(null);
        setBusy('');
        setDoubt(r.unsure ? preview.target : '');
        // A preview that moved, expired or was used: the daemon's new one is shown in its place (§19.9 item 1).
        if (r.again && asked) ask(asked.target, asked.proposed, r.words);
        else setSaid(r.words);
      },
    );
  };
  const clear = () => { turn.current += 1; setPreview(null); setAsked(null); setSaid(''); setBusy(''); setDoubt(''); };
  return { preview, said, busy, armed, unsure: busy === 'applying' ? preview?.target ?? '' : doubt, ask, apply, clear };
}

/** What the daemon says an apply changes, and its whole diff (Red is never shortened, §19.9 item 3). */
function Change({ preview }: { preview: RatifyPreview }) {
  return (
    <>
      <h3 className="caps">What changes if you apply this</h3>
      <ul className="ratify-lines">{preview.lines.map((l, i) => <li key={i}>{l}</li>)}</ul>
      <div className="diff-box" aria-label="The whole diff">
        {diffLines(preview.diff).map((l, i) => <div key={i} className={l.sign === '-' ? 'diff-del' : l.sign === '+' ? 'diff-add' : undefined}>{l.text}</div>)}
      </div>
    </>
  );
}
const NoApply = () => <span className="rel-time" role="status">No Apply here: set it at a terminal (edit config.toml, then <span className="mono">/ratify</span>).</span>;

/**
 * Settings' first page: the one card at the top of the column where a ◆ setting is previewed and applied (spec 151 §17.2 item 3; the
 * prototype's `#ratify-preview-card`). A change to the name or the value drops the preview, so Apply always stands for what is typed.
 */
export function RatifyCard({ target, value, setTarget, setValue, r, onClose }: { target: string; value: string; setTarget: (t: string) => void; setValue: (v: string) => void; r: Ratifying; onClose: () => void }) {
  const { preview, said, busy, armed } = r;
  const credential = credentialTarget(target);
  const guard = !preview?.apply || busy ? '' : armed.stale ? 'This preview can no longer be applied. Preview it again.' : armed.armed ? 'Guard elapsed · Ready to apply' : 'Every setting preview is Red · No auto-focus';
  return (
    <section className="card settings-top" aria-label="Change a ratified setting">
      <div className="red-banner" role="note">◆ Ratified setting preview · Every setting preview is Red · No auto-focus · 500 ms Apply guard</div>
      <div className="settings-line">
        <input {...PLAIN} className="settings-field" aria-label="Setting" value={target} disabled={busy === 'applying'} placeholder="e.g. exec.sandbox, library.pages.per_day, routing.max_cost_class" onChange={(e) => { r.clear(); setTarget(e.target.value.trim()); }} />
        <input {...PLAIN} className="settings-field" aria-label="Proposed value" value={value} disabled={busy === 'applying'} placeholder={credential ? 'keychain:name or env:NAME' : 'Proposed TOML value (e.g. "prefer", 25, true)'} onChange={(e) => { r.clear(); setValue(e.target.value); }} />
        <button type="button" className="btn small danger" disabled={!!busy || !target || !value.trim()} onClick={() => { const bad = r.ask(target, value); if (bad) setValue(''); if (bad === 'name') setTarget(''); }}>Preview (Red)</button>
      </div>
      <div className="rel-time" role="status">{withoutDaemon(said) || (busy === 'asking' ? 'Asking Delphi for the preview…' : busy ? 'Applying…' : preview?.apply ? 'Nothing is written until you press Apply.' : 'Enter any ratified dotted key and proposed TOML value. Secrets are masked with no Apply.')}</div>
      {credential && <div className="rel-time">For this setting, type {CREDENTIAL_HINT}.</div>}
      {preview && <Change preview={preview} />}
      <div className="settings-card-foot">
        <span className="rel-time">{guard}</span>
        <button type="button" className="btn small" disabled={busy === 'applying'} onClick={onClose}>Close</button>
        {preview && (preview.apply ? <button type="button" className="btn small danger" disabled={!armed.armed || !!busy} onClick={r.apply}>Apply</button> : <NoApply />)}
      </div>
    </section>
  );
}

export function RatifySettings({ bridge, conn }: { bridge: Bridge | null; conn: Conn }) {
  const cannot = ratifyCannot(bridge ? bridge.kind : null, conn) || (bridge?.ratifyPreview && bridge.ratifyApply ? '' : 'This window cannot change settings: edit config.toml at a terminal, then `/ratify`.');
  const [editing, setEditing] = useState<string | null>(null);
  const [other, setOther] = useState('');
  const [value, setValue] = useState('');
  const r = useRatify(bridge, !cannot, () => { setEditing(null); setValue(''); });
  const { preview, said, armed } = r;
  const busy = !!r.busy;
  const [lost, setLost] = useState('');
  const open = (target: string | null) => { setEditing(target); setValue(''); setLost(''); r.clear(); };
  // As on the first page: another connection may be another project, so nothing typed for the first is kept; an apply it cut off is said.
  useEffect(() => {
    const cut = r.unsure ? unsureApply(r.unsure) : lost;
    open(null);
    setOther('');
    setLost(cut);
  }, [conn.epoch, conn.connected, cannot]);
  const row = (target: string, label: string) => (
    <div key={target} className="setting-row">
      <span><code>{target}</code> <span className="rel-time">{label || (credentialTarget(target) ? CREDENTIAL_HINT : '')}</span></span>
      {editing === target ? (
        <span className="row" style={{ gap: 6 }}>
          <input {...PLAIN} className="field mono" aria-label={`New value for ${target}`} value={value} disabled={r.busy === 'applying'} placeholder={credentialTarget(target) ? 'keychain:name or env:NAME' : 'one TOML value'} onChange={(e) => { if (preview || busy) r.clear(); setValue(e.target.value); }} />
          <button type="button" className="btn small" disabled={busy || !value.trim()} onClick={() => { if (r.ask(target, value)) setValue(''); }}>Preview</button>
          <button type="button" className="btn small" disabled={r.busy === 'applying'} onClick={() => open(null)}>Cancel</button>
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
            <span>Another key of config.toml's ratified blocks: <input {...PLAIN} className="field mono" aria-label="Key" value={other} placeholder="harness.claude.command" onChange={(e) => setOther(e.target.value.trim())} /></span>
            {other && secretTarget(other) ? <span className="rel-time">A secret is set at a terminal, never through the app.</span>
              : other && editable(other) && !RATIFY_ROWS.some((r) => r.target === other) && editing !== other ? <button type="button" className="btn small" disabled={busy} onClick={() => open(other)}>Edit</button> : null}
          </div>
          {editing && !RATIFY_ROWS.some((r) => r.target === editing) && row(editing, '')}
        </div>
      )}
      {(said || lost) && <div className="daemon-line" role="status">{said || lost}</div>}
      {preview && (
        <section className="card stack" aria-label="What changes if you apply this">
          {preview.red && <div className="red-banner" role="note">Widens what agents can reach</div>}
          <Change preview={preview} />
          <div className="row" style={{ gap: 8, justifyContent: 'flex-end' }}>
            <button type="button" className="btn small" disabled={r.busy === 'applying'} onClick={() => open(null)}>Discard</button>
            {preview.apply
              ? <button type="button" className={`btn small ${preview.red ? 'danger' : 'primary'}`} disabled={!armed.armed || busy} onClick={r.apply}>Apply</button>
              : <NoApply />}
          </div>
        </section>
      )}
    </section>
  );
}
