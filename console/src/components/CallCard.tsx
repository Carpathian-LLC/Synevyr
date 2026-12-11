import { For, Match, Show, Switch, createSignal, createUniqueId } from "solid-js";

import * as api from "../api";
import { passFocus } from "../focus";
import { useNav, useRecount } from "../nav";
import { revealedText } from "../text";
import { argumentsOf, goalSummary, gradeLabel, isGoalReport, resultText } from "../tools";
import { Button } from "./Button";
import { Notice } from "./Notice";
import { Revealed } from "./Revealed";
import { CallStatusBadge } from "./Status";

export interface CallCardProps {
  call: api.ToolCall;
  run?: number | undefined;
  onDecided?: (call?: api.ToolCall) => unknown;
}

export function CallCard(props: CallCardProps) {
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<{ what: string; why: string }>();
  const [open, setOpen] = createSignal(false);
  const go = useNav();
  const recount = useRecount();
  const given = () => argumentsOf(props.call.arguments);
  const suggests = () => props.call.tool === "memory.suggest";
  const stands = () => props.call.grade === "G2";
  const lasts = () => (props.run === undefined ? "this chat" : "this run");

  const settle = async (what: string, decision: () => Promise<api.ToolCall | undefined>) => {
    const pass = passFocus();
    setBusy(true);
    setFailure();
    try {
      const decided = await decision();
      recount();
      await props.onDecided?.(decided);
    } catch (error) {
      setFailure({ what, why: api.failureOf(error).message });
    } finally {
      setBusy(false);
    }
    pass();
  };
  const decide = (approve: boolean) => {
    const id = props.call.id;
    return settle(approve ? "approve" : "decline", () => api.decideCall(id, approve));
  };
  const letItRun = () => {
    const { id } = props.call;
    const run = props.run;
    return settle("approve", () =>
      run === undefined
        ? api.decideCall(id, true, true)
        : api.approveRun(run, true, true).then(() => undefined),
    );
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
      <Show when={props.call.grant}>{(grant) => <GrantLine grant={grant()} />}</Show>
      <Switch>
        <Match when={props.call.status === "waiting"}>
          <div class="step-meta">
            {stands()
              ? `Approve runs it with the details above. Approve and Let It Run does the same, then lets ${lasts()} make up to ${api.MAX_PREAUTHORIZED_CALLS} more calls of the tool without asking. Decline tells the model it didn't run.`
              : "Approve runs it with the details above. Decline tells the model it didn't run."}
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
            <Show when={stands()}>
              <Button
                kind="secondary"
                icon="play"
                large
                disabled={busy()}
                onClick={() => void letItRun()}
              >
                Approve and Let It Run
              </Button>
            </Show>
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
            <div class="step-meta">
              Suggested a memory. Keep or discard it in Workspace Memories.
            </div>
          </Show>
          <div class="row">
            <Button kind="quiet" onClick={() => setOpen(!open())}>
              {open() ? "Hide Result" : "Show Result"}
            </Button>
            <Show when={suggests()}>
              <Button kind="quiet" onClick={() => go({ to: "memories" })}>
                Open Workspace Memories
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

export function GoalReport(props: { call: api.ToolCall }) {
  const title = createUniqueId();
  return (
    <div class="goal" role="group" aria-labelledby={title}>
      <div id={title} class="step-name">
        The model reports the goal met
      </div>
      <Show when={goalSummary(props.call)}>
        {(summary) => (
          <div class="goal-summary">
            <Revealed text={summary()} />
          </div>
        )}
      </Show>
    </div>
  );
}

const WITHOUT_ASKING: Partial<Record<api.CallGrant["kind"], string>> = {
  auto: "Ran without asking (Auto).",
  automatic: "Ran without asking, since this Play runs automatically.",
};

function GrantLine(props: { grant: api.CallGrant }) {
  const playbook = () => (props.grant.kind === "playbook" ? props.grant.playbook : undefined);
  return (
    <Show
      when={WITHOUT_ASKING[props.grant.kind] === undefined}
      fallback={<div class="step-meta">{WITHOUT_ASKING[props.grant.kind]}</div>}
    >
      <div class="step-meta">
        Ran without asking,{" "}
        <Show when={playbook()} fallback="on your standing approval.">
          {(name) => (
            <>
              pre-authorized by the <Revealed text={name()} /> playbook.
            </>
          )}
        </Show>
      </div>
    </Show>
  );
}

export interface CallListProps {
  calls: api.ToolCall[];
  run?: number | undefined;
  onDecided?: (call?: api.ToolCall) => unknown;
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
                <Show
                  when={isGoalReport(call())}
                  fallback={
                    <CallCard
                      call={call()}
                      run={props.run}
                      onDecided={(decided) => props.onDecided?.(decided)}
                    />
                  }
                >
                  <GoalReport call={call()} />
                </Show>
              )}
            </Show>
          )}
        </For>
      </div>
    </Show>
  );
}
