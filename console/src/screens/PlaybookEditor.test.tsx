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
const HANDOFF = "Handing off tasks";
const CATEGORY = "Category (optional)";
const IN_USE = "Categories in use";
const MANY = ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf"];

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

const include = (name: string) => groupOf(name).getByRole<HTMLInputElement>("switch", { name });

describe("PlaybookEditor skills", () => {
  it("playbook_editor_lists_each_skill_with_what_it_is_for", async () => {
    await openEditor(null);
    expect(noteOf(include(PLAIN))).toBe("Writes so a busy reader gets the point.");
  });

  it("playbook_editor_new_playbook_starts_with_the_basic_skills_on", async () => {
    answer("skills", () => [
      skill({ name: PLAIN }),
      skill({ name: SOURCES }),
      skill({ name: HANDOFF, description: "Hands side tasks to helpers in a run." }),
    ]);
    const sent = specsSent("save_playbook", playbook());
    await openEditor(null);
    expect(include(PLAIN).checked).toBe(true);
    expect(include(SOURCES).checked).toBe(true);
    expect(include(HANDOFF).checked).toBe(true);
    await type("Name", "Helper");
    await type("Instructions", "Help out.");
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: [SOURCES, PLAIN, HANDOFF] })]);
  });

  it("playbook_editor_saved_playbook_keeps_its_own_skills_off", async () => {
    await openEditor(playbook({}));
    expect(include(PLAIN).checked).toBe(false);
    expect(include(SOURCES).checked).toBe(false);
  });

  it("playbook_editor_turning_skills_on_sends_them_in_the_order_chosen", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({}));
    fireEvent.click(include(SOURCES));
    fireEvent.click(include(PLAIN));
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: [SOURCES, PLAIN] })]);
  });

  it.each([
    ["the second click of a double click", 1, 2],
    ["a click", 2, 1],
    ["a key press", 2, 0],
  ])(
    "playbook_editor_skill_switch_pressed_by_%s_on_the_skill_that_moved_under_it_leaves_%i_skills_on",
    async (_, on, detail) => {
      const sent = specsSent("save_playbook", playbook());
      await openEditor(playbook({}));
      fireEvent.click(include(SOURCES), { detail: 1 });
      fireEvent.click(include(PLAIN), { detail });
      await save();
      expect(sent).toEqual([expect.objectContaining({ skills: [SOURCES, PLAIN].slice(0, on) })]);
    },
  );

  it("playbook_editor_move_up_puts_the_skill_first", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({ skills: [PLAIN, SOURCES] }));
    fireEvent.click(groupOf(SOURCES).getByRole("button", { name: "Move up" }));
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: [SOURCES, PLAIN] })]);
  });

  it("playbook_editor_chosen_skills_show_first_in_their_order", async () => {
    await openEditor(playbook({ skills: [SOURCES] }));
    const names = screen
      .getAllByRole("switch")
      .map((control) => control.closest("[role=group]")?.getAttribute("aria-label"))
      .filter((name) => name === PLAIN || name === SOURCES);
    expect(names).toEqual([SOURCES, PLAIN]);
  });

  it("playbook_editor_skill_not_chosen_has_no_move_buttons", async () => {
    await openEditor(playbook({ skills: [SOURCES] }));
    expect(groupOf(PLAIN).queryByRole("button", { name: "Move up" })).toBeNull();
    expect(groupOf(PLAIN).queryByRole("button", { name: "Move down" })).toBeNull();
  });

  it("playbook_editor_many_skills_folds_the_ones_not_chosen", async () => {
    answer("skills", () => MANY.map((name) => skill({ name })));
    await openEditor(playbook({ skills: ["Alpha"] }));
    expect(screen.queryByRole("switch", { name: "Bravo" })).toBeNull();
    expect(include("Alpha").checked).toBe(true);
    await press(`Show ${MANY.length - 1} More Skills`);
    expect(include("Bravo").checked).toBe(false);
    await press("Show Fewer Skills");
    expect(screen.queryByRole("switch", { name: "Bravo" })).toBeNull();
  });

  it("playbook_editor_skill_search_shows_only_the_matching_skills", async () => {
    answer("skills", () => [
      ...MANY.map((name) => skill({ name })),
      skill({ name: "Port reading", description: "Reads which ports answer." }),
    ]);
    await openEditor(playbook({}));
    await type("Search skills", "ports answer");
    expect(include("Port reading").checked).toBe(false);
    expect(screen.queryByRole("switch", { name: "Alpha" })).toBeNull();
    await type("Search skills", "nothing like this");
    expect(screen.getByText("No skills match nothing like this.")).toBeTruthy();
  });

  it("playbook_editor_turning_a_skill_off_drops_it", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({ skills: [PLAIN] }));
    fireEvent.click(include(PLAIN));
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: [] })]);
  });

  it("playbook_editor_save_refused_for_a_skill_marks_that_skills_switch", async () => {
    answer("save_playbook", () => {
      throw { code: 1600, message: "No skill is called Source checking.", field: "/skills/1" };
    });
    await openEditor(playbook({ skills: [PLAIN, SOURCES] }));
    await save();
    expect(include(SOURCES).getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(include(SOURCES))).toBe("No skill is called Source checking.");
    expect(include(PLAIN).getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("playbook_editor_moving_a_skill_clears_its_mark", async () => {
    answer("save_playbook", () => {
      throw { code: 1600, message: "No skill is called Source checking.", field: "/skills/1" };
    });
    await openEditor(playbook({ skills: [PLAIN, SOURCES] }));
    await save();
    fireEvent.click(groupOf(SOURCES).getByRole("button", { name: "Move up" }));
    expect(include(SOURCES).getAttribute("aria-invalid")).toBeNull();
  });

  it("playbook_editor_saved_skill_no_longer_listed_is_marked_missing", async () => {
    await openEditor(playbook({ skills: ["Old style"] }));
    expect(groupOf("Old style").queryByText("Missing")).not.toBeNull();
    expect(noteOf(include("Old style"))).toBe(
      "Synevyr has no skill by this name now. Turn it off to take it off this playbook.",
    );
  });

  it("playbook_editor_missing_skill_turned_off_stays_marked_until_save", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({ skills: ["Old style"] }));
    fireEvent.click(include("Old style"));
    expect(include("Old style").checked).toBe(false);
    expect(groupOf("Old style").queryByText("Missing")).not.toBeNull();
    fireEvent.click(include("Old style"));
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: ["Old style"] })]);
  });

  it("playbook_editor_missing_skill_turned_off_keeps_keyboard_focus_on_its_switch", async () => {
    await openEditor(playbook({ skills: ["Old style"] }));
    include("Old style").focus();
    fireEvent.click(include("Old style"));
    expect(document.activeElement).toBe(include("Old style"));
  });

  it("playbook_editor_skill_turned_on_keeps_keyboard_focus_on_its_switch", async () => {
    await openEditor(playbook({}));
    include(SOURCES).focus();
    fireEvent.click(include(SOURCES));
    expect(document.activeElement).toBe(include(SOURCES));
  });

  it("playbook_editor_move_up_keeps_keyboard_focus_on_the_button", async () => {
    await openEditor(playbook({ skills: [PLAIN, SOURCES, "Old style"] }));
    const up = groupOf("Old style").getByRole("button", { name: "Move up" });
    up.focus();
    fireEvent.click(up);
    expect(document.activeElement).toBe(up);
  });

  it("playbook_editor_move_up_to_the_top_moves_keyboard_focus_to_move_down", async () => {
    await openEditor(playbook({ skills: [PLAIN, SOURCES] }));
    const up = groupOf(SOURCES).getByRole("button", { name: "Move up" });
    up.focus();
    fireEvent.click(up);
    expect(document.activeElement).toBe(
      groupOf(SOURCES).getByRole("button", { name: "Move down" }),
    );
  });

  it("playbook_editor_missing_skill_turned_off_is_dropped_on_save", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor(playbook({ skills: ["Old style"] }));
    fireEvent.click(include("Old style"));
    await save();
    expect(sent).toEqual([expect.objectContaining({ skills: [] })]);
  });

  it("playbook_editor_skills_listing_fails_says_what_could_not_be_loaded", async () => {
    answer("skills", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    await openEditor(playbook({}));
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't load the skills. Synevyr is not running.",
    );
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
  const RUN_ALL = "Run Without Stopping";

  const automaticSwitch = (card: string) =>
    cardOf(card).getByRole<HTMLInputElement>("switch", { name: "Run Automatically" });
  const runSwitch = (name: string) => screen.getByRole<HTMLInputElement>("switch", { name });
  const automaticAsked = () => {
    const asked: unknown[] = [];
    answer("run_playbook", (args) => {
      asked.push((args["run"] as api.RunPlaybook).automatic);
      return new Promise<never>(() => undefined);
    });
    return asked;
  };
  const startRun = async () => {
    type("Input", "10.0.0.5");
    await press("Start Run");
  };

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

  it("launcher_play_switched_on_runs_that_play_automatically", async () => {
    const asked = automaticAsked();
    await openEditor(portTesting());
    await press("Run Playbook");
    fireEvent.click(runSwitch("Run Fuzz Automatically"));
    await startRun();
    expect(asked).toEqual([["Fuzz"]]);
  });

  it("launcher_run_without_stopping_runs_every_play_automatically", async () => {
    const asked = automaticAsked();
    await openEditor(portTesting());
    await press("Run Playbook");
    fireEvent.click(runSwitch(RUN_ALL));
    await startRun();
    expect(asked).toEqual([["Read ports", "Fuzz"]]);
  });

  it("launcher_no_play_switched_on_sends_no_automatic_plays", async () => {
    const asked = automaticAsked();
    await openEditor(portTesting());
    await press("Run Playbook");
    await startRun();
    expect(asked).toEqual([undefined]);
  });

  it("launcher_every_play_switched_on_shows_run_without_stopping_on", async () => {
    await openEditor(portTesting());
    await press("Run Playbook");
    fireEvent.click(runSwitch("Run Read ports Automatically"));
    fireEvent.click(runSwitch("Run Fuzz Automatically"));
    expect(runSwitch(RUN_ALL).checked).toBe(true);
  });

  it("launcher_play_saved_to_run_automatically_is_on_and_stays_on", async () => {
    const asked = automaticAsked();
    await openEditor(portTesting([readPorts, { ...fuzz, automatic: true }]));
    await press("Run Playbook");
    const saved = runSwitch("Run Fuzz Automatically");
    expect([saved.checked, saved.disabled, noteOf(saved)]).toEqual([
      true,
      true,
      "Saved to run automatically.",
    ]);
    await startRun();
    expect(asked).toEqual([["Fuzz"]]);
  });

  it("launcher_for_one_play_shows_only_that_plays_switch", async () => {
    await openEditor(portTesting());
    fireEvent.click(cardOf("Play 2").getByRole("button", { name: "Run" }));
    expect([
      screen.queryByRole("switch", { name: RUN_ALL }),
      screen.queryByRole("switch", { name: "Run Read ports Automatically" }),
      runSwitch("Run Fuzz Automatically").checked,
    ]).toEqual([null, null, false]);
  });
});
