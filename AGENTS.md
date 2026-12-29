# Aspido 작업 지침

## 아키텍처 결정 기록(ADR)

중요한 아키텍처 결정은 `docs/adr`에 기록해요. 작성 기준, 형식, 상태 관리는 [ADR 작성 규칙](docs/adr/README.md)을 따라요.

- 작업 전: 바꾸려는 코드의 `설계 결정 기록` 주석을 확인하고, 관련 이름으로 `docs/adr`를 검색해요. 전체 ADR을 모두 읽을 필요는 없어요.
- 계획할 때: 새 ADR이 필요한지 판단해요. 데이터 모델, 프로세스 사이의 메시지 형식, crate 경계, 보안과 권한, 외부 의존성, SSH 실행 방식을 바꾸면 특히 확인해요.
- 작업 중: 기준에 해당하는 결정을 내렸다면 같은 변경에 ADR을 `proposed` 상태로 포함해요. 작은 기능, 버그 수정, 쉽게 되돌릴 수 있는 선택에는 만들지 않아요.
- 기존 결정과 충돌할 때: 임의로 진행하지 않고 사용자에게 알려요. 결정을 바꾸기로 하면 새 ADR을 작성하고, 이전 ADR은 상태 한 줄만 바꿔요.
- 승인: 사용자의 승인이나 MR 합의 없이 `accepted`로 바꾸지 않아요.
- 작업 후: 결정이 현재 설계나 제품 동작을 바꿨다면 [시스템 설계](docs/system-design.md)와 [기획서](docs/product-plan.md)도 함께 고쳐요. 완료 보고에는 작성하거나 대체한 ADR을 적어요.

설계 결정 기록:

- [독립 데스크톱 앱과 CLI를 Rust와 Tauri로 만든다](docs/adr/20261229-164425-build-standalone-app-with-rust-tauri-and-cli.md)
- [에이전트 원본을 프로젝트의 `.agents/agents`에서 Git으로 관리한다](docs/adr/20261229-164425-store-agents-in-project-git.md)
- [결정 권한과 도구 승인을 앱 DB에만 저장한다](docs/adr/20261229-164425-keep-decision-authority-in-app-db.md)
- [세션마다 session-host를 실행해 작업을 유지한다](docs/adr/20261229-164425-keep-sessions-alive-with-session-host.md)
