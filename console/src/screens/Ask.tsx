import { For, Show, createEffect, createResource, createSignal, onCleanup } from "solid-js";

import * as api from "../api";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { SelectField, TextField } from "../components/Field";
import { Notice } from "../components/Notice";

interface Turn {
  role: "user" | "assistant";
  content: string;
  by?: string;
}

export interface AskProps {
  onConnect: () => void;
}

export function Ask(props: AskProps) {
  const [listed] = createResource(api.models);
  const [model, setModel] = createSignal("");
  const [draft, setDraft] = createSignal("");
  const [turns, setTurns] = createSignal<Turn[]>([]);
  const [streaming, setStreaming] = createSignal("");
  const [inFlight, setInFlight] = createSignal<string>();
  const [failure, setFailure] = createSignal<string>();

  const choices = () =>
    (api.loaded(listed)?.models ?? []).map((m) => ({
      value: `${m.provider}/${m.id}`,
      label: `${m.provider}/${m.id}`,
    }));

  createEffect(() => {
    const first = choices()[0];
    if (model() === "" && first) setModel(first.value);
  });

  const send = async () => {
    const text = draft().trim();
    if (text === "" || inFlight()) return;
    const conversation: Turn[] = [...turns(), { role: "user", content: text }];
    setTurns(conversation);
    setDraft("");
    setFailure();
    setStreaming("");
    const request = crypto.randomUUID();
    setInFlight(request);
    const messages = conversation.map(({ role, content }) => ({ role, content }));
    try {
      const answer = await api.ask(request, model() || undefined, messages, (piece) =>
        setStreaming((sofar) => sofar + piece),
      );
      setTurns([
        ...conversation,
        { role: "assistant", content: answer.text, by: `${answer.provider}/${answer.model}` },
      ]);
    } catch (error) {
      const why = api.failureOf(error);
      const partial = streaming();
      if (partial !== "") {
        setTurns([...conversation, { role: "assistant", content: partial, by: "Stopped" }]);
      }
      if (why.code !== api.CANCELLED) setFailure(why.message);
    } finally {
      setStreaming("");
      setInFlight();
    }
  };

  const stop = () => {
    const request = inFlight();
    if (request) void api.cancel(request);
  };
  onCleanup(stop);

  const startOver = () => {
    setTurns([]);
    setFailure();
  };

  return (
    <div class="card-list">
      <Show when={api.loaded(listed)}>
        {(found) => (
          <Show
            when={found().models.length > 0}
            fallback={
              <Card
                title="No models yet"
                detail="Connect a provider to start asking."
                actions={
                  <Button kind="primary" onClick={() => props.onConnect()}>
                    Connect a Provider
                  </Button>
                }
              />
            }
          >
            <SelectField label="Model" value={model()} choices={choices()} onChange={setModel} />
            <Card>
              <div class="conversation">
                <For each={turns()}>
                  {(turn) => (
                    <div>
                      <div class="turn-author">{turn.role === "user" ? "You" : turn.by}</div>
                      <div class="turn">{turn.content}</div>
                    </div>
                  )}
                </For>
                <Show when={inFlight()}>
                  <div>
                    <div class="turn-author">{model()}</div>
                    <div class="turn">{streaming()}</div>
                  </div>
                </Show>
              </div>
            </Card>
            <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
            <TextField
              label="Prompt"
              multiline
              value={draft()}
              onInput={setDraft}
              onSubmit={() => void send()}
              placeholder="Enter to send, Shift and Enter for a new line"
            />
            <div class="row">
              <Show
                when={inFlight()}
                fallback={
                  <Button kind="primary" onClick={() => void send()}>
                    Send
                  </Button>
                }
              >
                <Button onClick={stop}>Stop</Button>
              </Show>
              <Button onClick={startOver} disabled={inFlight() !== undefined}>
                New conversation
              </Button>
            </div>
          </Show>
        )}
      </Show>
      <Show when={listed.error}>
        {(error) => <Notice kind="error">{api.failureOf(error()).message}</Notice>}
      </Show>
    </div>
  );
}
