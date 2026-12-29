import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { buildGroups, initialFilters, projectName, relativeTime, stateLabels } from "./view";
import { SessionsView } from "./view";

const sessions = [
  { id: "codex:root", provider: "codex" as const, native_id: "root", title: "Root", cwd: "/fixture/Book store", parent_id: null, is_subagent: false, state: "running" as const, last_activity_at: 120_000 },
  { id: "codex:child", provider: "codex" as const, native_id: "child", title: "Child", cwd: "/fixture/Book store", parent_id: "codex:root", is_subagent: true, state: "idle" as const, last_activity_at: 60_000 },
  { id: "claude:orphan", provider: "claude" as const, native_id: "orphan", title: "Orphan", cwd: "/fixture/Book store", parent_id: "claude:missing", is_subagent: true, state: "failed" as const, last_activity_at: 30_000 },
];

describe("session list view", () => {
  it("groups projects and folds subagents outside the top-level count", () => {
    const groups = buildGroups(sessions, initialFilters);
    expect(groups).toHaveLength(1);
    expect(groups[0]?.name).toBe("Book store");
    expect(groups[0]?.sessions[0]?.children.map((session) => session.id)).toEqual(["codex:child"]);
    expect(groups[0]?.orphans.map((session) => session.id)).toEqual(["claude:orphan"]);
  });

  it("filters both providers and evidence states", () => {
    expect(buildGroups(sessions, { tool: "codex", status: "all" })).toHaveLength(1);
    expect(buildGroups(sessions, { tool: "claude", status: "failed" })[0]?.orphans).toHaveLength(1);
    expect(buildGroups(sessions, { tool: "claude", status: "idle" })).toEqual([]);
  });

  it("uses an honest label for an open turn without recent records", () => {
    expect(stateLabels.no_recent_activity).toBe("기록 없음");
    expect(stateLabels).not.toHaveProperty("stopped");
  });

  it("handles folder names and relative times", () => {
    expect(projectName("/fixture/bookstore/")).toBe("bookstore");
    expect(projectName("/")).toBe("/");
    expect(relativeTime(0, 60_000)).toBe("1분 전");
  });

  it("renders accessible controls and an unreadable-file notice", () => {
    const html = renderToStaticMarkup(
      createElement(SessionsView, {
        data: { sessions, unreadable_files: 2 },
        error: false,
        filters: initialFilters,
        expanded: new Set<string>(),
        now: 180_000,
        onFiltersChange: () => undefined,
        onToggle: () => undefined,
      }),
    );
    expect(html).toContain("읽지 못한 파일 2개");
    expect(html).toContain("1개 작업");
    expect(html).toContain("하위 작업 1개 펼치기");
    expect(html).toContain("상위 세션을 찾지 못한 하위 작업 1개");
    expect(html).toContain('id="project-0"');
    expect(html).toContain('aria-labelledby="project-0"');
    expect(html).not.toContain("project-/fixture");
    expect(html).not.toContain(">Child<");
  });
});
