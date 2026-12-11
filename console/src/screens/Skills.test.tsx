import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  answer,
  callsTo,
  cardOf,
  groupOf,
  noteOf,
  playbook,
  press,
  refusing,
  resetDaemon,
  save,
  sectionsShown,
  settle,
  skill,
  specsSent,
  title,
  type,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("playbooks", () => []);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openSkills = async (saved: api.Skill[]) => {
  answer("skills", () => saved);
  render(() => <App />);
  await settle();
  await press("Skills");
};

describe("Skills", () => {
  it("skills_card_shows_the_description_and_the_playbooks_that_include_it", async () => {
    answer("playbooks", () => [
      playbook({ name: "Writer", skills: ["Plain language"] }),
      playbook({ name: "Editor", skills: ["Plain language"] }),
      playbook({ name: "Researcher" }),
    ]);
    await openSkills([skill({})]);
    const card = cardOf("Plain language");
    expect(
      card.queryByText("Writes so a busy reader gets the point on the first read."),
    ).not.toBeNull();
    expect(card.queryByText("Writer, Editor")).not.toBeNull();
    expect(card.queryByText("Used in")).not.toBeNull();
  });

  it("skills_card_from_carpathian_shows_where_it_came_from_and_no_edit", async () => {
    await openSkills([skill({ carpathian_level: "defense-team" })]);
    expect(cardOf("Plain language").queryByText("From Carpathian")).not.toBeNull();
    expect(cardOf("Plain language").queryByRole("button", { name: "Edit" })).toBeNull();
  });

  it("skills_not_in_any_playbook_says_so", async () => {
    await openSkills([skill({})]);
    expect(cardOf("Plain language").queryByText("Not in any playbook yet")).not.toBeNull();
  });

  it("skills_grouped_under_each_category_with_the_uncategorized_last", async () => {
    await openSkills([
      skill({ name: "Tables", category: "Data" }),
      skill({ name: "Loose" }),
      skill({ name: "Plain language", category: "Writing" }),
      skill({ name: "Charts", category: "data" }),
    ]);
    expect(sectionsShown()).toEqual([
      ["Data", "Tables", "Charts"],
      ["Writing", "Plain language"],
      ["No Category", "Loose"],
    ]);
  });

  it("skills_none_in_a_category_list_without_a_section_heading", async () => {
    await openSkills([skill({}), skill({ name: "Loose" })]);
    expect(sectionsShown()).toEqual([]);
    expect(cardOf("Loose").queryByRole("button", { name: "Edit" })).not.toBeNull();
  });

  it("skills_none_saved_says_no_skills_yet", async () => {
    await openSkills([]);
    expect(screen.queryByRole("heading", { name: "No skills yet" })).not.toBeNull();
  });

  it("skills_listing_fails_says_what_could_not_be_loaded", async () => {
    answer("skills", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <App />);
    await settle();
    await press("Skills");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't load the skills. Synevyr is not running.",
    );
  });
});

describe("SkillEditor", () => {
  const openEditor = async (saved: api.Skill[], name: string | null) => {
    await openSkills(saved);
    const opener =
      name === null
        ? screen.getAllByRole("button", { name: "New Skill" })[0]
        : cardOf(name).getByRole("button", { name: "Edit" });
    if (!opener) throw new Error("Nothing opens the editor");
    fireEvent.click(opener);
    await settle();
  };

  it("skill_editor_saving_a_new_skill_sends_all_of_it", async () => {
    const sent = specsSent("save_skill", skill());
    await openEditor([], null);
    type("Name", "Tables");
    type("What it's for (optional)", "Lays figures out so they compare.");
    type("Know-how", "Put figures in a table, one row each.");
    await save();
    expect(sent).toEqual([
      {
        name: "Tables",
        description: "Lays figures out so they compare.",
        category: "",
        text: "Put figures in a table, one row each.",
      },
    ]);
  });

  it("skill_editor_saving_an_edit_names_the_skill_it_replaces", async () => {
    const sent = specsSent("save_skill", skill());
    await openEditor([skill({})], "Plain language");
    type("Name", "Plain words");
    await save();
    expect(sent).toEqual([
      {
        name: "Plain words",
        description: skill({}).description,
        category: "",
        text: skill({}).text,
        replaces: "Plain language",
      },
    ]);
  });

  it("skill_editor_saving_an_edit_keeps_its_category", async () => {
    const sent = specsSent("save_skill", skill());
    await openEditor([skill({ category: "Writing" })], "Plain language");
    await save();
    expect(sent).toEqual([expect.objectContaining({ category: "Writing" })]);
  });

  it("skill_editor_category_suggests_each_category_in_use_once_in_order", async () => {
    await openEditor(
      [
        skill({ name: "Tables", category: "Data" }),
        skill({ name: "Plain language", category: "Writing" }),
        skill({ name: "Charts", category: "data" }),
      ],
      "Plain language",
    );
    const picks = groupOf("Categories in use").getAllByRole("button");
    expect(picks.map((pick) => pick.textContent)).toEqual(["Data", "Writing"]);
  });

  it("skill_editor_category_suggestion_pressed_is_saved", async () => {
    const sent = specsSent("save_skill", skill());
    await openEditor([skill({}), skill({ name: "Tables", category: "Data" })], "Plain language");
    fireEvent.click(groupOf("Categories in use").getByRole("button", { name: "Data" }));
    await save();
    expect(sent).toEqual([expect.objectContaining({ category: "Data" })]);
  });

  it("skill_editor_saved_goes_back_to_the_skills", async () => {
    specsSent("save_skill", skill());
    await openEditor([skill({})], "Plain language");
    await save();
    expect(title()).toBe("Skills");
  });

  async function saveRefused(field: string, message: string) {
    refusing("save_skill", field, message);
    await openEditor([skill({})], "Plain language");
    await save();
  }

  it.each([
    ["/name", "Name"],
    ["/replaces", "Name"],
    ["/description", "What it's for (optional)"],
    ["/category", "Category (optional)"],
    ["/text", "Know-how"],
  ])("skill_editor_save_refused_at_%s_marks_%s_with_the_reason", async (field, label) => {
    await saveRefused(field, "That can't be saved.");
    const marked = screen.getByLabelText(label);
    expect(marked.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(marked)).toBe("That can't be saved.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("skill_editor_typing_in_the_marked_field_clears_the_mark", async () => {
    await saveRefused("/name", "A skill called Plain language is already saved.");
    type("Name", "Plain words");
    expect(screen.getByLabelText("Name").getAttribute("aria-invalid")).toBeNull();
  });

  it("skill_editor_save_refused_for_a_field_not_on_screen_shows_the_banner", async () => {
    await saveRefused("/skill", "The skill couldn't be read.");
    expect(screen.getByRole("alert").textContent).toBe("The skill couldn't be read.");
  });

  const deleteIt = async () => {
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete Skill" }));
    await settle();
  };

  it("skill_editor_delete_removes_it_and_goes_back_to_the_skills", async () => {
    const removed: unknown[] = [];
    answer("remove_skill", (args) => {
      removed.push(args["name"]);
      return null;
    });
    await openEditor([skill({})], "Plain language");
    await deleteIt();
    expect(removed).toEqual(["Plain language"]);
    expect(title()).toBe("Skills");
  });

  it("skill_editor_delete_refused_as_in_use_names_the_playbooks_on_the_name", async () => {
    const why =
      "Plain language is included by Writer. Take it out of those playbooks, then remove it.";
    answer("remove_skill", () => {
      throw { code: 1602, message: why, field: "/name" };
    });
    await openEditor([skill({})], "Plain language");
    await deleteIt();
    expect(screen.getByLabelText("Name").getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(screen.getByLabelText("Name"))).toBe(why);
    expect(title()).toBe("Plain language");
  });

  it("skill_editor_new_skill_has_nothing_to_delete", async () => {
    await openEditor([], null);
    expect(screen.queryByRole("button", { name: "Delete" })).toBeNull();
  });

  it("skill_editor_skill_gone_says_it_could_not_be_found", async () => {
    await openSkills([skill({})]);
    answer("skills", () => []);
    fireEvent.click(cardOf("Plain language").getByRole("button", { name: "Edit" }));
    await settle();
    expect(
      screen.queryByText("This skill couldn't be found. It may have been renamed or deleted."),
    ).not.toBeNull();
    expect(callsTo("save_skill")).toBe(0);
  });
});
