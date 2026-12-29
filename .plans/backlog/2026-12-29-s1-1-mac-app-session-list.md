---
id: 2026-12-29-s1-1-mac-app-session-list
title: Mac 앱과 기본 세션 목록
status: backlog
created: 2026-12-29
updated: 2026-12-29
source: ../in-progress/2026-12-29-aspido-v1-control-tower.md
---

# Mac 앱과 기본 세션 목록

## Source

- [Aspido 첫 정식 버전](../in-progress/2026-12-29-aspido-v1-control-tower.md)의 S1-1
- [프로토타입](../../prototype/index.html)의 세션 화면
- [독립 앱과 CLI ADR](../../docs/adr/20261229-164425-build-standalone-app-with-rust-tauri-and-cli.md)

## Contract

- Goal: `Aspido.app`을 열어 이 Mac의 실제 Codex와 Claude Code 세션을 프로젝트 폴더별로 봐요.
- In scope:
  - Tauri 2, React, Vite로 만든 앱과 로컬 빌드
  - 최근 14일 세션의 제목, 실행 도구, 작업 폴더, 상태, 마지막 활동 시각
  - 프로젝트 폴더별 묶음, 실행 도구와 상태 필터, 자동 새로고침
  - 서브에이전트 세션은 상위 세션 아래에 접어서 표시
  - 세션, 턴, 단계, 모델 호출의 공통 타입 정의. 턴과 비용을 읽는 기능은 S1-2에서 구현
  - 화면마다 파일을 나누고 한곳에 등록하는 구조
  - CI
- Out of scope: 대화와 턴, 비용, DB, `agentd`, 세션 실행과 지시, 고정과 순서 변경, 앱 서명과 배포
- Acceptance criteria:
  1. 명령 하나로 `Aspido.app`을 만들고 Finder에서 열 수 있어요.
  2. 최근 14일의 세션 수와 제목이 실제 기록과 같고, 서브에이전트를 별도 작업으로 세지 않아요.
  3. 새 세션이 시작되거나 턴이 끝나면 10초 안에 목록에 반영돼요.
  4. 턴이 열린 채 20분 동안 새 기록이 없으면 실행 중이 아니라 "기록 없음"으로 구분해요. 앱이 확인할 수 없는 상태를 멈춤이라고 단정하지 않아요.
  5. 기록 폴더가 없거나 깨진 줄이 있어도 앱이 열리고, 읽지 못한 파일 수를 보여줘요.
  6. 밝은 화면과 어두운 화면에서 모두 읽을 수 있고, 키보드로 목록을 이동할 수 있어요.
- Boundaries:
  - Always: 기록 파일은 읽기만 하고, 화면에는 파일 접근 권한을 주지 않고 Rust 명령으로만 데이터를 전달해요.
  - Ask first: 아래에 적지 않은 의존성, Tauri 권한 추가, 네트워크 사용
  - Never: 실제 세션 내용이나 경로를 테스트, 화면 캡처, 저장소에 넣지 않아요.
- Constraints: 읽는 코드는 `adapters`에 두고 앱에는 호출하는 코드만 둬요. S1-4에서 `agentd` 연결로 바꾸기 위해서예요.
- Assumptions:
  - 이 Mac에는 Xcode 없이 Command Line Tools만 있어요. macOS 앱만 빌드하면 충분할 것으로 보고 Task 1에서 가장 먼저 확인해요.
  - 직접 빌드해 이 Mac에서만 쓰므로 Apple 개발자 서명은 필요하지 않다고 봐요.
- Open questions: 시작을 막는 질문은 없어요.

## Technical Plan

- Files/modules:
  - `apps/desktop/src-tauri`: Tauri 앱과 세션 목록 명령
  - `apps/desktop/src`: React 화면
  - `crates/core/src/record.rs`: 세션 요약 타입
  - `crates/adapters/src/{codex,claude,reader}.rs`: 파일 찾기와 요약 읽기
- Data flow: 기록 파일 → `adapters` → Tauri 명령 → React 화면
- Implementation order: 빈 앱 빌드 → 세션 요약 읽기 → 화면 → CI
- Dependencies: Rust는 `tauri`, `tauri-build`, `serde`, `serde_json`, 화면은 `react`, `react-dom`, `vite`, `typescript`, `vitest`, `@tauri-apps/api`, `@tauri-apps/cli`와 필요한 타입 패키지예요.
- Compatibility or migration: 아직 사용하는 앱이 없어요.
- Risks and mitigations:

| 위험 | 대응 |
|---|---|
| Codex 기록이 약 1.5GB라 목록이 늦게 열려요. | 최근 파일만 고르고 앞부분과 끝부분만 읽어요. 실제 기록에서 처음 여는 시간을 재서 카드에 남겨요. |
| 긴 턴은 파일 끝부분에 시작 기록이 없어 상태를 잘못 판단해요. | 시작이나 종료 기록을 찾을 때까지 뒤에서부터 더 읽어요. |
| 프로토타입을 그대로 옮기면 범위가 커져요. | 색상, 간격, 왼쪽 메뉴만 가져오고 아직 없는 화면은 메뉴에 넣지 않아요. |

- Verification:

```sh
. ~/.cargo/env
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
sqlite3 :memory: < crates/store/tests/schema-check.sql   # 오류 19개는 의도한 거부예요
cd apps/desktop && pnpm install --frozen-lockfile && pnpm test && pnpm tauri build --bundles app
```

## Tasks

- [ ] Task 1: 빈 앱 빌드와 ADR
  - Acceptance: `Aspido.app`이 열려요. React와 Vite를 고른 이유를 ADR에 `proposed`로 기록해요.
  - Verify: `pnpm tauri build --bundles app`, 빌드한 앱 실행
  - Files: `apps/desktop`, `Cargo.toml`, `docs/adr`
- [ ] Task 2: 세션 요약 읽기
  - Acceptance: 가상의 Codex와 Claude Code 기록에서 제목, 폴더, 상위 세션, 상태를 읽어요.
  - Verify: `cargo test -p aspido-adapters`
  - Files: `crates/core`, `crates/adapters`
- [ ] Task 3: 세션 목록 화면
  - Acceptance: Acceptance criteria 3~6번을 만족해요.
  - Verify: `pnpm test`, 가상의 기록으로 화면 캡처
  - Files: `apps/desktop`
- [ ] Task 4: CI, 문서, 실제 기록 확인
  - Acceptance: PR에서 Verification 명령이 통과하고, 실제 기록과 비교한 결과가 Acceptance criteria 2번을 만족해요.
  - Verify: PR의 CI 결과, 세션 수 비교
  - Files: `.github/workflows/ci.yml`, `README.md`, `apps/desktop/README.md`

## Project Rules

- Commit: `feat:`, `fix:` 같은 prefix를 쓰고 본문은 한국어로 작성해요. (사용자 전역 지침)
- MR: 브랜치마다 GitHub PR을 만들어요. (전체 계획의 Decisions)
- Branch update: none found
- Verification: 프로젝트 문서에는 `cargo check --workspace`와 스키마 검사가 있어요. (`README.md`)
- Documentation: 중요한 결정은 ADR에 `proposed`로 기록하고, 설계나 제품 동작이 바뀌면 시스템 설계와 기획서도 고쳐요. (`AGENTS.md`)
- Deployment: none found. 이 작업은 배포하지 않아요.
- Other: 의존성 추가와 CI 설정 변경은 먼저 승인받아요. (사용자 전역 지침) 공개 저장소에 회사 정보와 실제 세션 내용을 넣지 않아요. (`AGENTS.md`)

## Handoff

- Status: approved
- 승인 범위: 이 계획, 위 Dependencies, GitHub PR 사용, CI 추가

## Progress Log

- 2026-12-29: Created.
