import { RoleLessons } from './Lessons.tsx';
import { useEffect, useMemo, useState, type CSSProperties, type ReactNode } from 'react';
import { Crumbs, Narrow, PageHead } from '../components/Page.tsx';
import { Plate } from '../Badge.tsx';
import { DocView } from '../DocView.tsx';
import { colorOf, nameOf, spec } from '../avatar.ts';
import type { Bridge } from '../bridge.ts';
import { docInAddress, docTarget, listAll, type DocRow } from '../kb.ts';
import { Problem, useRead } from '../EncyParts.tsx';
import type { RoleCount, RoleMemory } from '../ency.ts';
import { escapeHidden } from '../inert.ts';
import type { Asked, Request } from '../requests.ts';
import { lessonItems, liveWords, manifestFacts, roleRows, skillRows, namedRoles, type LessonItem, type Manifest, TEACH_TARGET, teachArg, teachCannot, teachChoices, teachOutcome, teachPrompt, teachRoom, type AgentRow, type Layer, type RoleRow, type SkillRow, type TeachOutcome } from '../team.ts';
import type { Conn, Info, OState } from '../types.ts';
import { interactiveRoles } from '../work.ts';
import { clock } from '../view.ts';

/** `connected` and `at`: whether the daemon is attached and when the state was last read (App's own), so the live lines say how fresh they are. */
/** `conn`, `send` and `onChat`: for Teach Lesson (specs/151 §11.4), which sends one turn to the orchestrator; `send` only inside the app. */
type Props = { bridge: Bridge | null; info: Info | null; state?: OState | null; light: boolean; connected?: boolean; at?: number; conn?: Conn; send?: (r: Request) => Promise<Asked>; onChat?: () => void };
const LAYER: Record<Layer, string> = { local: 'Local Instance', org: 'Org Bundle', system: 'System' };

/**
 * Screen 5a (spec 111 §5.5, specs/151 §2.4 item 2): every role of the theme with its live state, and the skills the workspace holds.
 * Choosing one opens its page under breadcrumbs. Read-only but for Teach Lesson (§11.4), which asks the orchestrator to check a lesson
 * and writes none; a skill's hardening has no daemon read and says `Not live yet` (§9.3). Quarantine is not in the app (§11.3 item 1,
 * 146 §13.1): it stays at chat `/quarantine`.
 */
export function Team({ bridge, info, state = null, light, connected = true, at = 0, conn, send, onChat }: Props) {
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
  // Lesson and note counts per role (`memory.roles`, specs/151 §11.5 row 10): a role it does not list has none.
  const counts = useRead<{ roles: RoleCount[] }>(bridge, 'memory.roles');
  const openSkill = (name: string) => { const s = skillList.find((x) => x.name === name && x.layer === 'system') ?? skillList.find((x) => x.name === name); return s ? () => setOpen(s.path) : null; };
  const home = { label: 'Agents & Skills', go: () => setOpen('') };
  const fresh = freshWords(!!state, connected, at);

  if (open) {
    const agent = agents.find((a) => (open.startsWith('role:') ? a.role === open.slice(5) : a.path === open));
    // Keyed by role: opening another agent resets the teach box (the prototype's behaviour).
    if (agent) return <AgentPage key={agent.role} bridge={bridge} info={info} light={light} a={agent} home={home} fresh={fresh} conn={conn} send={send} interactive={interactiveRoles(session)} onChat={onChat} openSkill={openSkill} />;
    const skill = skillList.find((s) => s.path === open);
    return (
      <main className="main page">
        <div className="head-row"><Crumbs trail={[home, { label: skill?.name ?? open.split('/').slice(-2, -1)[0] ?? open }]} />{skill && <span className="row"><span className="tag">{LAYER[skill.layer]}</span><span className="tag not-live">hardening: Not live yet</span></span>}</div>
        <DocView bridge={bridge} info={info} light={light} path={open} />
      </main>
    );
  }

  return <TeamBody info={info} light={light} agents={agents} skills={skillList} problem={problem} filter={filter} setFilter={setFilter} open={setOpen} live={fresh} memory={Array.isArray(counts.data?.roles) ? counts.data.roles : null} />;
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

/**
 * A teach request sent (§11.4): `app.task_submit` to the orchestrator with the assembled prompt, through the frame's `send`. The
 * outcome is a task id or the refusal to show; `null` when there is nothing to send.
 */
export async function sendTeach(send: (r: Request) => Promise<Asked>, roles: string[], typed: string, named: string[]): Promise<TeachOutcome | null> {
  const arg = teachArg(roles, typed, named);
  if (!arg) return null;
  try {
    return teachOutcome(await send({ what: 'task.submit', arg }));
  } catch (e) {
    return { kind: 'refused', why: escapeHidden(e instanceof Error ? e.message : String(e)) };
  }
}

/** A role's manifest front matter, read with `kb.get /v1/doc` (specs/151 §11.5 row 9): its facts, or why there are none. */
function useManifest(bridge: Bridge | null, path: string): { m: Manifest | null; said: string } {
  const [got, setGot] = useState<{ path: string; m: Manifest | null; said: string }>({ path: '', m: null, said: '' });
  useEffect(() => {
    if (!bridge || !path) return;
    let gone = false;
    bridge.kb(docTarget(path)).then((r) => {
      if (gone) return;
      const text = (r.body as { text?: unknown } | null)?.text;
      setGot(r.status === 200 && typeof text === 'string' ? { path, m: manifestFacts(text), said: '' } : { path, m: null, said: `The knowledge base answered ${r.status}.` });
    }, (e: unknown) => { if (!gone) setGot({ path, m: null, said: e instanceof Error ? e.message : String(e) }); });
    return () => { gone = true; };
  }, [bridge, path]);
  return got.path === path ? got : { m: null, said: '' };
}

/** One role's page: its name in the head bar, Teach Lesson, its live lines, its manifest's facts, its lessons, and its manifest drawn unboxed. */
export function AgentPage({ bridge, info, light, a, home, fresh, conn, send, interactive = [], onChat, openSkill }: {
  bridge: Bridge | null; info: Info | null; light: boolean; a: RoleRow; home: { label: string; go: () => void }; fresh: string;
  conn?: Conn; send?: (r: Request) => Promise<Asked>; interactive?: string[]; onChat?: () => void; openSkill?: (name: string) => (() => void) | null;
}) {
  const name = nameOf(info, a.role);
  const manifest = useManifest(bridge, a.path);
  const memory = useRead<RoleMemory>(bridge, 'memory.role', { role: a.role });
  const lessons = useMemo(() => (memory.data && Array.isArray(memory.data.lessons) && Array.isArray(memory.data.notes) ? lessonItems(memory.data) : null), [memory.data]);
  const [teach, setTeach] = useState(false);
  // Only roles the daemon names enter a header (P2-c): this agent ticked when it is one, the siblings not (the prototype).
  const named = namedRoles(Object.keys(info?.roles ?? {}), interactive);
  const choices = teachChoices(a.role, interactive, named);
  // What the operator typed is never set from anything else.
  const [ticked, setTicked] = useState<string[]>(() => (named.includes(a.role) ? [a.role] : []));
  const [typed, setTyped] = useState('');
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<TeachOutcome | null>(null);
  const kind = bridge?.kind === 'fixture' ? 'fixture' : bridge?.kind === 'app' && send ? 'app' : null;
  const cannot = teachCannot(conn ?? null, kind, interactive, nameOf(info, TEACH_TARGET));
  const order = choices.filter((r) => ticked.includes(r));
  const onTick = (r: string) => setTicked((t) => (t.includes(r) ? t.filter((x) => x !== r) : [...t, r]));
  const onTyped = (s: string) => { setTyped(s); setOutcome((o) => (o?.kind === 'refused' ? null : o)); };
  const onSend = () => {
    if (!send || busy || cannot || outcome?.kind === 'sent') return;
    setBusy(true);
    setOutcome(null);
    void sendTeach(send, order, typed, named).then((o) => { if (o) setOutcome(o); }).finally(() => setBusy(false));
  };
  return (
    <main className="main page">
      <PageHead title={<span className="row">{a.role in spec(info).roles && <Plate info={info} role={a.role} light={light} activity={a.activity} size={13} />}<span className="agent-name" style={{ color: colorOf(info, a.role, light) }}>{name}</span></span>}
        sub={<>{name !== a.role ? `${a.role} · ` : ''}{fresh}</>}
        right={<button type="button" className="btn primary" aria-expanded={teach} onClick={() => setTeach((t) => !t)}>Teach Lesson</button>} />
      <Narrow width={920}>
        <Crumbs trail={[home, { label: name }]} />
        {teach && <TeachBox info={info} light={light} v={{ role: a.role, choices, named, ticked, typed, cannot, busy, outcome }} onTick={onTick} onTyped={onTyped} onSend={onSend} onChat={onChat} />}
        {a.flag && <span className="chip warn">{a.flag}</span>}
        {conn && bridge?.kind === 'app' && <RoleLessons role={a.role} bridge={bridge} conn={conn} />}
        <AgentFacts m={manifest.m} said={manifest.said} lessons={lessons} lessonsSaid={memory.problem} openSkill={openSkill} seats={<SeatLines a={a} />} />
        <div className="agent-prose">
          {a.path ? <DocView bridge={bridge} info={info} light={light} path={a.path} noTitle /> : <div className="empty">No manifest for this role is indexed in this workspace's knowledge base.</div>}
        </div>
      </Narrow>
    </main>
  );
}

/** What the page says is not served (specs/151 §9.3 as §11.5 corrects it). */
export const AGENT_NOT_SERVED = "Not served to the app yet: the tier this workspace configures for the role, local customizations, the skills loaded by default, and a skill's hardening.";

/**
 * The agent page's data (specs/151 §11.5 rows 9-10, the prototype's `#agent-detail-body`): the manifest's `role:` line, its default
 * tier, turn budget, write scope and tools, its lessons and open notes (`memory.role`), and its authorized skills. Each is drawn only
 * when it was read, as text; nothing stands in for a key the reader could not read.
 */
export function AgentFacts({ m, said = '', lessons, lessonsSaid = '', openSkill, seats }: {
  m: Manifest | null; said?: string; lessons: LessonItem[] | null; lessonsSaid?: string; openSkill?: (name: string) => (() => void) | null; seats?: ReactNode;
}) {
  const facts: [string, ReactNode][] = [];
  if (m?.tier) facts.push(['Default Tier', <>{m.tier}<div className="rel-time">the manifest's default</div></>]);
  if (m?.budget !== undefined) facts.push(['Turn Budget', `${m.budget} turns`]);
  if (m?.write) facts.push(['Write Scope', <span className="mono">{m.write.length ? m.write.join(', ') : 'read-only'}</span>]);
  if (m?.execute) facts.push(['Deterministic Tools', <span className="mono">{m.execute.length ? m.execute.join(', ') : 'none'}</span>]);
  return (
    <>
      {m?.job && <div className="muted" style={{ fontSize: 14 }}>{m.job}</div>}
      {seats}
      {said && <div className="time" role="note">The manifest could not be read: {said}</div>}
      {facts.length > 0 && (
        <div className="agent-facts" aria-label="From the manifest">
          {facts.map(([k, v]) => <div key={k} className="card" style={{ gap: 3 }}><div className="rel-time">{k}</div><div style={{ fontWeight: 600 }}>{v}</div></div>)}
        </div>
      )}
      <div className="rel-time">{AGENT_NOT_SERVED}</div>
      <section className="stack" aria-label="Lessons" style={{ gap: 8 }}>
        <h2 className="caps">Open &amp; system lessons{lessons ? ` (${lessons.length})` : ''}</h2>
        {lessons === null ? <Problem problem={lessonsSaid} waiting="Reading this role's lessons and notes." />
          : lessons.length === 0 ? <div className="muted" style={{ fontSize: 13 }}>This role has no lesson and no open note.</div>
          : lessons.slice(0, 60).map((l, i) => (
            <div key={i} className="card" style={{ flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center', gap: 12 }}>
              <div className="stack" style={{ gap: 2, minWidth: 0 }}>
                <strong style={{ fontSize: 13.5, overflowWrap: 'anywhere' }}>{l.title}</strong>
                {l.note && <span className="rel-time" style={{ overflowWrap: 'anywhere' }}>{l.note}</span>}
              </div>
              <span className={l.state === 'open' ? 'tag amber' : l.state === 'ratified' ? 'tag green' : 'tag'}>{lessonTag(l)}</span>
            </div>
          ))}
      </section>
      {m?.skills && (
        <section className="card" aria-label="Authorized skills">
          <div className="caps">Authorized skills ({m.skills.length})</div>
          <div className="pills">{m.skills.map((s) => { const go = openSkill?.(s); return go ? <button key={s} type="button" className="skill-pill" onClick={go}>{s}</button> : <span key={s} className="skill-pill">{s}</span>; })}</div>
        </section>
      )}
    </>
  );
}

/** A lesson's tag: ratified with its scope only, the workspace's working copy as not ratified, a note as open (red-team read of #1142). */
export const lessonTag = (l: LessonItem): string =>
  l.state === 'open' ? 'Open · not reviewed' : l.state === 'ratified' ? `Ratified · ${l.from}` : l.from === 'workspace' ? 'Workspace lessons file · not ratified' : `Lessons file (${l.from}) · not ratified`;

/** A role's lesson and note counts on its card, from `memory.roles`; `null` when that was not read. */
export function memoryWords(role: string, memory: RoleCount[] | null): string {
  if (!memory) return '';
  const r = memory.find((x) => x.role === role);
  if (!r) return 'No lessons or open notes';
  const n = (k: number, one: string, many: string) => `${k} ${k === 1 ? one : many}`;
  return `${n(r.lesson_files, 'lesson file', 'lesson files')} · ${n(r.notes, 'open note', 'open notes')}`;
}

/** The roles and skills once read: drawn from what the daemon sent, through the window's bridge (spec 138b H1 draws it whole). */
export function TeamBody({ info, light, agents, skills: skillList, problem, filter, setFilter, open: setOpen, live = '', memory = null }: {
  info: Info | null; light: boolean; agents: (AgentRow & Partial<RoleRow>)[]; skills: SkillRow[]; problem: string;
  filter: string; setFilter: (s: string) => void; open: (path: string) => void; live?: string; memory?: RoleCount[] | null;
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
      <span className="row" style={{ width: '100%' }}><span className="skill-name">{s.name}</span><span className="tag push">{LAYER[s.layer]}</span></span>
      <span className="rel-time">{s.source}</span>
    </button>
  );
  return (
    <main className="main">
      <PageHead title="Agents & Skills" sub="All roles of this workspace and its skills catalog" right={(
        <div className="search-wrap">
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><circle cx="7" cy="7" r="4.5" /><path d="M10.5 10.5L14 14" strokeLinecap="round" /></svg>
          <input className="search-input head-search" type="search" aria-label="Filter agents or skills" placeholder="Filter agents or skills…" value={filter} onChange={(e) => setFilter(e.target.value)} />
        </div>
      )} />
      <Narrow width={980}>
        {problem && <div className="empty">{problem}</div>}
        <section className="stack" style={{ gap: 10 }}>
          <div className="head-row"><h2 className="caps">All agents ({agents.length})</h2>{live && <span className="rel-time">{live}</span>}</div>
          <div className="rel-time">Each agent's page shows its manifest's default tier, turn budget, scopes and authorized skills, and its lessons. Not served yet: the tier this workspace configures, and a skill's hardening.</div>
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
                {memoryWords(a.role, memory) && <span className="rel-time">{memoryWords(a.role, memory)}</span>}
                <span className="row">{a.flag && <span className="chip warn">{a.flag}</span>}<span className="rel-time push">Inspect →</span></span>
              </button>
            ))}
          </div>
        </section>

        <section className="stack" style={{ gap: 10 }}>
          <div className="head-row">
            <h2 className="caps">Skills catalog · {shownSkills.length}</h2>
            <div className="segmented" role="group" aria-label="Filter skills">
              <button type="button" className="seg-btn" aria-pressed={layer === 'all'} onClick={() => setLayer('all')}>All</button>
              <button type="button" className="seg-btn" aria-pressed={layer === 'local'} onClick={() => setLayer('local')}>Local Instance</button>
              <button type="button" className="seg-btn" aria-pressed={layer === 'org'} onClick={() => setLayer('org')}>Org Bundle</button>
              {/* A skill's hardening is not served (specs/151 §9.3): these two say so and filter nothing. */}
              <button type="button" className="seg-btn" disabled title="Not live yet: a skill's hardening is not served">Markdown + Tools</button>
              <button type="button" className="seg-btn" disabled title="Not live yet: a skill's hardening is not served">Markdown-only</button>
              <span className="tag not-live">Not live yet</span>
            </div>
          </div>
          <h3 className="caps" style={{ color: 'var(--amber-ink)' }}>Local Instance &amp; Org Bundle skills</h3>
          {custom.length === 0 ? <div className="muted" style={{ fontSize: 13 }}>No local or org-bundle skill is indexed.</div> : <div className="skill-grid">{custom.map(skillCard)}</div>}
          {layer === 'all' && <><h3 className="caps">System skills</h3><div className="skill-grid">{system.map(skillCard)}</div></>}
        </section>
      </Narrow>
    </main>
  );
}

/**
 * What the teach box is drawn from (specs/151 §11.4): the page's role, the checkboxes (`teachChoices`) and the roles the daemon names,
 * what is ticked and typed, and where the send stands.
 */
export type TeachView = {
  role: string; choices: string[]; named: string[]; ticked: string[]; typed: string; cannot: string; busy: boolean; outcome: TeachOutcome | null;
};

/**
 * The Teach Lesson box (§11.4, the prototype's `.teach-box`): the orchestrator's chip, the tag, the line, the lesson as typed, the
 * roles to apply it to, the prompt exactly as it will be sent, and Send. The tag turns green only when the daemon returned a task id;
 * a refusal keeps it blue and is shown. Nothing here says the lesson was learned: the orchestrator checks it, and finishing stays at a
 * terminal (`delphi teach`, `delphi retro accept`).
 */
export function TeachBox({ info, light, v, onTick, onTyped, onSend, onChat }: {
  info: Info | null; light: boolean; v: TeachView; onTick: (role: string) => void; onTyped: (s: string) => void; onSend: () => void; onChat?: () => void;
}) {
  const who = nameOf(info, TEACH_TARGET);
  const sent = v.outcome?.kind === 'sent' ? v.outcome.task : '';
  const roles = v.choices.filter((r) => v.ticked.includes(r));
  const prompt = teachPrompt(roles, v.typed, v.named);
  // The lesson's room with the roles ticked (P2-b): the textarea holds no more, and a lesson typed before more roles were ticked says by how much it is over.
  const room = teachRoom(roles.length ? roles : v.choices);
  const over = roles.length ? Array.from(v.typed).length - teachRoom(roles) : 0;
  const label = (r: string) => `${nameOf(info, r)} (${r})`;
  return (
    <section className="card teach-box stack" aria-label="Teach Lesson" data-teach={sent ? 'sent' : v.outcome ? 'refused' : 'open'}>
      <div className="row">
        <span className="row" style={{ gap: 6 }}>
          {TEACH_TARGET in spec(info).roles && <Plate info={info} role={TEACH_TARGET} light={light} activity="idle" size={13} />}
          <strong style={{ color: colorOf(info, TEACH_TARGET, light) }}>{who}</strong>
          <span className="rel-time">orchestrator · lesson promotion</span>
        </span>
        <span className={sent ? 'tag green push' : 'tag blue push'} role="status">{sent ? `Sent to ${who} for review` : `Routes via ${who}`}</span>
      </div>
      <div className="rel-time">Teaching prompts go to <strong>{who}</strong> first, who applies the Rule of 25, checks for contradictions, and offers to expand the lesson to sibling agents.</div>
      <textarea className="field note-field" aria-label="The lesson to teach" placeholder="Write the lesson or guardrail to teach…" value={v.typed} disabled={!!sent} maxLength={room} onChange={(e) => onTyped(e.target.value)} />
      <div className="row teach-roles">
        <span>Also prompt {who} to apply to:</span>
        {v.choices.map((r) => (
          <label key={r} className="row" style={{ gap: 4 }}><input type="checkbox" checked={v.ticked.includes(r)} disabled={!!sent} onChange={() => onTick(r)} /> {label(r)}</label>
        ))}
      </div>
      {!v.choices.includes(v.role) && <span className="time" role="note">{label(v.role)} is not a role the daemon names (it is known only from a manifest), so it cannot be put in a teach request.</span>}
      {prompt !== null && (
        <div className="stack" style={{ gap: 4 }}>
          <span className="caps rel-time">What {who} is sent</span>
          <div className="code teach-prompt" style={{ whiteSpace: 'pre-wrap' }}>{prompt}</div>
        </div>
      )}
      <div className="row">
        {v.cannot ? <span className="time" role="note">{v.cannot}</span> : !sent && prompt === null ? <span className="time">{roles.length === 0 ? 'Tick at least one role.' : over > 0 ? `Over the length limit by ${over} ${over === 1 ? 'character' : 'characters'}: shorten the lesson or tick fewer roles.` : 'Write the lesson first.'}</span> : null}
        {v.outcome?.kind === 'refused' && <span className="daemon-line" role="status">Not sent: {v.outcome.why}</span>}
        {sent && <span className="time">Task <span className="mono">{sent}</span>. {who} replies in Chat; a lesson is only proposed there, and is finished at a terminal.</span>}
        {sent && onChat && <button type="button" className="btn small" onClick={onChat}>Open in Chat</button>}
        <button type="button" className="btn primary push" disabled={!!sent || v.busy || !!v.cannot || prompt === null} onClick={onSend}>{sent ? `Sent to ${who} ✓` : `Send to ${who}`}</button>
      </div>
    </section>
  );
}
