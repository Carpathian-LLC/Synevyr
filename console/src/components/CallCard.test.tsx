import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { answer, markedIn, resetDaemon, settle, toolCall } from "../test-support";
import { CallCard } from "./CallCard";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const DISGUISED = "files.\u{202E}etirw";

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("CallCard", () => {
  it("call_card_tool_name_with_a_hidden_character_names_the_card_with_it_spelled_out", () => {
    render(() => <CallCard call={toolCall({ tool: DISGUISED })} />);
    expect(screen.queryByRole("group", { name: "files.U+202Eetirw" })).not.toBeNull();
  });

  it("call_card_tool_name_with_a_hidden_character_shows_it_marked", () => {
    render(() => <CallCard call={toolCall({ tool: DISGUISED })} />);
    expect(markedIn(document.body).marks).toEqual(["U+202E"]);
  });

  it("call_card_failed_call_names_the_tool_with_its_hidden_character_marked", () => {
    const failed = toolCall({ tool: DISGUISED, status: "failed", result: "Denied." });
    render(() => <CallCard call={failed} />);
    expect(markedIn(screen.getByRole("alert")).marks).toEqual(["U+202E"]);
  });

  it("call_card_decision_failing_names_the_tool_with_its_hidden_character_marked", async () => {
    answer("decide_call", () => {
      throw { code: 0, message: "The run moved on." };
    });
    render(() => <CallCard call={toolCall({ tool: DISGUISED })} />);
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await settle();
    expect(markedIn(screen.getByRole("alert")).marks).toEqual(["U+202E"]);
  });
});
