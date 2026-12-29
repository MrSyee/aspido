---
id: 2026-12-29-aspido-v1-control-tower
title: Aspido 첫 정식 버전
status: in-progress
kind: control-tower
created: 2026-12-29
updated: 2026-12-29
source: ../../docs/product-plan.md
---

# Aspido 첫 정식 버전

## Source

- [기획서](../../docs/product-plan.md)의 8절 "개발 단계"
- [시스템 설계](../../docs/system-design.md), [ADR](../../docs/adr/README.md), [프로토타입](../../prototype/index.html)

## Scope

- Goal: 여러 프로젝트의 에이전트 작업, 에픽의 진행 상황, 나에게 온 요청을 한눈에 보고 관리하는 macOS 앱과 CLI를 만들어요.
- 첫 정식 버전은 기획서의 1~3단계예요. 이 카드에서는 **1단계만 작업 단위로 나누고**, 2단계와 3단계는 앞 단계를 통과한 뒤 나눠요. 실제로 써 보면 뒤 단계의 순서와 범위가 달라질 수 있기 때문이에요.
- 1단계에서는 세션을 시작하거나 지시하지 않아요. 외부에서 실행한 세션을 읽어 보여주기만 해요. 다만 프로젝트 설정, 세션 고정과 순서, 카드 연결은 앱 DB에 저장해요.
- 하지 않을 일: 세션 실행, 승인 전달, 에이전트 화면, 터미널, diff, 코드 편집기, Jira와 GitLab 동기화

### 1단계 통과 조건

- 진행 중인 control tower 작업 하나를 에픽과 태스크로 볼 수 있고, CLI에서도 같은 상태를 확인해요.
- 프로젝트 3개와 세션 10개를 연 상태에서, 앱을 열고 10초 안에 진행 중인 일, 멈춘 일, 내가 답할 일을 말할 수 있어요.
- 최근 14일의 날짜, 세션, 모델별 비용이 기존 Usage Cost 플러그인과 같아요.
- 앱과 `agentd`를 꺼도 실행 중인 Codex와 Claude Code 세션에 영향이 없어요.

### Order and dependencies

```text
1차  S1-1 Mac 앱, 공통 타입, CI
2차  S1-2 턴·단계·비용        | S1-3 SQLite
3차  S1-4 agentd              | S1-5a control tower 카드 해석
4차  S1-5b 프로젝트와 카드    | S1-9 비용 화면
5차  S1-6 조회용 CLI          | S1-7 상황판             | S1-8 세션 화면
6차  S1-10 SSH 기록 읽기      | S1-11 검색
7차  S1-12 설치와 통과 확인
```

- 같은 줄의 작업은 동시에 진행해요. 다음 차수는 앞 차수가 모두 머지된 뒤 시작해요.
- 워커는 동시에 최대 3개예요. 메모리가 16GB인 Mac에서 Rust와 Tauri 빌드를 함께 실행하므로 더 늘리지 않아요. 앱 전체 빌드는 한 번에 한 워커만 해요.
- S1-1에서 세션, 턴, 단계, 모델 호출의 공통 타입과 화면 등록 방식을 먼저 정해요. 2차부터 동시에 진행하기 위해서예요.
- S1-1과 S1-2의 앱은 기록 파일을 직접 읽어요. S1-4에서 `agentd`를 거치도록 바꾸므로 읽는 부분을 화면 코드와 분리해 둬요.
- 차수가 끝날 때마다 사용자가 앱을 써 보고, 필요하면 다음 순서를 바꿔요.

### 진행 방식

- 컨트롤타워 세션은 Progress Log에 적어요. 구현은 하지 않고 오더, Gate 판단, 머지 뒤 확인을 맡아요.
- 작업마다 화면에 보이는 새 워커 세션, 브랜치, worktree, PR을 하나씩 만들어요. 이슈 트래커는 쓰지 않고 이 카드와 작업별 상세 카드로 관리해요.
- 워커는 PR을 먼저 만들고 리뷰와 CI를 진행해요. 컨트롤타워는 승인할 커밋을 고정해 Gate 2를 판단해요.
- 워커는 Gate 1, 구현 시작, PR 생성, 리뷰 요청, 수정 완료, Gate 2, 머지, 막힘을 컨트롤타워 thread로 보고하고 전송 성공을 확인해요. 보고에는 `STAGE`, 작업, 결과, 근거, 필요한 답을 적어요. 모든 워커 오더에 이 규칙을 넣어요.
- 컨트롤타워는 보고만 기다리지 않고 워커 상태를 직접 확인해요. 보고 없이 끝난 워커는 마지막 답변을 읽고 이어서 진행하게 해요.
- 리뷰에서 고칠 점이 나오면 같은 워커가 고쳐요. 같은 문제로 세 번 멈추면 새 워커에게 넘기거나 사용자에게 알려요.

### Shared files and migration numbers

- `0001_init.sql`: 아직 만들어진 DB가 없으므로 S1-3에서 직접 고쳐요. S1-3을 머지한 뒤에는 고치지 않고 `0002`부터 새 파일을 추가하며, 번호는 이 카드에서 배정해요.
- 예약한 migration 번호: S1-5b는 `0002`, S1-8은 `0003`, S1-10은 `0004`, S1-11은 `0005`예요. 필요하지 않으면 비워 두고 다시 쓰지 않아요.
- `Cargo.toml`, `Cargo.lock`: 의존성을 추가하는 작업이 함께 고쳐요.
- 동시에 진행할 때 파일을 맡는 작업은 다음과 같아요. 다른 작업이 고쳐야 하면 컨트롤타워에 먼저 물어요.

| 차수 | 맡는 파일 |
|---|---|
| 2차 | S1-2: `crates/core/src/record.rs`, `crates/adapters`, 앱. S1-3: `crates/store` |
| 3차 | S1-4: `crates/daemon`, `crates/protocol`, 앱. S1-5a: `crates/adapters`의 새 파일 |
| 4차 | S1-5b: `crates/core`, `crates/store`, 프로젝트와 카드의 메시지. S1-9: 비용 화면과 비용 메시지 |
| 5차 | S1-6: `crates/cli`. S1-7: 상황판 화면과 앱 공통 화면. S1-8: 세션 화면 |
| 6차 | S1-10: SSH 연결과 프로젝트 폴더 화면. S1-11: 검색 색인과 검색 화면 |
- `docs/system-design.md`: 각 작업이 자기 기능의 절만 고쳐요.

### 스키마에서 고칠 것

기존 플러그인의 데이터와 `0001_init.sql`을 비교해서 찾았어요. S1-3에서 고쳐요.

| 지금 상태 | 생기는 문제 | 제안 |
|---|---|---|
| `steps`에 원문 위치가 한 쌍만 있어요. | 도구의 입력과 출력은 기록 파일의 서로 다른 줄에 있어서 출력을 찾을 수 없어요. 한 줄에 여러 블록이 있으면 어느 블록인지도 알 수 없어요. | 시작 줄과 끝 줄의 위치, 블록 번호를 저장해요. |
| `turns`에 지시 원문의 위치가 없어요. | 미리보기만 있고 전체 지시를 열 수 없어요. | 원문 위치를 추가해요. |
| `model_calls.turn_id`가 필수예요. | 어느 턴에도 속하지 않는 호출을 저장할 수 없어 비용이 빠져요. | 세션을 필수로 연결하고 턴은 비워 둘 수 있게 해요. |
| `model_calls`에 추론 수준과 상위 턴이 없어요. | 호출별 추론 수준을 표시할 수 없고, 서브에이전트 비용을 상위 세션의 턴에 표시할 수 없어요. | 두 값을 추가해요. |
| `transcript_cursors`에는 읽은 위치만 있어요. | 누적 토큰이나 끝나지 않은 도구 호출처럼 이어 읽는 데 필요한 상태를 잃어요. | 다시 켤 때 바뀐 파일만 처음부터 다시 읽어요. 읽기 상태는 저장하지 않아요. |

`card_done_requires_evidence` trigger는 완료 조건이 없는 카드를 `done`으로 바꾸지 못하게 해요. 그래서 가져온 카드의 원본이 `done`이 되면 갱신에 실패해요. S1-5b에서는 trigger를 약하게 만들지 않고, "원본 카드의 Stage가 done"이라는 완료 조건과 원본 파일을 가리키는 근거를 함께 저장해요.

## Tasks

- [x] Task: S1-1 Mac 앱과 기본 세션 목록
  - Stage: done
  - Session: codex:01a2c109-c70f-7d33-9803-f8c8651fff38
  - Card: [상세 계획](../complete/2026-12-29-s1-1-mac-app-session-list.md)
  - MR: [#1](https://github.com/MrSyee/aspido/pull/1)
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch: feat/s1-1-mac-app-session-list
  - 선행: 없음
  - Acceptance: `Aspido.app`을 빌드해서 열면 이 Mac의 최근 Codex와 Claude Code 세션이 프로젝트 폴더별로 보여요. 기록 파일은 읽기만 해요.
  - Verify: `cargo test --workspace`, 화면 테스트, 빌드한 앱을 열어 실제 세션과 비교
  - Files: `apps/desktop`, `crates/core`, `crates/adapters`, `.github/workflows/ci.yml`

- [ ] Task: S1-2 턴, 단계, 비용 읽기
  - Stage: todo
  - Session:
  - Card: [상세 계획](../backlog/2026-12-29-s1-2-session-record-reader.md)
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-1
  - Acceptance: Codex와 Claude Code 기록에서 세션, 턴, 단계, 모델 호출, 비용을 읽어요. 같은 기록을 넣으면 기존 두 플러그인과 결과가 같아요. 앱에서 세션을 누르면 턴, 단계, 비용을 간단한 목록으로 봐요.
  - Verify: `cargo test -p aspido-adapters`, 실제 기록으로 플러그인과 합계 비교
  - Files: `crates/core`, `crates/adapters`, `apps/desktop`

- [ ] Task: S1-3 SQLite 저장과 스키마 보완
  - Stage: todo
  - Session:
  - Card: [상세 계획](../backlog/2026-12-29-s1-3-sqlite-store.md)
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-1
  - Acceptance: 위의 "스키마에서 고칠 것"을 반영하고, 빈 DB 생성과 재실행, 세션 저장과 조회가 동작해요. 스키마를 바꾸기 전에 백업해요.
  - Verify: `cargo test -p aspido-store`, `schema-check.sql`
  - Files: `crates/store`

- [ ] Task: S1-4 `agentd`와 조회 프로토콜
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-2, S1-3
  - Acceptance: 기록 폴더의 변경을 반영하고, Unix socket으로 전체 상태와 이후 변경을 보내요. `agentd`를 강제 종료하고 다시 켜도 누락과 중복이 없어요. socket은 본인만 열 수 있어요. 앱은 기록 파일을 직접 읽지 않고 `agentd`에 연결하도록 바꿔요.
  - Verify: 프로세스를 띄우는 통합 테스트, 기록 추가부터 전달까지의 지연 측정
  - Files: `crates/daemon`, `crates/protocol`, `apps/desktop`

- [ ] Task: S1-5a control tower 카드 해석
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-1
  - Acceptance: `.plans/`의 control tower 카드에서 작업, 단계, 세션, MR, 막힌 이유를 읽어요. 형식이 조금 다르거나 값이 비어 있어도 나머지를 읽고, 원본 파일은 바꾸지 않아요.
  - Verify: 가상의 카드로 만든 테스트, 실제 카드 하나를 읽기 전용으로 확인
  - Files: `crates/adapters`의 새 파일

- [ ] Task: S1-5b 프로젝트 관리와 카드 저장
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-4, S1-5a
  - Acceptance: 여러 폴더를 가진 프로젝트를 만들고 고쳐요. 읽은 카드를 에픽과 태스크로 저장하고 `Session` 값으로 세션을 연결해요. 여러 번 가져와도 중복되지 않아요.
  - Verify: `cargo test --workspace`, 같은 카드를 두 번 가져오는 테스트
  - Files: `crates/core`, `crates/store`, `crates/daemon`, `crates/protocol`

- [ ] Task: S1-6 조회용 CLI
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-5b
  - Acceptance: `aspido`로 프로젝트, 카드, 세션, 요청을 조회하고 `--json`으로도 출력해요. `agentd`가 꺼져 있거나 버전이 다르면 이유를 알려요.
  - Verify: CLI 통합 테스트
  - Files: `crates/cli`, `Cargo.toml`

- [ ] Task: S1-7 상황판·에픽·요청함 화면
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-5b
  - Acceptance: Tauri 앱에서 프로젝트별 줄, 에픽 진행률, 단독 태스크, 카드 상세를 봐요. 카드에는 MR과 PR의 상태, CI 결과, 머지 순서를 읽기 전용으로 표시해요. 내 답변이 필요한 카드는 천천히 점멸하고, 움직임 줄이기 설정에서는 고정 색으로 표시해요. 프로젝트 만들기와 수정 화면도 포함해요.
  - Verify: 화면 테스트, 프로토타입과 비교한 화면 캡처
  - Files: `apps/desktop`

- [ ] Task: S1-8 세션 화면과 Run Timeline
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-5b
  - Acceptance: 필터, 고정, 드래그 순서, 카드 수동 연결이 앱을 다시 열어도 유지돼요. 세션, 턴, 단계를 펼쳐 대화 원문, 모델, 토큰, 비용을 봐요.
  - Verify: 화면 테스트, 플러그인과 같은 세션 비교
  - Files: `apps/desktop`, `crates/daemon`, `crates/protocol`

- [ ] Task: S1-9 비용 화면
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-4
  - Acceptance: 기획서 7절의 비용 기능을 모두 제공하고 카드별 비용을 추가해요. 날짜, 세션, 모델별 금액이 플러그인과 같아요.
  - Verify: 같은 기록으로 플러그인과 금액 비교, 화면 테스트
  - Files: `apps/desktop`, `crates/daemon`, `crates/protocol`

- [ ] Task: S1-10 SSH 서버의 기록 읽기
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-7
  - Acceptance: 서버에 파일을 설치하지 않고 세션 기록의 바뀐 부분만 읽어요. 서버의 폴더를 찾아 프로젝트에 추가해요. 연결이 끊기면 마지막으로 확인한 시각을 보여줘요.
  - Verify: 가짜 SSH 명령으로 만든 테스트, 사용자가 승인한 서버 한 대에서 확인
  - Files: `crates/daemon`, `apps/desktop`

- [ ] Task: S1-11 세션 원문 검색
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-8
  - Acceptance: 세션 제목과 대화 원문을 검색하고 해당 단계로 이동해요. 색인을 지워도 원본 기록에서 다시 만들 수 있어요.
  - Verify: `cargo test`, 실제 기록에서 색인 크기와 검색 시간 측정
  - Files: `crates/store`, `crates/daemon`, `apps/desktop`

- [ ] Task: S1-12 설치와 1단계 통과 확인
  - Stage: todo
  - Session:
  - Card:
  - MR:
  - Model: deepseek-v4.1-flash xhigh, 리뷰는 gemini-4-neon medium
  - Branch:
  - 선행: S1-6, S1-8, S1-9, S1-10, S1-11
  - Acceptance: 앱과 `agentd`를 이 Mac에 설치해 로그인할 때 시작하고, 제거할 수 있어요. 위의 "1단계 통과 조건"을 모두 확인해요.
  - Verify: 실제 control tower 작업 하나로 직접 확인
  - Files: `apps/desktop`, `crates/daemon`, `docs`

## 다음 단계

작업 단위와 순서는 앞 단계를 통과한 뒤 새 control tower 카드에서 확정해요.

### 2단계: 태스크 실행

통과 조건은 실제 작업 하나를 Orca 없이 계획부터 완료까지 진행하는 거예요. 예상하는 작업은 다음과 같아요.

1. 제품용 `session-host`와 30분 종료 규칙. 대화가 압축된 뒤에도 지침이 유지되는지, 오래 실행해도 문제가 없는지 먼저 시험해요.
2. 에이전트 파일 읽기와 동기화, 세션 시작 설정 주입
3. 세션 시작, 대화, 추가 지시, 중단, 재개
4. 요청함의 승인과 답변, `owner_only` 규칙
5. 카드 생성, 스레드, 완료 조건과 근거
6. 작업 절차 템플릿, 커밋별 검증 기록, 지시함
7. 1분마다 워커 상태 확인, 멈춤과 종료 알림. 이 단계에서는 매니저를 깨우지 않고 나에게 알려요.
8. SSH 서버에서 작업 유지, 설정 사본, 코드 상태 비교
9. 실행용 CLI와 외부 세션을 등록하는 `aspido link`

### 3단계: 에픽 지휘

통과 조건은 태스크 3개 이상인 에픽을 **Codex 앱과 Orca를 열지 않고** 끝내는 거예요. 매니저의 답변이 끝난 뒤에 워커를 일부러 멈춰도 앱이 알아차리고 이어가야 해요. 예상하는 작업은 다음과 같아요.

1. 매니저가 사용하는 MCP 도구와 호출자 확인
2. 종합 계획, 태스크 나누기, 태스크를 에픽으로 키우기
3. 지휘 세션과 워커 세션의 관계, 에이전트끼리 주고받는 메시지
4. 작업 확인 스케줄러: 변화가 있을 때 매니저 깨우기, 30분 정기 점검, 결과 확인, 일시정지
5. 담당 세션 교체, 자리를 비운 동안의 요약
6. 대화로 에이전트 만들기, 메모리 변경 제안

스케줄러는 다음 상황을 모두 시험해요.

- 매니저의 답변이 끝난 뒤 워커가 보고 없이 종료돼요.
- 매니저 세션이 교체된 뒤 이전 세션이 시작한 워커가 질문해요.
- 매니저가 도구를 한 번도 실행하지 못하고 정상 종료돼요.
- 내 답변을 기다리는 동안 점검이 여러 번 실행돼도 질문은 하나만 남아요.
- Mac이 두 시간 잠들었다가 깨어나요.

4단계(결정 위임, 사용자가 만드는 예약 작업, 새 이슈 찾기, Orca 봇 가져오기)와 5단계(백업, 모바일)는 첫 정식 버전 이후에 계획해요. 모바일은 목표로만 기록해요.

## Risks

| 위험 | 대응 |
|---|---|
| Codex와 Claude Code의 기록 형식이 바뀌어요. | 모르는 줄은 건너뛰고 개수를 남겨요. 형식별 테스트 기록을 유지해요. |
| 외부 세션의 기록만으로는 승인 대기인지 알 수 없을 수 있어요. | 1단계의 "답변 필요"는 원본 카드의 `gate1`, `gate2`, `Blocked`로 판단해요. 세션 기록에서 확인되는지는 S1-2에서 조사해요. |
| 저장소가 공개되어 있어 실제 세션 내용이 올라갈 수 있어요. | 테스트 기록은 가상으로 만들고, 실제 기록과 비교한 결과는 합계의 차이만 남겨요. |
| 1단계가 커져서 실제로 써 보는 시점이 늦어져요. | S1-1부터 작업이 끝날 때마다 앱을 직접 써 보고, 필요하면 나머지 순서를 다시 정해요. |

## Decisions

- 2026-12-29: 계획 문서는 `.plans/`에 두고 `dev-order` 절차를 따라요.
- 2026-12-29: 1단계부터 진행하고, 첫 작업에서 열어 볼 수 있는 Mac 앱을 만들어요.
- 2026-12-29: 화면에는 React와 Vite를 사용해요. S1-1에서 ADR로 기록해요.
- 2026-12-29: DB는 SQLite를 사용해요. S1-3에서 `rusqlite`의 bundled SQLite를 추가하는 안을 추천하며, 그 작업의 계획에서 확정해요.
- 2026-12-29: 작업 확인 스케줄러를 3단계에 넣어요. 회사와 개인 공간은 분리하지 않고, 모바일은 뒤로 미뤄요.
- 2026-12-29: 컨트롤타워 하나가 조율하고, 워커는 `deepseek-v4.1-flash`의 `xhigh`를 사용해요. Jira는 사용하지 않아요.
- 2026-12-29: 작업마다 브랜치와 GitHub PR을 만들고, S1-1에서 GitHub Actions로 Rust 검사, 화면 빌드, 스키마 검사를 추가해요. PR 담당자는 `MrSyee`예요.
- 2026-12-29: 사용자가 계획 승인(Gate 1)과 머지(Gate 2)를 컨트롤타워에 맡겼어요. 자리를 비운 동안 필요한 작은 화면 결정과 의존성은 컨트롤타워가 정하고 이 카드에 이유를 남겨요. 제품 방향이나 단계 범위를 바꾸는 결정, 데이터 삭제, 보안 경계 변경, 서버 접속은 사용자에게 물어요.
- 2026-12-29: 앞 차수를 머지하고 확인하면 다음 차수를 이어서 시작해요. 사용자의 앱 사용 의견은 받는 대로 다음 작업에 반영해요. 새 ADR은 사용자가 확인할 때까지 `proposed`로 둬요.
- 2026-12-29: 컨트롤타워가 S1-3 상세 계획을 승인했어요. `rusqlite`의 `bundled` 기능과 개발 의존성 `tempfile`을 이 작업에 한해 허용하고, 기존 DB가 없으므로 `0001_init.sql`을 직접 고쳐요. S1-1 머지 전에는 구현하지 않아요.
- 기획서와 시스템 설계의 단계 번호가 일부 달라요. 에이전트 설정은 기획서에서 2단계, 설계에서 3단계예요. 예약 실행과 Orca 봇 가져오기는 기획서에서 4단계, 설계에서 3단계예요. 이 카드는 기획서를 따랐고, 승인되면 설계 문서를 맞춰요.

## Handoff

- Status: approved
- Next: S1-1은 머지와 기본 브랜치 확인까지 끝났어요. 2차(S1-2, S1-3)를 준비해요. S1-3 계획은 승인됐고, S1-2 계획은 현재 main 코드에 맞는지 다시 확인한 뒤 시작해요.

## Progress Log

- 2026-12-29: Created.
- 2026-12-29: 컨트롤타워와 병렬 진행에 맞춰 7개 차수로 나누고, S1-5를 둘로 나눴어요.
- 2026-12-29: 첫 작업에서 앱이 나오도록 순서를 바꾸고 작업을 12개로 다시 나눴어요.
- 2026-12-29: 워커 모델이 일반 셸과 파일 수정 도구를 쓰는지 시험해 통과했어요. 1차를 시작해요.
- 2026-12-29: 컨트롤타워를 `codex:01a2bf4d-522e-7672-a47b-905267c2f9b2`에서 `codex:01a2c106-9dda-7451-851f-27fe397010f9`로 넘겼어요.
- 2026-12-29: S1-1의 Gate 1을 조건부로 승인했어요. 공통 타입을 "스키마에서 고칠 것"과 맞추고, 시간 경과에 따른 상태 재계산과 제목 규칙을 보완해요. 시각 변환에 쓰는 `time` 의존성도 승인했어요.
- 2026-12-29: 비용을 줄이려고 컨트롤타워를 `deepseek-v4.1-flash`의 `ultra` 추론 수준으로 바꿨어요. 모델 목록에 `ultra`가 있고, 이 세션의 `turn_context`와 도구 호출도 정상 동작했어요. 워커는 계속 `xhigh`예요.
- 2026-12-29: S1-1 워커가 구현과 로컬 검사를 마치고 PR #1을 열었어요. GitHub 토큰에 `workflow` 쓰기 권한이 없어 `.github/workflows/ci.yml`만 push하지 못해 CI와 리뷰가 대기 중이에요.
- 2026-12-29: 사용자가 GitHub 토큰에 `workflow` 쓰기 권한을 추가했어요. 하지만 이어가는 컨트롤타워 실행 환경에서는 Codex 앱 서버 소켓과 GitHub 네트워크에 접근하지 못해 워커를 다시 깨우거나 CI 파일을 push하지 못했어요.
- 2026-12-29: 사용자가 GitHub CI 해결은 보류하고 실패 경위를 기록한 뒤 다른 작업으로 넘어가자고 정했어요. S1-1은 PR #1, 원격 HEAD `bbfb92a`, 로컬 CI 파일은 untracked 상태로 남겨요. 원격 CI, 리뷰, 머지와 앱 확인은 아직 완료하지 않았어요.
- 2026-12-29: 실행 환경의 네트워크와 앱 서버 접근이 열려 S1-1 워커에 Gate 1 최종 승인과 CI push 재개 지시를 보냈어요.
- 2026-12-29: S1-1 PR #1의 CI가 `a8af88d`에서 통과했고, 합성 화면을 PR 댓글에 첨부했어요. 워커가 카드와 Task 4를 갱신하고 리뷰를 요청했어요.
- 2026-12-29: `gemini-4-neon` medium 리뷰 결과 P1 1건, P2 2건, P3 2건을 PR 댓글로 남기고 워커에 수정과 재검증을 지시했어요.
- 2026-12-29: S1-1 PR #1을 merge commit 43d34c3b96a0778ea8da8a36e1d370928f03570b으로 머지했어요. 기본 브랜치 CI run 52511541076의 verify가 12분 10초 만에 통과했고, 머지 뒤 main에서 화면 테스트 7개와 타입 검사, Tauri 앱 빌드도 통과했어요.
- 2026-12-29: S1-1을 완료로 기록하고 S1-1 worktree와 로컬 기능 브랜치를 정리했어요. 원격 기능 브랜치는 저장소의 delete_branch_on_merge가 false라 남아 있어요.
