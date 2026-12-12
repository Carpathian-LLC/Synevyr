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
import { PastChats } from "../components/PastChats";
import { Pill } from "../components/Pill";
import { PlaybookField } from "../components/PlaybookField";
import { useNav } from "../nav";
import { inWorkspace, useWorkspaces } from "../workspace";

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

const responded = (exchange: Exchange) => exchange.reply !== "" || exchange.calls.length > 0;

export function Chat(props: ChatProps) {
  const go = useNav();
  const [listed] = createResource(api.models);
  const [playbooks] = createResource(api.playbooks);
  const chat = () => props.session;
  const workspaces = useWorkspaces();
  const workspace = () => workspaces?.current();
  const [browsing, setBrowsing] = createSignal(false);
  const opened = (saved: api.SavedChat) => {
    chat().open(saved);
    setBrowsing(false);
  };
  const deleted = (id: string) => {
    if (chat().conversation() === id) chat().clear();
  };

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
      fill
      actions={
        <>
          <Show when={workspace()}>
            <Button
              icon={browsing() ? "back" : "clock"}
              disabled={chat().busy()}
              onClick={() => setBrowsing(!browsing())}
            >
              {browsing() ? "Back to Chat" : "Past Chats"}
            </Button>
          </Show>
          <Button
            icon="plus"
            disabled={chat().busy() || (chat().exchanges.length === 0 && !browsing())}
            onClick={() => {
              chat().clear();
              setBrowsing(false);
            }}
          >
            New Chat
          </Button>
        </>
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
            <Show when={browsing() && workspace()}>
              {(current) => (
                <PastChats workspace={current().id} onOpen={opened} onDeleted={deleted} />
              )}
            </Show>
            <Show when={!browsing() && found().models.length > 0 && workspace()}>
              <div class="form-pair">
                <ModelField
                  models={found().models}
                  value={chosen()}
                  onChange={(model) => chat().choose(model)}
                  error={chat().refusedAt("/model")}
                />
                <PlaybookField
                  label="Playbook"
                  playbooks={inWorkspace(api.loaded(playbooks), workspace()?.id)}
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
              <Conversation short={!chat().exchanges.some(responded)}>
                <Show when={chat().exchanges.length === 0}>
                  <div class="chat-start">
                    <p class="chat-start-title">What should we work on?</p>
                    <ul>
                      <li>Read, write and tidy the files here</li>
                      <li>Build playbooks and the Plays inside them</li>
                      <li>Write skills</li>
                      <li>Save workspace memories</li>
                    </ul>
                  </div>
                </Show>
                <For each={chat().exchanges}>
                  {(exchange) => (
                    <>
                      <Message from="you" text={exchange.message} />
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
    </Page>
  );
}
