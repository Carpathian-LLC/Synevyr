import { For, Show, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { Revealed } from "../components/Revealed";
import { createFormFailure } from "../failure";
import { passFocus } from "../focus";
import { LIVE_MS, every, useRecount } from "../nav";
import { useWorkspaces } from "../workspace";

export type MemoryScope = "project" | "platform";

type Draft = "write" | number;

const EDGE_SPACE = /^\p{White_Space}+|\p{White_Space}+$/gu;

const PAGES = {
  project: {
    title: "Project Memories",
    lead: "Facts this workspace's chats and runs remember.",
    empty: "Write one, or keep one a model suggests in Chat or a run.",
  },
  platform: {
    title: "Platform Memories",
    lead: "Facts every chat and run remembers, in every workspace.",
    empty: "Write one, or make a project memory a platform memory.",
  },
};

export interface MemoriesProps {
  scope: MemoryScope;
}

export function Memories(props: MemoriesProps) {
  const scope = untrack(() => props.scope);
  const page = PAGES[scope];
  const recount = useRecount();
  const choice = useWorkspaces();
  const owner = () => (scope === "platform" ? null : choice?.current()?.id);
  const filter = (): api.MemoryFilter | false => {
    const id = owner();
    if (id === undefined) return false;
    return id === null ? { platform: true } : { workspace: id };
  };
  const [memories, { refetch }] = createResource(filter, api.memories, {
    storage: api.reconcileBy<api.Memory[]>("id"),
  });
  every(LIVE_MS, () => void refetch());
  const [draft, setDraft] = createSignal<Draft>();
  const [problem, setProblem] = createSignal<string>();

  const all = () => api.loaded(memories);
  const suggested = () => (all() ?? []).filter((memory) => memory.state === "suggested");
  const kept = () => (all() ?? []).filter((memory) => memory.state === "kept");
  const empty = () => all()?.length === 0 && draft() !== "write";
  const homeless = () =>
    scope === "project" && choice !== undefined && api.loaded(choice.listed)?.length === 0;

  const open = (next: Draft) => {
    setProblem();
    setDraft(next);
  };
  const closed = () => {
    setDraft();
    recount();
    void refetch();
  };
  const acting = new Set<number>();
  const act = async (id: number, failed: string, change: () => Promise<unknown>) => {
    if (acting.has(id)) return;
    acting.add(id);
    const pass = passFocus();
    setProblem();
    try {
      await change();
    } catch (error) {
      setProblem(`${failed} ${api.failureOf(error).message}`);
    }
    recount();
    await api.refreshed(refetch);
    acting.delete(id);
    pass();
  };

  return (
    <Page
      title={page.title}
      lead={page.lead}
      actions={
        <Show when={owner() !== undefined}>
          <Button kind="primary" icon="plus" onClick={() => open("write")}>
            Write a Memory
          </Button>
        </Show>
      }
    >
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={homeless()}>
        <Card
          icon="workspaces"
          title="No workspaces yet"
          detail="Make one with the switcher at the top of the sidebar."
        />
      </Show>
      <Show when={draft() === "write" && owner() !== undefined}>
        <Card
          title="Write a Memory"
          detail="One short fact, like who reads the answers or which tools your team uses."
        >
          <MemoryForm
            text=""
            submit="Save Memory"
            onSave={(text) => api.writeMemory(owner() ?? null, text)}
            onClose={closed}
          />
        </Card>
      </Show>
      <Show when={suggested().length > 0}>
        <Card
          title="Suggestions"
          detail="A model suggested these. They aren't used until you keep them."
        >
          <RowList>
            <For each={suggested()}>
              {(memory) => (
                <Show
                  when={draft() === memory.id}
                  fallback={
                    <Row
                      wrap
                      title={<Revealed text={memory.text} />}
                      trail={
                        <>
                          <Button
                            kind="primary"
                            onClick={() =>
                              void act(memory.id, "Couldn't keep the memory.", () =>
                                api.keepMemory(memory.id),
                              )
                            }
                          >
                            Keep
                          </Button>
                          <Button onClick={() => open(memory.id)}>Edit</Button>
                          <Button
                            onClick={() =>
                              void act(memory.id, "Couldn't discard the memory.", () =>
                                api.removeMemory(memory.id),
                              )
                            }
                          >
                            Discard
                          </Button>
                        </>
                      }
                    />
                  }
                >
                  <Row>
                    <MemoryForm
                      text={memory.text}
                      submit="Keep"
                      onSave={(text) => api.keepMemory(memory.id, text)}
                      onClose={closed}
                    />
                  </Row>
                </Show>
              )}
            </For>
          </RowList>
        </Card>
      </Show>
      <Show when={kept().length > 0}>
        <Card icon="memories" title="Kept Memories">
          <RowList>
            <For each={kept()}>
              {(memory) => (
                <Show
                  when={draft() === memory.id}
                  fallback={
                    <Row
                      wrap
                      title={<Revealed text={memory.text} />}
                      trail={
                        <>
                          <Show when={scope === "project"}>
                            <Button
                              onClick={() =>
                                void act(memory.id, "Couldn't make it a platform memory.", () =>
                                  api.promoteMemory(memory.id),
                                )
                              }
                            >
                              Make Platform Memory
                            </Button>
                          </Show>
                          <Button onClick={() => open(memory.id)}>Edit</Button>
                          <Button
                            onClick={() =>
                              void act(memory.id, "Couldn't remove the memory.", () =>
                                api.removeMemory(memory.id),
                              )
                            }
                          >
                            Remove
                          </Button>
                        </>
                      }
                    />
                  }
                >
                  <Row>
                    <MemoryForm
                      text={memory.text}
                      submit="Save"
                      onSave={(text) => api.keepMemory(memory.id, text)}
                      onClose={closed}
                    />
                  </Row>
                </Show>
              )}
            </For>
          </RowList>
        </Card>
      </Show>
      <Show when={empty()}>
        <Card icon="memories" title="No memories yet" detail={page.empty} />
      </Show>
      <Show when={memories.error}>
        {(error) => (
          <Notice kind="error">Couldn't load the memories. {api.failureOf(error()).message}</Notice>
        )}
      </Show>
    </Page>
  );
}

interface MemoryFormProps {
  text: string;
  submit: string;
  onSave: (text: string) => Promise<unknown>;
  onClose: () => void;
}

function MemoryForm(props: MemoryFormProps) {
  const [text, setText] = createSignal(untrack(() => props.text));
  const [busy, setBusy] = createSignal(false);
  const failure = createFormFailure(() => ["/text"]);
  const used = () => [...text().replace(EDGE_SPACE, "")].length;
  const count = () => `${used()} of ${api.MAX_MEMORY_CHARS} characters`;
  const textError = () =>
    failure.errorAt("/text") ??
    (used() > api.MAX_MEMORY_CHARS ? `${count()}. Keep one short fact.` : undefined);

  const save = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await props.onSave(text());
      props.onClose();
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  return (
    <div class="form">
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <TextField
        label="Memory"
        multiline
        value={text()}
        onInput={(value) => {
          setText(value);
          failure.clearAt("/text");
        }}
        placeholder="The reader is the finance team."
        hint={count()}
        error={textError()}
      />
      <div class="row">
        <Button kind="primary" onClick={() => void save()}>
          {props.submit}
        </Button>
        <Button onClick={() => props.onClose()}>Cancel</Button>
      </div>
    </div>
  );
}
