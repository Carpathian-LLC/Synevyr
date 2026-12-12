import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  answer,
  cardOf,
  groupOf,
  noteOf,
  playbook,
  press,
  refusing,
  resetDaemon,
  save,
  settle,
  skill,
  specsSent,
  type,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const PLAIN = "Plain language";
const SOURCES = "Source checking";
const CATEGORY = "Category (optional)";
const IN_USE = "Categories in use";

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("models", () => ({ models: [], unreachable: [] }));
  answer("tools", () => [
    {
      name: "memory.suggest",
      description: "Suggests one short fact.",
      grade: "G1",
      floor: "G1",
      input_schema: {},
    },
  ]);
  answer("skills", () => [
    skill({ name: PLAIN, description: "Writes so a busy reader gets the point." }),
    skill({ name: SOURCES, description: "Checks each claim against its source." }),
  ]);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openEditor = async (saved: api.Playbook | null, others: api.Playbook[] = []) => {
  answer("playbooks", () => (saved ? [saved, ...others] : others));
  render(() => <App />);
  await settle();
  await press("Playbook Library");
  const opener = saved
    ? cardOf(saved.name).getByRole("button", { name: "Edit" })
    : screen.getAllByRole("button", { name: "New Playbook" })[0];
  if (!opener) throw new Error("Nothing opens the editor");
  fireEvent.click(opener);
  await settle();
};

describe("PlaybookEditor skills", () => {
  it("playbook_editor_has_no_skill_switches_and_keeps_the_saved_skills", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({ skills: [SOURCES] }));
    expect(screen.queryByRole("textbox", { name: "Search skills" })).toBeNull();
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: [SOURCES] })]);
  });

  it("playbook_editor_memory_tools_say_in_plain_words_what_they_do", async () => {
    await openEditor(null);
    const offer = groupOf("memory.suggest").getByRole("switch", { name: "memory.suggest" });
    expect(noteOf(offer)).toBe(
      "G1 · Changes this computer, can be undone, never asks. Suggests a fact for this playbook to remember. It waits in Memories until you keep it.",
    );
  });
});

describe("PlaybookEditor category", () => {
  it("playbook_editor_saving_an_edit_keeps_its_category", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({ category: "Writing" }));
    await save();
    expect(sent).toEqual([expect.objectContaining({ category: "Writing" })]);
  });

  it("playbook_editor_category_typed_is_saved", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({}));
    type(CATEGORY, "Research");
    await save();
    expect(sent).toEqual([expect.objectContaining({ category: "Research" })]);
  });

  it("playbook_editor_category_suggests_each_category_in_use_once_in_order", async () => {
    await openEditor(playbook({}), [
      playbook({ name: "Drafter", category: "Writing" }),
      playbook({ name: "Researcher", category: "Research" }),
      playbook({ name: "Editor", category: "writing" }),
    ]);
    const picks = groupOf(IN_USE).getAllByRole("button");
    expect(picks.map((pick) => pick.textContent)).toEqual(["Research", "Writing"]);
  });

  it("playbook_editor_category_suggestion_pressed_fills_the_field_and_is_saved", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({}), [playbook({ name: "Researcher", category: "Research" })]);
    fireEvent.click(groupOf(IN_USE).getByRole("button", { name: "Research" }));
    expect(screen.getByLabelText<HTMLInputElement>(CATEGORY).value).toBe("Research");
    await save();
    expect(sent).toEqual([expect.objectContaining({ category: "Research" })]);
  });

  it("playbook_editor_none_in_a_category_suggests_none", async () => {
    await openEditor(playbook({}));
    expect(screen.queryByRole("group", { name: IN_USE })).toBeNull();
  });

  it("playbook_editor_save_refused_at_category_marks_the_category_field", async () => {
    refusing("save_playbook", "/category", "Use one line of text.");
    await openEditor(playbook({}));
    await save();
    expect(screen.getByLabelText(CATEGORY).getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(screen.getByLabelText(CATEGORY))).toBe("Use one line of text.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("playbook_editor_suggestion_pressed_clears_the_category_mark", async () => {
    refusing("save_playbook", "/category", "Use one line of text.");
    await openEditor(playbook({}), [playbook({ name: "Researcher", category: "Research" })]);
    await save();
    fireEvent.click(groupOf(IN_USE).getByRole("button", { name: "Research" }));
    expect(screen.getByLabelText(CATEGORY).getAttribute("aria-invalid")).toBeNull();
  });
});

describe("PlaybookEditor tools", () => {
  const COMMAND_RUN = "command.run";
  const offer = (name: string) => groupOf(name).getByRole<HTMLInputElement>("switch", { name });
  const withCommandRun = () =>
    answer("tools", () => [
      {
        name: "memory.suggest",
        description: "Suggests one short fact.",
        grade: "G1",
        floor: "G1",
        input_schema: {},
      },
      {
        name: COMMAND_RUN,
        description: "Runs a program.",
        grade: "G2",
        floor: "G2",
        input_schema: {},
      },
    ]);

  it("playbook_editor_new_playbook_starts_with_command_run_on", async () => {
    withCommandRun();
    await openEditor(null);
    expect([offer(COMMAND_RUN).checked, offer("memory.suggest").checked]).toEqual([true, false]);
  });

  it("playbook_editor_saved_playbook_without_command_run_keeps_it_off", async () => {
    withCommandRun();
    await openEditor(playbook({ tools: ["memory.suggest"] }));
    expect([offer(COMMAND_RUN).checked, offer("memory.suggest").checked]).toEqual([false, true]);
  });
});

describe("PlaybookEditor pre-authorization", () => {
  it("playbook_editor_pre_authorize_says_how_many_calls_run_before_one_waits", async () => {
    await openEditor(playbook({ tools: ["memory.suggest"] }));
    const allow = groupOf("memory.suggest").getByRole("switch", { name: "Pre-authorize" });
    expect(noteOf(allow)).toBe(
      "While this playbook works, this tool's calls run without asking you, even at G2, up to 16 in one answer. A call past that waits for you.",
    );
  });
});

describe("PlaybookEditor automatic", () => {
  const readPorts: api.PlaySpec = {
    name: "Read ports",
    kind: "model",
    instructions: "List the open ports.",
  };
  const fuzz: api.PlaySpec = { name: "Fuzz", kind: "model", instructions: "Send odd input." };
  const portTesting = (plays = [readPorts, fuzz]) => playbook({ name: "Port Testing", plays });

  const automaticSwitch = (card: string) =>
    cardOf(card).getByRole<HTMLInputElement>("switch", { name: "Run Automatically" });

  it("plays_run_automatically_turned_on_is_saved_with_the_play", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(portTesting());
    fireEvent.click(automaticSwitch("Play 2"));
    await save();
    const plays = (sent[0] as api.SavePlaybook).plays;
    expect(plays.map((play) => play.automatic === true)).toEqual([false, true]);
  });

  it("plays_saved_to_run_automatically_shows_its_switch_on", async () => {
    await openEditor(portTesting([readPorts, { ...fuzz, automatic: true }]));
    expect([automaticSwitch("Play 1").checked, automaticSwitch("Play 2").checked]).toEqual([
      false,
      true,
    ]);
  });
});
