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

describe("CallCard standing approval", () => {
  const LET_IT_RUN = "Approve and Let It Run";

  it("call_card_g2_call_waiting_in_a_run_says_what_approve_and_let_it_run_does", () => {
    render(() => <CallCard call={toolCall({})} run={7} />);
    expect(screen.queryByRole("button", { name: LET_IT_RUN })).not.toBeNull();
    expect(screen.queryByText(/lets this run make up to 16 more calls of the tool/)).not.toBeNull();
  });

  it("call_card_approve_and_let_it_run_approves_the_run_standing_then_reloads", async () => {
    const sent: unknown[] = [];
    answer("approve_run", (args) => {
      sent.push(args);
      return null;
    });
    const decided = vi.fn();
    render(() => <CallCard call={toolCall({})} run={7} onDecided={decided} />);
    fireEvent.click(screen.getByRole("button", { name: LET_IT_RUN }));
    await settle();
    expect(sent).toEqual([{ run: 7, approve: true, standing: true }]);
    expect(decided).toHaveBeenCalledOnce();
  });

  it("call_card_approve_and_let_it_run_refused_shows_the_daemons_reason", async () => {
    answer("approve_run", () => {
      throw { code: -32602, message: "G3 asks every time.", field: "/standing" };
    });
    render(() => <CallCard call={toolCall({})} run={7} />);
    fireEvent.click(screen.getByRole("button", { name: LET_IT_RUN }));
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't approve web.fetch. G3 asks every time.",
    );
  });

  it("call_card_g3_call_waiting_in_a_run_offers_only_approve_and_decline", () => {
    render(() => <CallCard call={toolCall({ grade: "G3" })} run={7} />);
    expect(screen.queryByRole("button", { name: LET_IT_RUN })).toBeNull();
  });

  it("call_card_g2_call_waiting_in_a_chat_says_what_approve_and_let_it_run_does", () => {
    render(() => <CallCard call={toolCall({})} />);
    expect(screen.queryByRole("button", { name: LET_IT_RUN })).not.toBeNull();
    expect(
      screen.queryByText(/lets this chat make up to 16 more calls of the tool/),
    ).not.toBeNull();
  });

  it("call_card_approve_and_let_it_run_in_a_chat_decides_the_call_standing", async () => {
    const sent: unknown[] = [];
    answer("decide_call", (args) => {
      sent.push(args);
      return toolCall({ status: "running" });
    });
    const decided = vi.fn();
    render(() => <CallCard call={toolCall({})} onDecided={decided} />);
    fireEvent.click(screen.getByRole("button", { name: LET_IT_RUN }));
    await settle();
    expect(sent).toEqual([{ call: "c-1-0-0", approve: true, standing: true }]);
    expect(decided).toHaveBeenCalledOnce();
  });

  it("call_card_g3_call_waiting_in_a_chat_offers_only_approve_and_decline", () => {
    render(() => <CallCard call={toolCall({ grade: "G3" })} />);
    expect(screen.queryByRole("button", { name: LET_IT_RUN })).toBeNull();
  });

  it("call_card_call_run_on_a_standing_approval_says_so", () => {
    const grant = { kind: "standing" as const, call: "c-1-0-0" };
    render(() => <CallCard call={toolCall({ id: "c-1-0-1", status: "done", grant })} />);
    expect(screen.queryByText("Ran without asking, on your standing approval.")).not.toBeNull();
  });

  it("call_card_call_run_at_auto_says_it_ran_without_asking_auto", () => {
    const grant = { kind: "auto" as const };
    render(() => <CallCard call={toolCall({ status: "done", grant })} />);
    expect(screen.queryByText("Ran without asking (Auto).")).not.toBeNull();
  });

  it("call_card_call_a_playbook_pre_authorized_names_the_playbook_marked", () => {
    const grant = { kind: "playbook" as const, playbook: "Wri\u{202E}ter" };
    render(() => <CallCard call={toolCall({ status: "done", grant })} />);
    const line = screen.getByText(/^Ran without asking, pre-authorized by the/);
    expect(markedIn(line)).toEqual({
      shown: "Ran without asking, pre-authorized by the WriU+202Eter playbook.",
      marks: ["U+202E"],
    });
  });
});
