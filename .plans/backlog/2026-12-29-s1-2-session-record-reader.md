---
id: 2026-12-29-s1-2-session-record-reader
title: 턴, 단계, 비용 읽기
status: backlog
created: 2026-12-29
updated: 2026-12-29
source: ../in-progress/2026-12-29-aspido-v1-control-tower.md
---

# 턴, 단계, 비용 읽기

## Source

- [Aspido 첫 정식 버전](../in-progress/2026-12-29-aspido-v1-control-tower.md)의 S1-2
- [시스템 설계](../../docs/system-design.md)의 4.8절과 4.12절
- 옮길 코드: `my-orca-plugins` 저장소의 `run-timeline`, `usage-cost` 플러그인(커밋 `290b6df`)

## Contract

- Goal: Codex와 Claude Code가 남긴 기록 파일을 Rust에서 읽어, 화면과 DB가 함께 쓸 세션, 턴, 단계, 모델 호출, 비용으로 바꿔요.
- In scope:
  - S1-1에서 만든 파일 찾기를 활용해 추가된 부분만 이어서 읽기
  - 상위 세션과 서브에이전트 이름
  - 턴과 단계, 단계별 원문 위치, 원문을 필요할 때 읽기
  - 모델 호출별 토큰과 비용, 서브에이전트 비용을 상위 턴에 연결하기
  - 기간, 날짜, 세션, 모델별 비용 합계
  - 앱에서 고른 세션의 턴, 단계, 비용을 간단한 목록으로 보여주기
- Out of scope: DB 저장, 파일 변경 감시, SSH, 환율, 완성된 Run Timeline과 비용 화면, Orca에서 현재 세션을 찾는 기능
- Acceptance criteria:
  1. 아래 표의 플러그인 테스트 사례를 Rust 테스트로 옮기고 모두 통과해요.
  2. 최근 14일의 실제 기록에서 날짜, 세션, 모델별 토큰과 요청 수가 플러그인과 같고, 비용 차이는 항목마다 0.000001달러 이하예요.
  3. 파일에 줄을 나눠 추가해도 한 번에 읽은 결과와 같아요. 마지막 줄이 덜 써진 상태에서도 오류가 나지 않아요.
  4. 모르는 형식이나 깨진 줄이 있어도 나머지를 읽고, 건너뛴 줄 수를 알려줘요.
  5. 단가가 없는 모델은 비용을 0으로 숨기지 않고 "단가 없음"으로 구분해요.
  6. 앱에서 세션을 누르면 턴, 단계, 비용이 보여요.
  7. 기록 파일과 Codex, Claude Code 설정을 바꾸지 않아요.
- Boundaries:
  - Always: 가상의 테스트 기록을 사용해요. 원문 위치는 글자 수가 아니라 바이트로 계산해요.
  - Ask first: `serde`, `serde_json` 외의 의존성, CI 설정, 플러그인과 다른 계산 방식
  - Never: 실제 세션 내용, 경로, 프로젝트 이름을 저장소에 넣지 않아요. 통과시키려고 테스트를 지우지 않아요.
- Constraints:
  - `core`는 다른 workspace crate에 의존하지 않고, `adapters`는 `core`에만 의존해요.
  - 두 플러그인이 같은 기록을 따로 해석하고 단가표도 복사해서 써요. Rust에서는 한 번 읽어 타임라인과 비용에 함께 써요.
- Assumptions:
  - 플러그인의 비용 계산을 기준으로 삼아요. 두 플러그인의 값이 다르면 `usage-cost`를 따르고 차이를 기록해요.
  - 이 Mac에는 Codex 기록이 522개(약 1.5GB) 있고, 가장 큰 파일은 36MB예요. 최근 7일에 바뀐 파일은 125개예요.
- Open questions: 시작을 막는 질문은 없어요. 외부 세션의 승인 대기를 기록에서 알 수 있는지는 구현하면서 조사하고 결과를 카드에 남겨요.

### 옮길 테스트 사례

| 플러그인 | 사례 |
|---|---|
| `run-timeline` | Codex 턴과 단계, 추가된 줄만 읽기, Claude Code의 도구 입력과 결과 연결, 단계별 모델 호출, 열린 턴의 진행 중 생각, 한글이 앞에 있을 때의 원문 위치, 실행 중인 도구의 출력 없음 |
| `usage-cost` | 누적 토큰을 호출별 값으로 바꾸기, 물려받은 누적값 제외, 서브에이전트 이름과 상위 턴, Claude 메시지 중복 제거, 캐시 비용과 절감액, 긴 입력 단가, 모델 이름 정리, 날짜 경계, 기간별 합계, worktree를 프로젝트로 합치기 |

## Technical Plan

- Files/modules:
  - `crates/core/src/record.rs`: 세션, 턴, 단계, 모델 호출, 토큰의 공통 타입
  - `crates/adapters/src/{codex,claude}.rs`: 도구별 줄 해석
  - `crates/adapters/src/reader.rs`: 파일 찾기, 이어 읽기, 원문 읽기
  - `crates/adapters/src/{prices,usage}.rs`: 단가와 합계
  - `crates/adapters/tests/fixtures/`: 가상의 기록
  - `crates/adapters/examples/dump.rs`: 플러그인과 비교할 합계를 JSON으로 출력
- Data flow: 기록 파일 → 줄과 바이트 위치 → 도구별 해석 → 공통 타입 → 비용 합계
- Implementation order: 공통 타입과 Codex → Claude Code → 원문 읽기 → 비용 → 실제 기록 비교 → 앱 화면
- Compatibility: 아직 사용하는 코드가 없어서 호환 문제는 없어요. 여기서 정한 타입을 S1-3의 스키마에 반영해요.
- Risks and mitigations:

| 위험 | 대응 |
|---|---|
| Codex에는 누적 토큰과 호출별 토큰 기록이 섞여 있어요. | 두 형식의 테스트 기록을 따로 만들고, 한 호출을 두 번 세지 않는지 확인해요. |
| 비교하는 동안 실행 중인 세션의 기록이 늘어나요. | 기록을 임시 폴더에 복사한 뒤 두 프로그램에 똑같이 넣어요. 비교가 끝나면 사본을 지워요. |
| 큰 파일을 통째로 읽으면 메모리를 많이 써요. | 줄 단위로 읽고, 가장 큰 파일의 시간과 메모리를 측정해 카드에 남겨요. |

- Verification:

```sh
. ~/.cargo/env
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
sqlite3 :memory: < crates/store/tests/schema-check.sql   # 오류 19개는 의도한 거부예요
```

## Tasks

- [ ] Task 1: 공통 타입과 Codex 기록 읽기
  - Acceptance: Codex의 턴, 단계, 상위 세션, 호출별 토큰을 읽고, 이어 읽은 결과가 한 번에 읽은 결과와 같아요.
  - Verify: `cargo test -p aspido-adapters codex`
  - Files: `crates/core/src`, `crates/adapters/src/{codex,reader}.rs`, 테스트 기록
- [ ] Task 2: Claude Code 기록 읽기
  - Acceptance: 도구 입력과 결과를 연결하고, 여러 줄로 나뉜 메시지의 토큰을 한 번만 세요.
  - Verify: `cargo test -p aspido-adapters claude`
  - Files: `crates/adapters/src/claude.rs`, 테스트 기록
- [ ] Task 3: 단계의 원문 읽기
  - Acceptance: 지시, 도구의 입력과 출력, 생각 요약, 응답을 원문 위치로 다시 읽어요. 6만 자가 넘으면 전체 길이와 함께 나눠서 돌려줘요.
  - Verify: `cargo test -p aspido-adapters content`
  - Files: `crates/adapters/src/reader.rs`
- [ ] Task 4: 비용과 합계
  - Acceptance: 단가, 캐시, 긴 입력, 서브에이전트, 날짜 경계 사례가 플러그인과 같아요.
  - Verify: `cargo test -p aspido-adapters usage`
  - Files: `crates/adapters/src/{prices,usage}.rs`
- [ ] Task 5: 실제 기록으로 비교
  - Acceptance: Acceptance criteria 2번을 만족해요. 다른 값이 있으면 원인을 찾아 고치거나, 승인받은 차이로 기록해요.
  - Verify: 같은 사본을 `dump`와 플러그인에 넣고 비교해요. 카드에는 비교한 세션 수와 최대 차이만 적어요.
  - Files: `crates/adapters/examples/dump.rs`
- [ ] Task 6: 앱 화면과 문서
  - Acceptance: 세션을 누르면 턴, 단계, 비용이 보여요. 시스템 설계의 4.8절과 4.12절이 구현과 같아요.
  - Verify: 화면 테스트, 빌드한 앱에서 실제 세션 확인
  - Files: `apps/desktop`, `docs/system-design.md`

## Project Rules

- Commit: `feat:`, `fix:` 같은 prefix를 쓰고 본문은 한국어로 작성해요. (사용자 전역 지침)
- MR: 브랜치마다 GitHub PR을 만들어요. (전체 계획의 Decisions)
- Branch update: none found
- Verification: 프로젝트 문서에는 `cargo check --workspace`와 스키마 검사가 있어요. (`README.md`)
- Documentation: 중요한 결정은 ADR에 `proposed`로 기록하고, 설계나 제품 동작이 바뀌면 시스템 설계와 기획서도 고쳐요. (`AGENTS.md`)
- Deployment: none found. 이 작업은 배포하지 않아요.
- Other: 의존성 추가와 CI 설정 변경은 먼저 승인받아요. (사용자 전역 지침) 공개 저장소에 회사 정보와 실제 세션 내용을 넣지 않아요. (`AGENTS.md`)

## Handoff

- Status: waiting for approval
- Decision needed: S1-1을 머지한 뒤 현재 코드에 맞는지 확인하고 컨트롤타워에 승인받아요.

## Progress Log

- 2026-12-29: Created.
