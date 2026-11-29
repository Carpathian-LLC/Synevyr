import { createContext, onCleanup, useContext } from "solid-js";

export type Section =
  "home" | "approvals" | "workflows" | "runs" | "agents" | "connections" | "settings";

export type Route =
  | { to: Exclude<Section, "workflows" | "runs"> }
  | { to: "workflows"; launch?: string | undefined }
  | { to: "workflow"; name: string | null }
  | { to: "runs" }
  | { to: "run"; id: number };

export function sectionOf(route: Route): Section {
  if (route.to === "workflow") return "workflows";
  if (route.to === "run") return "runs";
  return route.to;
}

export const Nav = createContext<(route: Route) => void>(() => undefined);

export function useNav(): (route: Route) => void {
  return useContext(Nav);
}

export const LIVE_MS = 2000;

export function every(ms: number, act: () => void): void {
  const timer = setInterval(act, ms);
  onCleanup(() => clearInterval(timer));
}
