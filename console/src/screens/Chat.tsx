import { For, Show, createEffect, createResource, createSignal, onCleanup } from "solid-js";

import * as api from "../api";
import type { ChatSession, Exchange } from "../chat";
import { Button } from "../components/Button";
import { CallList } from "../components/CallCard";
import { Card } from "../components/Card";
import { Composer, Conversation, Message } from "../components/Conversation";
import { ModelField } from "../components/ModelField";
import { Notice, Unreachable } from "../components/Notice";
import { Page } from "../components/Page";
import { Pill } from "../components/Pill";
import { PlaybookField } from "../components/PlaybookField";
import { NewWorkspace } from "../components/WorkspaceSwitcher";
import { useNav } from "../nav";
import { useWorkspaces } from "../workspace";

export interface ChatProps {
  session: ChatSession;
  model?: string | undefined;
}

const NOTES: Partial<Record<Exchange["status"], string>> = {
  writing: "Writing",
  stopped: "Stopped",
};

const answered = (exchange: Exchange) =>
  exchange.status !== "failed" || exchange.reply !== "" || exchange.calls.length > 0;

export function Chat(props: ChatProps) {
  const go = useNav();
  const [listed] = createResource(api.models);
  const [playbooks] = createResource(api.playbooks);
  const chat = () => props.session;
  const workspaces = useWorkspaces();
  const workspace = () => workspaces?.current();
  const noWorkspace = () => {
    const all = workspaces ? api.loaded(workspaces.listed) : undefined;
    return all?.length === 0;
  };
  const [creating, setCreating] = createSignal(false);

  const choices = () => (api.loaded(listed)?.models ?? []).map(api.modelName);
  const chosen = () => {
    const all = choices();
    return all.includes(chat().model()) ? chat().model() : (all[0] ?? "");
  };
  const takeOn = (name: string) => {
    chat().takeOn(name);
    const wanted = api.loaded(playbooks)?.find((playbook) => playbook.name === name)?.model;
    const found = api
      .loaded(listed)
      ?.models.find((model) => api.modelName(model) === wanted || model.id === wanted);
    if (found) chat().choose(api.modelName(found));
  };

  createEffect(() => {
    if (props.model) chat().choose(props.model);
  });
  onCleanup(() => chat().stop());

  return (
    <Page
      title="Chat"
      lead="Chat with any model you've connected. Chats aren't kept after you quit Synevyr."
      fill
      actions={
        <Button
          icon="plus"
          disabled={chat().busy() || chat().exchanges.length === 0}
          onClick={() => chat().clear()}
        >
          New Chat
        </Button>
      }
    >
      <Show when={api.loaded(listed)}>
        {(found) => (
          <>
            <Unreachable providers={found().unreachable} />
            <Show when={found().models.length === 0 && found().unreachable.length === 0}>
              <Card
                icon="chat"
                title="No models connected yet"
                detail="Connect an AI service and its models show up here."
                actions={
                  <Button kind="primary" onClick={() => go({ to: "connections" })}>
                    Open Connections
                  </Button>
                }
              />
            </Show>
            <Show when={found().models.length > 0 && noWorkspace()}>
              <Card
                icon="workspaces"
                title="No workspaces yet"
                detail="Make one for your project first. Chats keep their files in it."
                actions={
                  <Button kind="primary" icon="plus" onClick={() => setCreating(true)}>
                    New Workspace
                  </Button>
                }
              />
            </Show>
            <Show when={found().models.length > 0 && workspace()}>
              <div class="form-pair">
                <ModelField
                  models={found().models}
                  value={chosen()}
                  onChange={(model) => chat().choose(model)}
                  error={chat().refusedAt("/model")}
                />
                <PlaybookField
                  label="Playbook"
                  playbooks={api.loaded(playbooks) ?? []}
                  value={chat().playbook()}
                  hint="Give the model a role, with its own instructions and tools."
                  error={chat().refusedAt("/playbook")}
                  onChange={takeOn}
                />
              </div>
              <Show when={playbooks.error}>
                {(error) => (
                  <Notice kind="error">
                    Couldn't load the playbooks. {api.failureOf(error()).message}
                  </Notice>
                )}
              </Show>
              <Conversation>
                <Show when={chat().exchanges.length === 0}>
                  <div class="empty">Ask anything. The reply shows up as the model writes it.</div>
                </Show>
                <For each={chat().exchanges}>
                  {(exchange) => (
                    <>
                      <Message from="you" author="You" text={exchange.message} />
                      <Show when={answered(exchange)}>
                        <Message
                          from="model"
                          author={exchange.by}
                          note={NOTES[exchange.status]}
                          mark={
                            <Show when={exchange.no_tools}>
                              <Pill>No tools</Pill>
                            </Show>
                          }
                          text={exchange.reply}
                          writing={exchange.status === "writing"}
                          working={
                            exchange.status === "writing" &&
                            !exchange.calls.some((call) => call.status === "waiting")
                          }
                        >
                          <CallList
                            calls={exchange.calls}
                            onDecided={(call) => call && chat().decided(call)}
                          />
                        </Message>
                      </Show>
                      <Show when={exchange.status === "failed"}>
                        <Notice kind="error">
                          Couldn't get a reply from {exchange.by}. {exchange.failure}
                        </Notice>
                      </Show>
                    </>
                  )}
                </For>
              </Conversation>
              <Composer
                value={chat().draft()}
                busy={chat().busy()}
                onInput={(text) => chat().setDraft(text)}
                onSend={() => {
                  const current = workspace();
                  if (current) void chat().send(chosen(), chat().playbook(), current.id);
                }}
                onStop={() => chat().stop()}
              />
            </Show>
          </>
        )}
      </Show>
      <Show when={listed.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
      <Show when={workspaces?.listed.error}>
        {(error) => (
          <Notice kind="error">
            Couldn't load the workspaces. {api.failureOf(error()).message}
          </Notice>
        )}
      </Show>
      <Show when={creating()}>
        <NewWorkspace onClose={() => setCreating(false)} />
      </Show>
    </Page>
  );
}
