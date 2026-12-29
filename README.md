# Aspido

여러 프로젝트의 Codex와 Claude Code 작업을 카드 단위로 관리하는 macOS 앱이에요. 지금은 기획과 구조만 있고, 제품 기능은 아직 구현하지 않았어요.

- [기획서](docs/product-plan.md)
- [시스템 설계와 디렉토리 구조](docs/system-design.md)
- [ADR 작성 규칙](docs/adr/README.md)
- [첫 정식 버전 작업 계획](.plans/in-progress/2026-12-29-aspido-v1-control-tower.md)
- [화면 프로토타입](prototype/index.html): 브라우저로 열어요.

```sh
. ~/.cargo/env
cargo check --workspace
sqlite3 :memory: < crates/store/tests/schema-check.sql   # 오류 19개는 의도한 거부예요
```
