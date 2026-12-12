import { Show } from "solid-js";

import type * as api from "../api";
import { useNav } from "../nav";
import { elapsed, writtenSoFar } from "../text";
import { Button } from "./Button";
import { CallList } from "./CallCard";
import { Card } from "./Card";
import { GoalCheck } from "./GoalCheck";
import { Markdown } from "./Markdown";
import { Notice } from "./Notice";
import { StepStatusBadge, StepStatusMark } from "./Status";

export interface StepViewProps {
  run: number;
  step: api.RunStep;
  playbookModel: string | null | undefined;
  now: number;
  onDecided: () => Promise<void>;
}

function automaticLine(step: api.RunStep): string {
  if (step.kind === "model") return "Runs automatically";
  return step.status === "done" ? "Passed automatically" : "Passes automatically";
}

export function StepView(props: StepViewProps) {
  const go = useNav();
  const meta = () => {
    const parts: string[] = [];
    if (props.step.kind === "approval") parts.push("Approval");
    if (props.step.kind === "review") parts.push("Review");
    if (props.step.automatic) parts.push(automaticLine(props.step));
    if (props.step.playbook) parts.push(`${props.step.playbook} playbook`);
    const answered = props.step.model ? `${props.step.provider ?? ""}/${props.step.model}` : null;
    const model = answered ?? props.step.requested_model ?? props.playbookModel;
    if (props.step.kind === "model" && model !== undefined) {
      parts.push(model ?? "The only model connected");
    }
    if (props.step.started_at !== null) {
      parts.push(elapsed(props.step.started_at, props.step.finished_at ?? props.now));
    }
    return parts.join(" · ");
  };
  const writing = () => props.step.status === "running" || props.step.status === "waiting";
  const written = () => writtenSoFar(props.step.output, writing());
  const showOutput = () => {
    if (props.step.kind !== "model") return false;
    return props.step.status === "running" || written() !== "";
  };

  return (
    <Card approval={props.step.kind === "approval"}>
      <div class="step">
        <StepStatusMark status={props.step.status} />
        <div class="step-body">
          <div class="step-head">
            <div>
              <div class="step-name">{props.step.name}</div>
              <div class="step-meta">{meta()}</div>
            </div>
            <div class="row">
              <StepStatusBadge status={props.step.status} />
              <Show when={props.step.run}>
                {(child) => (
                  <Button kind="quiet" onClick={() => go({ to: "run", id: child() })}>
                    Open Run
                  </Button>
                )}
              </Show>
            </div>
          </div>
          <Show when={props.step.error}>
            {(message) => <Notice kind="error">{message()}</Notice>}
          </Show>
          <CallList calls={props.step.calls} run={props.run} onDecided={() => props.onDecided()} />
          <Show when={props.step.goal_check}>{(check) => <GoalCheck check={check()} />}</Show>
          <Show when={showOutput()}>
            <div class="output output-text">
              <Show when={written()} fallback="Waiting for the model to write...">
                {(text) => <Markdown text={text()} />}
              </Show>
            </div>
          </Show>
        </div>
      </div>
    </Card>
  );
}
