import { EditorView } from "@codemirror/view";
import { cleanup, fireEvent, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  answer,
  cardOf,
  groupOf,
  noteOf,
  press,
  refusing,
  resetDaemon,
  settle,
  title,
  type,
  workspace,
} from "../test-support";
import { CHOSEN_WORKSPACE } from "../workspace";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const PROJECT = workspace({ files: 2, bytes: 2048, description: "Quarterly report." });

const ATLAS = workspace({ id: 2, name: "Atlas", files: 0, bytes: 0 });

const FILES: api.WorkspaceFile[] = [
  { path: "notes/plan.md", bytes: 1536, modified_at: 0 },
  { path: "chart.png", bytes: 512, modified_at: 0 },
];

let sent: { command: string; args: Record<string, unknown> }[] = [];
let listed: api.Workspace[] = [];

const recording = (command: string, reply: (args: Record<string, unknown>) => unknown) =>
  answer(command, (args) => {
    sent.push({ command, args });
    return reply(args);
  });

const textOf = (path: unknown): api.WorkspaceText =>
  path === "chart.png"
    ? { path, bytes: 512, text: null, truncated: false }
    : { path: String(path), bytes: 1536, text: "Step one.", truncated: false };

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  sent = [];
  listed = [PROJECT, ATLAS];
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("playbooks", () => []);
  answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
  answer("workspaces", () => listed);
  recording("workspace_files", (args) => ({
    files: args["workspace"] === PROJECT.id ? FILES : [],
    folders: args["workspace"] === PROJECT.id ? ["drafts"] : [],
    truncated: false,
  }));
  recording("read_workspace_file", (args) => textOf(args["path"]));
  recording("save_workspace_file", (args) => ({ path: args["path"] }));
  recording("make_workspace_path", (args) => ({ path: args["path"] }));
  recording("move_workspace_path", (args) => ({ path: args["to"] }));
  recording("delete_workspace_file", () => null);
  recording("clear_workspace", () => null);
  recording("open_workspace_folder", () => null);
  recording("rename_workspace", () => null);
  recording("remove_workspace", (args) => {
    listed = listed.filter((kept) => kept.id !== args["workspace"]);
    return null;
  });
  recording("create_workspace", (args) => {
    const made = workspace({ id: 3, name: String(args["name"]) });
    listed = [...listed, made];
    return made;
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openApp = async () => {
  render(() => <App />);
  await settle();
};

const openFiles = async () => {
  await openApp();
  await press("Files");
};

const sentTo = (command: string) =>
  sent.filter((call) => call.command === command).map((call) => call.args);

const switcher = () => {
  const [opener] = groupOf("Workspace").getAllByRole("button");
  if (!opener) throw new Error("No workspace switcher");
  return opener;
};

const tree = () => within(screen.getByRole("tree", { name: "Files" }));

const rowsShown = () =>
  tree()
    .queryAllByRole("treeitem")
    .map((row) => row.textContent);

const choose = async (name: string) => {
  fireEvent.click(tree().getByRole("treeitem", { name }));
  await settle();
};

const dialog = () => within(screen.getByRole("dialog"));

const inDialog = async (button: string) => {
  fireEvent.click(dialog().getByRole("button", { name: button }));
  await settle();
};

const editorOf = (path: string) => {
  const shell = screen.getByLabelText(`Text of ${path}`).querySelector(".cm-editor");
  const view = shell instanceof HTMLElement ? EditorView.findFromDOM(shell) : null;
  if (!view) throw new Error(`No editor for ${path}`);
  return view;
};

describe("Files", () => {
  it("files_lists_folders_first_and_a_folder_opens_on_click", async () => {
    await openFiles();
    expect(title()).toBe("Files");
    expect(sentTo("workspace_files")).toEqual([{ workspace: 1 }]);
    expect(rowsShown()).toEqual(["drafts", "notes", "chart.png"]);
    await choose("notes");
    expect(rowsShown()).toEqual(["drafts", "notes", "plan.md", "chart.png"]);
    await choose("notes");
    expect(rowsShown()).toEqual(["drafts", "notes", "chart.png"]);
  });

  it("files_with_no_workspace_says_to_make_one", async () => {
    listed = [];
    await openFiles();
    expect(cardOf("No workspaces yet")).not.toBeNull();
    expect(sentTo("workspace_files")).toEqual([]);
    expect(screen.queryByRole("button", { name: "New File" })).toBeNull();
  });

  it("files_choosing_a_file_opens_its_text_in_the_editor", async () => {
    await openFiles();
    await choose("notes");
    await choose("plan.md");
    expect(sentTo("read_workspace_file")).toEqual([{ workspace: 1, path: "notes/plan.md" }]);
    expect(editorOf("notes/plan.md").state.doc.toString()).toBe("Step one.");
    expect(cardOf("notes/plan.md").queryByText("1.5 KB")).not.toBeNull();
  });

  it("files_a_file_that_isnt_text_says_it_cant_be_edited", async () => {
    await openFiles();
    await choose("chart.png");
    expect(cardOf("chart.png").queryByText(/isn't text/)).not.toBeNull();
    expect(screen.queryByLabelText("Text of chart.png")).toBeNull();
  });

  it("files_edit_marks_the_file_not_saved_and_save_sends_the_text", async () => {
    await openFiles();
    await choose("notes");
    await choose("plan.md");
    const view = editorOf("notes/plan.md");
    view.dispatch({ changes: { from: view.state.doc.length, insert: " Step two." } });
    await settle();
    expect(cardOf("notes/plan.md").queryByText("1.5 KB · Not saved")).not.toBeNull();
    await press("Save");
    expect(sentTo("save_workspace_file")).toEqual([
      { workspace: 1, path: "notes/plan.md", text: "Step one. Step two." },
    ]);
    expect(cardOf("notes/plan.md").queryByText("19 bytes")).not.toBeNull();
  });

  it("files_save_with_nothing_changed_is_off", async () => {
    await openFiles();
    await choose("notes");
    await choose("plan.md");
    const save = screen.getByRole("button", { name: "Save" });
    expect(save.hasAttribute("disabled")).toBe(true);
  });

  it("files_new_file_starts_in_the_chosen_folder_then_opens_it", async () => {
    await openFiles();
    await choose("notes");
    await press("New File");
    const name = dialog().getByLabelText<HTMLInputElement>("File name");
    expect(name.value).toBe("notes/");
    type("File name", "notes/todo.md");
    await inDialog("Make File");
    expect(sentTo("make_workspace_path")).toEqual([
      { workspace: 1, path: "notes/todo.md", folder: false },
    ]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sentTo("read_workspace_file")).toEqual([{ workspace: 1, path: "notes/todo.md" }]);
    expect(rowsShown()).toEqual(["drafts", "notes", "plan.md", "chart.png"]);
    expect(screen.queryByRole("heading", { name: "notes/todo.md" })).not.toBeNull();
  });

  it("files_new_folder_sends_a_folder", async () => {
    await openFiles();
    await press("New Folder");
    type("Folder name", "drafts/old");
    await inDialog("Make Folder");
    expect(sentTo("make_workspace_path")).toEqual([
      { workspace: 1, path: "drafts/old", folder: true },
    ]);
  });

  it("files_new_file_refused_shows_why_under_the_name", async () => {
    const why = "The path ../out.md leads outside the workspace folder. Pick a path inside it.";
    refusing("make_workspace_path", "/path", why);
    await openFiles();
    await press("New File");
    type("File name", "../out.md");
    await inDialog("Make File");
    expect(noteOf(dialog().getByLabelText("File name"))).toBe(why);
  });

  it("files_rename_moves_the_chosen_file", async () => {
    await openFiles();
    await choose("chart.png");
    await press("Rename");
    expect(dialog().getByLabelText<HTMLInputElement>("New name").value).toBe("chart.png");
    type("New name", "images/chart.png");
    await inDialog("Rename");
    expect(sentTo("move_workspace_path")).toEqual([
      { workspace: 1, path: "chart.png", to: "images/chart.png" },
    ]);
  });

  it("files_rename_of_the_open_file_opens_it_at_its_new_path", async () => {
    await openFiles();
    await choose("notes");
    await choose("plan.md");
    await press("Rename");
    type("New name", "notes/goals.md");
    await inDialog("Rename");
    expect(sentTo("read_workspace_file")).toEqual([
      { workspace: 1, path: "notes/plan.md" },
      { workspace: 1, path: "notes/goals.md" },
    ]);
  });

  it("files_rename_refused_shows_why_under_the_name", async () => {
    refusing("move_workspace_path", "/to", "Something is already at notes.");
    await openFiles();
    await choose("chart.png");
    await press("Rename");
    type("New name", "notes");
    await inDialog("Rename");
    expect(noteOf(dialog().getByLabelText("New name"))).toBe("Something is already at notes.");
  });

  it("files_delete_asks_first_then_deletes_the_chosen_file", async () => {
    await openFiles();
    await choose("chart.png");
    await press("Delete");
    expect(sentTo("delete_workspace_file")).toEqual([]);
    await press("Delete chart.png");
    expect(sentTo("delete_workspace_file")).toEqual([{ workspace: 1, path: "chart.png" }]);
    expect(sentTo("workspace_files")).toHaveLength(2);
  });

  it("files_clear_asks_first_then_clears_the_current_workspace", async () => {
    await openFiles();
    await press("Clear");
    expect(sentTo("clear_workspace")).toEqual([]);
    await press("Clear Workspace");
    expect(sentTo("clear_workspace")).toEqual([{ workspace: 1 }]);
  });

  it("files_switching_workspace_lists_that_ones_files", async () => {
    await openFiles();
    await choose("chart.png");
    fireEvent.click(switcher());
    await settle();
    fireEvent.click(groupOf("Workspace").getByRole("button", { name: "Atlas" }));
    await settle();
    expect(sentTo("workspace_files")).toEqual([{ workspace: 1 }, { workspace: 2 }]);
    expect(screen.queryByText("No files yet. Make one with New File.")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Rename" })).toBeNull();
  });
});

describe("Overview", () => {
  it("overview_shows_the_current_workspace_and_how_much_it_holds", async () => {
    await openApp();
    expect(title()).toBe("Overview");
    expect(cardOf("Project").queryByText("Quarterly report. 2 files · 2.0 KB.")).not.toBeNull();
  });

  it("overview_with_no_workspace_says_so", async () => {
    listed = [];
    await openApp();
    expect(cardOf("No workspaces yet")).not.toBeNull();
  });

  it("overview_open_folder_opens_the_current_workspace", async () => {
    await openApp();
    await press("Open Folder");
    expect(sentTo("open_workspace_folder")).toEqual([{ workspace: 1 }]);
  });

  it("overview_delete_asks_first_then_moves_to_the_next_workspace", async () => {
    await openApp();
    await press("Delete");
    expect(sentTo("remove_workspace")).toEqual([]);
    await press("Delete Workspace and Files");
    expect(sentTo("remove_workspace")).toEqual([{ workspace: 1 }]);
    expect(switcher().textContent).toBe("Atlas");
  });

  it("overview_rename_sends_the_new_name", async () => {
    await openApp();
    await press("Rename");
    type("Name", "Apollo");
    await press("Save");
    expect(sentTo("rename_workspace")).toEqual([{ workspace: 1, name: "Apollo" }]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("overview_rename_refused_shows_the_reason_under_the_name", async () => {
    refusing("rename_workspace", "/name", "Another workspace is named Atlas.");
    await openApp();
    await press("Rename");
    type("Name", "Atlas");
    await press("Save");
    expect(noteOf(screen.getByLabelText("Name"))).toBe("Another workspace is named Atlas.");
  });
});

describe("WorkspaceSwitcher", () => {
  it("switcher_shows_the_workspace_chosen_last_time", async () => {
    localStorage.setItem(CHOSEN_WORKSPACE, "2");
    await openApp();
    expect(switcher().textContent).toBe("Atlas");
  });

  it("switcher_lists_every_workspace_and_switching_keeps_the_choice", async () => {
    await openApp();
    fireEvent.click(switcher());
    await settle();
    expect(switcher().getAttribute("aria-expanded")).toBe("true");
    const atlas = groupOf("Workspace").getByRole("button", { name: "Atlas" });
    expect(atlas.getAttribute("aria-current")).toBeNull();
    fireEvent.click(atlas);
    await settle();
    expect(switcher().textContent).toBe("Atlas");
    expect(switcher().getAttribute("aria-expanded")).toBe("false");
    expect(localStorage.getItem(CHOSEN_WORKSPACE)).toBe("2");
  });

  it("switcher_delete_workspace_asks_first_then_moves_to_the_next_workspace", async () => {
    await openApp();
    fireEvent.click(switcher());
    await settle();
    await press("Delete Workspace");
    expect(dialog().getByText(/every file in it/)).toBeTruthy();
    expect(dialog().getByText(/finished runs/)).toBeTruthy();
    expect(sentTo("remove_workspace")).toEqual([]);
    await inDialog("Delete Workspace and Files");
    expect(sentTo("remove_workspace")).toEqual([{ workspace: 1 }]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(switcher().textContent).toBe("Atlas");
  });

  it("switcher_delete_workspace_cancel_keeps_it", async () => {
    await openApp();
    fireEvent.click(switcher());
    await settle();
    await press("Delete Workspace");
    await inDialog("Cancel");
    expect(sentTo("remove_workspace")).toEqual([]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("switcher_new_workspace_makes_it_and_switches_to_it", async () => {
    await openApp();
    fireEvent.click(switcher());
    await settle();
    await press("New Workspace");
    type("Name", "Apollo");
    type("Description (optional)", "Moon notes");
    await press("Create Workspace");
    expect(sentTo("create_workspace")).toEqual([{ name: "Apollo", description: "Moon notes" }]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(switcher().textContent).toBe("Apollo");
    expect(localStorage.getItem(CHOSEN_WORKSPACE)).toBe("3");
  });

  it("switcher_new_workspace_refused_shows_the_reason_under_the_name", async () => {
    refusing("create_workspace", "/name", "Give the workspace a name.");
    await openApp();
    fireEvent.click(switcher());
    await settle();
    await press("New Workspace");
    await press("Create Workspace");
    expect(noteOf(screen.getByLabelText("Name"))).toBe("Give the workspace a name.");
    expect(screen.getByRole("dialog")).not.toBeNull();
  });
});

describe("Chat without a workspace", () => {
  it("chat_with_no_workspace_asks_for_one_before_any_message", async () => {
    listed = [];
    await openApp();
    await press("Chat");
    expect(cardOf("No workspaces yet")).not.toBeNull();
    expect(screen.queryByLabelText("Message")).toBeNull();
  });

  it("app_new_workspace_from_the_make_a_workspace_page_opens_it", async () => {
    listed = [];
    await openApp();
    expect(screen.queryByRole("heading", { name: "Make a Workspace" })).not.toBeNull();
    await press("New Workspace");
    type("Name", "Apollo");
    await press("Create Workspace");
    expect(sentTo("create_workspace")).toEqual([{ name: "Apollo", description: "" }]);
    expect(screen.queryByRole("heading", { name: "Make a Workspace" })).toBeNull();
    expect(screen.getByRole("button", { name: "Chat" }).hasAttribute("disabled")).toBe(false);
    expect(switcher().textContent).toBe("Apollo");
  });
});
