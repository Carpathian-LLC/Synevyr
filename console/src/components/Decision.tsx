import { Show, createSignal } from "solid-js";

import * as api from "../api";
import { passFocus } from "../focus";
import { useRecount } from "../nav";
import { Button } from "./Button";
import { Notice } from "./Notice";
import { Revealed } from "./Revealed";

const waitingApproval = (step: api.RunStep) =>
  step.status === "waiting" && step.kind === "approval";

export function awaiting(run: api.Run): { step: api.RunStep; input: string } | undefined {
  const index = run.steps.findIndex(waitingApproval);
  const step = run.steps[index];
  if (!step) return undefined;
  const before = run.steps
    .slice(0, index)
    .reverse()
    .find((earlier) => earlier.status === "done");
  return { step, input: before ? before.output : run.input };
}

export interface DecisionProps {
  run: api.Run;
  onDecided: () => unknown;
}

export function Decision(props: DecisionProps) {
  const recount = useRecount();
  const [busy, setBusy] = createSignal(false);
  const [failure, setFailure] = createSignal<string>();
  const waiting = () => awaiting(props.run);
  const next = () => {
    const index = props.run.steps.findIndex(waitingApproval);
    return props.run.steps[index + 1]?.name;
  };

  const decide = async (approve: boolean) => {
    const pass = passFocus();
    setBusy(true);
    setFailure();
    try {
      await api.approveRun(props.run.id, approve);
      recount();
      await props.onDecided();
    } catch (error) {
      setFailure(api.failureOf(error).message);
    } finally {
      setBusy(false);
    }
    pass();
  };

  return (
    <Show when={waiting()}>
      {(found) => (
        <div class="decision">
          <div>
            <div class="step-name">{found().step.name}: check this before the run goes on</div>
            <div class="step-meta">
              {next()
                ? `Approve sends it to ${next() ?? ""}. Reject ends the run.`
                : "Approve finishes the run. Reject ends it as failed."}
            </div>
          </div>
          <pre class="output">
            <Show when={found().input} fallback="Nothing was produced.">
              {(input) => <Revealed text={input()} />}
            </Show>
          </pre>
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
              Reject
            </Button>
          </div>
          <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
        </div>
      )}
    </Show>
  );
}
