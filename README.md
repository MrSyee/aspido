# Aspido

여러 프로젝트의 Codex와 Claude Code 작업을 한눈에 보는 macOS 앱이에요. 첫 단계로 최근 14일 세션을 프로젝트 폴더별로 읽는 앱을 만들고 있어요.

- [기획서](docs/product-plan.md)
- [시스템 설계와 디렉토리 구조](docs/system-design.md)
- [ADR 작성 규칙](docs/adr/README.md)
- [첫 정식 버전 작업 계획](.plans/in-progress/2026-12-29-aspido-v1-control-tower.md)
- [화면 프로토타입](prototype/index.html): 브라우저로 열어요.
- [데스크톱 앱](apps/desktop/README.md): 로컬 앱 빌드와 화면 시험 방법이에요.

```sh
. ~/.cargo/env
cargo check --workspace
sqlite3 :memory: < crates/store/tests/schema-check.sql   # 오류 19개는 의도한 거부예요
```

`Aspido.app`은 다음 명령으로 만들어요. 앱은 Codex와 Claude Code 기록을 읽기만 하고, 네트워크 권한이나 파일 접근 권한을 화면에 주지 않아요.

```sh
cd apps/desktop
pnpm install --frozen-lockfile
pnpm tauri build --bundles app
```
