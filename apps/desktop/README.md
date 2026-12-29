# 데스크톱 앱

Tauri 2, React, Vite로 만든 Aspido의 macOS 앱이에요. 이 Mac의 최근 14일 Codex와 Claude Code 세션을 프로젝트 폴더별로 보여 줘요.

## 준비

- macOS Command Line Tools
- Rust stable과 `rustfmt`, `clippy`
- Node.js 24와 pnpm 10.34.5

## 실행과 빌드

```sh
cd apps/desktop
pnpm install --frozen-lockfile
pnpm tauri build --bundles app
```

앱은 `../../target/release/bundle/macos/Aspido.app`에 생겨요. Finder에서 열거나 아래처럼 실행할 수 있어요.

```sh
open ../../target/release/bundle/macos/Aspido.app
```

개발 서버만 실행할 때는 `pnpm dev`를 사용해요. 개발 모드에서 `http://127.0.0.1:1420/?fixture=1`을 열면 저장소에 들어 있는 가상 기록으로 화면을 볼 수 있어요. 이 경로는 실제 기록을 읽지 않아요.

## 검사

```sh
pnpm test
pnpm typecheck
pnpm tauri build --bundles app
```

화면은 Rust의 `list_sessions` 명령으로만 목록을 받아요. 기록 파일은 `crates/adapters`에서 읽고, Tauri 파일·셸·HTTP 권한은 사용하지 않아요. 모든 테스트와 화면 캡처에는 가상의 기록만 사용해요.
