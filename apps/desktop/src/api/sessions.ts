import { invoke } from "@tauri-apps/api/core";
import { syntheticSessionList } from "./synthetic";

export type Provider = "codex" | "claude";
export type SessionState =
  | "running"
  | "waiting_for_input"
  | "idle"
  | "interrupted"
  | "failed"
  | "no_recent_activity"
  | "unknown";

export type Session = {
  id: string;
  provider: Provider;
  native_id: string;
  title: string;
  cwd: string;
  parent_id: string | null;
  is_subagent: boolean;
  state: SessionState;
  last_activity_at: number;
};

export type SessionList = {
  sessions: Session[];
  unreadable_files: number;
};

export async function listSessions(): Promise<SessionList> {
  if (
    import.meta.env.DEV &&
    new URLSearchParams(window.location.search).get("fixture") === "1"
  ) {
    return syntheticSessionList;
  }
  return invoke<SessionList>("list_sessions");
}
