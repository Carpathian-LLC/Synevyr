import { For, Show, createMemo, createResource, createSignal, untrack } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card, Row, RowList } from "../components/Card";
import { TextField } from "../components/Field";
import { Notice } from "../components/Notice";
import { Page } from "../components/Page";
import { PlaybookField } from "../components/PlaybookField";
import { Revealed } from "../components/Revealed";
import { createFormFailure } from "../failure";
import { passFocus } from "../focus";
import { LIVE_MS, every, useNav, useRecount } from "../nav";

type Draft = "write" | number;

const EDGE_SPACE = /^\p{White_Space}+|\p{White_Space}+$/gu;

export function Memories() {
  const go = useNav();
  const recount = useRecount();
  const [memories, { refetch }] = createResource(() => api.memories(), {
    storage: api.reconcileBy<api.Memory[]>("id"),
  });
  const [playbooks] = createResource(api.playbooks);
  every(LIVE_MS, () => void refetch());
  const [draft, setDraft] = createSignal<Draft>();
  const [problem, setProblem] = createSignal<string>();

  const all = () => api.loaded(memories);
  const suggested = () => (all() ?? []).filter((memory) => memory.state === "suggested");
  const kept = () => (all() ?? []).filter((memory) => memory.state === "kept");
  const names = createMemo(() => [...new Set(kept().map((memory) => memory.playbook))].sort());
  const empty = () => all()?.length === 0 && draft() !== "write";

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
  const act = async (id: number, what: string, change: () => Promise<unknown>) => {
    if (acting.has(id)) return;
    acting.add(id);
    const pass = passFocus();
    setProblem();
    try {
      await change();
    } catch (error) {
      setProblem(`Couldn't ${what} the memory. ${api.failureOf(error).message}`);
    }
    recount();
    await api.refreshed(refetch);
    acting.delete(id);
    pass();
  };
  const write = () => open("write");

  return (
    <Page
      title="Memories"
      lead="Facts a playbook keeps for later answers. What a model suggests waits here until you keep or discard it."
      actions={
        <Button kind="primary" icon="plus" onClick={write}>
          Write a Memory
        </Button>
      }
    >
      <Show when={problem()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={draft() === "write" ? api.loaded(playbooks) : undefined}>
        {(listed) => (
          <Show
            when={listed().length > 0}
            fallback={
              <Card
                icon="playbooks"
                title="No playbooks yet"
                detail="Each memory belongs to a playbook. Make one, then write the memories it keeps."
                actions={
                  <Button kind="primary" onClick={() => go({ to: "playbooks" })}>
                    Open Playbooks
                  </Button>
                }
              />
            }
          >
            <Card
              title="Write a Memory"
              detail="One short fact the playbook keeps, such as who reads its answers or which tools the team runs."
            >
              <MemoryForm
                text=""
                playbooks={listed()}
                submit="Save Memory"
                onSave={(playbook, text) => api.writeMemory(playbook, text)}
                onClose={closed}
              />
            </Card>
          </Show>
        )}
      </Show>
      <Show when={draft() === "write" && playbooks.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the playbooks. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={suggested().length > 0}>
        <Card
          title="Suggestions"
          detail="A model suggested these while it worked. No answer sees one until you keep it."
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
                      detail={`For ${memory.playbook}`}
                      trail={
                        <>
                          <Button
                            kind="primary"
                            onClick={() =>
                              void act(memory.id, "keep", () => api.keepMemory(memory.id))
                            }
                          >
                            Keep
                          </Button>
                          <Button onClick={() => open(memory.id)}>Edit</Button>
                          <Button
                            onClick={() =>
                              void act(memory.id, "discard", () => api.removeMemory(memory.id))
                            }
                          >
                            Discard
                          </Button>
                        </>
                      }
                    />
                  }
                >
                  <Row detail={`For ${memory.playbook}`}>
                    <MemoryForm
                      text={memory.text}
                      submit="Keep"
                      onSave={(_, text) => api.keepMemory(memory.id, text)}
                      onClose={closed}
                    />
                  </Row>
                </Show>
              )}
            </For>
          </RowList>
        </Card>
      </Show>
      <For each={names()}>
        {(name) => (
          <Card icon="memories" title={name}>
            <RowList>
              <For each={kept().filter((memory) => memory.playbook === name)}>
                {(memory) => (
                  <Show
                    when={draft() === memory.id}
                    fallback={
                      <Row
                        wrap
                        title={<Revealed text={memory.text} />}
                        trail={
                          <>
                            <Button onClick={() => open(memory.id)}>Edit</Button>
                            <Button
                              onClick={() =>
                                void act(memory.id, "remove", () => api.removeMemory(memory.id))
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
                        onSave={(_, text) => api.keepMemory(memory.id, text)}
                        onClose={closed}
                      />
                    </Row>
                  </Show>
                )}
              </For>
            </RowList>
          </Card>
        )}
      </For>
      <Show when={empty()}>
        <Card
          icon="memories"
          title="No memories yet"
          detail="A memory is one short fact a playbook keeps, such as who reads its answers. Write one here, or keep one a model suggests in Chat or a run."
          actions={
            <Button kind="primary" onClick={write}>
              Write a Memory
            </Button>
          }
        />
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
  playbooks?: api.Playbook[];
  submit: string;
  onSave: (playbook: string, text: string) => Promise<unknown>;
  onClose: () => void;
}

function MemoryForm(props: MemoryFormProps) {
  const picks = untrack(() => props.playbooks);
  const [playbook, setPlaybook] = createSignal(picks?.[0]?.name ?? "");
  const [text, setText] = createSignal(untrack(() => props.text));
  const [busy, setBusy] = createSignal(false);
  const failure = createFormFailure(() => (picks ? ["/playbook", "/text"] : ["/text"]));
  const used = () => [...text().replace(EDGE_SPACE, "")].length;
  const count = () => `${used()} of ${api.MAX_MEMORY_CHARS} characters`;
  const textError = () =>
    failure.errorAt("/text") ??
    (used() > api.MAX_MEMORY_CHARS ? `${count()}. Keep one short fact.` : undefined);

  const save = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await props.onSave(playbook(), text());
      props.onClose();
    } catch (error) {
      failure.fail(error);
      setBusy(false);
    }
  };

  return (
    <div class="form">
      <Show when={failure.banner()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
      <Show when={picks}>
        {(listed) => (
          <PlaybookField
            label="Playbook"
            required
            playbooks={listed()}
            value={playbook()}
            hint="The playbook whose answers carry this memory."
            error={failure.errorAt("/playbook")}
            onChange={(value) => {
              setPlaybook(value);
              failure.clearAt("/playbook");
            }}
          />
        )}
      </Show>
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
