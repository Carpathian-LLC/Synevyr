import { createContext, onCleanup, useContext } from "solid-js";

export type Section =
  | "home"
  | "chat"
  | "workflows"
  | "approvals"
  | "runs"
  | "agents"
  | "connections"
  | "integrations"
  | "access"
  | "settings"
  | "tutorial"
  | "playbooks"
  | "library"
  | "toolkit"
  | "skills"
  | "memories"
  | "platform-memories"
  | "files";

export type Route =
  | { to: Exclude<Section, "chat" | "runs"> }
  | { to: "chat"; model?: string | undefined }
  | { to: "runs" }
  | { to: "run"; id: number }
  | { to: "workflow"; name: string | null }
  | { to: "playbook"; name: string | null; library?: boolean }
  | { to: "skill"; name: string | null }
  | { to: "integration"; name: string | null }
  | { to: "level"; id: string };

export function sectionOf(route: Route): Section {
  if (route.to === "run") return "runs";
  if (route.to === "workflow") return "workflows";
  if (route.to === "playbook") return route.library ? "library" : "playbooks";
  if (route.to === "skill") return "skills";
  if (route.to === "integration") return "integrations";
  if (route.to === "level") return "access";
  return route.to;
}

export const Nav = createContext<(route: Route) => void>(() => undefined);

export function useNav(): (route: Route) => void {
  return useContext(Nav);
}

export const Recount = createContext<() => void>(() => undefined);

export function useRecount(): () => void {
  return useContext(Recount);
}

export const LIVE_MS = 2000;

export function every(ms: number, act: () => void): void {
  const timer = setInterval(act, ms);
  onCleanup(() => clearInterval(timer));
}
