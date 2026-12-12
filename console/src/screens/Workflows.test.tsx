import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  answer,
  cardOf,
  noteOf,
  playbook,
  press,
  refusing,
  resetDaemon,
  save,
  settle,
  type,
  workspace,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const EDGE = {
  left: 100,
  top: 50,
  right: 900,
  bottom: 450,
  width: 800,
  height: 400,
  x: 100,
  y: 50,
};
const LONG = "Quarterly Infrastructure Penetration Test Plan";

const placed = (id: number, name: string, x: number): api.WorkflowBox => ({
  id,
  kind: "playbook",
  playbook: name,
  x,
  y: 24,
});

const review = (change: Partial<api.Workflow> = {}): api.Workflow => ({
  workspace: 1,
  name: "Review",
  description: "Drafts, then checks the draft.",
  boxes: [placed(0, "Writer", 24), placed(1, "Reviewer", 280)],
  arrows: [],
  updated_at: 0,
  ...change,
});

const joined = (rules: api.ArrowRule[] = []) => review({ arrows: [{ from: 0, to: 1, rules }] });

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("workspaces", () => [workspace()]);
  answer("playbooks", () => [
    playbook({ name: "Writer", plays: [{ name: "Draft", kind: "model", instructions: "" }] }),
    playbook({ name: "Reviewer" }),
    playbook({ name: LONG }),
  ]);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({
    ...EDGE,
    toJSON: () => EDGE,
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const openWorkflows = async (saved: api.Workflow[]) => {
  answer("workflows", () => saved);
  render(() => <App />);
  await settle();
  await press("Workflows");
};

const openEditor = async (saved: api.Workflow | null) => {
  await openWorkflows(saved ? [saved] : []);
  await press(saved ? "Edit" : "New Workflow");
};

const savesSent = () => {
  const sent: api.SaveWorkflow[] = [];
  answer("save_workflow", (args) => {
    sent.push(args["save"] as api.SaveWorkflow);
    return review();
  });
  return sent;
};

const button = (name: string) => screen.getByRole("button", { name });
const at = (clientX: number, clientY: number) => ({ clientX, clientY });
const drag = (from: HTMLElement, to: { clientX: number; clientY: number }) => {
  fireEvent.pointerDown(from, at(0, 0));
  fireEvent.pointerMove(window, to);
  fireEvent.pointerUp(window, to);
};
const REVIEWER = at(480, 102);
const ARROW_MIDDLE = at(352, 102);

describe("Workflows", () => {
  it("workflows_none_saved_says_no_workflows_yet", async () => {
    await openWorkflows([]);
    expect(cardOf("No workflows yet")).not.toBeNull();
  });

  it("workflows_lists_each_workflow_with_how_many_playbooks_it_runs", async () => {
    await openWorkflows([review()]);
    expect(cardOf("Review").getByText("2 playbooks")).not.toBeNull();
  });

  it("workflows_sidebar_entry_sits_under_chat", async () => {
    await openWorkflows([]);
    const labels = screen
      .getByRole("navigation", { name: "Sections" })
      .querySelectorAll(".sidebar-item-label");
    const names = [...labels].map((label) => label.textContent);
    expect(names.indexOf("Workflows")).toBe(names.indexOf("Chat") + 1);
  });
});

describe("WorkflowEditor", () => {
  it("workflow_editor_saving_a_new_workflow_sends_its_workspace_name_and_boxes", async () => {
    const sent = savesSent();
    await openEditor(null);
    type("Name", "Review");
    fireEvent.click(cardOf("Playbooks").getByRole("button", { name: "Writer" }));
    await save();
    expect(sent).toEqual([
      {
        workspace: 1,
        name: "Review",
        description: "",
        boxes: [{ id: 0, kind: "playbook", playbook: "Writer", x: 24, y: 24 }],
        arrows: [],
      },
    ]);
  });

  it("workflow_canvas_dragging_a_playbook_onto_the_canvas_adds_its_box_where_dropped", async () => {
    const sent = savesSent();
    await openEditor(review());
    drag(cardOf("Playbooks").getByRole("button", { name: "Writer" }), at(500, 300));
    await save();
    expect(sent[0]?.boxes.at(-1)).toEqual({
      id: 2,
      kind: "playbook",
      playbook: "Writer",
      x: 300,
      y: 222,
    });
  });

  it("workflow_canvas_long_playbook_name_is_cut_short_on_its_box", async () => {
    await openEditor(review({ boxes: [placed(0, LONG, 24)] }));
    const name = button(`${LONG} box`).querySelector(".canvas-name");
    expect(name?.textContent).toBe(`${LONG.slice(0, 25)}…`);
  });

  it("workflow_canvas_box_says_how_many_plays_its_playbook_has", async () => {
    await openEditor(review());
    expect(button("Writer box").querySelector(".canvas-what")?.textContent).toBe("1 Play");
  });

  it("workflow_canvas_add_wait_adds_a_box_that_waits_for_your_ok", async () => {
    const sent = savesSent();
    await openEditor(review());
    await press("Add a Wait for My OK");
    await save();
    expect(sent[0]?.boxes.at(-1)).toMatchObject({ id: 2, kind: "wait" });
  });

  it("workflow_canvas_dragging_from_a_boxs_dot_to_another_box_adds_an_arrow", async () => {
    const sent = savesSent();
    await openEditor(review());
    drag(button("Connect Writer"), REVIEWER);
    await save();
    expect(sent[0]?.arrows).toEqual([{ from: 0, to: 1, rules: [] }]);
  });

  it("workflow_canvas_pressing_a_dot_then_a_box_adds_an_arrow", async () => {
    const sent = savesSent();
    await openEditor(review());
    fireEvent.pointerDown(button("Connect Writer"));
    fireEvent.pointerUp(window);
    expect(screen.getByText("Pick the box Writer leads to. Esc stops.")).not.toBeNull();
    fireEvent.pointerDown(button("Reviewer box"));
    fireEvent.pointerUp(window);
    await save();
    expect(sent[0]?.arrows).toEqual([{ from: 0, to: 1, rules: [] }]);
  });

  it("workflow_canvas_box_cannot_point_at_itself", async () => {
    const sent = savesSent();
    await openEditor(review());
    drag(button("Connect Writer"), at(224, 102));
    await save();
    expect(sent[0]?.arrows).toEqual([]);
  });

  it("workflow_canvas_dropping_a_rule_on_an_arrow_adds_it_to_that_arrow", async () => {
    const sent = savesSent();
    await openEditor(joined());
    drag(cardOf("Rules").getByRole("button", { name: "Answer Mentions" }), ARROW_MIDDLE);
    type("Words", "draft");
    await save();
    expect(sent[0]?.arrows).toEqual([
      { from: 0, to: 1, rules: [{ kind: "answer_mentions", words: "draft" }] },
    ]);
  });

  it("workflow_canvas_rule_pressed_with_an_arrow_chosen_adds_it_to_that_arrow", async () => {
    const sent = savesSent();
    await openEditor(joined());
    fireEvent.pointerDown(button("Arrow from Writer to Reviewer: Always"));
    fireEvent.click(cardOf("Rules").getByRole("button", { name: "Otherwise" }));
    await save();
    expect(sent[0]?.arrows[0]?.rules).toEqual([{ kind: "otherwise" }]);
  });

  it("workflow_canvas_clicking_an_arrow_shows_its_rules", async () => {
    await openEditor(joined([{ kind: "you_decide" }]));
    fireEvent.pointerDown(button("Arrow from Writer to Reviewer: You Decide"));
    const rules = cardOf("Writer to Reviewer");
    expect([
      rules.queryByText("You Decide") !== null,
      rules.queryByText("The run stops and asks you.") !== null,
    ]).toEqual([true, true]);
  });

  it("workflow_arrow_rules_remove_rule_drops_only_that_rule", async () => {
    const sent = savesSent();
    await openEditor(joined([{ kind: "you_decide" }, { kind: "file_exists", file: "notes.md" }]));
    fireEvent.pointerDown(button("Arrow from Writer to Reviewer: You Decide, notes.md exists"));
    const [first] = cardOf("Writer to Reviewer").getAllByRole("button", { name: "Remove Rule" });
    if (!first) throw new Error("No rule to remove");
    fireEvent.click(first);
    await save();
    expect(sent[0]?.arrows[0]?.rules).toEqual([{ kind: "file_exists", file: "notes.md" }]);
  });

  it("workflow_arrow_rules_remove_arrow_keeps_both_boxes", async () => {
    const sent = savesSent();
    await openEditor(joined());
    fireEvent.pointerDown(button("Arrow from Writer to Reviewer: Always"));
    await press("Remove Arrow");
    await save();
    expect([sent[0]?.boxes.length, sent[0]?.arrows]).toEqual([2, []]);
  });

  it("workflow_canvas_delete_key_removes_a_box_and_its_arrows", async () => {
    const sent = savesSent();
    await openEditor(joined());
    fireEvent.keyDown(button("Writer box"), { key: "Delete" });
    await save();
    expect([sent[0]?.boxes.map((box) => box.id), sent[0]?.arrows]).toEqual([[1], []]);
  });

  it("workflow_canvas_arrow_keys_move_a_box_and_its_place_is_saved", async () => {
    const sent = savesSent();
    await openEditor(review());
    fireEvent.keyDown(button("Writer box"), { key: "ArrowRight" });
    fireEvent.keyDown(button("Writer box"), { key: "ArrowDown" });
    await save();
    expect(sent[0]?.boxes[0]).toMatchObject({ x: 40, y: 40 });
  });

  it("workflow_canvas_dragging_a_box_moves_it", async () => {
    await openEditor(review());
    fireEvent.pointerDown(button("Writer box"), at(224, 102));
    fireEvent.pointerMove(window, at(264, 152));
    fireEvent.pointerUp(window, at(264, 152));
    expect(button("Writer box").getAttribute("transform")).toBe("translate(64 72)");
  });

  it("workflow_canvas_arrow_leaves_from_the_dot_and_ends_at_the_next_boxs_left_edge", async () => {
    await openEditor(joined());
    const arrow = button("Arrow from Writer to Reviewer: Always").querySelector(".canvas-arrow");
    const path = arrow?.getAttribute("d") ?? "";
    expect([path.startsWith("M224 52C"), path.endsWith(" 280 52")]).toEqual([true, true]);
  });

  it("workflow_canvas_tidy_up_puts_each_box_a_column_after_the_box_it_comes_from", async () => {
    const sent = savesSent();
    await openEditor(joined());
    fireEvent.click(screen.getByRole("button", { name: "Tidy Up" }));
    await save();
    const spots = sent[0]?.boxes.map((box) => [box.x, box.y]);
    expect(spots).toEqual([
      [24, 24],
      [336, 24],
    ]);
  });

  it("workflow_canvas_zoom_in_grows_the_canvas_and_says_by_how_much", async () => {
    await openEditor(review());
    const canvas = screen.getByRole("group", { name: "Canvas" });
    const width = Number(canvas.getAttribute("width"));
    fireEvent.click(button("Zoom In"));
    expect(Number(canvas.getAttribute("width"))).toBeCloseTo(width * 1.2);
    expect(screen.getByText("120%")).not.toBeNull();
  });

  it("workflow_editor_save_refused_at_a_rule_marks_that_rules_field", async () => {
    refusing("save_workflow", "/arrows/0/rules/0/words", "Type the words to look for.");
    await openEditor(joined([{ kind: "answer_mentions", words: "" }]));
    await save();
    const words = cardOf("Writer to Reviewer").getByLabelText("Words");
    expect([words.getAttribute("aria-invalid"), noteOf(words)]).toEqual([
      "true",
      "Type the words to look for.",
    ]);
  });

  const runsAsked = () => {
    const asked: unknown[] = [];
    answer("run_workflow", (args) => {
      asked.push(args["run"]);
      return new Promise<never>(() => undefined);
    });
    return asked;
  };

  it("workflow_editor_run_starts_a_run_of_the_saved_workflow", async () => {
    const asked = runsAsked();
    await openEditor(review());
    await press("Run Workflow");
    type("Input", "Notes");
    await press("Start Run");
    expect(asked).toEqual([{ workspace: 1, workflow: "Review", input: "Notes", max_turns: null }]);
  });

  it("workflows_list_run_starts_a_run_without_opening_the_editor", async () => {
    const asked = runsAsked();
    await openWorkflows([review()]);
    await press("Run Review");
    type("Input", "Notes");
    await press("Start Run");
    expect(asked).toEqual([{ workspace: 1, workflow: "Review", input: "Notes", max_turns: null }]);
  });

  it("workflows_list_run_maps_the_workflows_boxes_before_it_starts", async () => {
    await openWorkflows([joined()]);
    await press("Run Review");
    const map = screen.getByRole("group", { name: "What will run" });
    expect(Array.from(map.querySelectorAll(".run-map-name")).map((box) => box.textContent)).toEqual(
      ["Writer", "Reviewer"],
    );
  });

  it("workflow_editor_run_without_stopping_starts_an_automatic_run", async () => {
    const asked = runsAsked();
    await openEditor(review());
    await press("Run Workflow");
    fireEvent.click(screen.getByRole("switch", { name: "Run Without Stopping" }));
    type("Input", "Notes");
    await press("Start Run");
    expect(asked).toEqual([
      { workspace: 1, workflow: "Review", input: "Notes", max_turns: null, automatic: true },
    ]);
  });
});
