import type { SessionList } from "./sessions";

const minute = 60_000;
const now = Date.now();

export const syntheticSessionList: SessionList = {
  unreadable_files: 1,
  sessions: [
    {
      id: "codex:guide",
      provider: "codex",
      native_id: "guide",
      title: "릴리스 순서 점검",
      cwd: "/Users/example/Projects/bookstore",
      parent_id: null,
      is_subagent: false,
      state: "running",
      last_activity_at: now - minute,
    },
    {
      id: "codex:guide-helper",
      provider: "codex",
      native_id: "guide-helper",
      title: "배포 설정 조사",
      cwd: "/Users/example/Projects/bookstore",
      parent_id: "codex:guide",
      is_subagent: true,
      state: "idle",
      last_activity_at: now - 4 * minute,
    },
    {
      id: "claude:draft",
      provider: "claude",
      native_id: "draft",
      title: "주문 화면 문구 다듬기",
      cwd: "/Users/example/Projects/bookstore",
      parent_id: null,
      is_subagent: false,
      state: "no_recent_activity",
      last_activity_at: now - 27 * minute,
    },
    {
      id: "claude:map",
      provider: "claude",
      native_id: "map",
      title: "지도 타일 캐시 비교",
      cwd: "/Users/example/Projects/weather-map",
      parent_id: null,
      is_subagent: false,
      state: "idle",
      last_activity_at: now - 2 * 60 * minute,
    },
    {
      id: "codex:game",
      provider: "codex",
      native_id: "game",
      title: "보스전 테스트 정리",
      cwd: "/Users/example/Projects/rpg-defence",
      parent_id: null,
      is_subagent: false,
      state: "failed",
      last_activity_at: now - 22 * 60 * minute,
    },
  ],
};
