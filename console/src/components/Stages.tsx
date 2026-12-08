import { Index } from "solid-js";

import type { StepStatus } from "../api";
import { Row, RowList } from "./Card";
import { StepStatusMark } from "./Status";

export interface StagesProps {
  label: string;
  stages: string[];
  at: number;
}

function statusAt(index: number, at: number): StepStatus {
  if (index < at) return "done";
  return index === at ? "running" : "pending";
}

export function Stages(props: StagesProps) {
  return (
    <div role="group" aria-label={props.label}>
      <RowList>
        <Index each={props.stages}>
          {(stage, index) => (
            <Row lead={<StepStatusMark status={statusAt(index, props.at)} />} title={stage()} />
          )}
        </Index>
      </RowList>
    </div>
  );
}
