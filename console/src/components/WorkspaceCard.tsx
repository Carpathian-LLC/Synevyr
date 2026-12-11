import { Show, createSignal } from "solid-js";

import * as api from "../api";
import { plural, size } from "../text";
import { useWorkspaces } from "../workspace";
import { Button } from "./Button";
import { Card } from "./Card";
import { Confirm } from "./Confirm";
import { NameDialog } from "./NameDialog";
import { Notice } from "./Notice";

const holds = (workspace: api.Workspace) =>
  `${plural(workspace.files, "file")}${workspace.more ? " or more" : ""} · ${size(workspace.bytes)}`;

export interface WorkspaceCardProps {
  workspace: api.Workspace;
}

export function WorkspaceCard(props: WorkspaceCardProps) {
  const choice = useWorkspaces();
  const [problem, setProblem] = createSignal<string>();
  const [renaming, setRenaming] = createSignal(false);

  const act = async (what: string, change: (id: number) => Promise<unknown>) => {
    setProblem();
    try {
      await change(props.workspace.id);
    } catch (error) {
      setProblem(`Couldn't ${what}. ${api.failureOf(error).message}`);
    }
    await choice?.reload();
  };
  const rename = async (name: string) => {
    await api.renameWorkspace(props.workspace.id, name);
    await choice?.reload();
  };

  return (
    <>
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Card
        icon="workspaces"
        title={props.workspace.name}
        detail={`${props.workspace.description || "No description."} ${holds(props.workspace)}.`}
        actions={
          <div class="row">
            <Button onClick={() => setRenaming(true)}>Rename</Button>
            <Button
              onClick={() => void act("open the folder", (id) => api.openWorkspaceFolder(id))}
            >
              Open Folder
            </Button>
            <Confirm
              label="Delete"
              confirm="Delete Workspace and Files"
              onConfirm={() => void act("delete the workspace", (id) => api.removeWorkspace(id))}
            />
          </div>
        }
      />
      <Show when={renaming()}>
        <NameDialog
          title="Rename Workspace"
          label="Name"
          button="Save"
          field="/name"
          start={props.workspace.name}
          failed="Couldn't rename it."
          onSubmit={rename}
          onClose={() => setRenaming(false)}
        />
      </Show>
    </>
  );
}
