import { describe, expect, it } from "vitest";

import type * as api from "./api";
import { BOX } from "./canvas";
import { MAP_BOX, liveNode, playsMap, runMapOf, stepsMap, workflowMap } from "./runmap";
import { fullRun, step } from "./test-support";

const play = (name: string, kind: api.PlayKind = "model"): api.PlaySpec => ({
  name,
  kind,
  instructions: "",
});

const spec: api.WorkflowSpec = {
  name: "Review",
  description: "",
  boxes: [
    { id: 0, kind: "playbook", playbook: "Writer", x: 24, y: 24 },
    { id: 1, kind: "wait", x: 280, y: 24 },
    { id: 2, kind: "playbook", playbook: "Checker", x: 536, y: 24 },
  ],
  arrows: [
    { from: 0, to: 1, rules: [] },
    { from: 1, to: 2, rules: [] },
  ],
};

const statuses = (map: { nodes: { name: string; status?: api.StepStatus }[] }) =>
  map.nodes.map((node) => [node.name, node.status]);

const workflowRun = (steps: api.RunStep[], change: Partial<api.Run> = {}) =>
  fullRun({ workflow: "Review", steps, ...change });

describe("runmap plays", () => {
  it("plays_map_names_each_play_and_its_kind_in_order", () => {
    const map = playsMap([play("Plan"), play("Wait", "approval"), play("Check", "review")]);
    expect(map.nodes.map((node) => [node.name, node.what])).toEqual([
      ["Plan", "Model Play"],
      ["Wait", "Approval Play"],
      ["Check", "Review Play"],
    ]);
  });

  it("plays_map_joins_each_play_to_the_next", () => {
    const map = playsMap([play("Plan"), play("Scan"), play("Write")]);
    expect(map.lines.map((line) => line.key)).toEqual(["0-1", "1-2"]);
  });

  it("plays_map_places_boxes_far_enough_apart_not_to_overlap", () => {
    const [first, second] = playsMap([play("Plan"), play("Scan")]).nodes;
    expect((second?.spot.x ?? 0) - (first?.spot.x ?? 0)).toBeGreaterThan(MAP_BOX.width);
  });
});

describe("runmap steps", () => {
  it("steps_map_shows_each_steps_status", () => {
    const map = stepsMap([step({}), step({ name: "Check", status: "running" })]);
    expect(statuses(map)).toEqual([
      ["Draft", "done"],
      ["Check", "running"],
    ]);
  });

  it("steps_map_marks_a_line_passed_only_after_the_step_before_it_is_done", () => {
    const map = stepsMap([
      step({}),
      step({ name: "Check", status: "running" }),
      step({ name: "Send", status: "pending" }),
    ]);
    expect(map.lines.map((line) => line.passed)).toEqual([true, false]);
  });

  it("steps_map_names_a_step_with_a_playbook_as_a_playbook", () => {
    expect(stepsMap([step({ playbook: "Writer" })]).nodes[0]?.what).toBe("Playbook");
  });
});

describe("runmap workflow", () => {
  it("workflow_map_scales_each_box_so_none_overlap", () => {
    const map = workflowMap(spec);
    expect(map.nodes.map((node) => node.spot)).toEqual(
      spec.boxes.map((box) => ({
        x: Math.round((box.x * MAP_BOX.width) / BOX.width),
        y: Math.round((box.y * MAP_BOX.height) / BOX.height),
      })),
    );
  });

  it("workflow_map_before_a_run_has_no_status", () => {
    expect(statuses(workflowMap(spec))).toEqual([
      ["Writer", undefined],
      ["Wait for My OK", undefined],
      ["Checker", undefined],
    ]);
  });

  it("workflow_map_gives_each_box_its_steps_status_and_unreached_boxes_not_started", () => {
    const run = workflowRun([step({ name: "Writer", workflow_box: 0, status: "running" })]);
    expect(statuses(workflowMap(spec, run))).toEqual([
      ["Writer", "running"],
      ["Wait for My OK", "pending"],
      ["Checker", "pending"],
    ]);
  });

  it("workflow_map_after_the_run_ends_marks_unreached_boxes_skipped", () => {
    const run = workflowRun([step({ name: "Writer", workflow_box: 0, status: "failed" })], {
      status: "failed",
      finished_at: 5,
    });
    expect(statuses(workflowMap(spec, run)).map(([, status]) => status)).toEqual([
      "failed",
      "skipped",
      "skipped",
    ]);
  });

  it("workflow_map_box_waiting_on_an_ask_shows_it_needs_you", () => {
    const ask = step({ name: "Go to Checker?", kind: "approval", status: "waiting" });
    const run = workflowRun([
      step({ name: "Writer", workflow_box: 0 }),
      step({ name: "Wait for My OK", kind: "approval", workflow_box: 1 }),
      { ...ask, workflow_box: 2 },
    ]);
    expect(statuses(workflowMap(spec, run))[2]).toEqual(["Checker", "waiting"]);
  });

  it("workflow_map_ask_not_taken_leaves_the_box_unreached", () => {
    const ask = step({ name: "Go to Checker?", kind: "approval", output: "Not taken." });
    const run = workflowRun(
      [
        step({ name: "Writer", workflow_box: 0 }),
        step({ name: "Wait for My OK", kind: "approval", workflow_box: 1 }),
        { ...ask, workflow_box: 2 },
      ],
      { status: "succeeded", finished_at: 5 },
    );
    const map = workflowMap(spec, run);
    expect([statuses(map)[2], map.lines.map((line) => line.passed)]).toEqual([
      ["Checker", "skipped"],
      [true, false],
    ]);
  });

  it("workflow_map_gives_each_box_the_steps_that_belong_to_it", () => {
    const run = workflowRun([
      step({ name: "Writer", workflow_box: 0 }),
      step({ name: "Go to Wait for My OK?", kind: "approval", workflow_box: 1 }),
      step({ name: "Wait for My OK", kind: "approval", workflow_box: 1, status: "waiting" }),
    ]);
    const map = workflowMap(spec, run);
    expect([map.nodes.map((node) => node.steps), statuses(map)[1]]).toEqual([
      [[0], [1, 2], []],
      ["Wait for My OK", "waiting"],
    ]);
  });
});

describe("runmap run", () => {
  it("run_map_of_a_playbook_run_maps_its_steps", () => {
    expect(runMapOf(fullRun({})).nodes.map((node) => node.name)).toEqual(["Draft", "Check"]);
  });

  it("run_map_of_a_workflow_run_uses_the_workflows_boxes", () => {
    const run = workflowRun([step({ name: "Writer", workflow_box: 0 })]);
    expect(runMapOf(run, spec).nodes.map((node) => node.name)).toEqual([
      "Writer",
      "Wait for My OK",
      "Checker",
    ]);
  });

  it("run_map_of_a_workflow_run_with_a_step_from_before_boxes_were_kept_maps_its_steps", () => {
    const run = workflowRun([step({ name: "Writer" })]);
    expect(runMapOf(run, spec).nodes.map((node) => node.name)).toEqual(["Writer"]);
  });

  it("run_map_of_a_workflow_run_whose_box_was_since_removed_maps_its_steps", () => {
    const run = workflowRun([step({ name: "Writer", workflow_box: 9 })]);
    expect(runMapOf(run, spec).nodes.map((node) => node.name)).toEqual(["Writer"]);
  });
});

describe("runmap live node", () => {
  it("live_node_is_the_box_that_is_running_or_waiting", () => {
    const run = fullRun({});
    expect(liveNode(runMapOf(run), run.steps)).toBe(1);
  });

  it("live_node_with_nothing_running_is_the_last_box_that_started", () => {
    const steps = [step({}), step({ name: "Check" }), step({ name: "Send", started_at: null })];
    expect(liveNode(stepsMap(steps), steps)).toBe(1);
  });

  it("live_node_with_nothing_started_is_the_first_box", () => {
    const steps = [step({ started_at: null, status: "pending" })];
    expect(liveNode(stepsMap(steps), steps)).toBe(0);
  });
});
