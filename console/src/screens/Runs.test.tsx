import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  answer,
  callsTo,
  cardOf,
  noteOf,
  playbook,
  press,
  resetDaemon,
  settle,
  type,
  workspace,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const readPorts: api.PlaySpec = {
  name: "Read ports",
  kind: "model",
  instructions: "List the open ports.",
};
const fuzz: api.PlaySpec = { name: "Fuzz", kind: "model", instructions: "Send odd input." };
const portTesting = (plays = [readPorts, fuzz]) =>
  playbook({ name: "Port Testing", workspace: 1, plays });
const review: api.Workflow = {
  workspace: 1,
  name: "Review",
  description: "",
  boxes: [],
  arrows: [],
  updated_at: 0,
};

const never = () => new Promise<never>(() => undefined);
const PLAYS = "Plays";
const RUN_ALL = "Run Without Stopping";
const TURNS = "Turns per step";

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("cancel", () => null);
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("workspaces", () => [workspace()]);
  answer("workflows", () => [review]);
  answer("playbooks", () => [portTesting(), playbook({ name: "Writer" })]);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openNewRun = async () => {
  render(() => <App />);
  await settle();
  await press("Runs");
  await press("New Run");
};

const pick = (label: string, value: string) =>
  fireEvent.change(screen.getByLabelText(label), { target: { value } });

const choose = (name: string) => fireEvent.click(screen.getByRole("tab", { name }));

const choicesShown = () =>
  cardOf("New Run")
    .queryAllByRole("tab")
    .map((tab) => tab.textContent);

const boxesShown = () =>
  Array.from(
    screen.getByRole("group", { name: "What will run" }).querySelectorAll(".run-map-name"),
  ).map((box) => box.textContent);

const choicesOf = (label: string) =>
  Array.from(screen.getByLabelText<HTMLSelectElement>(label).options).map(
    (option) => option.textContent,
  );

const runsAsked = () => {
  const asked: unknown[] = [];
  answer("run_playbook", (args) => {
    asked.push(args["run"]);
    return never();
  });
  return asked;
};

const openPlaybook = async (plays?: api.PlaySpec[]) => {
  if (plays) answer("playbooks", () => [portTesting(plays)]);
  await openNewRun();
  choose("Port Testing");
};

const startRun = async () => {
  type("Input", "10.0.0.5");
  await press("Start Run");
};

describe("Runs new run", () => {
  it("runs_new_run_lists_this_workspaces_workflows_and_playbooks", async () => {
    await openNewRun();
    expect(choicesShown()).toEqual(["Review", "Port Testing"]);
  });

  it("runs_new_run_with_nothing_to_run_says_so", async () => {
    answer("workflows", () => []);
    answer("playbooks", () => [playbook({ name: "Writer" })]);
    await openNewRun();
    expect([choicesShown(), screen.queryByText("Nothing to run in this workspace yet.")]).toEqual([
      [],
      expect.anything(),
    ]);
  });

  it("runs_new_run_of_a_playbook_maps_every_play_in_order", async () => {
    await openPlaybook();
    expect(boxesShown()).toEqual(["Read ports", "Fuzz"]);
  });

  it("runs_new_run_of_a_playbook_starts_every_play", async () => {
    const asked = runsAsked();
    await openPlaybook();
    await startRun();
    expect(asked).toEqual([
      { playbook: "Port Testing", input: "10.0.0.5", max_turns: null, workspace: 1 },
    ]);
  });

  it("runs_new_run_of_one_play_starts_only_that_play", async () => {
    const asked = runsAsked();
    await openPlaybook();
    expect(choicesOf(PLAYS)).toEqual(["Every Play", "Read ports", "Fuzz"]);
    pick(PLAYS, "Fuzz");
    expect(boxesShown()).toEqual(["Fuzz"]);
    await startRun();
    expect(asked).toEqual([
      { playbook: "Port Testing", play: "Fuzz", input: "10.0.0.5", max_turns: null, workspace: 1 },
    ]);
  });

  it("runs_new_run_of_a_playbook_with_one_play_offers_no_plays_choice", async () => {
    await openPlaybook([fuzz]);
    expect(screen.queryByLabelText(PLAYS)).toBeNull();
  });

  it("runs_new_run_of_a_workflow_maps_its_boxes", async () => {
    answer("workflows", () => [
      {
        ...review,
        boxes: [
          { id: 0, kind: "playbook", playbook: "Port Testing", x: 24, y: 24 },
          { id: 1, kind: "wait", x: 280, y: 24 },
        ],
        arrows: [{ from: 0, to: 1, rules: [] }],
      },
    ]);
    await openNewRun();
    choose("Review");
    expect(boxesShown()).toEqual(["Port Testing", "Wait for My OK"]);
  });

  it("runs_new_run_of_a_workflow_starts_the_workflow", async () => {
    const asked: unknown[] = [];
    answer("run_workflow", (args) => {
      asked.push(args["run"]);
      return never();
    });
    await openNewRun();
    choose("Review");
    expect(screen.queryByLabelText(PLAYS)).toBeNull();
    await startRun();
    expect(asked).toEqual([
      { workspace: 1, workflow: "Review", input: "10.0.0.5", max_turns: null },
    ]);
  });

  it("runs_new_run_close_hides_the_picker", async () => {
    await openPlaybook();
    fireEvent.click(cardOf("New Run").getByRole("button", { name: "Close" }));
    expect([
      screen.queryByRole("tab", { name: "Port Testing" }),
      screen.queryByLabelText("Input"),
    ]).toEqual([null, null]);
  });

  it("runs_empty_points_to_new_run", async () => {
    render(() => <App />);
    await settle();
    await press("Runs");
    expect(screen.getByText("No runs yet. Choose New Run to start one.")).toBeTruthy();
  });
});

describe("Runs new run launcher", () => {
  const launch = async (start: (args: Record<string, unknown>) => unknown) => {
    answer("run_playbook", start);
    await openPlaybook();
  };

  it("launcher_enter_twice_starts_one_run", async () => {
    await launch(never);
    const input = screen.getByLabelText("Input");
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.keyDown(input, { key: "Enter" });
    await settle();
    expect(callsTo("run_playbook")).toBe(1);
  });

  const startRefused = async (failure: api.Failure) => {
    await launch(() => {
      throw failure;
    });
    await press("Start Run");
  };

  const NO_INPUT = "The run needs an input for the first step to work on.";
  const NO_TURNS = "A run takes 1 to 64 turns a step.";

  it("launcher_start_refused_for_the_input_marks_the_input_with_the_reason", async () => {
    await startRefused({ code: -32602, message: NO_INPUT, field: "/input" });
    const input = screen.getByLabelText("Input");
    expect([input.getAttribute("aria-invalid"), noteOf(input)]).toEqual(["true", NO_INPUT]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("launcher_typing_in_the_marked_input_clears_the_mark", async () => {
    await startRefused({ code: -32602, message: NO_INPUT, field: "/input" });
    type("Input", "10.0.0.5");
    expect(screen.getByLabelText("Input").getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText(NO_INPUT)).toBeNull();
  });

  it("launcher_start_refused_for_no_field_shows_the_notice", async () => {
    await startRefused({ code: 1200, message: "No playbook is called Port Testing." });
    expect(screen.getByRole("alert").textContent).toBe("No playbook is called Port Testing.");
  });

  it("launcher_starting_again_keeps_the_mark_until_the_answer", async () => {
    await startRefused({ code: -32602, message: NO_INPUT, field: "/input" });
    answer("run_playbook", never);
    await press("Start Run");
    expect(screen.getByLabelText("Input").getAttribute("aria-invalid")).toBe("true");
  });

  const starting = async (turns: string) => {
    const asked = runsAsked();
    await openPlaybook();
    type("Input", "10.0.0.5");
    type(TURNS, turns);
    await press("Start Run");
    return asked;
  };

  it.each([
    [" 8 ", 8],
    ["", null],
  ])("launcher_turns_of_%j_starts_a_run_with_max_turns_%s", async (turns, maxTurns) => {
    expect(await starting(turns)).toEqual([
      { playbook: "Port Testing", input: "10.0.0.5", max_turns: maxTurns, workspace: 1 },
    ]);
  });

  it.each(["0", "65", "2.5", "eight"])(
    "launcher_turns_of_%s_marks_the_turns_and_starts_nothing",
    async (turns) => {
      await starting(turns);
      const field = screen.getByLabelText(TURNS);
      expect([field.getAttribute("aria-invalid"), noteOf(field)]).toEqual([
        "true",
        "Enter a whole number from 1 to 64, or leave it blank.",
      ]);
      expect(callsTo("run_playbook")).toBe(0);
    },
  );

  it("launcher_start_refused_for_the_turns_marks_the_turns_with_the_reason", async () => {
    await startRefused({ code: -32602, message: NO_TURNS, field: "/max_turns" });
    const field = screen.getByLabelText(TURNS);
    expect([field.getAttribute("aria-invalid"), noteOf(field)]).toEqual(["true", NO_TURNS]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("launcher_typing_in_the_marked_turns_clears_the_mark", async () => {
    await startRefused({ code: -32602, message: NO_TURNS, field: "/max_turns" });
    type(TURNS, "8");
    expect(screen.getByLabelText(TURNS).getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText(NO_TURNS)).toBeNull();
  });
});

describe("Runs new run automatic", () => {
  const runSwitch = (name: string) => screen.getByRole<HTMLInputElement>("switch", { name });
  const automaticAsked = () => {
    const asked: unknown[] = [];
    answer("run_playbook", (args) => {
      asked.push((args["run"] as api.RunPlaybook).automatic);
      return never();
    });
    return asked;
  };

  it("launcher_play_switched_on_runs_that_play_automatically", async () => {
    const asked = automaticAsked();
    await openPlaybook();
    fireEvent.click(runSwitch("Run Fuzz on Its Own"));
    await startRun();
    expect(asked).toEqual([["Fuzz"]]);
  });

  it("launcher_run_without_stopping_runs_every_play_automatically", async () => {
    const asked = automaticAsked();
    await openPlaybook();
    fireEvent.click(runSwitch(RUN_ALL));
    await startRun();
    expect(asked).toEqual([["Read ports", "Fuzz"]]);
  });

  it("launcher_no_play_switched_on_sends_no_automatic_plays", async () => {
    const asked = automaticAsked();
    await openPlaybook();
    await startRun();
    expect(asked).toEqual([undefined]);
  });

  it("launcher_every_play_switched_on_shows_run_without_stopping_on", async () => {
    await openPlaybook();
    fireEvent.click(runSwitch("Run Read ports on Its Own"));
    fireEvent.click(runSwitch("Run Fuzz on Its Own"));
    expect(runSwitch(RUN_ALL).checked).toBe(true);
  });

  it("launcher_play_saved_to_run_automatically_is_on_and_stays_on", async () => {
    const asked = automaticAsked();
    await openPlaybook([readPorts, { ...fuzz, automatic: true }]);
    const saved = runSwitch("Run Fuzz on Its Own");
    expect([saved.checked, saved.disabled, saved.closest("label")?.textContent]).toEqual([
      true,
      true,
      "Always Runs on Its Own",
    ]);
    await startRun();
    expect(asked).toEqual([["Fuzz"]]);
  });

  it("launcher_for_one_play_shows_only_that_plays_switch", async () => {
    await openPlaybook();
    pick(PLAYS, "Fuzz");
    expect([
      screen.queryByRole("switch", { name: RUN_ALL }),
      screen.queryByRole("switch", { name: "Run Read ports on Its Own" }),
      runSwitch("Run Fuzz on Its Own").checked,
    ]).toEqual([null, null, false]);
  });
});
