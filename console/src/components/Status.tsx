import type { CallStatus, RunStatus, StepStatus } from "../api";
import { Icon, type IconName } from "./Icon";

type Tone = "running" | "waiting" | "success" | "error" | "quiet";

interface Look {
  icon: IconName;
  word: string;
  tone: Tone;
}

const RUN: Record<RunStatus, Look> = {
  running: { icon: "runs", word: "Running", tone: "running" },
  waiting: { icon: "clock", word: "Needs you", tone: "waiting" },
  succeeded: { icon: "check", word: "Succeeded", tone: "success" },
  failed: { icon: "alert", word: "Failed", tone: "error" },
  cancelled: { icon: "skip", word: "Stopped", tone: "quiet" },
};

const STEP: Record<StepStatus, Look> = {
  pending: { icon: "pending", word: "Not started", tone: "quiet" },
  running: { icon: "runs", word: "Working", tone: "running" },
  waiting: { icon: "clock", word: "Needs you", tone: "waiting" },
  done: { icon: "check", word: "Done", tone: "success" },
  failed: { icon: "alert", word: "Failed", tone: "error" },
  skipped: { icon: "skip", word: "Skipped", tone: "quiet" },
};

const CALL: Record<CallStatus, Look> = {
  pending: { icon: "pending", word: "Not started", tone: "quiet" },
  waiting: { icon: "clock", word: "Needs you", tone: "waiting" },
  running: { icon: "runs", word: "Running", tone: "running" },
  done: { icon: "check", word: "Done", tone: "success" },
  failed: { icon: "alert", word: "Failed", tone: "error" },
  declined: { icon: "cross", word: "Declined", tone: "quiet" },
  stopped: { icon: "skip", word: "Stopped", tone: "quiet" },
};

function Badge(props: { look: Look }) {
  return (
    <span class={`status status-${props.look.tone}`}>
      <Icon name={props.look.icon} />
      {props.look.word}
    </span>
  );
}

export function RunStatusBadge(props: { status: RunStatus }) {
  return <Badge look={RUN[props.status]} />;
}

export function StepStatusBadge(props: { status: StepStatus }) {
  return <Badge look={STEP[props.status]} />;
}

export function CallStatusBadge(props: { status: CallStatus }) {
  return <Badge look={CALL[props.status]} />;
}

export function StepStatusMark(props: { status: StepStatus }) {
  const look = () => STEP[props.status];
  return (
    <span class={`step-mark status-${look().tone}`}>
      <Icon name={look().icon} label={look().word} />
    </span>
  );
}
