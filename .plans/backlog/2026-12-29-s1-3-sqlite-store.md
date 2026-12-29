---
id: 2026-12-29-s1-3-sqlite-store
title: SQLite 저장과 스키마 보완
status: backlog
created: 2026-12-29
updated: 2026-12-29
source: ../in-progress/2026-12-29-aspido-v1-control-tower.md
---

# SQLite 저장과 스키마 보완

## Source

- [Aspido 첫 정식 버전](../in-progress/2026-12-29-aspido-v1-control-tower.md)의 S1-3과 "스키마에서 고칠 것"
- [시스템 설계](../../docs/system-design.md)의 4.12절과 5절
- 현재 스키마: `crates/store/migrations/0001_init.sql`
- 스키마 검사: `crates/store/tests/schema-check.sql`
- S1-1 공통 타입: `crates/core/src/record.rs`

## Contract

- Goal: 실제 기록을 저장할 수 있도록 초기 SQLite 스키마를 보완하고, `aspido-store`가 DB 열기, 마이그레이션, 백업, 세션 저장과 조회를 제공하게 해요.
- In scope:
  - `turns`, `steps`, `model_calls`, `transcript_cursors`의 스키마 보완
  - 연결 설정과 초기 스키마 적용
  - 스키마를 바꾸기 전에 DB를 백업하는 경로
  - 세션 한 건을 저장하고 다시 읽는 최소 API
  - 스키마 제약과 저장소 동작을 확인하는 자동 테스트
- Out of scope: 기록 파일 해석, 파일 변경 감시, `agentd`와 소켓, 프로젝트와 카드 저장, 검색 색인, 화면
- Acceptance criteria:
  1. `steps`는 도구 입력과 출력처럼 서로 다른 줄에 있는 원문을 찾도록 시작 줄과 끝 줄의 바이트 위치, 블록 번호를 따로 저장해요.
  2. `turns`는 지시 원문의 바이트 위치를 저장해요.
  3. `model_calls`는 세션을 필수로 연결하고 턴은 비워 둘 수 있어요. 추론 수준과 상위 턴도 선택 값으로 저장해요.
  4. 읽기 위치와 부분 해석 상태를 저장하지 않아요. 다시 켤 때는 바뀐 파일만 처음부터 다시 읽을 수 있도록 `transcript_cursors`를 초기 스키마에서 없애요.
  5. 빈 DB를 열면 최신 스키마가 만들어지고, 다시 열어도 마이그레이션이 중복 실행되지 않아요.
  6. 연결할 때마다 외래 키 제약을 켜고 WAL 모드를 사용해요.
  7. 기존 DB에 적용할 마이그레이션이 있으면 변경 전에 백업을 만들고, 백업에 기존 행이 남아 있는지 확인한 뒤 트랜잭션으로 적용해요.
  8. 합성한 세션 한 건을 저장하고 다시 읽으면 필수 값과 선택 값이 모두 같아요. 같은 세션을 다시 저장하면 중복 행을 만들지 않아요.
  9. 잘못된 위치 범위, 세션이 없는 모델 호출, 허용하지 않은 상태 값은 DB 제약이나 저장 API에서 거부해요.
  10. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, 스키마 검사가 통과해요.
- Boundaries:
  - Always: 테스트는 임시 폴더의 합성 데이터만 사용해요. 스키마 변경과 데이터 쓰기는 트랜잭션으로 처리해요. 원문 본문은 DB에 복사하지 않아요.
  - Ask first: 이 카드에 적은 의존성 외의 새 의존성, DB 파일을 지우거나 덮어쓰는 작업, 보안 경계를 바꾸는 결정
  - Never: 실제 세션 내용과 경로를 저장소에 넣지 않아요. 실패하는 테스트를 지워서 통과시키지 않아요.
- Constraints:
  - 현재는 사용하는 DB 파일이 없으므로 `0001_init.sql`을 직접 고쳐요. 구현을 시작할 때 실제 DB가 이미 쓰이고 있으면 직접 고치지 말고 백업과 새 migration으로 전환해요.
  - 스키마는 SQLite 3.37 이상의 `STRICT` 테이블을 사용하고, 시각은 UTC Unix milliseconds, id는 UUIDv7 문자열로 저장해요.
  - `aspido-store`는 `aspido-core`의 공통 타입만 사용하고 `adapters`, `daemon`, 화면 코드에 의존하지 않아요.
  - 이 작업에서는 DB를 여는 라이브러리만 제공해요. 실제로 쓰기를 맡는 프로세스는 S1-4의 `agentd`예요.
- Dependencies to approve:
  - `rusqlite`와 `bundled` 기능을 사용해 시스템 SQLite 버전에 기대지 않아요.
  - 테스트에서 임시 DB 폴더를 안전하게 치우기 위해 개발 의존성 `tempfile`을 사용해요.
- Assumptions:
  - S1-1에서 정한 `LineSpan`, `SourceSpan`, `ModelCall` 필드 이름과 의미를 기준으로 해요. 구현 시작 전에 머지된 `crates/core/src/record.rs`를 다시 확인해요.
  - 비용이 빠지지 않도록 모델 호출은 턴이 없어도 세션에는 반드시 속하게 해요.
- Open questions: 승인을 막는 질문은 없어요.

## Technical Plan

- Files/modules:
  - `crates/store/Cargo.toml`: `aspido-core`, `rusqlite`, 개발 의존성 `tempfile`
  - `crates/store/src/lib.rs`: DB 열기와 공개 API
  - `crates/store/src/migrate.rs`: 스키마 버전 확인, 백업, 트랜잭션 마이그레이션
  - `crates/store/src/session.rs`: 세션 저장과 조회
  - `crates/store/migrations/0001_init.sql`: 초기 스키마 보완
  - `crates/store/tests/`: 스키마 제약과 저장소 동작 테스트
  - `docs/system-design.md`: 4.12절과 5절의 위치 저장 방식과 모델 호출 연결 갱신
- Data or control flow: `Store::open` → 연결 설정 → `user_version` 확인 → 필요하면 백업 → 트랜잭션 안에서 스키마 적용 → 세션 저장·조회
- Schema changes:
  - `turns`: `prompt_offset_bytes`, `prompt_length_bytes`를 선택 값으로 추가하고 두 값이 함께 있도록 제한해요.
  - `steps`: 기존 `source_offset`, `source_length`를 시작 줄·끝 줄·블록 번호로 나눠요. 시작과 끝 각각의 바이트 위치는 함께 있거나 함께 없어야 하고, 음수일 수 없어요.
  - `model_calls`: `session_id`를 필수 외래 키로 추가해요. `turn_id`는 선택 값으로 바꾸고 `effort`, `parent_turn_id`를 추가해요. 턴을 지워도 세션의 비용 기록은 남도록 `turn_id`와 `parent_turn_id`에는 `ON DELETE SET NULL`을 사용해요. `turn_id`가 있으면 같은 세션의 턴인지 저장할 때 확인해요.
  - `transcript_cursors`: 테이블을 없애요. 변경 파일을 찾는 정보와 해석 상태는 파일 읽기 계층이 관리하고 DB에는 남기지 않아요.
- Implementation order: 스키마와 제약 테스트 → 연결·마이그레이션·백업 → 세션 저장·조회 → 문서와 ADR → 전체 검증
- Compatibility or migration: 아직 배포한 DB가 없어 초기 스키마를 직접 고쳐요. 이후 버전부터는 기존 파일을 백업한 뒤 새 migration을 추가해요.
- Risks and mitigations:

| 위험 | 대응 |
|---|---|
| 마이그레이션 중간에 실패해 반쯤 바뀐 DB가 남아요. | 스키마 변경 전체를 트랜잭션으로 묶고, 실패하면 rollback한 뒤 백업 파일은 남겨요. |
| `PRAGMA foreign_keys`와 WAL 설정이 트랜잭션 안에서는 적용되지 않아요. | 트랜잭션 전에 연결 설정을 마치고, 연결 직후 외래 키와 WAL 상태를 테스트로 확인해요. |
| 위치 값이 반씩만 있거나 다른 세션의 턴이 연결돼요. | NULL 조합을 CHECK 제약으로 막고, 교차 세션 연결은 저장 API에서 거부하는 테스트를 둬요. |
| 백업 기능이 실제로 복구 가능한지 확인하지 않아요. | 백업 파일을 별도 연결로 열어 기존 행 수와 값을 확인해요. |

- Verification:

```sh
. ~/.cargo/env
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
sqlite3 :memory: < crates/store/tests/schema-check.sql
```

스키마 검사는 의도한 제약 위반이 모두 거부되는지 확인해요. 새 검사를 추가하면 `schema-check.sql`의 기대 개수와 CI가 확인하는 개수를 함께 맞춰요.

## Tasks

- [ ] Task 1: 초기 스키마 보완과 제약 테스트
  - Acceptance: `turns`, `steps`, `model_calls`가 위 스키마 계약을 따르고 `transcript_cursors`가 없어요. 한 줄 위치와 두 줄 위치, 턴이 없는 모델 호출이 저장되고 잘못된 조합은 거부돼요.
  - Verify: `sqlite3 :memory: < crates/store/tests/schema-check.sql`
  - Files: `crates/store/migrations/0001_init.sql`, `crates/store/tests/schema-check.sql`
- [ ] Task 2: DB 열기, 마이그레이션, 백업
  - Acceptance: 새 DB와 다시 연 DB 모두 최신 스키마이고, 마이그레이션 전 백업과 실패 시 rollback이 동작해요. 외래 키와 WAL이 켜져 있어요.
  - Verify: `cargo test -p aspido-store migrate`
  - Files: `crates/store/Cargo.toml`, `crates/store/src/{lib,migrate}.rs`, 저장소 테스트
- [ ] Task 3: 세션 저장과 조회
  - Acceptance: 합성 세션을 저장·조회·갱신해도 값과 행 수가 기대와 같고, 잘못된 세션과 다른 세션의 턴 연결을 거부해요.
  - Verify: `cargo test -p aspido-store session`
  - Files: `crates/store/src/session.rs`, 저장소 테스트
- [ ] Task 4: 설계 문서와 ADR
  - Acceptance: 시스템 설계의 원문 위치와 모델 호출 설명이 스키마와 같아요. 바뀐 데이터 모델 결정을 `proposed` 상태 ADR에 기록하고, 전체 검사가 통과해요.
  - Verify: `cargo test --workspace`, 스키마 검사, 문서 링크 확인
  - Files: `docs/system-design.md`, `docs/adr/`, 작업 카드

## Project Rules

- Commit: `feat:`, `fix:`, `docs:` 같은 prefix를 쓰고 본문은 한국어로 작성해요. (사용자 전역 지침)
- MR: 브랜치마다 GitHub PR을 만들어요. PR 담당자는 `MrSyee`예요. (전체 계획의 Decisions)
- Branch update: none found
- Verification: `cargo check --workspace`와 스키마 검사를 실행해요. (`README.md`) CI의 전체 검사는 S1-1에서 추가한 workflow를 따라요.
- Documentation: 데이터 모델처럼 중요한 결정은 ADR에 `proposed`로 기록해요. 설계가 바뀌면 `docs/system-design.md`와 `docs/product-plan.md`도 고쳐요. (`AGENTS.md`)
- Deployment: none found. 이 작업은 배포하지 않아요.
- Other: 새 의존성과 CI 설정 변경은 먼저 승인받아요. 공개 저장소에 회사 정보, 비밀 정보, 실제 세션 내용을 넣지 않아요. (`AGENTS.md`)

## Handoff

- Status: approved
- Approved: `rusqlite`의 `bundled` 기능, 개발 의존성 `tempfile`, 기존 DB가 없으므로 `0001_init.sql` 직접 수정
- Next: S1-1이 머지된 뒤 현재 `main`과 공통 타입을 다시 확인하고 구현을 시작해요.

## Progress Log

- 2026-12-29: Created.
- 2026-12-29: 컨트롤타워가 계획과 의존성을 승인했어요. S1-1 머지 전에는 구현하지 않아요.
