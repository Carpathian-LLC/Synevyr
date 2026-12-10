import { For, Show, createResource, createSignal } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { Confirm } from "../components/Confirm";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { plural, size } from "../text";

const nameOf = (playbook: string | null) => playbook ?? "General";

const holds = (workspace: api.Workspace) =>
  `${plural(workspace.files, "file")}${workspace.more ? " or more" : ""} · ${size(workspace.bytes)}`;

export function Workspaces() {
  const [workspaces, { refetch }] = createResource(api.workspaces);
  const [chosen, setChosen] = createSignal<string | null>(null);
  const [files, { refetch: refetchFiles }] = createResource(
    () => ({ playbook: chosen() }),
    ({ playbook }) => api.workspaceFiles(playbook),
  );
  const [shown, setShown] = createSignal<string>();
  const [text] = createResource(
    () => {
      const path = shown();
      return path === undefined ? undefined : { playbook: chosen(), path };
    },
    ({ playbook, path }) => api.readWorkspaceFile(playbook, path),
  );
  const [problem, setProblem] = createSignal<string>();

  const choose = (playbook: string | null) => {
    setProblem();
    setShown();
    setChosen(playbook);
  };
  const act = async (what: string, change: () => Promise<unknown>) => {
    setProblem();
    try {
      await change();
    } catch (error) {
      setProblem(`Couldn't ${what}. ${api.failureOf(error).message}`);
    }
    void refetch();
    void refetchFiles();
  };
  const remove = (path: string) => {
    const playbook = chosen();
    const showing = shown() === path;
    return act(`delete ${path}`, async () => {
      await api.deleteWorkspaceFile(playbook, path);
      if (showing) setShown();
    });
  };
  const clear = () => {
    const playbook = chosen();
    return act("clear the workspace", async () => {
      await api.clearWorkspace(playbook);
      setShown();
    });
  };
  const openFolder = () => {
    const playbook = chosen();
    return act("open the folder", () => api.openWorkspaceFolder(playbook));
  };

  return (
    <Page
      title="Workspaces"
      lead="Folders where models write and run code. General chats share one, and each playbook keeps its own."
    >
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={workspaces.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the workspaces. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={api.loaded(workspaces)}>
        {(listed) => (
          <Card title="All Workspaces" detail="Choose one to see its files.">
            <RowList>
              <For each={listed()}>
                {(workspace) => (
                  <Row
                    title={nameOf(workspace.playbook)}
                    detail={holds(workspace)}
                    onOpen={() => choose(workspace.playbook)}
                  />
                )}
              </For>
            </RowList>
          </Card>
        )}
      </Show>
      <Show when={api.loaded(files)}>
        {(listed) => (
          <Show
            when={listed().files.length > 0}
            fallback={
              <Card
                icon="workspaces"
                title="No files yet"
                detail={`${nameOf(chosen())} has no files. A model writes here when it uses the workspace tools.`}
                actions={<Button onClick={() => void openFolder()}>Open Folder</Button>}
              />
            }
          >
            <Card
              title={`${nameOf(chosen())} Files`}
              detail={
                listed().truncated
                  ? "Only the first files are listed. Open the folder to see the rest."
                  : "Choose a file to read it."
              }
              actions={
                <div class="row">
                  <Button onClick={() => void openFolder()}>Open Folder</Button>
                  <Confirm label="Clear" confirm="Clear Workspace" onConfirm={() => void clear()} />
                </div>
              }
            >
              <RowList>
                <For each={listed().files}>
                  {(file) => (
                    <Row
                      title={file.path}
                      detail={size(file.bytes)}
                      onOpen={() => setShown(file.path)}
                      trail={
                        <Button
                          kind="quiet"
                          icon="trash"
                          label={`Delete ${file.path}`}
                          onClick={() => void remove(file.path)}
                        />
                      }
                    />
                  )}
                </For>
              </RowList>
            </Card>
          </Show>
        )}
      </Show>
      <Show when={shown() !== undefined ? api.loaded(text) : undefined}>
        {(file) => <FileText file={file()} onClose={() => setShown()} />}
      </Show>
      <Show when={text.error}>
        {(error) => (
          <Notice kind="error">Couldn't read the file. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
    </Page>
  );
}

function FileText(props: { file: api.WorkspaceText; onClose: () => void }) {
  return (
    <Card
      title={props.file.path}
      detail={`${size(props.file.bytes)}${props.file.truncated ? ", showing the start" : ""}`}
      actions={<Button onClick={() => props.onClose()}>Close</Button>}
    >
      <Show
        when={props.file.text}
        fallback={<p>This file isn't text, such as an image. Open the folder to see it.</p>}
      >
        {(text) => (
          <pre class="output">
            <Revealed text={text()} />
          </pre>
        )}
      </Show>
    </Card>
  );
}
