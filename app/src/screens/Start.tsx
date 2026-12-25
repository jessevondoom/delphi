import { useState, type ReactNode } from 'react';
import { INSTALL_COMMAND, REGISTER_COMMAND, releaseVersion, selfInstallCommand } from '../daemons.ts';
import type { ProjectList } from '../projects.ts';
import { Words } from '../components/OpenStrip.tsx';
import { ProjectLines } from './Projects.tsx';

async function toClipboard(text: string): Promise<boolean> {
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
}

/**
 * A command to run in a terminal, shown and copied by a button. This window starts nothing (spec 111 §2, spec 130 §1.1): the
 * only thing the button does is put the text on the clipboard, and it says so.
 */
export function CopyButton({ command, label = 'Copy command' }: { command: string; label?: string }) {
  const [done, setDone] = useState<boolean | null>(null);
  return (
    <span className="copy-line">
      <code className="mono">{command}</code>
      <button type="button" className="btn small" onClick={() => { void toClipboard(command).then(setDone); }}>{label}</button>
      {done !== null && <span className="muted" role="status">{done ? 'Copied. Run it in a terminal; this window does not start it.' : 'The clipboard was not available; copy the command above by hand.'}</span>}
    </span>
  );
}

/**
 * The start screen (spec 130 §4, as spec 151 §14.6 item 7 changes it): drawn while no project is open, the same list as the menu's, in the
 * page. `strip`: what the last pick is doing. `say`: why the last project was not opened again. With no project it says how to add one, and
 * how to get Delphi when there is none. `update`: a release that a running Delphi names, with the command to copy.
 */
export function Start({ list, strip, say, focus, open, mac, update, onPick, held }: { list: ProjectList | null; strip: ReactNode; say: string; focus: string | null; open: string | null; mac: boolean; update: string | null; onPick: (key: string) => void; held?: (busy: boolean) => void }) {
  const none = !!list && list.lines.length === 0;
  const selfInstall = list ? selfInstallCommand(list.program) : null;
  const version = releaseVersion(update);
  return (
    <main className="main start">
      <h1 className="title">Projects</h1>
      {strip}
      {say && <div className="start-say" role="status"><Words s={say} /></div>}
      <ProjectLines list={list} open={open} connected={false} mac={mac} focus={focus} onPick={onPick} held={held} />
      {none && (
        <div className="empty stack">
          <span>To add a project, run this in its folder, in a terminal:</span>
          <CopyButton command={REGISTER_COMMAND} />
          {list?.program?.installed !== true && (
            <>
              <span>No <span className="mono">delphi</span> on this computer yet? Install it with:</span>
              <CopyButton command={INSTALL_COMMAND} />
            </>
          )}
          {selfInstall && (
            <>
              <b>Install the delphi command</b>
              <span>This app carries its own copy. To put it on your <span className="mono">PATH</span>, run this in a terminal (the app copies nothing itself):</span>
              <CopyButton command={selfInstall} />
            </>
          )}
        </div>
      )}
      {version && <div className="update-banner" role="status"><b>Update to v{version} available</b><CopyButton command="delphi update" /></div>}
    </main>
  );
}
