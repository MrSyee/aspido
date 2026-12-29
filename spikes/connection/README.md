# 연결 검증

Codex와 Claude Code를 Rust에서 직접 제어할 수 있는지 확인하는 시험 코드예요. 제품 코드가 아니에요.

- `session-host`: CLI 하나를 실행하고, 입출력을 순번과 함께 파일에 남기며, 접속한 화면에 전달해요.
- `probe`: 실제 CLI로 시작, 승인, 질문, 추가 지시, 재접속, 중단, 재개를 확인해요.

```sh
. ~/.cargo/env
cargo build
./target/debug/probe load     # 모델을 호출하지 않아요
./target/debug/probe claude   # 실제 모델을 호출해요
PROBE_CODEX_MODEL=gpt-6.2-sol \
PROBE_DISABLE_MCP="node_repl computer-use" \
  ./target/debug/probe codex
```

`PROBE_DISABLE_MCP`에는 `config.toml`의 `mcp_servers` 가운데 끌 서버 이름을 공백으로 구분해 적어요.
`PROBE_CODEX_CATALOG`에는 시험용 모델 목록 파일의 경로를 지정할 수 있어요.

에이전트 지침과 스킬을 주입하는 방법은 다음 명령으로 확인해요. 실제 모델을 호출해요.

```sh
node inject-check.mjs claude
PROBE_DISABLE_MCP="node_repl computer-use" node inject-check.mjs codex
```

결과와 설계에 미친 영향은 [시스템 설계](../../docs/system-design.md)의 4.1절과 8절에 있어요.
