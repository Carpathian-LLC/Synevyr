import { cleanup, fireEvent, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import { answer, callsTo, press, resetDaemon, settle, workspace } from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const SAVED: api.SavedChat = {
  id: "c1",
  title: "Plan the scan",
  model: "local/m",
  updated_at: 0,
  messages: [
    { role: "user", content: "Plan the scan for Acme" },
    { role: "assistant", content: "Start with the web servers." },
  ],
};

const summary = (saved: api.SavedChat): api.ChatSummary => ({
  id: saved.id,
  title: saved.title,
  model: saved.model,
  updated_at: saved.updated_at,
});

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("cancel", () => null);
  answer("playbooks", () => []);
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("workspaces", () => [workspace()]);
  answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openPastChats = async (saved: api.ChatSummary[]) => {
  answer("chats", () => saved);
  answer("chat", () => SAVED);
  render(() => <App />);
  await settle();
  await press("Chat");
  await press("Past Chats");
};

const conversation = () => within(screen.getByRole("log"));

describe("Chat history", () => {
  it("chat_history_with_none_saved_says_so", async () => {
    await openPastChats([]);
    expect(screen.queryByText(/No past chats yet/)).not.toBeNull();
  });

  it("chat_history_opening_a_chat_shows_its_messages", async () => {
    await openPastChats([summary(SAVED)]);
    fireEvent.click(screen.getByRole("button", { name: /Plan the scan/ }));
    await settle();
    expect(conversation().queryByText("Plan the scan for Acme")).not.toBeNull();
    expect(conversation().queryByText("Start with the web servers.")).not.toBeNull();
  });

  it("chat_history_sending_in_an_opened_chat_carries_on_the_same_conversation", async () => {
    const asked: Record<string, unknown>[] = [];
    answer("ask", (args) => {
      asked.push(args["question"] as Record<string, unknown>);
      return { provider: "local", model: "m", text: "Done.", no_tools: false };
    });
    await openPastChats([summary(SAVED)]);
    fireEvent.click(screen.getByRole("button", { name: /Plan the scan/ }));
    await settle();
    const box = screen.getByLabelText("Message");
    fireEvent.input(box, { target: { value: "Go on" } });
    fireEvent.keyDown(box, { key: "Enter" });
    await settle();
    expect(asked[0]?.["conversation"]).toBe("c1");
    expect((asked[0]?.["messages"] as api.ChatMessage[]).map((m) => m.content)).toEqual([
      "Plan the scan for Acme",
      "Start with the web servers.",
      "Go on",
    ]);
  });

  it("chat_history_delete_asks_first_then_deletes_and_lists_again", async () => {
    const deleted: unknown[] = [];
    answer("delete_chat", (args) => {
      deleted.push(args["id"]);
      return null;
    });
    await openPastChats([summary(SAVED)]);
    const listed = callsTo("chats");
    await press("Delete");
    expect(deleted).toEqual([]);
    await press("Delete Chat");
    expect(deleted).toEqual(["c1"]);
    expect(callsTo("chats")).toBe(listed + 1);
  });
});
