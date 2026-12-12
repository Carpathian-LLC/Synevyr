import { cleanup, fireEvent, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import { answer, callsTo, cardOf, playbook, press, resetDaemon, settle } from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const WRITER = playbook();
const SHARPER = "Write plainly. Keep every fact. Lead with the point.";
const ASK = "Ask for Suggestions";
const RUN_FIELD = "Run to learn from (optional)";

const suggestion = (change: Partial<api.Suggestion> = {}): api.Suggestion => ({
  id: 4,
  playbook: WRITER.name,
  run: 12,
  reason: "The run buried its point.",
  was: { description: WRITER.description, instructions: WRITER.instructions, skills: [] },
  change: { instructions: SHARPER },
  created_at: 0,
  ...change,
});

const finished = (id: number, playbook: string): api.RunSummary => ({
  id,
  playbook,
  controller: "synevyr-app/0.1.0",
  status: "succeeded",
  steps_done: 1,
  steps_total: 1,
  error: null,
  started_at: 0,
  finished_at: 1,
});

let waiting: api.Suggestion[] = [];

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  waiting = [suggestion()];
  answer("cancel", () => null);
  answer("playbooks", () => [WRITER]);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("tools", () => []);
  answer("skills", () => []);
  answer("models", () => ({ models: [], unreachable: [] }));
  answer("runs", () => [
    finished(12, WRITER.name),
    finished(13, "Other"),
    { ...finished(14, WRITER.name), status: "running", finished_at: null },
  ]);
  answer("suggestions", () => waiting);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openSuggestions = async () => {
  render(() => <App />);
  await settle();
  await press("Playbook Library");
  fireEvent.click(cardOf(WRITER.name).getByRole("button", { name: "Edit" }));
  await settle();
  fireEvent.click(screen.getByRole("tab", { name: "Suggestions" }));
  await settle();
};

const side = (field: string, which: string) =>
  within(within(screen.getByRole("group", { name: field })).getByRole("group", { name: which }));

describe("Suggestions", () => {
  it("suggestions_card_shows_the_current_text_beside_the_suggested_text", async () => {
    await openSuggestions();
    expect(side("Instructions", "Now").queryByText(WRITER.instructions)).not.toBeNull();
    expect(side("Instructions", "Suggested").queryByText(SHARPER)).not.toBeNull();
    expect(screen.queryByText("The run buried its point.")).not.toBeNull();
  });

  it("suggestions_card_shows_a_plays_instructions_beside_the_suggested_ones", async () => {
    const was = { ...suggestion().was, plays: [{ name: "Draft", instructions: "Write it." }] };
    const plays = [{ name: "Draft", instructions: "Write it in short lines." }];
    waiting = [suggestion({ was, change: { plays } })];
    await openSuggestions();
    expect(side("Play: Draft", "Now").queryByText("Write it.")).not.toBeNull();
    expect(side("Play: Draft", "Suggested").queryByText("Write it in short lines.")).not.toBeNull();
  });

  it("suggestions_run_picker_lists_only_finished_runs_of_the_playbook", async () => {
    await openSuggestions();
    const picker = screen.getByLabelText<HTMLSelectElement>(RUN_FIELD);
    const labels = [...picker.options].map((option) => option.text);
    expect(labels).toEqual(["No run, the playbook alone", `Run 12 of ${WRITER.name}`]);
  });

  it("suggestions_ask_sends_the_playbook_and_the_picked_run_then_lists_what_came_back", async () => {
    const sent: unknown[] = [];
    waiting = [];
    answer("suggest_playbook", (args) => {
      sent.push({ playbook: args["playbook"], run: args["run"] });
      waiting = [suggestion({ id: 5 })];
      return waiting[0];
    });
    await openSuggestions();
    fireEvent.change(screen.getByLabelText(RUN_FIELD), { target: { value: "12" } });
    await press(ASK);
    expect(sent).toEqual([{ playbook: WRITER.name, run: 12 }]);
    expect(screen.queryByRole("heading", { name: "Suggestion 5" })).not.toBeNull();
  });

  it("suggestions_cancel_while_asking_cancels_that_request", async () => {
    let request: unknown;
    const cancelled: unknown[] = [];
    answer("suggest_playbook", (args) => {
      request = args["request"];
      return new Promise(() => undefined);
    });
    answer("cancel", (args) => {
      cancelled.push(args["request"]);
      return null;
    });
    await openSuggestions();
    await press(ASK);
    await press("Cancel");
    expect(cancelled).toEqual([request]);
  });

  it("suggestions_ask_refused_at_the_run_marks_the_run_picker", async () => {
    answer("suggest_playbook", () => {
      throw { code: -32602, message: "Run 12 used no step with Writer.", field: "/run" };
    });
    await openSuggestions();
    await press(ASK);
    const picker = screen.getByLabelText(RUN_FIELD);
    expect(picker.getAttribute("aria-invalid")).toBe("true");
  });

  it("suggestions_keep_applies_it_and_the_settings_tab_shows_the_kept_text", async () => {
    answer("keep_suggestion", () => {
      waiting = [];
      return { ...WRITER, instructions: SHARPER };
    });
    await openSuggestions();
    await press("Keep");
    expect(callsTo("keep_suggestion")).toBe(1);
    fireEvent.click(screen.getByRole("tab", { name: "Settings" }));
    await settle();
    expect(screen.getByLabelText<HTMLTextAreaElement>("Instructions").value).toBe(SHARPER);
  });

  it("suggestions_keep_says_the_playbook_was_saved", async () => {
    answer("keep_suggestion", () => {
      waiting = [];
      return { ...WRITER, instructions: SHARPER };
    });
    await openSuggestions();
    await press("Keep");
    expect(screen.getByRole("status").textContent).toBe(`Kept and saved to ${WRITER.name}.`);
  });

  it("suggestions_keep_refused_as_stale_says_why_and_keeps_the_suggestion", async () => {
    answer("keep_suggestion", () => {
      throw { code: 1405, message: "Writer changed since this was suggested." };
    });
    await openSuggestions();
    await press("Keep");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't keep the suggestion. Writer changed since this was suggested.",
    );
    expect(screen.queryByRole("heading", { name: "Suggestion 4" })).not.toBeNull();
  });

  it("suggestions_discard_removes_it_and_shows_the_empty_state", async () => {
    const discarded: unknown[] = [];
    answer("discard_suggestion", (args) => {
      discarded.push(args["id"]);
      waiting = [];
      return null;
    });
    await openSuggestions();
    await press("Discard");
    expect(discarded).toEqual([4]);
    expect(screen.queryByRole("heading", { name: "No suggestions yet" })).not.toBeNull();
  });

  it("suggestions_new_playbook_has_no_tabs", async () => {
    render(() => <App />);
    await settle();
    await press("Playbook Library");
    const opener = screen.getAllByRole("button", { name: "New Playbook" })[0];
    if (!opener) throw new Error("Nothing opens the editor");
    fireEvent.click(opener);
    await settle();
    expect(screen.queryByRole("tab", { name: "Suggestions" })).toBeNull();
  });
});
