import { cleanup, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { RunView } from "../screens/RunView";
import { answer, fullRun, markedIn, resetDaemon, settle, step, toolCall } from "../test-support";
import { GoalCheck } from "./GoalCheck";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const CHECK = "A second model's check";

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("cancel", () => null);
  answer("playbooks", () => []);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const checked = () => within(screen.getByRole("group", { name: CHECK }));

describe("GoalCheck", () => {
  it.each([
    ["met", "Met"],
    ["not_met", "Not met"],
    ["unchecked", "Couldn't check"],
  ] as const)("goal_check_%s_verdict_shows_the_word_%s", (verdict, word) => {
    render(() => <GoalCheck check={{ verdict, reason: "Why." }} />);
    expect(checked().queryByText(word)).not.toBeNull();
  });

  it("goal_check_met_verdict_says_it_is_a_second_models_reading_not_proof", () => {
    render(() => <GoalCheck check={{ verdict: "met", reason: "The answer covers it." }} />);
    expect(checked().getByText(/not proof/).textContent).toContain("second model");
  });

  it("goal_check_unchecked_verdict_says_nothing_checked_the_goal", () => {
    render(() => <GoalCheck check={{ verdict: "unchecked", reason: "No verdict." }} />);
    expect(checked().queryByText(/Nothing checked the goal/)).not.toBeNull();
  });

  it("goal_check_reason_with_a_hidden_character_shows_it_marked", () => {
    render(() => <GoalCheck check={{ verdict: "not_met", reason: "Mis\u{202E}sing" }} />);
    expect(markedIn(screen.getByRole("group", { name: CHECK })).marks).toEqual(["U+202E"]);
  });
});

describe("GoalCheck in RunView", () => {
  const goalStep = (goalCheck: api.GoalCheck | undefined) =>
    step({
      calls: [
        toolCall({
          id: "c-7-0-0",
          tool: "run.goal_met",
          status: "done",
          arguments: { summary: "Listed every term." },
        }),
      ],
      ...(goalCheck ? { goal_check: goalCheck } : {}),
    });

  it("run_view_step_with_a_goal_check_shows_it_beside_the_report", async () => {
    const run = fullRun({ steps: [goalStep({ verdict: "met", reason: "All terms listed." })] });
    answer("watch_run", () => run);
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.queryByText("The model reports the goal met")).not.toBeNull();
    expect(checked().queryByText("All terms listed.")).not.toBeNull();
  });

  it("run_view_step_without_a_goal_check_shows_no_check", async () => {
    answer("watch_run", () => fullRun({ steps: [goalStep(undefined)] }));
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.queryByRole("group", { name: CHECK })).toBeNull();
  });

  it("run_view_hook_started_run_names_the_hook_and_the_run_behind_it", async () => {
    answer("watch_run", () => fullRun({ id: 8, started_by: { hook: 3, run: 7 } }));
    render(() => <RunView id={8} />);
    await settle();
    expect(screen.queryByText("Run 8, started by hook 3 after run 7")).not.toBeNull();
  });
});
