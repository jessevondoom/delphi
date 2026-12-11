import { useEffect, useMemo, useState, type CSSProperties } from 'react';
import { Crumbs, Narrow, PageHead } from '../components/Page.tsx';
import { Plate } from '../Badge.tsx';
import { DocView } from '../DocView.tsx';
import { colorOf, nameOf, spec } from '../avatar.ts';
import type { Bridge } from '../bridge.ts';
import { docInAddress, listAll, type DocRow } from '../kb.ts';
import { liveWords, roleRows, skillRows, type AgentRow, type Layer, type RoleRow, type SkillRow } from '../team.ts';
import type { Info, OState } from '../types.ts';
import { clock } from '../view.ts';

/** `connected` and `at`: whether the daemon is attached and when the state was last read (App's own), so the live lines say how fresh they are. */
type Props = { bridge: Bridge | null; info: Info | null; state?: OState | null; light: boolean; connected?: boolean; at?: number };
const LAYER: Record<Layer, string> = { local: 'Local Instance', org: 'Org Bundle', system: 'System' };

/**
 * Screen 5a (spec 111 §5.5, specs/151 §2.4 item 2): every role of the theme with its live state, and the skills the workspace holds.
 * Choosing one opens its page under breadcrumbs. Read-only: what has no daemon method (Teach Lesson, Quarantine, a skill's
 * hardening) is drawn disabled and says `Not live yet` (§9.3).
 */
export function Team({ bridge, info, state = null, light, connected = true, at = 0 }: Props) {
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

  const agents = useMemo(() => roleRows(Object.keys(info?.roles ?? {}), docs, session, state), [info, docs, session, state]);
  const skillList = useMemo(() => skillRows(skills), [skills]);
  const home = { label: 'Agents & Skills', go: () => setOpen('') };
  const fresh = freshWords(!!state, connected, at);

  if (open) {
    const agent = agents.find((a) => (open.startsWith('role:') ? a.role === open.slice(5) : a.path === open));
    if (agent) return <AgentPage bridge={bridge} info={info} light={light} a={agent} home={home} fresh={fresh} />;
    const skill = skillList.find((s) => s.path === open);
    return (
      <main className="main page">
        <div className="head-row"><Crumbs trail={[home, { label: skill?.name ?? open.split('/').slice(-2, -1)[0] ?? open }]} />{skill && <span className="row"><span className="tag">{LAYER[skill.layer]}</span><span className="tag not-live">hardening: Not live yet</span></span>}</div>
        <DocView bridge={bridge} info={info} light={light} path={open} />
      </main>
    );
  }

  return <TeamBody info={info} light={light} agents={agents} skills={skillList} problem={problem} filter={filter} setFilter={setFilter} open={setOpen} live={fresh} />;
}

/** How fresh the live lines are, from what App already holds: no state read, the daemon not attached, or the time of the read. */
export const freshWords = (hasState: boolean, connected: boolean, at: number): string =>
  !hasState ? 'No mission state is read, so no role shows what it is doing' : !connected ? `Not connected: live state as of ${clock(at)}` : `Live state as of ${clock(at)}`;

/** Each seat of a role on its own line (a role can hold several), or why there is none. */
function SeatLines({ a }: { a: AgentRow & Partial<RoleRow> }) {
  if (!a.live) return null;
  const seats = a.seats ?? [];
  if (seats.length < 2) return <span className="rel-time">{liveWords({ live: a.live, doing: a.doing ?? '' })}{a.family ? ` · ${a.family}` : ''}</span>;
  return (
    <span className="stack" style={{ gap: 2 }}>
      <span className="rel-time">{seats.length} seats</span>
      {seats.map((x, i) => <span key={i} className="rel-time">· {x.doing || 'Idle'}{x.family ? ` · ${x.family}` : ''}</span>)}
    </span>
  );
}

/** One role's page: its name in the head bar, the controls it will have, its live lines, and its manifest drawn unboxed. */
export function AgentPage({ bridge, info, light, a, home, fresh }: { bridge: Bridge | null; info: Info | null; light: boolean; a: RoleRow; home: { label: string; go: () => void }; fresh: string }) {
  const name = nameOf(info, a.role);
  return (
    <main className="main page">
      <PageHead title={<span className="row">{a.role in spec(info).roles && <Plate info={info} role={a.role} light={light} activity={a.activity} size={13} />}<span style={{ color: colorOf(info, a.role, light) }}>{name}</span></span>}
        sub={<>{name !== a.role ? `${a.role} · ` : ''}{fresh}</>}
        right={<span className="not-live-ctl"><button type="button" className="btn primary" disabled>Teach Lesson</button><button type="button" className="btn danger" disabled>Quarantine</button><span className="tag not-live">Not live yet</span></span>} />
      <Narrow width={920}>
        <Crumbs trail={[home, { label: name }]} />
        {a.flag && <span className="chip warn">{a.flag}</span>}
        <SeatLines a={a} />
        <div className="rel-time">Local customizations, lessons and the skill matrix are not served to the app yet.</div>
        <div className="agent-prose">
          {a.path ? <DocView bridge={bridge} info={info} light={light} path={a.path} noTitle /> : <div className="empty">No manifest for this role is indexed in this workspace's knowledge base.</div>}
        </div>
      </Narrow>
    </main>
  );
}

/** The roles and skills once read: drawn from what the daemon sent, through the window's bridge (spec 138b H1 draws it whole). */
export function TeamBody({ info, light, agents, skills: skillList, problem, filter, setFilter, open: setOpen, live = '' }: {
  info: Info | null; light: boolean; agents: (AgentRow & Partial<RoleRow>)[]; skills: SkillRow[]; problem: string;
  filter: string; setFilter: (s: string) => void; open: (path: string) => void; live?: string;
}) {
  const [layer, setLayer] = useState<'all' | 'local' | 'org'>('all');
  const known = spec(info).roles;
  const words = filter.trim().toLowerCase();
  const matches = (...xs: string[]) => !words || xs.some((x) => x.toLowerCase().includes(words));
  const shownAgents = agents.filter((a) => matches(a.role, nameOf(info, a.role)));
  const shownSkills = skillList.filter((s) => matches(s.name) && (layer === 'all' || s.layer === layer));
  const custom = shownSkills.filter((s) => s.layer !== 'system');
  const system = shownSkills.filter((s) => s.layer === 'system');
  const skillCard = (s: SkillRow) => (
    <button key={s.path} type="button" className="skill-card" onClick={() => setOpen(s.path)}>
      <span className="row" style={{ width: '100%' }}><span className="mono" style={{ fontWeight: 600 }}>{s.name}</span><span className="tag push">{LAYER[s.layer]}</span></span>
      <span className="rel-time">{s.source}</span>
    </button>
  );
  return (
    <main className="main">
      <PageHead title="Agents & Skills" sub="All roles of this workspace and its skills catalog · Quarantine narrows only" right={(
        <div className="search-wrap">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="M10.5 10.5L14 14" strokeLinecap="round" /></svg>
          <input className="search-input head-search" type="search" aria-label="Filter agents or skills" placeholder="Filter agents or skills…" value={filter} onChange={(e) => setFilter(e.target.value)} />
        </div>
      )} />
      <Narrow width={980}>
        {problem && <div className="empty">{problem}</div>}
        <section className="stack" style={{ gap: 10 }}>
          <div className="head-row"><h2 className="caps">All agents ({agents.length})</h2>{live && <span className="rel-time">{live}</span>}</div>
          <div className="rel-time">Not available yet: per-role skill, lesson and authorization counts, the tier, and a skill's hardening.</div>
          {agents.length === 0 && !problem && <div className="muted" style={{ fontSize: 13 }}>The daemon named no role, and no agent manifest is listed in this workspace's knowledge base.</div>}
          <div className="team-grid">
            {shownAgents.map((a) => (
              <button key={a.role} type="button" className="card link team-card" style={{ '--c': colorOf(info, a.role, light) } as CSSProperties} onClick={() => setOpen(a.path || `role:${a.role}`)}>
                <span className="row">
                  {a.role in known && <Plate info={info} role={a.role} light={light} activity={a.activity ?? 'idle'} />}
                  <span className="who">{nameOf(info, a.role)}</span>
                  <span className="tag push">{a.role}</span>
                </span>
                <SeatLines a={a} />
                <span className="row">{a.flag && <span className="chip warn">{a.flag}</span>}<span className="rel-time push">Inspect →</span></span>
              </button>
            ))}
          </div>
        </section>

        <section className="stack" style={{ gap: 10 }}>
          <div className="head-row">
            <h2 className="caps">Skills catalog · {shownSkills.length}</h2>
            <div className="pills" role="group" aria-label="Filter skills">
              <button type="button" className="pill" aria-pressed={layer === 'all'} onClick={() => setLayer('all')}>All</button>
              <button type="button" className="pill" aria-pressed={layer === 'local'} onClick={() => setLayer('local')}>Local Instance</button>
              <button type="button" className="pill" aria-pressed={layer === 'org'} onClick={() => setLayer('org')}>Org Bundle</button>
              {/* A skill's hardening is not served (specs/151 §9.3): these two say so and filter nothing. */}
              <button type="button" className="pill" disabled title="Not live yet: a skill's hardening is not served">Markdown + Tools</button>
              <button type="button" className="pill" disabled title="Not live yet: a skill's hardening is not served">Markdown-only</button>
              <span className="tag not-live">Not live yet</span>
            </div>
          </div>
          <h3 className="caps" style={{ color: 'var(--amber)' }}>Local Instance &amp; Org Bundle skills</h3>
          {custom.length === 0 ? <div className="muted" style={{ fontSize: 13 }}>No local or org-bundle skill is indexed.</div> : <div className="skill-grid">{custom.map(skillCard)}</div>}
          {layer === 'all' && <><h3 className="caps">System skills</h3><div className="skill-grid">{system.map(skillCard)}</div></>}
        </section>
      </Narrow>
    </main>
  );
}
