import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import { Agents } from "./Agents";
import { Approvals } from "./Approvals";
import { Ask } from "./Ask";
import { Home } from "./Home";
import { RunView } from "./RunView";
import { Runs } from "./Runs";
import { WorkflowEditor } from "./WorkflowEditor";
import { Workflows } from "./Workflows";

type Handler = (args: Record<string, unknown>) => unknown;

const daemon = vi.hoisted(() => ({
  handlers: new Map<string, Handler>(),
  calls: [] as string[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (command: string, args?: Record<string, unknown>) =>
    Promise.resolve().then(() => {
      daemon.calls.push(command);
      const handler = daemon.handlers.get(command);
      if (!handler) throw new Error(`No handler for ${command}`);
      return handler(args ?? {});
    }),
  Channel: class {
    onmessage: (message: unknown) => void = () => undefined;
  },
}));

const settle = () => vi.advanceTimersByTimeAsync(0);
const answer = (command: string, handler: Handler) => daemon.handlers.set(command, handler);
const callsTo = (command: string) => daemon.calls.filter((call) => call === command).length;
const never = () => new Promise<never>(() => undefined);

function step(change: Partial<api.RunStep>): api.RunStep {
  return {
    name: "Draft",
    kind: "model",
    requested_model: null,
    status: "done",
    provider: "local",
    model: "m",
    output: "First draft",
    error: null,
    started_at: 0,
    finished_at: 1,
    ...change,
  };
}

function fullRun(change: Partial<api.Run>): api.Run {
  return {
    id: 7,
    workflow: "Review",
    controller: "synevyr-app/0.1.0",
    status: "running",
    steps_done: 1,
    steps_total: 2,
    error: null,
    started_at: 0,
    finished_at: null,
    input: "Contract",
    steps: [step({}), step({ name: "Check", status: "running", output: "" })],
    ...change,
  };
}

const waitingRun = () =>
  fullRun({
    status: "waiting",
    steps: [step({}), step({ name: "Approve", kind: "approval", status: "waiting", output: "" })],
  });

beforeEach(() => {
  vi.useFakeTimers();
  daemon.handlers.clear();
  daemon.calls.length = 0;
  answer("cancel", () => null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("App", () => {
  it("app_live_refresh_keeps_the_sidebar_buttons", async () => {
    answer("runs", () => [fullRun({})]);
    answer("status", () => ({ daemon: "0.1.0" }));
    answer("workflows", () => []);
    answer("providers", () => []);
    render(() => <App />);
    await settle();
    const home = screen.getByRole("button", { name: "Home" });
    await vi.advanceTimersByTimeAsync(2000);
    expect(home.isConnected).toBe(true);
  });
});

const DAY = 24 * 60 * 60;
const nowSeconds = () => Math.floor(Date.now() / 1000);

const savedWorkflow = (): api.Workflow => ({
  name: "Review",
  description: "",
  steps: [{ name: "Draft", kind: "model", model: null, instruction: "" }],
  updated_at: 0,
  last_run: null,
});

function homeDaemon(runs: () => api.RunSummary[]) {
  answer("runs", runs);
  answer("workflows", () => [savedWorkflow()]);
  answer("providers", () => []);
}

describe("Home", () => {
  it("home_live_refresh_keeps_the_workflow_run_button", async () => {
    homeDaemon(() => []);
    render(() => <Home />);
    await settle();
    const run = screen.getByRole("button", { name: "Run" });
    await vi.advanceTimersByTimeAsync(2000);
    expect(run.isConnected).toBe(true);
  });

  it("home_live_refresh_keeps_the_waiting_run_row", async () => {
    homeDaemon(() => [waitingRun()]);
    render(() => <Home />);
    await settle();
    const row = screen.getByText("Run 7, started by synevyr-app/0.1.0").closest("button");
    await vi.advanceTimersByTimeAsync(2000);
    expect(row?.isConnected).toBe(true);
  });

  it("home_live_refresh_shows_a_runs_new_state", async () => {
    let failed = false;
    const failure = () =>
      fullRun({ status: "failed", error: "Out of credit.", finished_at: nowSeconds() });
    homeDaemon(() => [failed ? failure() : waitingRun()]);
    render(() => <Home />);
    await settle();
    failed = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByText("Out of credit.")).not.toBeNull();
  });

  it("home_run_started_yesterday_and_failed_today_needs_you", async () => {
    const now = nowSeconds();
    homeDaemon(() => [
      fullRun({
        status: "failed",
        error: "The model refused.",
        started_at: now - 2 * DAY,
        finished_at: now - 60,
      }),
    ]);
    render(() => <Home />);
    await settle();
    expect(screen.queryByText("The model refused.")).not.toBeNull();
  });

  it("home_runs_still_loading_does_not_say_nothing_needs_you", async () => {
    homeDaemon(() => []);
    answer("runs", never);
    render(() => <Home />);
    await settle();
    expect(screen.queryByText("Nothing needs you. Every run is on track.")).toBeNull();
  });

  it("home_listing_fails_does_not_say_nothing_needs_you", async () => {
    homeDaemon(() => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Home />);
    await settle();
    expect(screen.queryByText("Nothing needs you. Every run is on track.")).toBeNull();
  });
});

describe("Agents", () => {
  it("agents_listing_fails_does_not_say_no_agent_has_started_a_run", async () => {
    answer("runs", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Agents />);
    await settle();
    expect(screen.queryByText("No agent has started a run yet.")).toBeNull();
  });
});

describe("Ask", () => {
  const ready = () =>
    answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));

  const sendPrompt = async (text: string) => {
    const prompt = screen.getByLabelText("Prompt");
    fireEvent.input(prompt, { target: { value: text } });
    fireEvent.keyDown(prompt, { key: "Enter" });
    await settle();
  };

  it("ask_leaving_mid_answer_cancels_the_request", async () => {
    ready();
    answer("ask", never);
    const { unmount } = render(() => <Ask onConnect={() => undefined} />);
    await settle();
    await sendPrompt("Hello");
    unmount();
    await settle();
    expect(callsTo("cancel")).toBe(1);
  });

  it("ask_new_conversation_clears_the_last_error", async () => {
    ready();
    answer("ask", () => {
      throw { code: 0, message: "The provider did not answer." };
    });
    render(() => <Ask onConnect={() => undefined} />);
    await settle();
    await sendPrompt("Hello");
    fireEvent.click(screen.getByRole("button", { name: "New conversation" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("Runs", () => {
  it("runs_listing_fails_shows_the_daemons_message", async () => {
    answer("runs", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Runs />);
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });

  it("runs_listing_fails_after_succeeding_shows_the_daemons_message", async () => {
    let up = true;
    answer("runs", () => {
      if (up) return [];
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Runs />);
    await settle();
    up = false;
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });
});

describe("Approvals", () => {
  it("approvals_live_refresh_keeps_the_waiting_card_without_refetching_it", async () => {
    answer("runs", () => [waitingRun()]);
    answer("run", () => waitingRun());
    render(() => <Approvals />);
    await settle();
    const card = screen.getByText("Review").closest("section");
    await vi.advanceTimersByTimeAsync(2000);
    expect(callsTo("run")).toBe(1);
    expect(card?.isConnected).toBe(true);
  });

  it("approvals_run_reaching_a_second_approval_shows_the_second_step", async () => {
    let approved = false;
    const second = () =>
      fullRun({
        status: "waiting",
        steps_done: 2,
        steps_total: 3,
        steps: [
          step({}),
          step({ name: "Approve", kind: "approval", output: "" }),
          step({ name: "Sign Off", kind: "approval", status: "waiting", output: "" }),
        ],
      });
    answer("runs", () => [approved ? second() : waitingRun()]);
    answer("run", () => (approved ? second() : waitingRun()));
    answer("approve_run", () => {
      approved = true;
      return second();
    });
    render(() => <Approvals />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByText("Sign Off: check this before the run goes on")).not.toBeNull();
  });
});

describe("WorkflowEditor", () => {
  it("workflow_editor_typing_a_step_name_keeps_the_same_input", async () => {
    answer("models", () => ({ models: [], unreachable: [] }));
    render(() => <WorkflowEditor name={null} />);
    await settle();
    const stepName = screen.getAllByLabelText("Name")[1];
    if (!stepName) throw new Error("No step name field");
    fireEvent.input(stepName, { target: { value: "Extract" } });
    expect(stepName.isConnected).toBe(true);
  });

  it("workflow_editor_saved_model_stays_chosen_once_models_load", async () => {
    answer("workflows", () => [
      {
        name: "Review",
        description: "",
        steps: [{ name: "Draft", kind: "model", model: "local/m", instruction: "" }],
        updated_at: 0,
        last_run: null,
      },
    ]);
    answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    await settle();
    expect(screen.getByLabelText<HTMLSelectElement>("Model").value).toBe("local/m");
  });

  it("workflow_editor_load_fails_shows_the_daemons_message", async () => {
    answer("workflows", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });
});

describe("Workflows", () => {
  it("launcher_enter_twice_starts_one_run", async () => {
    answer("workflows", () => []);
    answer("run_workflow", never);
    render(() => <Workflows launch="Review" />);
    await settle();
    const input = screen.getByLabelText("Input");
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.keyDown(input, { key: "Enter" });
    await settle();
    expect(callsTo("run_workflow")).toBe(1);
  });
});

describe("RunView", () => {
  it("run_view_update_keeps_an_opened_output_open", async () => {
    let send: (run: api.Run) => void = () => undefined;
    answer("watch_run", (args) => {
      const channel = args["onChange"] as { onmessage: (run: api.Run) => void };
      send = (run) => channel.onmessage(run);
      return never();
    });
    render(() => <RunView id={7} />);
    await settle();
    send(fullRun({}));
    fireEvent.click(screen.getByText("Show Output"));
    send(fullRun({ steps: [step({}), step({ name: "Check", status: "running", output: "Ok" })] }));
    expect(screen.queryByText("Hide Output")).not.toBeNull();
  });

  it("run_view_approval_racing_the_poll_watches_once", async () => {
    let approved: () => void = () => undefined;
    answer("watch_run", () => (callsTo("watch_run") === 1 ? waitingRun() : never()));
    answer("run", () => fullRun({}));
    answer("approve_run", () => new Promise((resolve) => (approved = () => resolve(fullRun({})))));
    render(() => <RunView id={7} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await vi.advanceTimersByTimeAsync(2000);
    approved();
    await settle();
    expect(callsTo("watch_run")).toBe(2);
  });

  it("run_view_stopped_run_does_not_promise_output_below", async () => {
    answer("watch_run", () =>
      fullRun({
        status: "cancelled",
        finished_at: 5,
        steps: [step({}), step({ status: "failed" })],
      }),
    );
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.getByText("1 step done.")).not.toBeNull();
  });
});
