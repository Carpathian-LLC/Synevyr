import { cleanup, fireEvent, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import {
  answer,
  callsTo,
  cardOf,
  daemon,
  noteOf,
  press,
  resetDaemon,
  settle,
} from "../test-support";
import { Toolkit } from "./Toolkit";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const tool = (name: string, floor: api.Grade, grade = floor): api.Tool => ({
  name,
  description: "Reads a file from a shared folder. Give it the file's path.",
  grade,
  floor,
  input_schema: {},
});

const openToolkit = async (tools: api.Tool[]) => {
  answer("tools", () => tools);
  render(() => <Toolkit />);
  await settle();
};

const levelOf = (name: string) => cardOf(name).getByLabelText<HTMLSelectElement>("Level");

const choose = async (name: string, value: string) => {
  levelOf(name).focus();
  fireEvent.change(levelOf(name), { target: { value } });
  await settle();
};

function recording(command: string, reply: (args: Record<string, unknown>) => api.Tool) {
  const sent: unknown[] = [];
  answer(command, (args) => {
    sent.push(args);
    return reply(args);
  });
  return sent;
}

const AUTO_QUESTION =
  "Let web.fetch run without asking? It reaches outside this computer, and it won't wait for you.";

describe("Toolkit", () => {
  it("toolkit_lead_says_what_tools_do_and_that_a_level_decides_whether_it_asks", async () => {
    await openToolkit([]);
    expect(document.querySelector(".page-lead")?.textContent).toBe(
      "Tools let a model do things while it works, like read a web page or run code. A tool's level decides whether it asks you first.",
    );
  });

  it("toolkit_how_levels_work_opens_tool_levels_explaining_each_level", async () => {
    await openToolkit([]);
    await press("How levels work");
    const levels = within(screen.getByRole("dialog", { name: "Tool levels" }));
    const terms = levels.getAllByRole("term").map((term) => term.textContent);
    const meanings = levels.getAllByRole("definition").map((meaning) => meaning.textContent);
    expect(terms.map((term, at) => [term, meanings[at]])).toEqual([
      ["G0", "Only reads, like checking the time. Runs without asking."],
      [
        "G1",
        "Changes things on this computer that you can undo, like a file in the model's workspace. Runs without asking.",
      ],
      ["G2", "Reaches outside this computer, like reading a web page. Asks you first."],
      ["G3", "Can't be undone, or acts for you in another service. Asks you every time."],
      [
        "Auto",
        "Never asks, whatever the tool does. Use it only for tools you trust. Every call is still recorded.",
      ],
    ]);
  });

  it("toolkit_how_levels_work_names_the_floor_and_the_ways_a_g2_call_runs_unasked", async () => {
    await openToolkit([]);
    await press("How levels work");
    const levels = within(screen.getByRole("dialog", { name: "Tool levels" }));
    expect(levels.getAllByRole("paragraph").map((line) => line.textContent)).toEqual([
      "Every tool has a level. It says how much the tool can change, and whether it waits for your OK.",
      "Each tool has a lowest level and can't go below it, except to Auto.",
      "A playbook can let one of its G2 tools run without asking, up to 16 calls an answer. Let It Run does the same for the rest of a chat or run, up to 16 calls.",
    ]);
  });

  it("toolkit_shows_a_tool_with_a_plain_line_and_its_level_in_plain_words", async () => {
    await openToolkit([tool("web.fetch", "G2")]);
    expect(cardOf("web.fetch").queryByText(/web page/)).not.toBeNull();
    expect(levelOf("web.fetch").selectedOptions[0]?.textContent).toBe(
      "G2 · Reaches outside this computer, asks first",
    );
  });

  it("toolkit_level_choices_read_in_plain_words_and_end_with_auto", async () => {
    await openToolkit([tool("time.now", "G0")]);
    expect(Array.from(levelOf("time.now").options, (option) => option.textContent)).toEqual([
      "G0 · Only reads, never asks",
      "G1 · Changes this computer, can be undone, never asks",
      "G2 · Reaches outside this computer, asks first",
      "G3 · Can't be undone, asks first",
      "Auto · Never asks",
    ]);
  });

  it("toolkit_tool_with_no_plain_line_shows_the_first_sentence_of_its_own", async () => {
    await openToolkit([tool("files.read", "G0")]);
    const line = "Reads a file from a shared folder.";
    expect(cardOf("files.read").queryByText(line)).not.toBeNull();
  });

  it("toolkit_level_choices_start_at_the_tools_floor_and_end_with_auto", async () => {
    await openToolkit([tool("time.now", "G0"), tool("web.fetch", "G2")]);
    const levels = (name: string) => Array.from(levelOf(name).options, (option) => option.value);
    expect([levels("time.now"), levels("web.fetch")]).toEqual([
      ["G0", "G1", "G2", "G3", "auto"],
      ["G2", "G3", "auto"],
    ]);
  });

  it("toolkit_tool_from_an_integration_names_the_integration", async () => {
    await openToolkit([{ ...tool("tracker.search", "G0", "G3"), integration: "tracker" }]);
    expect(cardOf("tracker.search").queryByText("tracker")).not.toBeNull();
  });

  it("toolkit_tool_name_with_a_hidden_character_shows_it_marked", async () => {
    await openToolkit([tool("files.\u{202E}etirw", "G0")]);
    const name = screen.getByRole("heading", { name: "files.U+202Eetirw" });
    expect(within(name).getByText("U+202E").className).toBe("hidden-char");
  });

  it("toolkit_integration_name_with_a_hidden_character_shows_it_marked", async () => {
    await openToolkit([{ ...tool("tracker.search", "G0"), integration: "trac\u{202E}ker" }]);
    const named = cardOf("tracker.search").getByText("U+202E");
    expect([named.className, named.closest("dd")?.textContent]).toEqual([
      "hidden-char",
      "tracU+202Eker",
    ]);
  });

  it("toolkit_tool_line_from_its_server_with_a_hidden_character_shows_it_marked", async () => {
    await openToolkit([{ ...tool("tracker.search", "G0"), description: "Finds \u{202E}issues." }]);
    const line = cardOf("tracker.search").getByText("U+202E");
    expect([line.className, line.closest("p")?.textContent]).toEqual([
      "hidden-char",
      "Finds U+202Eissues.",
    ]);
  });

  it("toolkit_tool_synevyr_ships_names_no_integration", async () => {
    await openToolkit([tool("time.now", "G0")]);
    expect(cardOf("time.now").queryByText("Integration")).toBeNull();
  });

  it("toolkit_tool_starting_above_its_floor_names_only_its_floor", async () => {
    await openToolkit([tool("notes.write", "G1", "G3")]);
    expect(noteOf(levelOf("notes.write"))).toBe("The lowest it can go is G1.");
  });

  it("toolkit_choosing_a_grade_saves_it_for_that_tool", async () => {
    const sent = recording("grade_tool", () => tool("time.now", "G0", "G2"));
    await openToolkit([tool("time.now", "G0")]);
    await choose("time.now", "G2");
    expect([sent, levelOf("time.now").value]).toEqual([[{ tool: "time.now", grade: "G2" }], "G2"]);
  });

  it("toolkit_grade_refused_marks_the_level_and_puts_it_back", async () => {
    const refusal = "time.now can't be set to G3.";
    answer("grade_tool", () => {
      throw { code: 1302, message: refusal, field: "/grade" };
    });
    await openToolkit([tool("time.now", "G0")]);
    await choose("time.now", "G3");
    expect(levelOf("time.now").getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(levelOf("time.now"))).toBe(refusal);
    expect(levelOf("time.now").value).toBe("G0");
  });
});

describe("Toolkit Auto", () => {
  it("toolkit_tool_at_auto_shows_auto_chosen", async () => {
    await openToolkit([{ ...tool("web.fetch", "G2"), auto: true }]);
    expect(levelOf("web.fetch").value).toBe("auto");
  });

  it("toolkit_choosing_auto_for_a_g1_tool_sets_it_without_asking_you", async () => {
    const sent = recording("auto_tool", () => ({ ...tool("code.run", "G1"), auto: true }));
    await openToolkit([tool("code.run", "G1")]);
    await choose("code.run", "auto");
    expect([sent, levelOf("code.run").value]).toEqual([[{ tool: "code.run", auto: true }], "auto"]);
  });

  it("toolkit_choosing_auto_for_a_g2_tool_asks_first_naming_the_tool_and_its_reach", async () => {
    await openToolkit([tool("web.fetch", "G2")]);
    await choose("web.fetch", "auto");
    expect([cardOf("web.fetch").queryByText(AUTO_QUESTION) !== null, callsTo("auto_tool")]).toEqual(
      [true, 0],
    );
  });

  it("toolkit_choosing_auto_for_a_g3_tool_says_what_it_does_cant_be_undone", async () => {
    await openToolkit([tool("tracker.create", "G1", "G3")]);
    await choose("tracker.create", "auto");
    const question =
      "Let tracker.create run without asking? What it does can't be undone, and it won't wait for you.";
    expect(cardOf("tracker.create").queryByText(question)).not.toBeNull();
  });

  it("toolkit_auto_question_names_a_tool_with_a_hidden_character_marked", async () => {
    await openToolkit([tool("web.\u{202E}fetch", "G2")]);
    await choose("web.U+202Efetch", "auto");
    const mark = cardOf("web.U+202Efetch").getByText("U+202E", { selector: "p .hidden-char" });
    expect(mark.closest("p")?.textContent).toContain("Let web.U+202Efetch run without asking?");
  });

  it("toolkit_auto_confirmed_for_a_g2_tool_sets_it", async () => {
    const sent = recording("auto_tool", () => ({ ...tool("web.fetch", "G2"), auto: true }));
    await openToolkit([tool("web.fetch", "G2")]);
    await choose("web.fetch", "auto");
    await press("Set to Auto");
    expect([
      sent,
      levelOf("web.fetch").value,
      cardOf("web.fetch").queryByText(AUTO_QUESTION),
    ]).toEqual([[{ tool: "web.fetch", auto: true }], "auto", null]);
  });

  it("toolkit_auto_canceled_puts_the_level_back_sends_nothing_and_returns_focus", async () => {
    await openToolkit([tool("web.fetch", "G2")]);
    await choose("web.fetch", "auto");
    await press("Cancel");
    expect([
      levelOf("web.fetch").value,
      callsTo("auto_tool"),
      cardOf("web.fetch").queryByText(AUTO_QUESTION),
      document.activeElement === levelOf("web.fetch"),
    ]).toEqual(["G2", 0, null, true]);
  });

  it("toolkit_leaving_auto_for_another_grade_turns_auto_off_then_sets_the_grade", async () => {
    const sent = recording("auto_tool", () => tool("web.fetch", "G2"));
    const graded = recording("grade_tool", () => tool("web.fetch", "G2", "G3"));
    await openToolkit([{ ...tool("web.fetch", "G2"), auto: true }]);
    await choose("web.fetch", "G3");
    expect([daemon.calls.slice(-2), sent, graded, levelOf("web.fetch").value]).toEqual([
      ["auto_tool", "grade_tool"],
      [{ tool: "web.fetch", auto: false }],
      [{ tool: "web.fetch", grade: "G3" }],
      "G3",
    ]);
  });

  it("toolkit_leaving_auto_for_the_grade_it_kept_only_turns_auto_off", async () => {
    const sent = recording("auto_tool", () => tool("web.fetch", "G2"));
    await openToolkit([{ ...tool("web.fetch", "G2"), auto: true }]);
    await choose("web.fetch", "G2");
    expect([sent, callsTo("grade_tool"), levelOf("web.fetch").value]).toEqual([
      [{ tool: "web.fetch", auto: false }],
      0,
      "G2",
    ]);
  });

  it("toolkit_auto_refused_says_why_and_puts_the_level_back", async () => {
    const refusal = "Only a person can turn Auto on or off, from the Synevyr app or the CLI.";
    answer("auto_tool", () => {
      throw { code: -32602, message: refusal };
    });
    await openToolkit([tool("code.run", "G1")]);
    await choose("code.run", "auto");
    expect([
      cardOf("code.run").queryByText(`Couldn't change the level of code.run. ${refusal}`) !== null,
      levelOf("code.run").value,
    ]).toEqual([true, "G1"]);
  });
});
