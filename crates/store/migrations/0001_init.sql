-- Aspido 초기 스키마 (SQLite 3.37 이상)
-- 시각은 모두 UTC Unix milliseconds, id는 앱이 만드는 UUIDv7 문자열이에요.
-- 연결할 때마다 PRAGMA foreign_keys = ON 을 실행해야 해요.
PRAGMA foreign_keys = ON;

-- 1. 실행 환경과 프로젝트 ------------------------------------------------------

CREATE TABLE hosts (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL UNIQUE,
  kind TEXT NOT NULL CHECK (kind IN ('local', 'ssh')),
  -- ~/.ssh/config의 이름이에요. 키와 비밀번호는 저장하지 않아요.
  ssh_alias TEXT,
  helper_version TEXT,
  last_seen_at INTEGER,
  created_at INTEGER NOT NULL,
  CHECK ((kind = 'ssh') = (ssh_alias IS NOT NULL))
) STRICT;

-- 인증 값은 저장하지 않고 각 CLI의 로그인 폴더 위치만 기록해요.
CREATE TABLE provider_accounts (
  id TEXT PRIMARY KEY,
  host_id TEXT NOT NULL REFERENCES hosts(id),
  provider TEXT NOT NULL CHECK (provider IN ('codex', 'claude')),
  label TEXT NOT NULL,
  config_dir TEXT NOT NULL,
  is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
  UNIQUE (host_id, provider, config_dir)
) STRICT;
CREATE UNIQUE INDEX one_default_account
  ON provider_accounts(host_id, provider) WHERE is_default = 1;

CREATE TABLE projects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  position REAL NOT NULL,
  max_running_sessions INTEGER NOT NULL DEFAULT 3 CHECK (max_running_sessions > 0),
  daily_budget_usd REAL CHECK (daily_budget_usd IS NULL OR daily_budget_usd >= 0),
  backup_enabled INTEGER NOT NULL DEFAULT 0 CHECK (backup_enabled IN (0, 1)),
  archived_at INTEGER,
  created_at INTEGER NOT NULL
) STRICT;

-- 프로젝트에는 폴더를 여러 개 등록해요. Git 저장소가 아니어도 되고, 서로 다른 컴퓨터에 있어도 돼요.
-- 같은 폴더를 여러 프로젝트에 등록할 수 있어요. 에이전트는 대표 폴더의 .agents/agents/에 저장해요.
CREATE TABLE project_folders (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id),
  host_id TEXT NOT NULL REFERENCES hosts(id),
  path TEXT NOT NULL,
  is_primary INTEGER NOT NULL DEFAULT 0 CHECK (is_primary IN (0, 1)),
  is_git INTEGER NOT NULL CHECK (is_git IN (0, 1)),
  default_branch TEXT,
  -- 같은 저장소의 다른 clone을 찾는 데 써요. 사용자 이름과 토큰은 빼고 저장해요.
  git_remote TEXT,
  position REAL NOT NULL DEFAULT 0,
  UNIQUE (project_id, host_id, path),
  CHECK (is_git = 1 OR (default_branch IS NULL AND git_remote IS NULL))
) STRICT;
CREATE INDEX folders_by_remote ON project_folders(git_remote) WHERE git_remote IS NOT NULL;
CREATE UNIQUE INDEX one_primary_folder ON project_folders(project_id) WHERE is_primary = 1;

-- worktree는 필요할 때만 만들어요. 세션은 worktree 없이 폴더에서 바로 실행할 수 있어요.

CREATE TABLE worktrees (
  id TEXT PRIMARY KEY,
  folder_id TEXT NOT NULL REFERENCES project_folders(id),
  path TEXT NOT NULL,
  branch TEXT,
  created_by_app INTEGER NOT NULL CHECK (created_by_app IN (0, 1)),
  state TEXT NOT NULL CHECK (state IN ('creating', 'ready', 'removing', 'removed', 'failed')),
  created_at INTEGER NOT NULL,
  UNIQUE (folder_id, path)
) STRICT;

-- 2. 조직과 에이전트 ----------------------------------------------------------------

-- 화면의 에이전트는 manager와 agent예요. 나도 owner 한 행으로 저장해서 작성자와 결정권자를 같은 방식으로 표현해요.
-- purpose에는 '주문 API 구현', 'staging QA'처럼 구체적으로 맡은 일을 적어요. project_id가 없는 에이전트도 허용해요.
-- 에이전트 설정의 원본은 Git 저장소의 파일이고, 이 표는 화면과 관계를 위한 사본이에요.
-- folder_id가 있으면 home_path는 등록한 폴더 안의 상대 경로예요. 없으면 이 Mac의 절대 경로예요.
CREATE TABLE agents (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('owner', 'manager', 'agent')),
  name TEXT NOT NULL,
  purpose TEXT NOT NULL DEFAULT '',
  parent_id TEXT REFERENCES agents(id),
  project_id TEXT REFERENCES projects(id),
  folder_id TEXT REFERENCES project_folders(id),
  home_path TEXT,
  config_hash TEXT,
  provider TEXT CHECK (provider IN ('codex', 'claude')),
  model TEXT,
  effort TEXT,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  archived_at INTEGER,
  created_at INTEGER NOT NULL,
  CHECK ((kind = 'owner') = (parent_id IS NULL)),
  CHECK (kind = 'owner' OR (home_path IS NOT NULL AND provider IS NOT NULL)),
  CHECK (kind <> 'manager' OR project_id IS NOT NULL),
  CHECK (parent_id IS NULL OR parent_id <> id)
) STRICT;
CREATE UNIQUE INDEX one_owner ON agents(kind) WHERE kind = 'owner';
CREATE UNIQUE INDEX one_agent_home
  ON agents(ifnull(folder_id, ''), home_path) WHERE home_path IS NOT NULL;
CREATE UNIQUE INDEX one_active_manager
  ON agents(project_id) WHERE kind = 'manager' AND archived_at IS NULL;
CREATE INDEX agents_by_parent ON agents(parent_id);

CREATE TABLE agent_capabilities (
  agent_id TEXT NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('skill', 'mcp')),
  name TEXT NOT NULL,
  config_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(config_json)),
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  PRIMARY KEY (agent_id, kind, name)
) STRICT;

-- 정책은 수정하지 않고 새 revision을 추가해요. 결정이 어떤 정책을 따랐는지 남기기 위해서예요.
CREATE TABLE policy_revisions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id),
  revision INTEGER NOT NULL CHECK (revision > 0),
  autonomy_level INTEGER NOT NULL CHECK (autonomy_level BETWEEN 1 AND 4),
  rules_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(rules_json)),
  created_at INTEGER NOT NULL,
  UNIQUE (project_id, revision)
) STRICT;

-- 3. 작업 ---------------------------------------------------------------------

-- 큰 일은 epic, 에이전트 하나가 끝내는 일은 task예요. 계획 전에는 undecided로 둘 수 있어요.
-- project_id가 없는 카드는 상황판의 공통 줄에 표시해요. 에픽의 태스크는 다른 프로젝트에 속할 수 있어요.
CREATE TABLE cards (
  id TEXT PRIMARY KEY,
  project_id TEXT REFERENCES projects(id),
  kind TEXT NOT NULL CHECK (kind IN ('undecided', 'task', 'epic')),
  parent_id TEXT REFERENCES cards(id),
  created_by_agent_id TEXT NOT NULL REFERENCES agents(id),
  plan_approver_agent_id TEXT NOT NULL REFERENCES agents(id),
  title TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  stage TEXT NOT NULL DEFAULT 'todo' CHECK (stage IN (
    'todo', 'planning', 'gate1', 'implementing', 'mr', 'review',
    'gate2', 'merged', 'verified', 'done', 'dropped')),
  blocked_reason TEXT,
  last_progress_at INTEGER,
  stall_retries INTEGER NOT NULL DEFAULT 0 CHECK (stall_retries >= 0),
  position REAL NOT NULL,
  external_url TEXT,
  -- 에픽의 종합 계획이에요. 승인한 뒤 고치면 두 버전이 달라져 다시 승인받아야 해요.
  plan_entry_id TEXT REFERENCES card_entries(id),
  approved_plan_revision INTEGER,
  version INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  closed_at INTEGER,
  CHECK (parent_id IS NULL OR kind = 'task'),
  CHECK (approved_plan_revision IS NULL OR plan_entry_id IS NOT NULL)
) STRICT;
CREATE INDEX cards_for_board ON cards(project_id, stage, position);
CREATE INDEX cards_by_parent ON cards(parent_id);
CREATE TRIGGER card_parent_insert BEFORE INSERT ON cards
WHEN NEW.parent_id IS NOT NULL AND (SELECT kind FROM cards WHERE id = NEW.parent_id) IS NOT 'epic'
BEGIN SELECT RAISE(ABORT, 'parent must be an epic'); END;
CREATE TRIGGER card_parent_update BEFORE UPDATE OF parent_id ON cards
WHEN NEW.parent_id IS NOT NULL AND (SELECT kind FROM cards WHERE id = NEW.parent_id) IS NOT 'epic'
BEGIN SELECT RAISE(ABORT, 'parent must be an epic'); END;
CREATE TRIGGER epic_keeps_children BEFORE UPDATE OF kind ON cards
WHEN OLD.kind = 'epic' AND NEW.kind <> 'epic' AND EXISTS (SELECT 1 FROM cards WHERE parent_id = OLD.id)
BEGIN SELECT RAISE(ABORT, 'epic has tasks'); END;

-- 카드는 에이전트가 소유하지 않아요. 책임 에이전트 한 명과 리뷰, QA 에이전트가 참여해요.
CREATE TABLE card_participants (
  card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  agent_id TEXT NOT NULL REFERENCES agents(id),
  role TEXT NOT NULL CHECK (role IN ('lead', 'review', 'verify', 'support')),
  created_at INTEGER NOT NULL,
  PRIMARY KEY (card_id, agent_id, role)
) STRICT;
CREATE UNIQUE INDEX one_card_lead ON card_participants(card_id) WHERE role = 'lead';
CREATE INDEX cards_by_participant ON card_participants(agent_id);

CREATE TABLE card_criteria (
  id TEXT PRIMARY KEY,
  card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  position REAL NOT NULL,
  description TEXT NOT NULL,
  verification TEXT NOT NULL CHECK (trim(verification) <> ''),
  evidence_entry_id TEXT REFERENCES card_entries(id),
  met_at INTEGER,
  CHECK ((met_at IS NULL) = (evidence_entry_id IS NULL))
) STRICT;
CREATE INDEX criteria_by_card ON card_criteria(card_id, position);
CREATE TRIGGER card_done_requires_evidence BEFORE UPDATE OF stage ON cards
WHEN NEW.stage = 'done' AND OLD.stage <> 'done' AND (
  NOT EXISTS (SELECT 1 FROM card_criteria WHERE card_id = NEW.id)
  OR EXISTS (SELECT 1 FROM card_criteria WHERE card_id = NEW.id AND met_at IS NULL)
  OR EXISTS (SELECT 1 FROM cards WHERE parent_id = NEW.id AND stage NOT IN ('done', 'dropped')))
BEGIN SELECT RAISE(ABORT, 'criteria or tasks are not complete'); END;

CREATE TABLE card_relations (
  card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  related_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  note TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (card_id, related_id),
  CHECK (card_id < related_id)
) STRICT;

CREATE TABLE card_dependencies (
  card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  depends_on_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  PRIMARY KEY (card_id, depends_on_id),
  CHECK (card_id <> depends_on_id)
) STRICT;

-- 4. 세션 ---------------------------------------------------------------------

-- 세션을 시작할 때 주입한 내용을 그대로 보관해요. 재개할 때도 같은 내용을 사용해요.
CREATE TABLE context_snapshots (
  hash TEXT PRIMARY KEY,
  instructions TEXT NOT NULL,
  capabilities_json TEXT NOT NULL CHECK (json_valid(capabilities_json)),
  -- 메모리와 스킬 파일의 내용이에요. 서버에 보낸 사본이 없어져도 다시 만들 수 있어요.
  files_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(files_json)),
  source_folder_id TEXT REFERENCES project_folders(id),
  source_commit TEXT,
  created_at INTEGER NOT NULL
) STRICT;

-- 카드와 세션, 에이전트와 세션은 모두 1:n이에요. 에픽의 지휘 세션은 에픽 카드에 연결해요.
CREATE TABLE sessions (
  id TEXT PRIMARY KEY,
  host_id TEXT NOT NULL REFERENCES hosts(id),
  provider TEXT NOT NULL CHECK (provider IN ('codex', 'claude')),
  native_id TEXT,
  account_id TEXT REFERENCES provider_accounts(id),
  project_id TEXT REFERENCES projects(id),
  card_id TEXT REFERENCES cards(id),
  -- 카드 연결의 근거예요. 추천만 된 상태는 저장하지 않고, 확정했을 때 card_id와 함께 기록해요.
  card_link_source TEXT CHECK (card_link_source IN ('app', 'inherited', 'self', 'imported', 'manual')),
  card_link_dismissed_at INTEGER,
  agent_id TEXT REFERENCES agents(id),
  purpose TEXT NOT NULL DEFAULT 'work' CHECK (purpose IN (
    'plan', 'command', 'work', 'review', 'verify', 'chat', 'create_agent')),
  worktree_id TEXT REFERENCES worktrees(id),
  cwd TEXT NOT NULL,
  title TEXT NOT NULL DEFAULT '',
  model TEXT,
  effort TEXT,
  control TEXT NOT NULL CHECK (control IN ('managed', 'observed')),
  state TEXT NOT NULL CHECK (state IN (
    'starting', 'running', 'waiting', 'idle', 'interrupted', 'failed', 'closed', 'unknown')),
  context_hash TEXT REFERENCES context_snapshots(hash),
  transcript_path TEXT,
  -- 값이 있으면 고정한 세션이에요. 고정을 풀어도 list_position은 남아서 원래 자리로 돌아가요.
  pinned_position REAL,
  list_position REAL NOT NULL DEFAULT 0,
  archived_at INTEGER,
  last_activity_at INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE (host_id, provider, native_id),
  CHECK ((card_id IS NULL) = (card_link_source IS NULL))
) STRICT;
CREATE INDEX sessions_in_list ON sessions(project_id, list_position);
CREATE INDEX pinned_sessions ON sessions(pinned_position) WHERE pinned_position IS NOT NULL;
CREATE INDEX sessions_by_card ON sessions(card_id, last_activity_at DESC);
CREATE INDEX sessions_by_agent ON sessions(agent_id, last_activity_at DESC);
CREATE INDEX live_sessions ON sessions(state, last_activity_at)
  WHERE state IN ('starting', 'running', 'waiting');

-- cwd 말고도 세션이 읽거나 쓸 수 있는 폴더예요. 프로젝트에 등록하지 않은 폴더도 넣을 수 있어요.
CREATE TABLE session_folders (
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  position INTEGER NOT NULL,
  -- 세션을 시작할 때의 코드 상태예요. Git 폴더가 아니거나 확인하지 못했으면 비워 둬요.
  start_branch TEXT,
  start_commit TEXT,
  start_changes INTEGER CHECK (start_changes >= 0),
  PRIMARY KEY (session_id, path)
) STRICT;

CREATE TABLE session_links (
  from_session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  to_session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('supervises', 'subagent', 'continues', 'reviews')),
  source TEXT NOT NULL CHECK (source IN ('app', 'imported', 'manual')),
  created_at INTEGER NOT NULL,
  PRIMARY KEY (from_session_id, to_session_id, kind),
  CHECK (from_session_id <> to_session_id)
) STRICT;
CREATE INDEX links_to_session ON session_links(to_session_id);
CREATE UNIQUE INDEX one_parent_session ON session_links(to_session_id)
  WHERE kind IN ('supervises', 'subagent');
CREATE TRIGGER session_parent_no_cycle
BEFORE INSERT ON session_links WHEN NEW.kind IN ('supervises', 'subagent')
BEGIN
  SELECT RAISE(ABORT, 'session hierarchy cycle')
  WHERE EXISTS (
    WITH RECURSIVE ancestors(id) AS (
      SELECT NEW.from_session_id
      UNION
      SELECT l.from_session_id FROM session_links l JOIN ancestors a ON l.to_session_id = a.id
      WHERE l.kind IN ('supervises', 'subagent')
    )
    SELECT 1 FROM ancestors WHERE id = NEW.to_session_id
  );
END;
CREATE TRIGGER session_links_immutable
BEFORE UPDATE ON session_links
BEGIN SELECT RAISE(ABORT, 'delete and recreate the link'); END;

-- 카드 스레드예요. 문서를 고치면 새 revision을 추가하고 이전 내용은 남겨요.
CREATE TABLE card_entries (
  id TEXT PRIMARY KEY,
  card_id TEXT NOT NULL REFERENCES cards(id) ON DELETE CASCADE,
  author_agent_id TEXT NOT NULL REFERENCES agents(id),
  session_id TEXT REFERENCES sessions(id),
  kind TEXT NOT NULL CHECK (kind IN ('plan', 'context', 'evidence', 'comment', 'decision', 'note')),
  title TEXT NOT NULL DEFAULT '',
  source_path TEXT,
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX card_thread ON card_entries(card_id, created_at);

CREATE TABLE card_entry_revisions (
  entry_id TEXT NOT NULL REFERENCES card_entries(id) ON DELETE CASCADE,
  revision INTEGER NOT NULL CHECK (revision > 0),
  body TEXT NOT NULL,
  author_agent_id TEXT NOT NULL REFERENCES agents(id),
  session_id TEXT REFERENCES sessions(id),
  created_at INTEGER NOT NULL,
  PRIMARY KEY (entry_id, revision)
) STRICT;

-- 한 세션을 재개할 때마다 프로세스 실행 한 번을 기록해요.
CREATE TABLE session_runs (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  host_socket TEXT,
  pid INTEGER,
  cli_version TEXT,
  last_event_seq INTEGER NOT NULL DEFAULT 0,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  exit_reason TEXT
) STRICT;
CREATE UNIQUE INDEX one_live_run ON session_runs(session_id) WHERE ended_at IS NULL;

-- unknown은 전송 직후 연결이 끊겨 도착 여부를 모르는 상태예요. 자동으로 다시 보내지 않아요.
CREATE TABLE session_inputs (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  sender_agent_id TEXT NOT NULL REFERENCES agents(id),
  kind TEXT NOT NULL CHECK (kind IN ('prompt', 'steer')),
  body TEXT NOT NULL,
  attachments_json TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(attachments_json)),
  state TEXT NOT NULL CHECK (state IN ('queued', 'sending', 'accepted', 'failed', 'cancelled', 'unknown')),
  position REAL NOT NULL,
  created_at INTEGER NOT NULL,
  accepted_at INTEGER
) STRICT;
CREATE INDEX input_queue ON session_inputs(session_id, position) WHERE state = 'queued';

-- 5. Run Timeline: 원본 기록에서 다시 만들 수 있는 표시용 색인 -------------------

CREATE TABLE turns (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  native_id TEXT,
  prompt_preview TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL CHECK (state IN ('running', 'completed', 'interrupted', 'failed')),
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  UNIQUE (session_id, ordinal)
) STRICT;

CREATE TABLE steps (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  native_id TEXT,
  kind TEXT NOT NULL CHECK (kind IN ('thinking', 'tool', 'response', 'waiting')),
  name TEXT NOT NULL,
  preview TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL CHECK (state IN ('running', 'completed', 'failed', 'cancelled')),
  source_offset INTEGER,
  source_length INTEGER,
  -- 생각과 도구처럼 한 호출에서 나온 단계는 같은 값을 가져요. 비용은 model_calls에서 한 번만 더해요.
  model_call_id TEXT REFERENCES model_calls(id),
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  UNIQUE (turn_id, ordinal)
) STRICT;

CREATE TABLE model_calls (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
  model TEXT NOT NULL,
  input_tokens INTEGER NOT NULL DEFAULT 0,
  cached_tokens INTEGER NOT NULL DEFAULT 0,
  cache_write_tokens INTEGER NOT NULL DEFAULT 0,
  output_tokens INTEGER NOT NULL DEFAULT 0,
  estimated_usd REAL,
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX calls_by_turn ON model_calls(turn_id);

CREATE TABLE transcript_cursors (
  host_id TEXT NOT NULL REFERENCES hosts(id),
  path TEXT NOT NULL,
  file_identity TEXT NOT NULL,
  byte_offset INTEGER NOT NULL DEFAULT 0,
  parser_version INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (host_id, path)
) STRICT;

-- 6. 요청, 결정, 에이전트 간 메시지 --------------------------------------------------

CREATE TABLE requests (
  id TEXT PRIMARY KEY,
  session_id TEXT REFERENCES sessions(id),
  run_id TEXT REFERENCES session_runs(id),
  native_request_id TEXT,
  card_id TEXT REFERENCES cards(id),
  requester_agent_id TEXT REFERENCES agents(id),
  decider_agent_id TEXT NOT NULL REFERENCES agents(id),
  kind TEXT NOT NULL CHECK (kind IN ('tool', 'question', 'plan', 'merge', 'report', 'failure')),
  risk TEXT NOT NULL CHECK (risk IN ('normal', 'owner_only')),
  title TEXT NOT NULL,
  detail_json TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(detail_json)),
  recommendation TEXT,
  state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN (
    'pending', 'delivering', 'resolved', 'cancelled', 'expired', 'delivery_unknown')),
  version INTEGER NOT NULL DEFAULT 1,
  created_at INTEGER NOT NULL,
  resolved_at INTEGER,
  UNIQUE (run_id, native_request_id),
  CHECK (native_request_id IS NULL OR run_id IS NOT NULL)
) STRICT;
CREATE INDEX request_inbox ON requests(decider_agent_id, created_at) WHERE state = 'pending';
CREATE INDEX requests_by_card ON requests(card_id, state);
CREATE TRIGGER owner_only_insert BEFORE INSERT ON requests
WHEN NEW.risk = 'owner_only'
  AND (SELECT kind FROM agents WHERE id = NEW.decider_agent_id) <> 'owner'
BEGIN SELECT RAISE(ABORT, 'owner decision required'); END;
CREATE TRIGGER owner_only_update BEFORE UPDATE OF risk, decider_agent_id ON requests
WHEN NEW.risk = 'owner_only'
  AND (SELECT kind FROM agents WHERE id = NEW.decider_agent_id) <> 'owner'
BEGIN SELECT RAISE(ABORT, 'owner decision required'); END;

-- 결정 한 건이 요청 하나를 끝내요. 상위로 넘기는 것은 결정이 아니라 decider 변경이에요.
CREATE TABLE decisions (
  id TEXT PRIMARY KEY,
  request_id TEXT NOT NULL UNIQUE REFERENCES requests(id),
  decided_by_agent_id TEXT NOT NULL REFERENCES agents(id),
  answer_json TEXT NOT NULL CHECK (json_valid(answer_json)),
  reason TEXT NOT NULL DEFAULT '',
  policy_revision_id TEXT REFERENCES policy_revisions(id),
  overturned_at INTEGER,
  created_at INTEGER NOT NULL
) STRICT;
CREATE TRIGGER decision_by_decider BEFORE INSERT ON decisions
WHEN NEW.decided_by_agent_id <> (SELECT decider_agent_id FROM requests WHERE id = NEW.request_id)
BEGIN SELECT RAISE(ABORT, 'not the current decider'); END;

CREATE TABLE agent_messages (
  id TEXT PRIMARY KEY,
  from_agent_id TEXT NOT NULL REFERENCES agents(id),
  to_agent_id TEXT NOT NULL REFERENCES agents(id),
  card_id TEXT REFERENCES cards(id),
  reply_to_id TEXT REFERENCES agent_messages(id),
  kind TEXT NOT NULL CHECK (kind IN ('handoff', 'question', 'answer', 'report')),
  body TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'delivered', 'failed')),
  created_at INTEGER NOT NULL,
  delivered_at INTEGER
) STRICT;
CREATE INDEX agent_mailbox ON agent_messages(to_agent_id, created_at) WHERE state = 'pending';

-- 7. 메모리와 자동 실행 --------------------------------------------------------

-- 메모리 원본은 Markdown 파일이에요. 이 표는 순차 적용과 변경 이력을 위한 기록이에요.
CREATE TABLE memory_changes (
  id TEXT PRIMARY KEY,
  agent_id TEXT NOT NULL REFERENCES agents(id),
  session_id TEXT REFERENCES sessions(id),
  relative_path TEXT NOT NULL,
  base_hash TEXT,
  proposed_text TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('pending', 'applied', 'conflict', 'rejected')),
  created_at INTEGER NOT NULL,
  applied_at INTEGER
) STRICT;

CREATE TABLE automations (
  id TEXT PRIMARY KEY,
  agent_id TEXT NOT NULL REFERENCES agents(id),
  name TEXT NOT NULL,
  trigger_kind TEXT NOT NULL CHECK (trigger_kind IN ('schedule', 'event', 'once')),
  trigger_json TEXT NOT NULL CHECK (json_valid(trigger_json)),
  timezone TEXT NOT NULL,
  prompt TEXT NOT NULL,
  precheck_command TEXT,
  session_mode TEXT NOT NULL CHECK (session_mode IN ('new', 'reuse')),
  missed_run_grace_ms INTEGER NOT NULL DEFAULT 0 CHECK (missed_run_grace_ms >= 0),
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  next_run_at INTEGER,
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX due_automations ON automations(next_run_at) WHERE enabled = 1;

CREATE TABLE automation_runs (
  id TEXT PRIMARY KEY,
  automation_id TEXT NOT NULL REFERENCES automations(id) ON DELETE CASCADE,
  trigger_key TEXT NOT NULL,
  session_id TEXT REFERENCES sessions(id),
  state TEXT NOT NULL CHECK (state IN (
    'queued', 'prechecking', 'running', 'succeeded', 'skipped', 'failed', 'cancelled')),
  note TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  ended_at INTEGER,
  UNIQUE (automation_id, trigger_key)
) STRICT;

-- 8. 화면 갱신과 외부 데이터 이관 ------------------------------------------------

CREATE TABLE events (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  entity_type TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  kind TEXT NOT NULL,
  data_json TEXT NOT NULL CHECK (json_valid(data_json)),
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX events_by_entity ON events(entity_type, entity_id, seq);

CREATE TABLE import_links (
  source TEXT NOT NULL CHECK (source IN ('orca', 'plan-board')),
  external_kind TEXT NOT NULL,
  external_id TEXT NOT NULL,
  entity_type TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  content_hash TEXT,
  imported_at INTEGER NOT NULL,
  PRIMARY KEY (source, external_kind, external_id)
) STRICT;

CREATE VIRTUAL TABLE search_index USING fts5(entity_type UNINDEXED, entity_id UNINDEXED, title, body);

PRAGMA user_version = 1;
