import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import { answer, callsTo, cardOf, press, resetDaemon, settle, title } from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const GENERAL: api.Workspace = {
  playbook: null,
  folder: "/home/workspaces/general",
  files: 2,
  bytes: 2048,
  more: false,
};

const WRITER: api.Workspace = {
  playbook: "Writer",
  folder: "/home/workspaces/writer",
  files: 0,
  bytes: 0,
  more: false,
};

const FILES: api.WorkspaceFile[] = [
  { path: "notes/plan.md", bytes: 1536, modified_at: 0 },
  { path: "chart.png", bytes: 512, modified_at: 0 },
];

let sent: { command: string; args: Record<string, unknown> }[] = [];

const recording = (command: string, reply: (args: Record<string, unknown>) => unknown) =>
  answer(command, (args) => {
    sent.push({ command, args });
    return reply(args);
  });

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  sent = [];
  answer("runs", () => []);
  answer("memories", () => []);
  answer("workspaces", () => [GENERAL, WRITER]);
  recording("workspace_files", (args) => ({
    files: args["playbook"] === null ? FILES : [],
    truncated: false,
  }));
  recording("read_workspace_file", (args) =>
    args["path"] === "chart.png"
      ? { path: "chart.png", bytes: 512, text: null, truncated: false }
      : { path: "notes/plan.md", bytes: 1536, text: "Step one.", truncated: false },
  );
  recording("delete_workspace_file", () => null);
  recording("clear_workspace", () => null);
  recording("open_workspace_folder", () => null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openWorkspaces = async () => {
  render(() => <App />);
  await settle();
  await press("Workspaces");
};

const sentTo = (command: string) =>
  sent.filter((call) => call.command === command).map((call) => call.args);

describe("Workspaces", () => {
  it("workspaces_lists_each_workspace_with_how_much_it_holds", async () => {
    await openWorkspaces();
    expect(title()).toBe("Workspaces");
    const list = cardOf("All Workspaces");
    expect(list.getByText("General")).not.toBeNull();
    expect(list.getByText("2 files · 2.0 KB")).not.toBeNull();
    expect(list.getByText("Writer")).not.toBeNull();
    expect(list.getByText("0 files · 0 bytes")).not.toBeNull();
  });

  it("workspaces_shows_the_general_workspaces_files_first", async () => {
    await openWorkspaces();
    const files = cardOf("General Files");
    expect(files.getByText("notes/plan.md")).not.toBeNull();
    expect(files.getByText("chart.png")).not.toBeNull();
    expect(sentTo("workspace_files")).toEqual([{ playbook: null }]);
  });

  it("workspaces_choosing_a_workspace_with_no_files_says_so", async () => {
    await openWorkspaces();
    fireEvent.click(screen.getByRole("button", { name: /^Writer/ }));
    await settle();
    expect(cardOf("No files yet")).not.toBeNull();
    expect(sentTo("workspace_files")).toEqual([{ playbook: null }, { playbook: "Writer" }]);
  });

  it("workspaces_choosing_a_file_shows_its_text", async () => {
    await openWorkspaces();
    fireEvent.click(screen.getByRole("button", { name: /^notes\/plan\.md/ }));
    await settle();
    expect(cardOf("notes/plan.md").getByText("Step one.")).not.toBeNull();
    expect(sentTo("read_workspace_file")).toEqual([{ playbook: null, path: "notes/plan.md" }]);
  });

  it("workspaces_a_file_that_isnt_text_says_to_open_the_folder", async () => {
    await openWorkspaces();
    fireEvent.click(screen.getByRole("button", { name: /^chart\.png/ }));
    await settle();
    const viewer = cardOf("chart.png");
    expect(viewer.getByText(/isn't text/)).not.toBeNull();
  });

  it("workspaces_delete_removes_the_file_from_its_workspace", async () => {
    await openWorkspaces();
    fireEvent.click(screen.getByRole("button", { name: "Delete chart.png" }));
    await settle();
    expect(sentTo("delete_workspace_file")).toEqual([{ playbook: null, path: "chart.png" }]);
    expect(callsTo("workspace_files")).toBe(2);
  });

  it("workspaces_clear_asks_first_then_clears_the_chosen_workspace", async () => {
    await openWorkspaces();
    await press("Clear");
    expect(sentTo("clear_workspace")).toEqual([]);
    await press("Clear Workspace");
    expect(sentTo("clear_workspace")).toEqual([{ playbook: null }]);
  });

  it("workspaces_open_folder_opens_the_chosen_workspace", async () => {
    await openWorkspaces();
    fireEvent.click(screen.getByRole("button", { name: /^Writer/ }));
    await settle();
    await press("Open Folder");
    expect(sentTo("open_workspace_folder")).toEqual([{ playbook: "Writer" }]);
  });
});
