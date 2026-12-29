import type { ComponentType } from "react";
import { SessionsScreen } from "./sessions/SessionsScreen";

export type ScreenDefinition = {
  id: string;
  label: string;
  icon: "sessions";
  component: ComponentType;
};

export const screens = [
  {
    id: "sessions",
    label: "세션",
    icon: "sessions",
    component: SessionsScreen,
  },
] as const satisfies readonly ScreenDefinition[];
