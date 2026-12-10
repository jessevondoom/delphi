import { useEffect, useMemo, useState } from 'react';
import { Agent, Mascot } from '../Badge.tsx';
import { DocView } from '../DocView.tsx';
import { spec } from '../avatar.ts';
import type { Bridge } from '../bridge.ts';
import { docInAddress, listAll, type DocRow } from '../kb.ts';
import { skillRows, teamRows } from '../team.ts';
import type { Info } from '../types.ts';

type Props = { bridge: Bridge | null; info: Info | null; light: boolean };

/**
 * Screen 5a (spec 111 §5.5): the roles and the skills the workspace holds. Choosing one opens its manifest across the full
 * width, a role's headed by its mascot, with a way back. Read-only.
 */
export function Team({ bridge, info, light }: Props) {
  const [docs, setDocs] = useState<DocRow[]>([]);
  const [skills, setSkills] = useState<DocRow[]>([]);
  const [session, setSession] = useState<Record<string, unknown>>({});
  const [filter, setFilter] = useState('');
  const [open, setOpen] = useState(() => (typeof location !== 'undefined' ? docInAddress(location.search) : ''));
  const [problem, setProblem] = useState('');

  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    // Asked for by collection and by kind, and read to the end: the newest documents of the whole knowledge base hold
    // only the manifests that changed lately.
    const list = (where: { kind?: string; collection?: string }, set: (d: DocRow[]) => void) =>
      listAll((t) => bridge.kb(t), where).then((r) => { if (gone) return; if (r.rows.length) set(r.rows); if (r.status !== 200) setProblem(`The knowledge base answered ${r.status}.`); }).catch((e: unknown) => { if (!gone) setProblem(String(e)); });
    void list({ collection: 'agents' }, setDocs);
    void list({ kind: 'skill' }, setSkills);
    bridge.session().then((s) => { if (!gone) setSession(s); }).catch(() => {});
    return () => { gone = true; };
  }, [bridge]);

  const known = spec(info).roles;
  const agents = useMemo(() => teamRows(docs, session), [docs, session]);
  const skillList = useMemo(() => skillRows(skills).filter((s) => !filter.trim() || s.name.toLowerCase().includes(filter.trim().toLowerCase())), [skills, docs, filter]);

  if (open) {
    const role = agents.find((a) => a.path === open)?.role;
    return (
      <main className="main page">
        <DocView bridge={bridge} info={info} light={light} path={open} back={{ label: 'Back to agents and skills', go: () => setOpen('') }}
          lead={role && role in known ? <Mascot info={info} role={role} light={light} size={12} /> : undefined} />
      </main>
    );
  }

  return <TeamBody info={info} light={light} agents={agents} skills={skillList} problem={problem} filter={filter} setFilter={setFilter} open={setOpen} />;
}

/** The roles and skills once read: drawn from what the daemon sent, through the window's bridge (spec 138b H1 draws it whole). */
export function TeamBody({ info, light, agents, skills: skillList, problem, filter, setFilter, open: setOpen }: {
  info: Info | null; light: boolean; agents: ReturnType<typeof teamRows>; skills: ReturnType<typeof skillRows>; problem: string;
  filter: string; setFilter: (s: string) => void; open: (path: string) => void;
}) {
  const [layer, setLayer] = useState<'all' | 'local' | 'org' | 'system'>('all');
  const known = spec(info).roles;
  const filteredSkills = skillList.filter((s) => {
    const src = s.source.toLowerCase();
    if (layer === 'local') return src.includes('local') || src.includes('operator') || src.includes('user');
    if (layer === 'org') return src.includes('bundle') || src.includes('org');
    if (layer === 'system') return !src.includes('local') && !src.includes('bundle') && !src.includes('org');
    return true;
  });
  return (
    <main className="main">
      <div className="stack" style={{ gap: 6 }}>
        <h1 className="title">Agents &amp; Skills</h1>
        <div style={{ fontSize: 13, color: 'var(--text2)' }}>All roles, local customizations, org bundles, and skills. Teaching prompts route through the orchestrator in <code>delphi chat</code>.</div>
      </div>
      {problem && <div className="empty">{problem}</div>}

      <section className="stack">
        <h2 className="caps">Agents · {agents.length}</h2>
        {agents.length === 0 && !problem && <div className="muted" style={{ fontSize: 13 }}>No agent manifest is listed in this workspace's knowledge base.</div>}
        <div className="tiles" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(300px, 1fr))' }}>
          {agents.map((a) => (
            <button key={a.path} type="button" className="card link" onClick={() => setOpen(a.path)}>
              <span className="row">
                {a.role in known ? <Agent info={info} role={a.role} light={light} /> : <strong>{a.role}</strong>}
                {a.flag && <span className="chip warn push">{a.flag}</span>}
              </span>
              <span className="time" style={{ overflowWrap: 'anywhere' }}>{a.path}</span>
            </button>
          ))}
        </div>
      </section>

      <section className="stack">
        <div className="head-row">
          <div className="stack" style={{ gap: 6 }}>
            <h2 className="caps">Skills · {filteredSkills.length}</h2>
            <div className="pills" role="group" aria-label="Filter skills by layer">
              <button type="button" className="pill" aria-pressed={layer === 'all'} onClick={() => setLayer('all')}>All</button>
              <button type="button" className="pill" aria-pressed={layer === 'local'} onClick={() => setLayer('local')}>Local Instance</button>
              <button type="button" className="pill" aria-pressed={layer === 'org'} onClick={() => setLayer('org')}>Org Bundle</button>
              <button type="button" className="pill" aria-pressed={layer === 'system'} onClick={() => setLayer('system')}>System</button>
            </div>
          </div>
          <div className="stack" style={{ gap: 4, width: 280, maxWidth: '100%' }}>
            <label htmlFor="skillq" className="muted" style={{ fontSize: 12 }}>Find a skill by name</label>
            <div className="search-wrap">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="M10.5 10.5L14 14" strokeLinecap="round" /></svg>
              <input id="skillq" className="search-input" type="search" value={filter} onChange={(e) => setFilter(e.target.value)} />
            </div>
          </div>
        </div>
        <div className="tiles" style={{ gridTemplateColumns: 'repeat(auto-fill, minmax(260px, 1fr))', gap: 8 }}>
          {filteredSkills.map((s) => (
            <button key={s.path} type="button" className="card link" style={{ padding: '10px 14px', gap: 4 }} onClick={() => setOpen(s.path)}>
              <span className="row" style={{ width: '100%' }}>
                <span style={{ fontWeight: 600 }}>{s.name}</span>
                <span className="chip line push">{s.source}</span>
              </span>
              <span className="muted" style={{ fontSize: 12 }}>{s.path}</span>
            </button>
          ))}
        </div>
      </section>
    </main>
  );
}
