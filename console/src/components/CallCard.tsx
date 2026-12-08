import { For, Match, Show, Switch, createSignal } from "solid-js";

import * as api from "../api";
import { passFocus } from "../focus";
import { useNav, useRecount } from "../nav";
import { revealedText } from "../text";
import { argumentsOf, gradeLabel, resultText } from "../tools";
import { Button } from "./Button";
import { Notice } from "./Notice";
import { Revealed } from "./Revealed";
import { CallStatusBadge } from "./Status";

export interface CallCardProps {
  call: api.ToolCall;
  onDecided?: (call: api.ToolCall) => unknown;
}

export function CallCard(props: CallCardProps) {
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<{ what: string; why: string }>();
  const [open, setOpen] = createSignal(false);
  const go = useNav();
  const recount = useRecount();
  const given = () => argumentsOf(props.call.arguments);
  const suggests = () => props.call.tool === "memory.suggest";

  const decide = async (approve: boolean) => {
    const pass = passFocus();
    setBusy(true);
    setFailure();
    try {
      const decided = await api.decideCall(props.call.id, approve);
      recount();
      await props.onDecided?.(decided);
    } catch (error) {
      setFailure({ what: approve ? "approve" : "decline", why: api.failureOf(error).message });
    } finally {
      setBusy(false);
    }
    pass();
  };

  return (
    <div
      class="call"
      classList={{ decision: props.call.status === "waiting" }}
      role="group"
      aria-label={revealedText(props.call.tool)}
    >
      <div class="step-head">
        <div>
          <div class="step-name">
            <Revealed text={props.call.tool} />
          </div>
          <div class="step-meta">{gradeLabel(props.call.grade)}</div>
        </div>
        <CallStatusBadge status={props.call.status} />
      </div>
      <Show when={given().length > 0} fallback={<div class="step-meta">No arguments</div>}>
        <dl class="facts">
          <For each={given()}>
            {(fact) => (
              <>
                <dt>
                  <Revealed text={fact.label} />
                </dt>
                <dd>
                  <Revealed text={fact.value} />
                </dd>
              </>
            )}
          </For>
        </dl>
      </Show>
      <Switch>
        <Match when={props.call.status === "waiting"}>
          <div class="step-meta">
            Approve runs it with the details above. Decline tells the model it didn't run.
          </div>
          <div class="decision-buttons">
            <Button
              kind="primary"
              icon="check"
              large
              disabled={busy()}
              onClick={() => void decide(true)}
            >
              Approve
            </Button>
            <Button
              kind="danger"
              icon="cross"
              large
              disabled={busy()}
              onClick={() => void decide(false)}
            >
              Decline
            </Button>
          </div>
        </Match>
        <Match when={props.call.status === "done"}>
          <Show when={suggests()}>
            <div class="step-meta">Suggested a memory. Keep or discard it in Memories.</div>
          </Show>
          <div class="row">
            <Button kind="quiet" onClick={() => setOpen(!open())}>
              {open() ? "Hide Result" : "Show Result"}
            </Button>
            <Show when={suggests()}>
              <Button kind="quiet" onClick={() => go({ to: "memories" })}>
                Open Memories
              </Button>
            </Show>
          </div>
          <Show when={open()}>
            <pre class="output">
              <Revealed text={resultText(props.call.result ?? "")} />
            </pre>
          </Show>
        </Match>
        <Match when={props.call.status === "failed"}>
          <Notice kind="error">
            Couldn't run <Revealed text={props.call.tool} />.{" "}
            <Revealed text={props.call.result ?? ""} />
          </Notice>
        </Match>
        <Match when={props.call.status === "declined"}>
          <div class="step-meta">It didn't run. The model was told you declined it.</div>
        </Match>
        <Match when={props.call.status === "stopped"}>
          <div class="step-meta">Stopped before it finished.</div>
        </Match>
      </Switch>
      <Show when={failure()}>
        {(failed) => (
          <Notice kind="error">
            Couldn't {failed().what} <Revealed text={props.call.tool} />. {failed().why}
          </Notice>
        )}
      </Show>
    </div>
  );
}

export interface CallListProps {
  calls: api.ToolCall[];
  onDecided?: (call: api.ToolCall) => unknown;
}

export function CallList(props: CallListProps) {
  const callWith = (id: string) => props.calls.find((call) => call.id === id);
  return (
    <Show when={props.calls.length > 0}>
      <div class="calls">
        <For each={props.calls.map((call) => call.id)}>
          {(id) => (
            <Show when={callWith(id)}>
              {(call) => (
                <CallCard call={call()} onDecided={(decided) => props.onDecided?.(decided)} />
              )}
            </Show>
          )}
        </For>
      </div>
    </Show>
  );
}
