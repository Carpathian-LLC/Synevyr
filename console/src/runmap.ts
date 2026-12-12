import type * as api from "./api";
import { BOX, type Size, type Spot, nextSpot } from "./canvas";
import { WAIT_NAME, boxName } from "./workflow";

export const MAP_BOX: Size = { width: 208, height: 120 };

export interface MapNode {
  key: number;
  name: string;
  what: string;
  spot: Spot;
  status?: api.StepStatus;
  steps: number[];
}

export interface MapLine {
  key: string;
  from: Spot;
  to: Spot;
  passed: boolean;
}

export interface RunMapModel {
  nodes: MapNode[];
  lines: MapLine[];
}

const KIND_WHAT: Record<api.PlayKind, string> = {
  model: "Model Play",
  approval: "Approval Play",
  review: "Review Play",
};

const WORK_WHAT = { playbook: "Playbook", wait: "Waits for your OK" };

function chain(nodes: Omit<MapNode, "spot">[]): RunMapModel {
  const placed: MapNode[] = [];
  for (const node of nodes) placed.push({ ...node, spot: nextSpot(placed.at(-1)?.spot, MAP_BOX) });
  const lines = placed.slice(1).map((to, at) => {
    const from = placed[at] ?? to;
    return {
      key: `${from.key}-${to.key}`,
      from: from.spot,
      to: to.spot,
      passed: from.status === "done",
    };
  });
  return { nodes: placed, lines };
}

export const playsMap = (plays: readonly api.PlaySpec[]): RunMapModel =>
  chain(
    plays.map((play, at) => ({ key: at, name: play.name, what: KIND_WHAT[play.kind], steps: [] })),
  );

const stepWhat = (step: api.RunStep) => (step.playbook ? WORK_WHAT.playbook : KIND_WHAT[step.kind]);

export const stepsMap = (steps: readonly api.RunStep[]): RunMapModel =>
  chain(
    steps.map((step, at) => ({
      key: at,
      name: step.name,
      what: stepWhat(step),
      status: step.status,
      steps: [at],
    })),
  );

const scaled = (spot: Spot): Spot => ({
  x: Math.round((spot.x * MAP_BOX.width) / BOX.width),
  y: Math.round((spot.y * MAP_BOX.height) / BOX.height),
});

const asks = (box: api.WorkflowBox, step: api.RunStep) =>
  box.kind === "playbook" ? step.kind === "approval" : step.name !== WAIT_NAME;

function boxState(box: api.WorkflowBox, mine: api.RunStep[], ended: boolean) {
  const ran = mine.filter((step) => !asks(box, step));
  const last = mine.at(-1);
  const unseen: api.StepStatus = ended ? "skipped" : "pending";
  if (!last) return { status: unseen, reached: false };
  const status = asks(box, last) && last.status === "done" ? ran.at(-1)?.status : last.status;
  return { status: status ?? unseen, reached: ran.length > 0 };
}

export function workflowMap(spec: api.WorkflowSpec, run?: api.Run): RunMapModel {
  const steps = run?.steps ?? [];
  const ended = run !== undefined && run.finished_at !== null;
  const nodes = spec.boxes.map((box) => {
    const at = steps.flatMap((step, index) => (step.workflow_box === box.id ? [index] : []));
    const mine = at.flatMap((index) => steps[index] ?? []);
    const state = run ? boxState(box, mine, ended) : undefined;
    return {
      node: {
        key: box.id,
        name: boxName(box),
        what: WORK_WHAT[box.kind],
        spot: scaled(box),
        ...(state ? { status: state.status } : {}),
        steps: at,
      },
      reached: state?.reached ?? false,
    };
  });
  const byId = new Map(nodes.map((one) => [one.node.key, one]));
  const lines = spec.arrows.flatMap((arrow) => {
    const from = byId.get(arrow.from);
    const to = byId.get(arrow.to);
    if (!from || !to) return [];
    const passed = from.node.status === "done" && to.reached;
    return [{ key: `${arrow.from}-${arrow.to}`, from: from.node.spot, to: to.node.spot, passed }];
  });
  return { nodes: nodes.map((one) => one.node), lines };
}

export function runMapOf(run: api.Run, spec?: api.WorkflowSpec): RunMapModel {
  if (!run.workflow || !spec) return stepsMap(run.steps);
  const ids = new Set(spec.boxes.map((box) => box.id));
  const placed = run.steps.every(
    (step) => step.workflow_box !== undefined && ids.has(step.workflow_box),
  );
  return placed ? workflowMap(spec, run) : stepsMap(run.steps);
}

export function liveNode(map: RunMapModel, steps: readonly api.RunStep[]): number | undefined {
  const live = map.nodes.find((node) => node.status === "running" || node.status === "waiting");
  if (live) return live.key;
  const started = steps.flatMap((step, at) => (step.started_at === null ? [] : [at])).at(-1);
  const last = map.nodes.find((node) => started !== undefined && node.steps.includes(started));
  return (last ?? map.nodes[0])?.key;
}
