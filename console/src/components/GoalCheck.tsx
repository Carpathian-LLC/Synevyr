import { Show, createUniqueId } from "solid-js";

import type * as api from "../api";
import { Pill, type PillProps } from "./Pill";
import { Revealed } from "./Revealed";

interface Look {
  word: string;
  kind: NonNullable<PillProps["kind"]>;
  meaning: string;
}

const READ =
  "A second model read the goal, the input, the final answer and the summary. It's that model's reading, not proof, and it changes nothing the run may do.";

const VERDICT: Record<api.GoalVerdict, Look> = {
  met: { word: "Met", kind: "success", meaning: READ },
  not_met: { word: "Not met", kind: "error", meaning: READ },
  unchecked: {
    word: "Couldn't check",
    kind: "neutral",
    meaning:
      "A second model was asked to check the report and couldn't, so the step ended on the model's own report. Nothing checked the goal.",
  },
};

export function GoalCheck(props: { check: api.GoalCheck }) {
  const title = createUniqueId();
  const look = () => VERDICT[props.check.verdict];
  return (
    <div class="goal" role="group" aria-labelledby={title}>
      <div class="step-head">
        <div id={title} class="step-name">
          A second model's check
        </div>
        <Pill kind={look().kind}>{look().word}</Pill>
      </div>
      <div class="step-meta">{look().meaning}</div>
      <Show when={props.check.reason}>
        {(reason) => (
          <div class="goal-summary">
            <Revealed text={reason()} />
          </div>
        )}
      </Show>
    </div>
  );
}
