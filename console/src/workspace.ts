import {
  type Accessor,
  type Resource,
  createContext,
  createResource,
  createSignal,
  useContext,
} from "solid-js";

import * as api from "./api";

export const CHOSEN_WORKSPACE = "synevyr.workspace";

export interface WorkspaceChoice {
  listed: Resource<api.Workspace[]>;
  current: Accessor<api.Workspace | undefined>;
  choose: (id: number) => void;
  reload: () => Promise<void>;
}

function kept(): number | undefined {
  const id = Number(localStorage.getItem(CHOSEN_WORKSPACE));
  return Number.isInteger(id) && id > 0 ? id : undefined;
}

export function createWorkspaceChoice(): WorkspaceChoice {
  const [listed, { refetch }] = createResource(api.workspaces);
  const [chosen, setChosen] = createSignal(kept());
  const current = () => {
    const all = api.loaded(listed) ?? [];
    return all.find((workspace) => workspace.id === chosen()) ?? all[0];
  };
  const choose = (id: number) => {
    setChosen(id);
    localStorage.setItem(CHOSEN_WORKSPACE, String(id));
  };
  return { listed, current, choose, reload: () => api.refreshed(refetch) };
}

export const WorkspaceChoice = createContext<WorkspaceChoice>();

export function useWorkspaces(): WorkspaceChoice | undefined {
  return useContext(WorkspaceChoice);
}
