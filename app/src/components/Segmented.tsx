// A segmented control (spec 138b-A8 §19.3 item 3: every filter is one; the prototype v2's `.segmented`). One group of buttons, the
// chosen one pressed; every label is the app's own words. Nothing here moves: the pressed segment changes colour, never slides.
import type { ReactNode } from 'react';

export type Segment<K extends string> = { key: K; label: ReactNode; disabled?: boolean; title?: string };

export function Segmented<K extends string>({ label, segments, value, onChange, className }: {
  /** What the group chooses, read by a screen reader ("Show", "Theme"). */
  label: string; segments: readonly Segment<K>[]; value: K; onChange: (key: K) => void; className?: string;
}) {
  return (
    <div className={className ? `segmented ${className}` : 'segmented'} role="group" aria-label={label}>
      {segments.map((s) => (
        <button key={s.key} type="button" className="seg-btn" aria-pressed={value === s.key} disabled={s.disabled} title={s.title} onClick={() => onChange(s.key)}>{s.label}</button>
      ))}
    </div>
  );
}
