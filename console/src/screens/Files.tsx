import {
  Show,
  createEffect,
  createMemo,
  createResource,
  createSignal,
  on,
  untrack,
} from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { CodeEditor } from "../components/CodeEditor";
import { Confirm } from "../components/Confirm";
import { FileTree } from "../components/FileTree";
import { NameDialog } from "../components/NameDialog";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { type TreeRow, inside, nameOf, parentOf, placeIn, treeRows } from "../files";
import { plural, size } from "../text";
import { useWorkspaces } from "../workspace";

interface Opened {
  workspace: number;
  path: string;
}

type Asking = { kind: "file" | "folder" | "rename"; start: string };

const without = (drafts: Record<string, string>, path: string) =>
  Object.fromEntries(Object.entries(drafts).filter(([key]) => key !== path));

export function Files() {
  const choice = useWorkspaces();
  const current = () => choice?.current();
  const [listing, { refetch }] = createResource(
    () => current()?.id,
    (id) => api.workspaceFiles(id),
  );
  const [open, setOpen] = createSignal<ReadonlySet<string>>(new Set());
  const [chosen, setChosen] = createSignal<TreeRow>();
  const [opened, setOpened] = createSignal<Opened>();
  const [file, { mutate }] = createResource(opened, (at) =>
    api.readWorkspaceFile(at.workspace, at.path),
  );
  const [drafts, setDrafts] = createSignal<Record<string, string>>({});
  const [asking, setAsking] = createSignal<Asking>();
  const [problem, setProblem] = createSignal<string>();

  const currentId = createMemo(() => current()?.id);

  createEffect(
    on(
      currentId,
      () => {
        setOpen(new Set<string>());
        setChosen();
        setOpened();
        setDrafts({});
        setProblem();
      },
      { defer: true },
    ),
  );

  const rows = () => {
    const listed = api.loaded(listing);
    return listed
      ? treeRows(
          listed.files.map((one) => one.path),
          listed.folders,
          open(),
        )
      : [];
  };
  const shown = () => {
    const loaded = api.loaded(file);
    return loaded && loaded.path === opened()?.path ? loaded : undefined;
  };
  const draft = () => {
    const path = opened()?.path;
    return path === undefined ? undefined : drafts()[path];
  };
  const openFolders = (path: string) => {
    const next = new Set(open());
    for (let at = path; at !== ""; at = parentOf(at)) next.add(at);
    setOpen(next);
  };
  const openFile = (path: string) => {
    const id = current()?.id;
    if (id !== undefined) setOpened({ workspace: id, path });
  };

  const choose = (row: TreeRow) => {
    setChosen(row);
    if (!row.folder) return openFile(row.path);
    const next = new Set(open());
    if (!next.delete(row.path)) next.add(row.path);
    setOpen(next);
  };
  const act = async (what: string, change: (id: number) => Promise<unknown>) => {
    const id = current()?.id;
    if (id === undefined) return;
    setProblem();
    try {
      await change(id);
    } catch (error) {
      setProblem(`Couldn't ${what}. ${api.failureOf(error).message}`);
    }
    await choice?.reload();
    await api.refreshed(refetch);
  };
  const edit = (text: string) => {
    const loaded = shown();
    if (!loaded) return;
    setDrafts(
      text === loaded.text ? without(drafts(), loaded.path) : { ...drafts(), [loaded.path]: text },
    );
  };
  const save = () => {
    const loaded = shown();
    const text = draft();
    if (!loaded || text === undefined) return;
    return act(`save ${loaded.path}`, async (id) => {
      await api.saveWorkspaceFile(id, loaded.path, text);
      mutate({ ...loaded, text, bytes: new TextEncoder().encode(text).length });
      setDrafts((all) => (all[loaded.path] === text ? without(all, loaded.path) : all));
    });
  };
  const remove = (row: TreeRow) =>
    act(`delete ${row.path}`, async (id) => {
      await api.deleteWorkspaceFile(id, row.path);
      setOpened((now) => (now && inside(now.path, row.path) ? undefined : now));
      setChosen();
    });
  const clear = () =>
    act("clear the workspace", async (id) => {
      await api.clearWorkspace(id);
      setOpened();
      setChosen();
      setDrafts({});
    });

  const make = async (path: string, folder: boolean) => {
    const id = current()?.id;
    if (id === undefined) return;
    const made = await api.makeWorkspacePath(id, path, folder);
    openFolders(folder ? made.path : parentOf(made.path));
    setChosen({ path: made.path, name: nameOf(made.path), folder, depth: 0 });
    if (!folder) openFile(made.path);
    await api.refreshed(refetch);
    await choice?.reload();
  };
  const rename = async (from: string, to: string) => {
    const id = current()?.id;
    if (id === undefined) return;
    const moved = await api.moveWorkspacePath(id, from, to);
    const at = opened()?.path;
    if (at !== undefined && inside(at, from)) {
      const path = moved.path + at.slice(from.length);
      const kept = drafts()[at];
      if (kept !== undefined) setDrafts({ ...without(drafts(), at), [path]: kept });
      openFile(path);
    }
    openFolders(parentOf(moved.path));
    setChosen();
    await api.refreshed(refetch);
  };
  const submit = (asked: Asking, value: string) =>
    asked.kind === "rename" ? rename(asked.start, value) : make(value, asked.kind === "folder");
  const startIn = () => {
    const row = chosen();
    return placeIn(row ? (row.folder ? row.path : parentOf(row.path)) : undefined, "");
  };

  return (
    <Page
      title="Files"
      lead="Open a file in this workspace to edit it."
      fill
      actions={
        <Show when={current()}>
          <div class="row">
            <Button
              kind="primary"
              icon="plus"
              onClick={() => setAsking({ kind: "file", start: startIn() })}
            >
              New File
            </Button>
            <Button onClick={() => setAsking({ kind: "folder", start: startIn() })}>
              New Folder
            </Button>
            <Confirm label="Clear" confirm="Clear Workspace" onConfirm={() => void clear()} />
          </div>
        </Show>
      }
    >
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={listing.error}>
        {(error) => (
          <Notice kind="error">Couldn't list the files. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
      <Show
        when={current()}
        fallback={
          <Card
            icon="workspaces"
            title="No workspaces yet"
            detail="Make one with the switcher at the top of the sidebar."
          />
        }
      >
        {(workspace) => (
          <div class="files-layout">
            <Card
              title={workspace().name}
              detail={filesDetail(api.loaded(listing))}
              actions={
                <Show when={chosen()}>
                  {(row) => (
                    <div class="row">
                      <Button onClick={() => setAsking({ kind: "rename", start: row().path })}>
                        Rename
                      </Button>
                      <Confirm
                        label="Delete"
                        confirm={`Delete ${row().name}`}
                        onConfirm={() => void remove(row())}
                      />
                    </div>
                  )}
                </Show>
              }
            >
              <Show
                when={rows().length > 0}
                fallback={<div class="empty">No files yet. Make one with New File.</div>}
              >
                <FileTree rows={rows()} chosen={chosen()?.path} open={open()} onChoose={choose} />
              </Show>
            </Card>
            <Show
              when={opened()}
              keyed
              fallback={<Card icon="file" title="Choose a File" detail="Its text opens here." />}
            >
              <Show when={shown()}>
                {(loaded) => (
                  <Card
                    title={loaded().path}
                    detail={textDetail(loaded(), draft() !== undefined)}
                    actions={
                      <Button
                        kind="primary"
                        disabled={draft() === undefined}
                        onClick={() => void save()}
                      >
                        Save
                      </Button>
                    }
                  >
                    <Show
                      when={loaded().text !== null}
                      fallback={
                        <p>This file isn't text, such as an image. It can't be edited here.</p>
                      }
                    >
                      <CodeEditor
                        path={loaded().path}
                        text={untrack(() => draft() ?? loaded().text ?? "")}
                        readOnly={loaded().truncated}
                        onChange={edit}
                        onSave={() => void save()}
                      />
                    </Show>
                  </Card>
                )}
              </Show>
            </Show>
          </div>
        )}
      </Show>
      <Show when={file.error}>
        {(error) => (
          <Notice kind="error">Couldn't open the file. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
      <Show when={asking()} keyed>
        {(asked) => (
          <NameDialog
            {...DIALOGS[asked.kind]}
            start={asked.start}
            failed="Couldn't do that."
            onSubmit={(value) => submit(asked, value)}
            onClose={() => setAsking()}
          />
        )}
      </Show>
    </Page>
  );
}

function filesDetail(listed: api.WorkspaceFiles | undefined): string {
  if (!listed) return "";
  const counted = plural(listed.files.length, "file");
  return listed.truncated ? `${counted} or more. Only the first are listed.` : counted;
}

function textDetail(file: api.WorkspaceText, changed: boolean): string {
  if (file.truncated) return `${size(file.bytes)}. Too big to edit here, so only the start shows.`;
  return changed ? `${size(file.bytes)} · Not saved` : size(file.bytes);
}

const DIALOGS = {
  file: { title: "New File", label: "File name", button: "Make File", field: "/path" },
  folder: { title: "New Folder", label: "Folder name", button: "Make Folder", field: "/path" },
  rename: { title: "Rename", label: "New name", button: "Rename", field: "/to" },
} as const;
