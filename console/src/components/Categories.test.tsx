import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../App";
import {
  answer,
  playbook,
  press,
  resetDaemon,
  sectionsShown,
  settle,
  skill,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("playbooks", () => [
    playbook({ name: "Writer", category: "Writing" }),
    playbook({ name: "Researcher", category: "Research" }),
    playbook({ name: "Editor", category: "writing" }),
    playbook({ name: "Loose" }),
  ]);
  answer("skills", () => [
    skill({ name: "Plain language", category: "Writing" }),
    skill({ name: "Tables", category: "Data" }),
  ]);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const open = async (page: string) => {
  render(() => <App />);
  await settle();
  await press(page);
};

const tabsShown = () =>
  screen
    .getAllByRole("tab")
    .map((tab) => [tab.firstChild?.textContent, tab.lastChild?.textContent]);

const choose = async (name: string) => {
  fireEvent.click(screen.getByRole("tab", { name: new RegExp(`^${name}`) }));
  await settle();
};

const chosen = () => screen.getByRole("tab", { selected: true }).firstChild?.textContent;

describe("CategorySections", () => {
  it("category_filter_lists_all_then_each_category_then_no_category_with_counts", async () => {
    await open("Playbook Library");
    expect(tabsShown()).toEqual([
      ["All", "4"],
      ["Research", "1"],
      ["Writing", "2"],
      ["No Category", "1"],
    ]);
    expect(chosen()).toBe("All");
  });

  it("category_filter_is_one_row_of_chips", async () => {
    await open("Playbook Library");
    expect(screen.getByRole("tablist").className).toBe("chips");
  });

  it("category_filter_choosing_a_category_shows_only_its_section", async () => {
    await open("Playbook Library");
    await choose("Writing");
    expect(sectionsShown()).toEqual([["Writing", "Writer", "Editor"]]);
    expect(chosen()).toBe("Writing");
  });

  it("category_filter_choosing_no_category_shows_only_the_uncategorized", async () => {
    await open("Playbook Library");
    await choose("No Category");
    expect(sectionsShown()).toEqual([["No Category", "Loose"]]);
  });

  it("category_filter_choosing_all_shows_every_section_again", async () => {
    await open("Playbook Library");
    await choose("Research");
    await choose("All");
    expect(sectionsShown()).toEqual([
      ["Research", "Researcher"],
      ["Writing", "Writer", "Editor"],
      ["No Category", "Loose"],
    ]);
  });

  it("category_filter_choice_holds_after_leaving_the_page_and_coming_back", async () => {
    await open("Playbook Library");
    await choose("Research");
    await press("Skills");
    await press("Playbook Library");
    expect(chosen()).toBe("Research");
    expect(sectionsShown()).toEqual([["Research", "Researcher"]]);
  });

  it("category_filter_skills_keep_a_choice_of_their_own", async () => {
    await open("Playbook Library");
    await choose("Writing");
    await press("Skills");
    expect(chosen()).toBe("All");
    await choose("Data");
    expect(sectionsShown()).toEqual([["Data", "Tables"]]);
    await press("Playbook Library");
    expect(chosen()).toBe("Writing");
  });

  it("category_filter_choice_no_longer_in_use_falls_back_to_all", async () => {
    await open("Playbook Library");
    await choose("Research");
    answer("playbooks", () => [playbook({ name: "Writer", category: "Writing" })]);
    await press("Skills");
    await press("Playbook Library");
    expect(chosen()).toBe("All");
    expect(sectionsShown()).toEqual([["Writing", "Writer"]]);
  });

  it("category_filter_hidden_when_no_category_is_in_use", async () => {
    answer("playbooks", () => [playbook({ name: "Loose" })]);
    await open("Playbook Library");
    expect(screen.queryAllByRole("tab")).toEqual([]);
  });
});
