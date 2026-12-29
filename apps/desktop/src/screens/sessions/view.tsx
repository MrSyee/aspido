import type { Provider, Session, SessionList, SessionState } from "../../api/sessions";

export type SessionFilters = { tool: "all" | Provider; status: "all" | SessionState };
export const initialFilters: SessionFilters = { tool: "all", status: "all" };

export const stateLabels: Record<SessionState, string> = {
  running: "실행 중",
  waiting_for_input: "답변 대기",
  idle: "대기",
  interrupted: "중단됨",
  failed: "오류",
  no_recent_activity: "기록 없음",
  unknown: "상태 확인 못함",
};

const providerLabels: Record<Provider, string> = { codex: "Codex", claude: "Claude Code" };
const stateOrder: SessionState[] = [
  "running",
  "waiting_for_input",
  "idle",
  "no_recent_activity",
  "interrupted",
  "failed",
  "unknown",
];

export type SessionTree = { session: Session; children: Session[] };
export type ProjectGroup = { key: string; name: string; sessions: SessionTree[]; orphans: Session[] };

export function projectName(cwd: string): string {
  const trimmed = cwd.replace(/\/+$/, "");
  return trimmed.split("/").at(-1) || "/";
}

export function buildGroups(sessions: Session[], filters: SessionFilters): ProjectGroup[] {
  const visible = sessions.filter(
    (session) =>
      (filters.tool === "all" || session.provider === filters.tool) &&
      (filters.status === "all" || session.state === filters.status),
  );
  const byId = new Map(visible.map((session) => [session.id, session]));
  const children = new Map<string, Session[]>();
  const roots: Session[] = [];
  const orphans: Session[] = [];
  for (const session of visible) {
    if (!session.is_subagent) roots.push(session);
    else if (session.parent_id && byId.has(session.parent_id)) {
      const list = children.get(session.parent_id) ?? [];
      list.push(session);
      children.set(session.parent_id, list);
    } else orphans.push(session);
  }
  const grouped = new Map<string, ProjectGroup>();
  const groupFor = (session: Session) => {
    const existing = grouped.get(session.cwd);
    if (existing) return existing;
    const group = { key: session.cwd, name: projectName(session.cwd), sessions: [], orphans: [] };
    grouped.set(session.cwd, group);
    return group;
  };
  for (const root of roots) {
    groupFor(root).sessions.push({ session: root, children: children.get(root.id) ?? [] });
  }
  for (const orphan of orphans) groupFor(orphan).orphans.push(orphan);
  return [...grouped.values()].sort((a, b) => latest(b) - latest(a));
}

function latest(group: ProjectGroup): number {
  return Math.max(0, ...[...group.sessions.flatMap(({ session, children }) => [session, ...children]), ...group.orphans].map((session) => session.last_activity_at));
}

type Props = {
  data: SessionList | null;
  error: boolean;
  filters: SessionFilters;
  expanded: Set<string>;
  now: number;
  onFiltersChange: (filters: SessionFilters) => void;
  onToggle: (id: string) => void;
};

export function SessionsView({ data, error, filters, expanded, now, onFiltersChange, onToggle }: Props) {
  const groups = data ? buildGroups(data.sessions, filters) : [];
  const topLevel = data?.sessions.filter((session) => !session.is_subagent).length ?? 0;
  return (
    <section className="screen" aria-labelledby="sessions-title">
      <header className="screen-header split-header">
        <div>
          <p className="eyebrow">ASPIDO</p>
          <h1 id="sessions-title">세션</h1>
          <p className="lede">최근 14일 동안 이 Mac에서 작업한 Codex와 Claude Code 세션이에요.</p>
        </div>
        <p className="summary-count" aria-live="polite">{topLevel}개 작업</p>
      </header>
      <div className="toolbar" aria-label="세션 필터">
        <label>실행 도구
          <select value={filters.tool} onChange={(event) => onFiltersChange({ ...filters, tool: event.target.value as SessionFilters["tool"] })}>
            <option value="all">모두</option><option value="codex">Codex</option><option value="claude">Claude Code</option>
          </select>
        </label>
        <label>상태
          <select value={filters.status} onChange={(event) => onFiltersChange({ ...filters, status: event.target.value as SessionFilters["status"] })}>
            <option value="all">모두</option>
            {stateOrder.map((state) => <option key={state} value={state}>{stateLabels[state]}</option>)}
          </select>
        </label>
        {data && data.unreadable_files > 0 ? <p className="warning" role="status">읽지 못한 파일 {data.unreadable_files}개</p> : null}
      </div>
      {error ? <p className="error" role="alert">세션을 불러오지 못했어요. 기록은 바꾸지 않았어요.</p> : null}
      {!data && !error ? <p className="empty">세션을 불러오고 있어요.</p> : null}
      {data && groups.length === 0 ? <p className="empty">조건에 맞는 세션이 없어요.</p> : null}
      <div className="project-list">
        {groups.map((group, index) => {
          const headingId = `project-${index}`;
          return <section className="project" key={group.key} aria-labelledby={headingId}>
            <div className="project-header">
              <h2 id={headingId} title={group.key}>{group.name}</h2>
              <span>{group.sessions.length}개 작업</span>
            </div>
            <div className="session-list">
              {group.sessions.map(({ session, children }) => (
                <SessionNode key={session.id} session={session} children={children} expanded={expanded} now={now} onToggle={onToggle} />
              ))}
              {group.orphans.length ? (
                <details className="orphans">
                  <summary>상위 세션을 찾지 못한 하위 작업 {group.orphans.length}개</summary>
                  {group.orphans.map((session) => <SessionRow key={session.id} session={session} now={now} />)}
                </details>
              ) : null}
            </div>
          </section>;
        })}
      </div>
    </section>
  );
}

function SessionNode({ session, children, expanded, now, onToggle }: { session: Session; children: Session[]; expanded: Set<string>; now: number; onToggle: (id: string) => void }) {
  const open = expanded.has(session.id);
  return (
    <div className="session-node">
      <div className="session-row">
        {children.length ? (
          <button className="disclosure" type="button" aria-expanded={open} aria-label={`${session.title} 하위 작업 ${children.length}개 ${open ? "접기" : "펼치기"}`} onClick={() => onToggle(session.id)}>{open ? "▾" : "▸"}</button>
        ) : <span className="disclosure-spacer" aria-hidden="true" />}
        <SessionRow session={session} now={now} />
      </div>
      {open ? <div className="child-list">{children.map((child) => <SessionRow key={child.id} session={child} now={now} subagent />)}</div> : null}
    </div>
  );
}

function SessionRow({ session, now, subagent = false }: { session: Session; now: number; subagent?: boolean }) {
  return (
    <button className={subagent ? "session-row-button subagent" : "session-row-button"} type="button" tabIndex={0}>
      <span className={`state-dot ${session.state}`} aria-hidden="true" />
      <span className="session-copy"><strong>{session.title}</strong><span>{providerLabels[session.provider]} · {subagent ? "하위 작업 · " : ""}{stateLabels[session.state]}</span></span>
      <time dateTime={new Date(session.last_activity_at).toISOString()}>{relativeTime(session.last_activity_at, now)}</time>
    </button>
  );
}

export function relativeTime(at: number, now: number): string {
  const minutes = Math.max(0, Math.floor((now - at) / 60_000));
  if (minutes < 1) return "방금";
  if (minutes < 60) return `${minutes}분 전`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}시간 전`;
  return `${Math.floor(hours / 24)}일 전`;
}
