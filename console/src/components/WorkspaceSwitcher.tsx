import { For, Show, createSignal, createUniqueId } from "solid-js";

import * as api from "../api";
import { createFormFailure } from "../failure";
import { useWorkspaces } from "../workspace";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { TextField } from "./Field";
import { Icon } from "./Icon";
import { Notice } from "./Notice";

const FIELDS = ["/name", "/description"];

export interface NewWorkspaceProps {
  onClose: () => void;
}

export function NewWorkspace(props: NewWorkspaceProps) {
  const choice = useWorkspaces();
  const [name, setName] = createSignal("");
  const [description, setDescription] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const refusal = createFormFailure(() => FIELDS);

  const create = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      const made = await api.createWorkspace(name(), description());
      await choice?.reload();
      choice?.choose(made.id);
      props.onClose();
    } catch (error) {
      refusal.fail(error);
      setBusy(false);
    }
  };

  return (
    <Dialog title="New Workspace" onClose={props.onClose}>
      <div class="form">
        <TextField label="Name" value={name()} onInput={setName} error={refusal.errorAt("/name")} />
        <TextField
          label="Description (optional)"
          multiline
          value={description()}
          onInput={setDescription}
          hint="What the project is about. It goes in the workspace's README."
          error={refusal.errorAt("/description")}
        />
        <Show when={refusal.banner()}>
          {(message) => <Notice kind="error">Couldn't make the workspace. {message()}</Notice>}
        </Show>
        <div class="row">
          <Button kind="primary" disabled={busy()} onClick={() => void create()}>
            Create Workspace
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

export interface DeleteWorkspaceProps {
  workspace: api.Workspace;
  onClose: () => void;
}

export function DeleteWorkspace(props: DeleteWorkspaceProps) {
  const choice = useWorkspaces();
  const [busy, setBusy] = createSignal(false);
  const [problem, setProblem] = createSignal<string>();

  const remove = async () => {
    if (busy()) return;
    setBusy(true);
    setProblem();
    try {
      await api.removeWorkspace(props.workspace.id);
      await choice?.reload();
      props.onClose();
    } catch (error) {
      setProblem(`Couldn't delete the workspace. ${api.failureOf(error).message}`);
      setBusy(false);
    }
  };

  return (
    <Dialog title={`Delete ${props.workspace.name}?`} onClose={props.onClose}>
      <div class="form">
        <p>
          This deletes the workspace's folder and every file in it, with its playbooks, workflows,
          workspace memories and finished runs. You can't get them back.
        </p>
        <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
        <div class="row">
          <Button kind="danger" disabled={busy()} onClick={() => void remove()}>
            Delete Workspace and Files
          </Button>
          <Button onClick={props.onClose}>Cancel</Button>
        </div>
      </div>
    </Dialog>
  );
}

export function WorkspaceSwitcher() {
  const choice = useWorkspaces();
  const menuId = createUniqueId();
  const [open, setOpen] = createSignal(false);
  const [creating, setCreating] = createSignal(false);
  const [deleting, setDeleting] = createSignal<api.Workspace>();
  let opener: HTMLButtonElement | undefined;

  const listed = () => (choice ? api.loaded(choice.listed) : undefined) ?? [];
  const isCurrent = (workspace: api.Workspace) => workspace.id === choice?.current()?.id;
  const shut = () => {
    setOpen(false);
    opener?.focus();
  };
  const pick = (workspace: api.Workspace) => {
    choice?.choose(workspace.id);
    shut();
  };
  const startNew = () => {
    setOpen(false);
    setCreating(true);
  };
  const doneNew = () => {
    setCreating(false);
    opener?.focus();
  };
  const startDelete = (workspace: api.Workspace) => {
    setOpen(false);
    setDeleting(workspace);
  };
  const doneDelete = () => {
    setDeleting();
    opener?.focus();
  };

  return (
    <div class="switcher" role="group" aria-label="Workspace">
      <button
        ref={opener}
        type="button"
        class="switcher-button"
        aria-expanded={open()}
        aria-controls={menuId}
        onClick={() => setOpen(!open())}
      >
        <Icon name="workspaces" />
        <span class="switcher-name">{choice?.current()?.name ?? "No workspace"}</span>
        <Icon name="chevron" />
      </button>
      <Show when={open()}>
        <div
          id={menuId}
          class="switcher-menu"
          onKeyDown={(event) => {
            if (event.key === "Escape") shut();
          }}
        >
          <For each={listed()}>
            {(workspace) => (
              <button
                type="button"
                class="sidebar-item"
                aria-current={isCurrent(workspace) ? "true" : undefined}
                onClick={() => pick(workspace)}
              >
                <span class="sidebar-item-label">{workspace.name}</span>
                <Show when={isCurrent(workspace)}>
                  <Icon name="check" />
                </Show>
              </button>
            )}
          </For>
          <button type="button" class="sidebar-item" onClick={startNew}>
            <Icon name="plus" />
            <span class="sidebar-item-label">New Workspace</span>
          </button>
          <Show when={choice?.current()}>
            {(current) => (
              <button type="button" class="sidebar-item" onClick={() => startDelete(current())}>
                <Icon name="trash" />
                <span class="sidebar-item-label">Delete Workspace</span>
              </button>
            )}
          </Show>
        </div>
      </Show>
      <Show when={creating()}>
        <NewWorkspace onClose={doneNew} />
      </Show>
      <Show when={deleting()}>
        {(workspace) => <DeleteWorkspace workspace={workspace()} onClose={doneDelete} />}
      </Show>
    </div>
  );
}
