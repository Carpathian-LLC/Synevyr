import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { answer, noteOf, press, refusing, resetDaemon, settle } from "../test-support";
import { WorkflowEditor } from "./WorkflowEditor";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const REVIEW = "Review";
const FOLLOW = "Follow up";
const THEN = "Then";
const STARTS = "Workflow to start";

const workflow = (name: string): api.Workflow => ({
  name,
  description: "",
  steps: [{ name: "Draft", kind: "model", model: null, instruction: "" }],
  updated_at: 0,
  last_run: null,
});

const hook = (change: Partial<api.Hook> = {}): api.Hook => ({
  id: 2,
  workflow: REVIEW,
  event: "finished",
  action: "notify",
  updated_at: 0,
  ...change,
});

let saved: api.Hook[] = [];
let sent: unknown[] = [];

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  saved = [hook(), hook({ id: 3, event: "failed", action: "run", starts: FOLLOW })];
  sent = [];
  answer("playbooks", () => []);
  answer("models", () => ({ models: [], unreachable: [] }));
  answer("workflows", () => [workflow(REVIEW), workflow(FOLLOW)]);
  answer("hooks", () => saved);
  answer("save_hook", (args) => {
    sent.push({ hook: args["hook"], id: args["id"] });
    return hook();
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openHooks = async (name: string | null = REVIEW) => {
  render(() => <WorkflowEditor name={name} />);
  await settle();
  fireEvent.click(screen.getByRole("tab", { name: "Hooks" }));
  await settle();
};

const choose = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

describe("Hooks", () => {
  it("hooks_tab_lists_each_hook_in_words", async () => {
    await openHooks();
    expect(screen.queryByText("When a run finishes, notify you")).not.toBeNull();
    expect(screen.queryByText(`When a run fails, start ${FOLLOW}`)).not.toBeNull();
  });

  it("hooks_add_a_notify_hook_sends_no_workflow_to_start", async () => {
    await openHooks();
    await press("Add a Hook");
    choose("When a run", "waiting");
    await press("Save Hook");
    expect(sent).toEqual([
      { hook: { workflow: REVIEW, event: "waiting", action: "notify" }, id: null },
    ]);
  });

  it("hooks_notify_hint_says_notices_need_the_app_open", async () => {
    await openHooks();
    await press("Add a Hook");
    expect(noteOf(screen.getByLabelText(THEN))).toContain("while the Synevyr app is open");
  });

  it("hooks_add_a_run_hook_sends_the_workflow_it_starts", async () => {
    await openHooks();
    await press("Add a Hook");
    choose(THEN, "run");
    choose(STARTS, FOLLOW);
    await press("Save Hook");
    expect(sent).toEqual([
      { hook: { workflow: REVIEW, event: "finished", action: "run", starts: FOLLOW }, id: null },
    ]);
  });

  it("hooks_run_hint_says_grades_still_hold_and_names_the_depth_limit", async () => {
    await openHooks();
    await press("Add a Hook");
    choose(THEN, "run");
    const hint = noteOf(screen.getByLabelText(STARTS)) ?? "";
    expect(hint).toContain("G2 and G3 calls still wait for you");
    expect(hint).toContain("stops after 4");
  });

  it("hooks_save_refused_at_starts_marks_the_workflow_picker", async () => {
    refusing("save_hook", "/starts", "A hook that starts a run needs the workflow it starts.");
    await openHooks();
    await press("Add a Hook");
    choose(THEN, "run");
    await press("Save Hook");
    const picker = screen.getByLabelText(STARTS);
    expect(picker.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(picker)).toBe("A hook that starts a run needs the workflow it starts.");
  });

  it("hooks_edit_saves_over_the_hook_it_opened", async () => {
    await openHooks();
    const edits = screen.getAllByRole("button", { name: "Edit" });
    const first = edits[0];
    if (!first) throw new Error("No Edit button");
    fireEvent.click(first);
    await settle();
    choose("When a run", "failed");
    await press("Save Hook");
    expect(sent).toEqual([
      { hook: { workflow: REVIEW, event: "failed", action: "notify" }, id: 2 },
    ]);
  });

  it("hooks_remove_deletes_the_hook_and_shows_the_empty_state", async () => {
    const removed: unknown[] = [];
    saved = [hook()];
    answer("remove_hook", (args) => {
      removed.push(args["id"]);
      saved = [];
      return null;
    });
    await openHooks();
    await press("Remove");
    expect(removed).toEqual([2]);
    expect(screen.queryByText(/No hooks yet/)).not.toBeNull();
  });

  it("hooks_new_workflow_has_no_hooks_tab", async () => {
    render(() => <WorkflowEditor name={null} />);
    await settle();
    expect(screen.queryByRole("tab", { name: "Hooks" })).toBeNull();
  });
});
