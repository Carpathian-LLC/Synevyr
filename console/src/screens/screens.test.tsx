import { cleanup, fireEvent, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import { Nav, type Route } from "../nav";
import {
  ADDRESS,
  answer,
  callsTo,
  cardElement,
  cardOf,
  fullRun,
  groupOf,
  makerLink,
  markedIn,
  noteOf,
  playbook,
  press,
  pressFocused,
  refusing,
  resetDaemon,
  save,
  sectionsShown,
  settingsDaemon,
  settle,
  sidebarFooter,
  specsSent,
  step,
  title,
  toolCall,
  type,
  waitingRun,
} from "../test-support";
import { Agents } from "./Agents";
import { Approvals } from "./Approvals";
import { Connections } from "./Connections";
import { Home } from "./Home";
import { Integrations } from "./Integrations";
import { Memories } from "./Memories";
import { Playbooks } from "./Playbooks";
import { Providers } from "./Providers";
import { RunView } from "./RunView";
import { Runs } from "./Runs";
import { Settings } from "./Settings";
import { Skills } from "./Skills";
import { WorkflowEditor } from "./WorkflowEditor";
import { Workflows } from "./Workflows";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const never = () => new Promise<never>(() => undefined);

const callCard = (tool = "web.fetch") => within(screen.getByRole("group", { name: tool }));

const waitingOnACall = () =>
  fullRun({
    status: "waiting",
    steps: [step({ status: "waiting", output: "", calls: [toolCall({})] })],
  });

const APPROVAL_PROMPT = /check this before the run goes on/;

function decisions() {
  const sent: unknown[] = [];
  answer("decide_call", (args) => {
    sent.push(args);
    return toolCall({ status: "running" });
  });
  return sent;
}

const LET_IT_RUN = "Approve and Let It Run";

function standingApprovals() {
  const sent: unknown[] = [];
  answer("approve_run", (args) => {
    sent.push(args);
    return fullRun({});
  });
  return sent;
}

const someWithoutTools = () =>
  answer("models", () => ({
    models: [
      { id: "m", provider: "local", no_tools: false },
      { id: "tiny", provider: "local", no_tools: true },
    ],
    unreachable: [],
  }));

const optionsOf = (picker: HTMLSelectElement) =>
  Array.from(picker.options, (option) => option.textContent);

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("cancel", () => null);
  answer("playbooks", () => []);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function appDaemon() {
  answer("runs", () => [fullRun({})]);
  answer("workflows", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
}

describe("App", () => {
  it("app_live_refresh_keeps_the_sidebar_buttons", async () => {
    appDaemon();
    render(() => <App />);
    await settle();
    const home = screen.getByRole("button", { name: "Home" });
    await vi.advanceTimersByTimeAsync(2000);
    expect(home.isConnected).toBe(true);
  });

  it("app_sidebar_footer_links_only_carpathian_ai", async () => {
    appDaemon();
    render(() => <App />);
    await settle();
    expect(sidebarFooter().closest("a")).toBeNull();
    const links = within(sidebarFooter()).getAllByRole("link");
    expect(links.map((link) => link.textContent)).toEqual(["Carpathian AI"]);
  });

  it("app_sidebar_footer_links_to_the_synevyr_page", async () => {
    appDaemon();
    render(() => <App />);
    await settle();
    expect(makerLink().getAttribute("href")).toBe("https://carpathian.ai/synevyr");
  });

  it("app_sidebar_footer_click_opens_the_page_through_the_app_not_the_window", async () => {
    appDaemon();
    answer("open_synevyr_page", () => null);
    render(() => <App />);
    await settle();
    expect(fireEvent.click(makerLink())).toBe(false);
    await settle();
    expect(callsTo("open_synevyr_page")).toBe(1);
  });
});

describe("Sidebar", () => {
  const approvals = () => screen.getByRole("button", { name: /^Approvals/ });

  const showApp = async (runs: () => api.RunSummary[]) => {
    appDaemon();
    answer("runs", runs);
    render(() => <App />);
    await settle();
  };

  it("sidebar_run_waiting_for_approval_shows_its_count_on_approvals", async () => {
    await showApp(() => [waitingRun(), fullRun({ id: 8 })]);
    expect(within(approvals()).queryByText("1")).not.toBeNull();
  });

  it("sidebar_run_reaching_an_approval_shows_the_count_at_the_next_refresh", async () => {
    let waiting = false;
    await showApp(() => [waiting ? waitingRun() : fullRun({})]);
    waiting = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(within(approvals()).queryByText("1")).not.toBeNull();
  });

  it("sidebar_run_reaching_an_approval_keeps_keyboard_focus_on_the_sidebar", async () => {
    let waiting = false;
    await showApp(() => [waiting ? waitingRun() : fullRun({})]);
    const runs = screen.getByRole("button", { name: "Runs" });
    runs.focus();
    waiting = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(document.activeElement).toBe(runs);
  });

  it("sidebar_refresh_failing_keeps_the_last_approvals_count", async () => {
    let up = true;
    await showApp(() => {
      if (up) return [waitingRun()];
      throw { code: 0, message: "Synevyr is not running." };
    });
    up = false;
    await vi.advanceTimersByTimeAsync(2000);
    expect(within(approvals()).queryByText("1")).not.toBeNull();
  });

  it("sidebar_approvals_count_is_read_out_as_waiting", async () => {
    await showApp(() => [waitingRun()]);
    expect(screen.queryByRole("button", { name: "Approvals, 1 waiting" })).not.toBeNull();
  });

  it("sidebar_approvals_open_still_shows_its_count", async () => {
    answer("run", () => waitingRun());
    await showApp(() => [waitingRun()]);
    fireEvent.click(approvals());
    await settle();
    expect(within(approvals()).queryByText("1")).not.toBeNull();
  });

  it("sidebar_approvals_count_follows_a_decision_at_once_and_keeps_its_number_until_then", async () => {
    let answered: () => void = () => undefined;
    const later = new Promise<void>((resolve) => {
      answered = resolve;
    });
    let decided = false;
    answer("run", () => waitingRun());
    answer("approve_run", () => {
      decided = true;
      return null;
    });
    await showApp(() => [waitingRun()]);
    answer("runs", () => (decided ? later.then(() => []) : [waitingRun()]));
    fireEvent.click(approvals());
    await settle();
    await press("Approve");
    expect(within(approvals()).queryByText("1")).not.toBeNull();
    answered();
    await settle();
    expect(approvals().textContent).toBe("Approvals");
  });

  it("sidebar_approvals_count_follows_stopping_a_run_from_its_page_at_once", async () => {
    let stopped = false;
    const shown = () => (stopped ? fullRun({ status: "cancelled", finished_at: 1 }) : waitingRun());
    answer("run", shown);
    answer("watch_run", shown);
    answer("cancel_run", () => {
      stopped = true;
      return shown();
    });
    await showApp(() => [shown()]);
    fireEvent.click(approvals());
    await settle();
    await press("Open Run");
    await press("Stop Run");
    expect(approvals().textContent).toBe("Approvals");
  });

  it("sidebar_nothing_waiting_shows_no_count_on_approvals", async () => {
    await showApp(() => [fullRun({ status: "succeeded", finished_at: 1 })]);
    expect(approvals().textContent).toBe("Approvals");
  });

  it("sidebar_lists_chat_right_after_home", async () => {
    await showApp(() => []);
    const sections = within(screen.getByRole("navigation", { name: "Sections" }));
    const labels = sections.getAllByRole("button").map((button) => button.textContent);
    expect(labels.slice(0, 3)).toEqual(["Home", "Chat", "Approvals"]);
  });

  it("sidebar_groups_show_only_built_screens", async () => {
    await showApp(() => []);
    const sections = within(screen.getByRole("navigation", { name: "Sections" }));
    const groups = ["Work", "Platform", "Library"].map((label) => {
      const group = sections.getByText(label).parentElement;
      if (!group) throw new Error(`No ${label} group`);
      const buttons = within(group).getAllByRole("button");
      return buttons.map((button) => button.textContent);
    });
    expect(groups).toEqual([
      ["Home", "Chat", "Approvals", "Workflows", "Runs"],
      ["Agents", "Connections", "Integrations", "Settings"],
      ["Playbooks", "Toolkit", "Skills", "Memories"],
    ]);
  });

  it("sidebar_run_waiting_on_a_tool_call_counts_on_approvals", async () => {
    await showApp(() => [waitingOnACall(), { ...waitingRun(), id: 8 }]);
    expect(screen.queryByRole("button", { name: "Approvals, 2 waiting" })).not.toBeNull();
  });
});

describe("Chat", () => {
  const oneModel = () =>
    answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
  const twoModels = () =>
    answer("models", () => ({
      models: [
        { id: "m", provider: "local" },
        { id: "big", provider: "cloud" },
      ],
      unreachable: [],
    }));

  const openChat = async () => {
    appDaemon();
    render(() => <App />);
    await settle();
    await press("Chat");
  };

  const send = async (text: string) => {
    const box = screen.getByLabelText("Message");
    fireEvent.input(box, { target: { value: text } });
    fireEvent.keyDown(box, { key: "Enter" });
    await settle();
  };

  const conversation = () => within(screen.getByRole("log"));
  const modelChoice = () => screen.getByLabelText<HTMLSelectElement>("Model").value;

  function replying() {
    const reply: {
      write: (piece: string) => void;
      call: (call: api.ToolCall) => void;
      finish: (answer: api.Answer) => void;
      fail: (failure: api.Failure) => void;
    } = {
      write: () => undefined,
      call: () => undefined,
      finish: () => undefined,
      fail: () => undefined,
    };
    answer("ask", (args) => {
      const channel = args["onDelta"] as { onmessage: (piece: string) => void };
      const calls = args["onCall"] as { onmessage: (call: api.ToolCall) => void };
      reply.write = (piece) => channel.onmessage(piece);
      reply.call = (call) => calls.onmessage(call);
      return new Promise((resolve, reject) => {
        reply.finish = resolve;
        reply.fail = reject;
      });
    });
    return reply;
  }

  const stopping = (reply: ReturnType<typeof replying>) =>
    answer("cancel", () => {
      reply.fail({ code: 1002, message: "Cancelled." });
      return null;
    });

  const askingFirst = async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("What's in the Q4 report?");
    reply.call(toolCall({}));
    return reply;
  };

  it("chat_call_waiting_shows_the_tool_and_its_whole_address", async () => {
    await askingFirst();
    expect(callCard().queryByText(ADDRESS)).not.toBeNull();
    expect(callCard().queryByText("Needs you")).not.toBeNull();
  });

  it.each([
    ["Approve", true],
    ["Decline", false],
  ])("chat_pressing_%s_on_a_waiting_call_sends_the_decision", async (button, approve) => {
    const sent = decisions();
    await askingFirst();
    fireEvent.click(callCard().getByRole("button", { name: button }));
    await settle();
    expect(sent).toEqual([{ call: "c-1-0-0", approve }]);
  });

  it("chat_deciding_a_call_moves_focus_to_the_next_waiting_calls_same_button", async () => {
    decisions();
    const reply = await askingFirst();
    reply.call(toolCall({ id: "c-1-0-1", tool: "time.now", arguments: {} }));
    await pressFocused(callCard().getByRole("button", { name: "Approve" }));
    expect(callCard().queryByRole("button", { name: "Approve" })).toBeNull();
    expect(document.activeElement).toBe(
      callCard("time.now").getByRole("button", { name: "Approve" }),
    );
  });

  it("chat_deciding_the_last_waiting_call_moves_focus_to_the_page_heading", async () => {
    decisions();
    await askingFirst();
    await pressFocused(callCard().getByRole("button", { name: "Approve" }));
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Chat" }));
  });

  it("chat_call_that_finished_before_its_decision_returned_stays_done", async () => {
    const reply = await askingFirst();
    answer("decide_call", () => {
      reply.call(toolCall({ status: "done", result: "Q4 revenue rose." }));
      return toolCall({ status: "running" });
    });
    await pressFocused(callCard().getByRole("button", { name: "Approve" }));
    expect(callCard().queryByText("Done")).not.toBeNull();
  });

  it("chat_call_change_updates_its_card_in_place", async () => {
    const reply = await askingFirst();
    reply.call(toolCall({ status: "done", result: "Q4 revenue rose." }));
    expect(screen.getAllByRole("group", { name: "web.fetch" })).toHaveLength(1);
    expect(callCard().queryByText("Done")).not.toBeNull();
    expect(callCard().queryByRole("button", { name: "Approve" })).toBeNull();
  });

  it("chat_failed_call_says_what_could_not_be_done", async () => {
    const reply = await askingFirst();
    reply.call(toolCall({ status: "failed", result: "The site answered 404." }));
    expect(callCard().getByRole("alert").textContent).toBe(
      "Couldn't run web.fetch. The site answered 404.",
    );
  });

  it("chat_stop_while_a_call_waits_marks_the_call_stopped", async () => {
    const reply = await askingFirst();
    stopping(reply);
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await settle();
    expect(callCard().queryByText("Stopped")).not.toBeNull();
    expect(callCard().queryByRole("button", { name: "Approve" })).toBeNull();
  });

  it("chat_leaving_while_a_call_waits_shows_it_stopped_on_return", async () => {
    const reply = await askingFirst();
    stopping(reply);
    await press("Home");
    await press("Chat");
    expect(callCard().queryByText("Stopped")).not.toBeNull();
  });

  const HELLO: api.Answer = { provider: "local", model: "m", text: "Hello", no_tools: false };

  it("chat_call_settled_after_the_answer_shows_how_it_ended_not_stopped", async () => {
    const reply = await askingFirst();
    reply.call(toolCall({ status: "running" }));
    reply.finish(HELLO);
    await settle();
    expect(callCard().queryByText("Stopped")).toBeNull();
    reply.call(toolCall({ status: "done", result: "Q4 revenue rose." }));
    expect(callCard().queryByText("Done")).not.toBeNull();
  });

  it("chat_call_change_arriving_after_stop_keeps_the_call_stopped", async () => {
    const reply = await askingFirst();
    stopping(reply);
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await settle();
    reply.call(toolCall({ status: "running" }));
    expect(callCard().queryByText("Stopped")).not.toBeNull();
  });

  it("chat_stop_keeps_a_call_that_finished_as_it_ended", async () => {
    const reply = await askingFirst();
    reply.call(toolCall({ status: "done", result: "Q4 revenue rose." }));
    reply.call(toolCall({ id: "c-1-0-1", tool: "time.now", arguments: {} }));
    stopping(reply);
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await settle();
    expect(callCard().queryByText("Done")).not.toBeNull();
    expect(callCard("time.now").queryByText("Stopped")).not.toBeNull();
  });

  it("chat_call_from_before_new_chat_stays_out_of_the_new_chat", async () => {
    const reply = await askingFirst();
    const late = reply.call;
    reply.finish(HELLO);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "New Chat" }));
    await send("Again");
    late(toolCall({ status: "done", result: "Q4 revenue rose." }));
    expect(screen.queryByRole("group", { name: "web.fetch" })).toBeNull();
  });

  it("chat_answer_from_a_model_without_tools_is_marked", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.finish({ provider: "local", model: "m", text: "Hello", no_tools: true });
    await settle();
    expect(conversation().queryByText("No tools")).not.toBeNull();
  });

  it("chat_picker_marks_a_model_without_tools", async () => {
    someWithoutTools();
    await openChat();
    const picker = screen.getByLabelText<HTMLSelectElement>("Model");
    expect(optionsOf(picker)).toEqual(["local/m", "local/tiny · No tools"]);
    expect(screen.queryByText("No tools")).toBeNull();
    fireEvent.change(picker, { target: { value: "local/tiny" } });
    expect(screen.queryByText("No tools")).not.toBeNull();
  });

  const failing = () =>
    answer("ask", () => {
      throw { code: 0, message: "The provider did not answer." };
    });

  it("chat_sending_a_message_streams_the_reply_into_the_conversation", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.write("Hello ");
    reply.write("there");
    expect(conversation().queryByText("Hello there")).not.toBeNull();
  });

  it("chat_finished_reply_names_the_provider_and_model_that_answered", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.finish({ provider: "local", model: "m-7b", text: "Hello", no_tools: false });
    await settle();
    expect(conversation().queryByText("local/m-7b")).not.toBeNull();
  });

  it("chat_piece_arriving_after_the_reply_finished_is_left_out", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.write("Hello");
    reply.finish({ provider: "local", model: "m", text: "Hello", no_tools: false });
    await settle();
    reply.write(" again");
    expect(conversation().queryByText("Hello")).not.toBeNull();
  });

  it("chat_piece_from_before_new_chat_stays_out_of_the_new_chat", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    const late = reply.write;
    reply.finish({ provider: "local", model: "m", text: "Hello", no_tools: false });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "New Chat" }));
    await send("Again");
    late("Stale");
    expect(conversation().queryByText("Stale")).toBeNull();
  });

  it("chat_enter_while_a_reply_streams_sends_nothing", async () => {
    oneModel();
    replying();
    await openChat();
    await send("Hi");
    await send("Again");
    expect(callsTo("ask")).toBe(1);
  });

  it("chat_shift_and_enter_adds_a_line_without_sending", async () => {
    oneModel();
    replying();
    await openChat();
    const box = screen.getByLabelText("Message");
    fireEvent.input(box, { target: { value: "Hi" } });
    const lineAdded = fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
    await settle();
    expect([lineAdded, callsTo("ask")]).toEqual([true, 0]);
  });

  it("chat_message_box_is_described_by_how_enter_works", async () => {
    oneModel();
    await openChat();
    expect(noteOf(screen.getByLabelText("Message"))).toBe(
      "Enter sends. Shift and Enter adds a new line.",
    );
  });

  it("chat_only_provider_unreachable_does_not_say_no_models_connected", async () => {
    answer("models", () => ({
      models: [],
      unreachable: [{ provider: "cloud", reason: "Timed out." }],
    }));
    await openChat();
    expect(screen.queryByText("No models connected yet")).toBeNull();
  });

  it("chat_provider_unreachable_beside_listed_models_says_so", async () => {
    answer("models", () => ({
      models: [{ id: "m", provider: "local" }],
      unreachable: [{ provider: "cloud", reason: "Timed out." }],
    }));
    await openChat();
    expect(screen.queryByText("cloud could not be reached. Timed out.")).not.toBeNull();
  });

  it("chat_sends_the_whole_conversation_to_the_chosen_model", async () => {
    twoModels();
    const sent: unknown[] = [];
    answer("ask", (args) => {
      sent.push(args["question"]);
      return { provider: "cloud", model: "big", text: "Hello", no_tools: false };
    });
    await openChat();
    fireEvent.change(screen.getByLabelText("Model"), { target: { value: "cloud/big" } });
    await send("Hi");
    await send("Again");
    expect(sent[1]).toEqual({
      model: "cloud/big",
      messages: [
        { role: "user", content: "Hi" },
        { role: "assistant", content: "Hello" },
        { role: "user", content: "Again" },
      ],
    });
  });

  it("chat_answer_echo_goes_back_unchanged_on_its_message_in_the_next_turn", async () => {
    oneModel();
    const sent: unknown[] = [];
    answer("ask", (args) => {
      sent.push(args["question"]);
      return { provider: "local", model: "m", text: "Hello", no_tools: false, echo: "opaque" };
    });
    await openChat();
    await send("Hi");
    await send("Again");
    expect(sent[1]).toEqual({
      model: "local/m",
      messages: [
        { role: "user", content: "Hi" },
        { role: "assistant", content: "Hello", echo: "opaque" },
        { role: "user", content: "Again" },
      ],
    });
  });

  it("chat_stop_cancels_the_reply", async () => {
    oneModel();
    replying();
    await openChat();
    await send("Hi");
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await settle();
    expect(callsTo("cancel")).toBe(1);
  });

  it("chat_sending_with_the_button_hands_focus_to_stop", async () => {
    oneModel();
    replying();
    await openChat();
    fireEvent.input(screen.getByLabelText("Message"), { target: { value: "Hi" } });
    await pressFocused(screen.getByRole("button", { name: "Send" }));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Stop" }));
  });

  it("chat_stopping_with_the_button_hands_focus_back_to_send", async () => {
    oneModel();
    stopping(replying());
    await openChat();
    await send("Hi");
    await pressFocused(screen.getByRole("button", { name: "Stop" }));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Send" }));
  });

  it("chat_message_box_names_no_model", async () => {
    oneModel();
    await openChat();
    expect(screen.getByLabelText("Message").getAttribute("placeholder") ?? "").toBe("");
  });

  const working = () => conversation().queryByRole("status", { name: "Working" });

  it("chat_model_with_nothing_written_yet_shows_it_is_working", async () => {
    oneModel();
    replying();
    await openChat();
    await send("Hi");
    expect(working()).not.toBeNull();
  });

  it("chat_model_working_sign_gives_way_to_the_first_words", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.write("Once upon");
    await settle();
    expect(working()).toBeNull();
    expect(conversation().queryByText("Once upon")).not.toBeNull();
  });

  it("chat_call_waiting_for_you_shows_no_working_sign", async () => {
    await askingFirst();
    await settle();
    expect(working()).toBeNull();
  });

  it("chat_second_click_of_a_double_click_on_send_does_not_stop_the_reply", async () => {
    oneModel();
    replying();
    await openChat();
    fireEvent.input(screen.getByLabelText("Message"), { target: { value: "Hi" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }), { detail: 1 });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }), { detail: 2 });
    await settle();
    expect(callsTo("cancel")).toBe(0);
  });

  it("chat_stopped_reply_keeps_what_the_model_wrote", async () => {
    oneModel();
    const reply = replying();
    answer("cancel", () => {
      reply.fail({ code: 1002, message: "Cancelled." });
      return null;
    });
    await openChat();
    await send("Hi");
    reply.write("Once upon");
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await settle();
    expect(conversation().queryByText("Once upon")).not.toBeNull();
  });

  it("chat_leaving_mid_reply_cancels_it", async () => {
    oneModel();
    replying();
    await openChat();
    await send("Hi");
    await press("Home");
    expect(callsTo("cancel")).toBe(1);
  });

  it("chat_reply_fails_says_so_in_the_conversation", async () => {
    oneModel();
    failing();
    await openChat();
    await send("Hi");
    expect(conversation().getByRole("alert").textContent).toContain("The provider did not answer.");
  });

  it("chat_reply_fails_keeps_what_was_typed", async () => {
    oneModel();
    failing();
    await openChat();
    await send("Hi");
    expect(screen.getByLabelText<HTMLTextAreaElement>("Message").value).toBe("Hi");
  });

  it("chat_reply_marks_each_hidden_character_in_place_and_keeps_its_line_breaks", async () => {
    oneModel();
    const text = "Paid in full.\u{202E}\nFile it.\u{E0041}";
    answer("ask", () => ({ provider: "local", model: "m", text }));
    await openChat();
    await send("Hi");
    expect(markedIn(document.querySelector(".message-model .message-text"))).toEqual({
      shown: "Paid in full.U+202E\nFile it.U+E0041",
      marks: ["U+202E", "U+E0041"],
    });
  });

  it("chat_reply_with_windows_line_endings_shows_one_line_break_each_and_no_mark", async () => {
    oneModel();
    const text = "Paid in full.\r\nFile it.\r\nSend it.";
    answer("ask", () => ({ provider: "local", model: "m", text }));
    await openChat();
    await send("Hi");
    expect(markedIn(document.querySelector(".message-model .message-text"))).toEqual({
      shown: "Paid in full.\nFile it.\nSend it.",
      marks: [],
    });
  });

  it("chat_reply_streaming_a_windows_line_ending_in_two_pieces_never_shows_a_mark", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.write("Paid in full.\r");
    const between = markedIn(document.querySelector(".message-model .message-text")).marks;
    reply.write("\nFile it.");
    expect(between).toEqual([]);
  });

  it("chat_reply_with_only_a_held_back_carriage_return_so_far_shows_no_empty_reply", async () => {
    oneModel();
    const reply = replying();
    await openChat();
    await send("Hi");
    reply.write("\r");
    expect(document.querySelector(".message-model .message-text")).toBeNull();
  });

  it("chat_own_message_shows_as_typed_with_no_mark", async () => {
    oneModel();
    replying();
    await openChat();
    await send("Pay \u{202E}me");
    expect(markedIn(document.querySelector(".message-you .message-text"))).toEqual({
      shown: "Pay \u{202E}me",
      marks: [],
    });
  });

  it("chat_new_chat_clears_the_conversation", async () => {
    oneModel();
    answer("ask", () => ({ provider: "local", model: "m", text: "Hello" }));
    await openChat();
    await send("Hi");
    fireEvent.click(screen.getByRole("button", { name: "New Chat" }));
    expect(conversation().queryByText("Hello")).toBeNull();
  });

  it("chat_coming_back_keeps_the_conversation", async () => {
    oneModel();
    answer("ask", () => ({ provider: "local", model: "m", text: "Hello" }));
    await openChat();
    await send("Hi");
    await press("Home");
    await press("Chat");
    expect(conversation().queryByText("Hello")).not.toBeNull();
  });

  it("chat_coming_back_keeps_the_chosen_model", async () => {
    twoModels();
    await openChat();
    fireEvent.change(screen.getByLabelText("Model"), { target: { value: "cloud/big" } });
    await press("Home");
    await press("Chat");
    expect(modelChoice()).toBe("cloud/big");
  });

  it("chat_no_models_connected_links_to_connections", async () => {
    answer("models", () => ({ models: [], unreachable: [] }));
    answer("catalog", () => []);
    await openChat();
    expect(screen.queryByText("No models connected yet")).not.toBeNull();
    await press("Open Connections");
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Connections");
  });

  it("chat_opened_from_a_model_in_connections_chooses_that_model", async () => {
    twoModels();
    answer("catalog", () => []);
    appDaemon();
    render(() => <App />);
    await settle();
    await press("Connections");
    fireEvent.click(screen.getByRole("tab", { name: "Models" }));
    await settle();
    await press("Chat with cloud/big");
    expect(modelChoice()).toBe("cloud/big");
  });

  const playbookChoice = () => screen.getByLabelText<HTMLSelectElement>("Playbook");
  const analystAndWriter = () =>
    answer("playbooks", () => [
      playbook({
        name: "Analyst",
        description: "Works through numbers step by step.",
        tools: ["math.calculate"],
        model: "cloud/big",
      }),
      playbook({}),
    ]);
  const NEEDS_TOOLS = "Analyst needs tools, and local/m can't call them. Pick another model.";
  const askRefusedAt = (field: string, message: string) =>
    answer("ask", () => {
      throw { code: 1403, message, field };
    });

  it("chat_playbook_picker_offers_no_playbook_then_each_playbook", async () => {
    oneModel();
    analystAndWriter();
    await openChat();
    expect(optionsOf(playbookChoice())).toEqual(["No playbook", "Analyst", "Writer"]);
  });

  it("chat_chosen_playbook_is_described_under_the_picker", async () => {
    oneModel();
    analystAndWriter();
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Writer" } });
    expect(noteOf(playbookChoice())).toBe("Turns notes into clear drafts.");
  });

  it("chat_sends_the_chosen_playbook_with_the_conversation", async () => {
    oneModel();
    analystAndWriter();
    const sent: unknown[] = [];
    answer("ask", (args) => {
      sent.push(args["question"]);
      return { provider: "local", model: "m", text: "Hello", no_tools: false };
    });
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Writer" } });
    await send("Hi");
    expect(sent).toEqual([
      { model: "local/m", playbook: "Writer", messages: [{ role: "user", content: "Hi" }] },
    ]);
  });

  it("chat_choosing_a_playbook_with_a_model_chooses_that_model", async () => {
    twoModels();
    analystAndWriter();
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Analyst" } });
    expect(modelChoice()).toBe("cloud/big");
  });

  it("chat_model_refused_for_the_playbook_marks_the_model_with_the_reason", async () => {
    oneModel();
    analystAndWriter();
    askRefusedAt("/model", NEEDS_TOOLS);
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Analyst" } });
    await send("Hi");
    const model = screen.getByLabelText("Model");
    expect(model.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(model)).toBe(NEEDS_TOOLS);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("chat_model_refused_for_the_playbook_puts_the_message_back_unsent", async () => {
    oneModel();
    analystAndWriter();
    askRefusedAt("/model", NEEDS_TOOLS);
    await openChat();
    await send("Hi");
    expect(conversation().queryByText("Hi")).toBeNull();
    expect(screen.getByLabelText<HTMLTextAreaElement>("Message").value).toBe("Hi");
  });

  it("chat_playbook_refused_marks_the_playbook_with_the_reason", async () => {
    const gone = "No playbook is called Writer. Pick one from the playbook list.";
    oneModel();
    analystAndWriter();
    askRefusedAt("/playbook", gone);
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Writer" } });
    await send("Hi");
    expect(playbookChoice().getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(playbookChoice())).toBe(gone);
  });

  it("chat_choosing_another_model_clears_the_mark", async () => {
    twoModels();
    analystAndWriter();
    askRefusedAt("/model", NEEDS_TOOLS);
    await openChat();
    await send("Hi");
    fireEvent.change(screen.getByLabelText("Model"), { target: { value: "cloud/big" } });
    expect(screen.getByLabelText("Model").getAttribute("aria-invalid")).toBeNull();
  });

  it("chat_coming_back_keeps_the_chosen_playbook", async () => {
    oneModel();
    analystAndWriter();
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Writer" } });
    await press("Home");
    await press("Chat");
    expect(playbookChoice().value).toBe("Writer");
  });

  it("chat_coming_back_sends_the_chosen_playbook_while_the_playbooks_load", async () => {
    oneModel();
    analystAndWriter();
    const sent: unknown[] = [];
    answer("ask", (args) => {
      sent.push(args["question"]);
      return { provider: "local", model: "m", text: "Hello", no_tools: false };
    });
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Writer" } });
    await press("Home");
    answer("playbooks", never);
    await press("Chat");
    expect(playbookChoice().value).toBe("Writer");
    await send("Hi");
    expect(sent).toEqual([
      { model: "local/m", playbook: "Writer", messages: [{ role: "user", content: "Hi" }] },
    ]);
  });

  it("chat_playbook_removed_elsewhere_stays_chosen_until_the_daemon_refuses_it", async () => {
    const gone = "No playbook is called Writer. Pick one from the playbook list.";
    oneModel();
    analystAndWriter();
    askRefusedAt("/playbook", gone);
    await openChat();
    fireEvent.change(playbookChoice(), { target: { value: "Writer" } });
    await press("Home");
    answer("playbooks", () => [playbook({ name: "Analyst" })]);
    await press("Chat");
    expect(playbookChoice().value).toBe("Writer");
    await send("Hi");
    expect(noteOf(playbookChoice())).toBe(gone);
    expect(screen.getByLabelText<HTMLTextAreaElement>("Message").value).toBe("Hi");
  });

  it("chat_playbooks_listing_fails_says_what_could_not_be_loaded", async () => {
    oneModel();
    answer("playbooks", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    await openChat();
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't load the playbooks. Synevyr is not running.",
    );
  });
});

describe("Empty lists", () => {
  it.each([
    ["integrations", () => <Integrations />, "Add Integration"],
    ["skills", () => <Skills />, "New Skill"],
    ["playbooks", () => <Playbooks />, "New Playbook"],
    ["workflows", () => <Workflows />, "New Workflow"],
    ["memories", () => <Memories />, "Write a Memory"],
  ])("%s_with_none_yet_offers_its_add_button_once_in_the_header", async (_, shown, add) => {
    for (const command of ["integrations", "skills", "workflows", "memories"]) {
      answer(command, () => []);
    }
    render(shown);
    await settle();
    expect(screen.getAllByRole("button", { name: add })).toHaveLength(1);
  });
});

describe("Connections", () => {
  it("connections_offers_no_try_a_model_tab", async () => {
    appDaemon();
    answer("catalog", () => []);
    render(() => <App />);
    await settle();
    await press("Connections");
    expect(screen.queryByRole("tab", { name: "Try a Model" })).toBeNull();
  });

  it("connections_model_without_tools_carries_a_no_tools_pill", async () => {
    appDaemon();
    answer("catalog", () => []);
    someWithoutTools();
    render(() => <App />);
    await settle();
    await press("Connections");
    fireEvent.click(screen.getByRole("tab", { name: "Models" }));
    await settle();
    expect(screen.getAllByText("No tools")).toHaveLength(1);
    expect(screen.getByText("local/tiny").closest(".list-row")?.textContent).toContain("No tools");
  });
});

describe("Toolkit", () => {
  const tool = (name: string, floor: api.Grade, grade = floor): api.Tool => ({
    name,
    description: "Reads a file from a shared folder. Give it the file's path.",
    grade,
    floor,
    input_schema: {},
  });

  const openToolkit = async (tools: api.Tool[]) => {
    appDaemon();
    answer("tools", () => tools);
    render(() => <App />);
    await settle();
    await press("Toolkit");
  };

  const gradeOf = (name: string) => cardOf(name).getByLabelText<HTMLSelectElement>("Grade");

  it("toolkit_shows_a_tool_with_a_plain_line_and_its_grade_in_plain_words", async () => {
    await openToolkit([tool("web.fetch", "G2")]);
    expect(cardOf("web.fetch").queryByText(/web page/)).not.toBeNull();
    expect(gradeOf("web.fetch").selectedOptions[0]?.textContent).toBe(
      "G2 · Asks you first, reaches outside your machine",
    );
  });

  it("toolkit_tool_with_no_plain_line_shows_the_first_sentence_of_its_own", async () => {
    await openToolkit([tool("files.read", "G0")]);
    const line = "Reads a file from a shared folder.";
    expect(cardOf("files.read").queryByText(line)).not.toBeNull();
  });

  it("toolkit_grade_choices_start_at_the_tools_floor", async () => {
    await openToolkit([tool("time.now", "G0"), tool("web.fetch", "G2")]);
    const grades = (name: string) => Array.from(gradeOf(name).options, (option) => option.value);
    expect([grades("time.now"), grades("web.fetch")]).toEqual([
      ["G0", "G1", "G2", "G3"],
      ["G2", "G3"],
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
    expect(noteOf(gradeOf("notes.write"))).toBe("The lowest it can go is G1.");
  });

  it("toolkit_choosing_a_grade_saves_it_for_that_tool", async () => {
    const sent: unknown[] = [];
    answer("grade_tool", (args) => {
      sent.push(args);
      return tool("time.now", "G0", "G2");
    });
    await openToolkit([tool("time.now", "G0")]);
    fireEvent.change(gradeOf("time.now"), { target: { value: "G2" } });
    await settle();
    expect(sent).toEqual([{ tool: "time.now", grade: "G2" }]);
    expect(gradeOf("time.now").value).toBe("G2");
  });

  it("toolkit_grade_refused_marks_the_grade_and_puts_it_back", async () => {
    const refusal = "time.now can't be set to G3.";
    answer("grade_tool", () => {
      throw { code: 1302, message: refusal, field: "/grade" };
    });
    await openToolkit([tool("time.now", "G0")]);
    fireEvent.change(gradeOf("time.now"), { target: { value: "G3" } });
    await settle();
    expect(gradeOf("time.now").getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(gradeOf("time.now"))).toBe(refusal);
    expect(gradeOf("time.now").value).toBe("G0");
  });
});

describe("Playbooks", () => {
  const tool = (name: string, grade: api.Grade): api.Tool => ({
    name,
    description: "Deletes a file in a shared folder. Give it the file's path.",
    grade,
    floor: "G0",
    input_schema: {},
  });

  const openPlaybooks = async (saved: api.Playbook[]) => {
    appDaemon();
    answer("playbooks", () => saved);
    answer("tools", () => [
      tool("time.now", "G0"),
      tool("web.fetch", "G2"),
      tool("files.delete", "G3"),
    ]);
    answer("models", () => ({
      models: [{ id: "m", provider: "local", no_tools: false }],
      unreachable: [],
    }));
    answer("skills", () => []);
    render(() => <App />);
    await settle();
    await press("Playbooks");
  };

  it("playbooks_card_shows_the_description_tool_count_and_model", async () => {
    await openPlaybooks([playbook({ tools: ["time.now", "web.fetch"], model: "local/m" })]);
    const card = cardOf("Writer");
    expect(card.queryByText("Turns notes into clear drafts.")).not.toBeNull();
    expect(card.queryByText("2 tools")).not.toBeNull();
    expect(card.queryByText("local/m")).not.toBeNull();
  });

  it("playbooks_card_without_a_model_says_any_model", async () => {
    await openPlaybooks([playbook({})]);
    expect(cardOf("Writer").queryByText("Any model")).not.toBeNull();
  });

  it("playbooks_grouped_under_each_category_with_the_uncategorized_last", async () => {
    await openPlaybooks([
      playbook({ name: "Writer", category: "Writing" }),
      playbook({ name: "Loose" }),
      playbook({ name: "Researcher", category: "Research" }),
      playbook({ name: "Editor", category: "writing" }),
    ]);
    expect(sectionsShown()).toEqual([
      ["Research", "Researcher"],
      ["Writing", "Writer", "Editor"],
      ["No Category", "Loose"],
    ]);
  });

  it("playbooks_none_in_a_category_list_without_a_section_heading", async () => {
    await openPlaybooks([playbook({}), playbook({ name: "Loose" })]);
    expect(sectionsShown()).toEqual([]);
    expect(cardOf("Loose").queryByRole("button", { name: "Edit" })).not.toBeNull();
  });

  it("playbooks_none_saved_says_no_playbooks_yet", async () => {
    await openPlaybooks([]);
    expect(screen.queryByRole("heading", { name: "No playbooks yet" })).not.toBeNull();
  });

  it("playbooks_listing_fails_says_what_could_not_be_loaded", async () => {
    await openPlaybooks([]);
    answer("playbooks", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    await press("Home");
    await press("Playbooks");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't load the playbooks. Synevyr is not running.",
    );
  });

  const openEditor = async (saved: api.Playbook[], name: string | null) => {
    await openPlaybooks(saved);
    const opener =
      name === null
        ? screen.getAllByRole("button", { name: "New Playbook" })[0]
        : cardOf(name).getByRole("button", { name: "Edit" });
    if (!opener) throw new Error("Nothing opens the editor");
    fireEvent.click(opener);
    await settle();
  };

  const offer = (name: string) => groupOf(name).getByRole<HTMLInputElement>("switch", { name });
  const preauthorize = (name: string) =>
    groupOf(name).getByRole("switch", { name: "Pre-authorize" });

  it("playbook_editor_shows_each_tool_with_its_grade_in_plain_words", async () => {
    await openEditor([], null);
    expect(noteOf(offer("web.fetch"))).toBe(
      "G2 · Asks you first, reaches outside your machine. Reads a web page at an address the model picks.",
    );
  });

  it("playbook_editor_saving_a_new_playbook_sends_all_of_it", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor([], null);
    type("Name", "Analyst");
    type("What it's for (optional)", "Works through numbers step by step.");
    type("Category (optional)", "Data");
    type("Instructions", "Show your working.");
    fireEvent.click(offer("time.now"));
    fireEvent.click(offer("web.fetch"));
    fireEvent.click(preauthorize("web.fetch"));
    fireEvent.change(screen.getByLabelText("Model"), { target: { value: "local/m" } });
    await save();
    expect(sent).toEqual([
      {
        name: "Analyst",
        description: "Works through numbers step by step.",
        category: "Data",
        instructions: "Show your working.",
        skills: [],
        tools: ["time.now", "web.fetch"],
        preauthorized: ["web.fetch"],
        model: "local/m",
      },
    ]);
  });

  it("playbook_editor_saving_an_edit_names_the_playbook_it_replaces_and_keeps_its_skills", async () => {
    const sent = specsSent("save_playbook", playbook());
    const saved = playbook({
      skills: ["Plain style"],
      tools: ["web.fetch"],
      preauthorized: ["web.fetch"],
    });
    await openEditor([saved], "Writer");
    type("Name", "Editor");
    await save();
    expect(sent).toEqual([
      {
        name: "Editor",
        description: saved.description,
        category: "",
        instructions: saved.instructions,
        skills: ["Plain style"],
        tools: ["web.fetch"],
        preauthorized: ["web.fetch"],
        model: null,
        replaces: "Writer",
      },
    ]);
  });

  it("playbook_editor_saved_goes_back_to_the_playbooks", async () => {
    specsSent("save_playbook", playbook());
    await openEditor([playbook({})], "Writer");
    await save();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Playbooks");
  });

  it("playbook_editor_tool_not_offered_has_no_pre_authorize_choice", async () => {
    await openEditor([], null);
    expect(groupOf("web.fetch").queryByRole("switch", { name: "Pre-authorize" })).toBeNull();
  });

  it("playbook_editor_g3_tool_has_no_pre_authorize_choice_and_says_why", async () => {
    await openEditor([], null);
    fireEvent.click(offer("files.delete"));
    const group = groupOf("files.delete");
    expect(group.queryByRole("switch", { name: "Pre-authorize" })).toBeNull();
    expect(
      group.queryByText(
        "Runs at G3, so every call waits for you. A playbook can't pre-authorize it.",
      ),
    ).not.toBeNull();
  });

  it("playbook_editor_saved_pre_authorization_of_a_tool_raised_to_g3_is_kept_on_save", async () => {
    const sent = specsSent("save_playbook", playbook());
    const saved = playbook({ tools: ["files.delete"], preauthorized: ["files.delete"] });
    await openEditor([saved], "Writer");
    const group = groupOf("files.delete");
    expect(group.queryByRole("switch", { name: "Pre-authorize" })).toBeNull();
    expect(
      group.queryByText(
        "Runs at G3, so every call waits for you. This playbook's pre-authorization is kept and works again once the tool is below G3.",
      ),
    ).not.toBeNull();
    await save();
    expect(sent).toEqual([
      expect.objectContaining({ tools: ["files.delete"], preauthorized: ["files.delete"] }),
    ]);
  });

  it("playbook_editor_turning_off_a_g3_tool_drops_the_pre_authorization_it_kept", async () => {
    const sent = specsSent("save_playbook", playbook());
    const saved = playbook({ tools: ["files.delete"], preauthorized: ["files.delete"] });
    await openEditor([saved], "Writer");
    fireEvent.click(offer("files.delete"));
    await save();
    expect(sent).toEqual([expect.objectContaining({ tools: [], preauthorized: [] })]);
  });

  it("playbook_editor_turning_a_tool_off_drops_its_pre_authorization", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor([playbook({ tools: ["web.fetch"], preauthorized: ["web.fetch"] })], "Writer");
    fireEvent.click(offer("web.fetch"));
    await save();
    expect(sent).toEqual([expect.objectContaining({ tools: [], preauthorized: [] })]);
  });

  it("playbook_editor_saved_tool_no_longer_listed_can_be_turned_off", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor([playbook({ tools: ["mail.send"] })], "Writer");
    fireEvent.click(offer("mail.send"));
    await save();
    expect(sent).toEqual([expect.objectContaining({ tools: [] })]);
  });

  it("playbook_editor_saved_tool_no_longer_listed_is_marked_missing", async () => {
    await openEditor([playbook({ tools: ["mail.send"] })], "Writer");
    expect(groupOf("mail.send").queryByText("Missing")).not.toBeNull();
    expect(noteOf(offer("mail.send"))).toBe(
      "Synevyr has no tool by this name now. Turn it off to take it off this playbook.",
    );
  });

  it("playbook_editor_missing_tool_turned_off_stays_marked_until_save", async () => {
    const sent = specsSent("save_playbook", playbook());
    await openEditor([playbook({ tools: ["mail.send"] })], "Writer");
    offer("mail.send").focus();
    fireEvent.click(offer("mail.send"));
    expect(offer("mail.send").checked).toBe(false);
    expect(groupOf("mail.send").queryByText("Missing")).not.toBeNull();
    expect(document.activeElement).toBe(offer("mail.send"));
    fireEvent.click(offer("mail.send"));
    await save();
    expect(sent).toEqual([expect.objectContaining({ tools: ["mail.send"] })]);
  });

  it("playbook_editor_saved_model_not_connected_stays_chosen", async () => {
    await openEditor([playbook({ model: "cloud/big" })], "Writer");
    expect(screen.getByLabelText<HTMLSelectElement>("Model").value).toBe("cloud/big");
  });

  async function saveRefused(field: string, message: string) {
    refusing("save_playbook", field, message);
    const saved = playbook({ tools: ["time.now", "web.fetch"], preauthorized: ["web.fetch"] });
    await openEditor([saved], "Writer");
    await save();
  }

  it.each([
    ["/name", "Name"],
    ["/description", "What it's for (optional)"],
    ["/instructions", "Instructions"],
  ])("playbook_editor_save_refused_at_%s_marks_%s_with_the_reason", async (field, label) => {
    await saveRefused(field, "That can't be saved.");
    const marked = screen.getByLabelText(label);
    expect(marked.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(marked)).toBe("That can't be saved.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("playbook_editor_save_refused_for_a_tool_marks_that_tools_switch", async () => {
    await saveRefused("/tools/1", "No tool is called web.fetch.");
    expect(offer("web.fetch").getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(offer("web.fetch"))).toBe("No tool is called web.fetch.");
    expect(offer("time.now").getAttribute("aria-invalid")).toBeNull();
  });

  it("playbook_editor_save_refused_for_a_pre_authorization_marks_that_switch", async () => {
    const why = "web.fetch runs at G3, so every call waits for a person.";
    await saveRefused("/preauthorized/0", why);
    expect(preauthorize("web.fetch").getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(preauthorize("web.fetch"))).toBe(why);
  });

  it("playbook_editor_turning_a_tool_off_clears_its_mark", async () => {
    await saveRefused("/tools/1", "No tool is called web.fetch.");
    fireEvent.click(offer("web.fetch"));
    expect(offer("web.fetch").getAttribute("aria-invalid")).toBeNull();
  });

  it("playbook_editor_typing_in_the_marked_field_clears_the_mark", async () => {
    await saveRefused("/name", "A playbook called Writer is already saved.");
    type("Name", "Writer 2");
    expect(screen.getByLabelText("Name").getAttribute("aria-invalid")).toBeNull();
  });

  it("playbook_editor_save_refused_for_a_field_not_on_screen_shows_the_banner", async () => {
    await saveRefused("/skills/0", "No skill is called Plain style.");
    expect(screen.getByRole("alert").textContent).toBe("No skill is called Plain style.");
  });

  const deleteIt = async () => {
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete Playbook" }));
    await settle();
  };

  it("playbook_editor_delete_removes_it_and_goes_back_to_the_playbooks", async () => {
    const removed: unknown[] = [];
    answer("remove_playbook", (args) => {
      removed.push(args["name"]);
      return null;
    });
    await openEditor([playbook({})], "Writer");
    await deleteIt();
    expect(removed).toEqual(["Writer"]);
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Playbooks");
  });

  it("playbook_editor_delete_refused_as_in_use_names_the_workflows_on_the_name", async () => {
    const why = "Writer is used by a step in Review. Pick another playbook for those steps.";
    answer("remove_playbook", () => {
      throw { code: 1402, message: why, field: "/name" };
    });
    await openEditor([playbook({})], "Writer");
    await deleteIt();
    expect(screen.getByLabelText("Name").getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(screen.getByLabelText("Name"))).toBe(why);
  });

  it("playbook_editor_delete_cancelled_removes_nothing", async () => {
    answer("remove_playbook", () => null);
    await openEditor([playbook({})], "Writer");
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await settle();
    expect(callsTo("remove_playbook")).toBe(0);
    expect(screen.queryByRole("button", { name: "Delete Playbook" })).toBeNull();
  });

  it("playbook_editor_listing_fails_says_it_could_not_be_opened", async () => {
    await openPlaybooks([playbook({})]);
    answer("playbooks", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    fireEvent.click(cardOf("Writer").getByRole("button", { name: "Edit" }));
    await settle();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Writer");
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });

  it("playbook_editor_playbook_gone_says_it_could_not_be_found_and_goes_back", async () => {
    await openPlaybooks([playbook({})]);
    answer("playbooks", () => []);
    fireEvent.click(cardOf("Writer").getByRole("button", { name: "Edit" }));
    await settle();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Writer");
    expect(
      screen.queryByText("This playbook couldn't be found. It may have been renamed or deleted."),
    ).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    await settle();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Playbooks");
  });

  it("playbook_editor_rename_carries_over_to_the_chat_using_it", async () => {
    answer("save_playbook", () => playbook({ name: "Editor" }));
    await openPlaybooks([playbook({})]);
    await press("Chat");
    fireEvent.change(screen.getByLabelText("Playbook"), { target: { value: "Writer" } });
    await press("Playbooks");
    fireEvent.click(cardOf("Writer").getByRole("button", { name: "Edit" }));
    await settle();
    type("Name", "Editor");
    answer("playbooks", () => [playbook({ name: "Editor" })]);
    await save();
    await press("Chat");
    expect(screen.getByLabelText<HTMLSelectElement>("Playbook").value).toBe("Editor");
  });
});

describe("Providers", () => {
  const openAi = (): api.Platform => ({
    id: "openai",
    label: "OpenAI",
    wire: "openai",
    base_url: "https://api.openai.com/v1",
    needs_key: true,
    local: false,
  });

  const openAiConnected = (): api.Provider => ({
    name: "openai",
    catalog: "openai",
    wire: "openai",
    base_url: "https://api.openai.com/v1",
    models: [],
  });

  const ollama = (): api.Platform => ({
    id: "ollama",
    label: "Ollama",
    wire: "openai",
    base_url: "http://localhost:11434/v1",
    needs_key: false,
    local: true,
  });

  async function connectRefused(failure: api.Failure) {
    answer("catalog", () => [openAi(), ollama()]);
    answer("providers", () => []);
    answer("add_provider", () => {
      throw failure;
    });
    render(() => <Providers />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await settle();
  }

  it.each([
    ["/catalog", "Platform"],
    ["/base_url", "Address"],
    ["/api_key", "API key"],
    ["/name", "Name (optional)"],
  ])("providers_refused_at_%s_marks_%s_with_the_reason", async (field, label) => {
    await connectRefused({ code: 1106, message: "OpenAI: the provider answered 401.", field });
    const input = screen.getByLabelText(label);
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(input)).toBe("OpenAI: the provider answered 401.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("providers_typing_in_the_marked_field_clears_the_mark", async () => {
    await connectRefused({ code: 1107, message: "OpenAI needs an API key.", field: "/api_key" });
    fireEvent.input(screen.getByLabelText("API key"), { target: { value: "sk-1" } });
    expect(screen.getByLabelText("API key").getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText("OpenAI needs an API key.")).toBeNull();
  });

  it("providers_choosing_another_platform_clears_every_mark", async () => {
    await connectRefused({ code: 1107, message: "OpenAI needs an API key.", field: "/api_key" });
    fireEvent.change(screen.getByLabelText("Platform"), { target: { value: "ollama" } });
    expect(screen.getByLabelText("API key (optional)").getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText("OpenAI needs an API key.")).toBeNull();
  });

  it("providers_connect_refused_for_no_field_shows_the_notice", async () => {
    await connectRefused({ code: 1106, message: "OpenAI: the reply was not readable." });
    expect(screen.getByRole("alert").textContent).toBe("OpenAI: the reply was not readable.");
  });

  it("providers_connecting_again_keeps_the_mark_until_the_answer", async () => {
    await connectRefused({ code: 1107, message: "OpenAI needs an API key.", field: "/api_key" });
    answer("add_provider", never);
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await settle();
    expect(screen.getByLabelText("API key").getAttribute("aria-invalid")).toBe("true");
  });

  it("providers_connect_succeeding_after_a_refusal_clears_the_mark", async () => {
    await connectRefused({ code: 1107, message: "OpenAI needs an API key.", field: "/api_key" });
    answer("add_provider", openAiConnected);
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await settle();
    expect(screen.getByLabelText("API key").getAttribute("aria-invalid")).toBeNull();
  });

  it("providers_connect_refused_after_connecting_drops_the_connected_note", async () => {
    await connectRefused({ code: 1106, message: "OpenAI: the provider answered 401." });
    answer("add_provider", openAiConnected);
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await settle();
    expect(screen.queryByText("Connected openai, 0 models")).not.toBeNull();
    answer("add_provider", () => {
      throw { code: 1106, message: "OpenAI: the provider answered 401." };
    });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    await settle();
    expect(screen.queryByText("Connected openai, 0 models")).toBeNull();
  });

  async function listing(names: string[]) {
    let connected = names.map((each) => ({ ...openAiConnected(), name: each }));
    answer("catalog", () => [openAi()]);
    answer("providers", () => connected);
    answer("remove_provider", (args) => {
      connected = connected.filter((provider) => provider.name !== args["name"]);
      return null;
    });
    render(() => <Connections />);
    await settle();
  }

  async function disconnecting(names: string[], name: string) {
    await listing(names);
    fireEvent.click(cardOf(name).getByRole("button", { name: "Disconnect" }));
    await pressFocused(cardOf(name).getByRole("button", { name: "Disconnect and delete key" }));
  }

  it("providers_disconnect_moves_keyboard_focus_to_the_next_providers_disconnect", async () => {
    await disconnecting(["openai", "work"], "openai");
    expect(document.activeElement).toBe(cardOf("work").getByRole("button", { name: "Disconnect" }));
  });

  it("providers_disconnect_on_the_only_provider_moves_keyboard_focus_to_the_page_heading", async () => {
    await disconnecting(["openai"], "openai");
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });

  const confirming = async () => {
    answer("catalog", () => [openAi()]);
    answer("providers", () => [openAiConnected()]);
    render(() => <Connections />);
    await settle();
    await pressFocused(cardOf("openai").getByRole("button", { name: "Disconnect" }));
  };

  it("providers_disconnect_moves_keyboard_focus_to_the_cancel_that_takes_its_place", async () => {
    await confirming();
    expect(document.activeElement).toBe(cardOf("openai").getByRole("button", { name: "Cancel" }));
  });

  it("providers_disconnect_gives_its_place_at_the_end_to_cancel", async () => {
    await confirming();
    const shown = cardOf("openai").getAllByRole("button");
    expect(shown.map((each) => each.textContent)).toEqual(["Disconnect and delete key", "Cancel"]);
    expect(document.activeElement).toBe(shown.at(-1));
  });

  it("providers_cancel_puts_keyboard_focus_back_on_disconnect", async () => {
    await confirming();
    await pressFocused(cardOf("openai").getByRole("button", { name: "Cancel" }));
    expect(document.activeElement).toBe(
      cardOf("openai").getByRole("button", { name: "Disconnect" }),
    );
  });

  it("providers_disconnect_and_delete_key_pressed_again_before_it_goes_through_sends_one_removal", async () => {
    const sent: unknown[] = [];
    answer("catalog", () => [openAi()]);
    answer("providers", () => (sent.length > 0 ? [] : [openAiConnected()]));
    answer("remove_provider", (args) => {
      sent.push(args);
      return null;
    });
    render(() => <Connections />);
    await settle();
    fireEvent.click(cardOf("openai").getByRole("button", { name: "Disconnect" }));
    const confirm = cardOf("openai").getByRole("button", { name: "Disconnect and delete key" });
    fireEvent.click(confirm);
    fireEvent.click(confirm);
    await settle();
    expect(sent).toEqual([{ name: "openai" }]);
  });

  it.each([
    ["the second click of a double click", 1, 2],
    ["a click", 2, 1],
    ["a key press", 2, 0],
  ])(
    "providers_disconnect_and_delete_key_by_%s_on_the_card_that_moved_up_sends_%i_removals",
    async (_, removals, detail) => {
      await listing(["openai", "work"]);
      const confirm = (name: string) =>
        cardOf(name).getByRole("button", { name: "Disconnect and delete key" });
      for (const name of ["openai", "work"]) {
        fireEvent.click(cardOf(name).getByRole("button", { name: "Disconnect" }));
      }
      fireEvent.click(confirm("openai"), { detail: 1 });
      await settle();
      fireEvent.click(confirm("work"), { detail });
      await settle();
      expect(callsTo("remove_provider")).toBe(removals);
    },
  );
});

const DAY = 24 * 60 * 60;
const nowSeconds = () => Math.floor(Date.now() / 1000);

const savedWorkflow = (): api.Workflow => ({
  name: "Review",
  description: "",
  steps: [{ name: "Draft", kind: "model", model: null, instruction: "" }],
  updated_at: 0,
  last_run: null,
});

function homeDaemon(runs: () => api.RunSummary[]) {
  answer("runs", runs);
  answer("workflows", () => [savedWorkflow()]);
  answer("providers", () => []);
}

describe("Home", () => {
  it("home_live_refresh_keeps_the_workflow_run_button", async () => {
    homeDaemon(() => []);
    render(() => <Home />);
    await settle();
    const run = screen.getByRole("button", { name: "Run" });
    await vi.advanceTimersByTimeAsync(2000);
    expect(run.isConnected).toBe(true);
  });

  it("home_live_refresh_keeps_the_waiting_run_row", async () => {
    homeDaemon(() => [waitingRun()]);
    render(() => <Home />);
    await settle();
    const row = screen.getByText("Run 7, started by synevyr-app/0.1.0").closest("button");
    await vi.advanceTimersByTimeAsync(2000);
    expect(row?.isConnected).toBe(true);
  });

  it("home_live_refresh_shows_a_runs_new_state", async () => {
    let failed = false;
    const failure = () =>
      fullRun({ status: "failed", error: "Out of credit.", finished_at: nowSeconds() });
    homeDaemon(() => [failed ? failure() : waitingRun()]);
    render(() => <Home />);
    await settle();
    failed = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByText("Out of credit.")).not.toBeNull();
  });

  it("home_run_started_yesterday_and_failed_today_needs_you", async () => {
    const now = nowSeconds();
    homeDaemon(() => [
      fullRun({
        status: "failed",
        error: "The model refused.",
        started_at: now - 2 * DAY,
        finished_at: now - 60,
      }),
    ]);
    render(() => <Home />);
    await settle();
    expect(screen.queryByText("The model refused.")).not.toBeNull();
  });

  it("home_runs_still_loading_does_not_say_nothing_needs_you", async () => {
    homeDaemon(() => []);
    answer("runs", never);
    render(() => <Home />);
    await settle();
    expect(screen.queryByText("Nothing needs you. Every run is on track.")).toBeNull();
  });

  it("home_listing_fails_does_not_say_nothing_needs_you", async () => {
    homeDaemon(() => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Home />);
    await settle();
    expect(screen.queryByText("Nothing needs you. Every run is on track.")).toBeNull();
  });

  it("home_runs_still_loading_counts_nothing", async () => {
    homeDaemon(() => []);
    answer("runs", never);
    render(() => <Home />);
    await settle();
    expect(screen.queryAllByText("0")).toHaveLength(0);
  });
  it("home_waiting_and_running_runs_offer_stop_run_and_a_failed_one_does_not", async () => {
    homeDaemon(() => [
      fullRun({ id: 1 }),
      { ...waitingRun(), id: 2 },
      fullRun({ id: 3, status: "failed", error: "Out of credit.", finished_at: nowSeconds() }),
    ]);
    render(() => <Home />);
    await settle();
    expect(screen.getAllByRole("button", { name: "Stop Run" })).toHaveLength(2);
  });

  it("home_stop_run_stops_that_run_and_reloads_the_runs", async () => {
    const stopped: unknown[] = [];
    homeDaemon(() => [fullRun({ id: 4 })]);
    answer("cancel_run", (args) => {
      stopped.push(args["run"]);
      return fullRun({ id: 4, status: "cancelled", finished_at: 5 });
    });
    render(() => <Home />);
    await settle();
    const listed = callsTo("runs");
    await press("Stop Run");
    expect([stopped, callsTo("runs")]).toEqual([[4], listed + 1]);
  });

  it("home_stop_run_failing_names_the_run_and_says_why", async () => {
    homeDaemon(() => [fullRun({})]);
    answer("cancel_run", () => {
      throw { code: 0, message: "The run already finished." };
    });
    render(() => <Home />);
    await settle();
    await press("Stop Run");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't stop run 7. The run already finished.",
    );
  });

  it("home_stop_failing_on_a_second_run_keeps_the_first_runs_notice", async () => {
    homeDaemon(() => [fullRun({ id: 7 }), fullRun({ id: 8 })]);
    answer("cancel_run", (args) => {
      throw { code: 0, message: `Run ${String(args["run"])} is busy.` };
    });
    render(() => <Home />);
    await settle();
    for (const stop of screen.getAllByRole("button", { name: "Stop Run" })) {
      fireEvent.click(stop);
      await settle();
    }
    expect(screen.getAllByRole("alert").map((alert) => alert.textContent)).toEqual([
      "Couldn't stop run 7. Run 7 is busy.",
      "Couldn't stop run 8. Run 8 is busy.",
    ]);
  });
});

describe("Agents", () => {
  it("agents_live_refresh_keeps_the_controller_row", async () => {
    answer("runs", () => [fullRun({})]);
    render(() => <Agents />);
    await settle();
    const row = screen.getByText("synevyr-app/0.1.0");
    await vi.advanceTimersByTimeAsync(2000);
    expect(row.isConnected).toBe(true);
  });

  it("agents_listing_fails_does_not_say_no_agent_has_started_a_run", async () => {
    answer("runs", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Agents />);
    await settle();
    expect(screen.queryByText("No agent has started a run yet.")).toBeNull();
  });

  it("agents_lead_names_only_controllers_that_can_start_a_run", async () => {
    answer("runs", never);
    render(() => <Agents />);
    await settle();
    expect(
      screen.getByText("The controllers that start runs: this app and any agent you connect."),
    ).toBeTruthy();
    expect(screen.queryByText(/synevyr command/)).toBeNull();
  });
});

describe("Runs", () => {
  it("runs_live_refresh_keeps_the_run_row", async () => {
    answer("runs", () => [fullRun({})]);
    render(() => <Runs />);
    await settle();
    const row = screen.getByText("Run 7, started by synevyr-app/0.1.0").closest("button");
    await vi.advanceTimersByTimeAsync(2000);
    expect(row?.isConnected).toBe(true);
  });

  it("runs_live_refresh_keeps_the_filter_tab", async () => {
    answer("runs", () => [fullRun({})]);
    render(() => <Runs />);
    await settle();
    const tab = screen.getByRole("tab", { name: /Failed/ });
    await vi.advanceTimersByTimeAsync(2000);
    expect(tab.isConnected).toBe(true);
  });

  it("runs_still_loading_shows_no_empty_state_and_no_counts", async () => {
    answer("runs", never);
    render(() => <Runs />);
    await settle();
    expect(screen.queryByText("No runs yet. Start one from Workflows.")).toBeNull();
    expect(screen.queryAllByText("0")).toHaveLength(0);
  });

  const stoppable = () => [
    fullRun({ id: 1 }),
    { ...waitingRun(), id: 2 },
    fullRun({ id: 3, status: "succeeded", finished_at: 5 }),
  ];

  it("runs_running_and_waiting_runs_offer_stop_run_and_a_finished_one_does_not", async () => {
    answer("runs", stoppable);
    render(() => <Runs />);
    await settle();
    expect(screen.getAllByRole("button", { name: "Stop Run" })).toHaveLength(2);
  });

  it("runs_stop_run_stops_that_run_and_reloads_the_list", async () => {
    const stopped: unknown[] = [];
    answer("runs", () => [fullRun({ id: 2 }), fullRun({ status: "succeeded", finished_at: 5 })]);
    answer("cancel_run", (args) => {
      stopped.push(args["run"]);
      return fullRun({ id: 2, status: "cancelled", finished_at: 5 });
    });
    render(() => <Runs />);
    await settle();
    const listed = callsTo("runs");
    await press("Stop Run");
    expect([stopped, callsTo("runs")]).toEqual([[2], listed + 1]);
  });

  it("runs_stop_run_failing_names_the_run_and_says_why", async () => {
    answer("runs", () => [fullRun({})]);
    answer("cancel_run", () => {
      throw { code: 0, message: "The run already finished." };
    });
    render(() => <Runs />);
    await settle();
    await press("Stop Run");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't stop run 7. The run already finished.",
    );
  });

  const failingToStop = () =>
    answer("cancel_run", (args) => {
      throw { code: 0, message: `Run ${String(args["run"])} is busy.` };
    });

  const alertsShown = () => screen.queryAllByRole("alert").map((alert) => alert.textContent);

  it("runs_stop_failing_on_a_second_run_keeps_the_first_runs_notice", async () => {
    answer("runs", () => [fullRun({ id: 7 }), fullRun({ id: 8 })]);
    failingToStop();
    render(() => <Runs />);
    await settle();
    for (const stop of screen.getAllByRole("button", { name: "Stop Run" })) {
      fireEvent.click(stop);
      await settle();
    }
    expect(alertsShown()).toEqual([
      "Couldn't stop run 7. Run 7 is busy.",
      "Couldn't stop run 8. Run 8 is busy.",
    ]);
  });

  it("runs_stop_failing_again_on_the_same_run_shows_one_notice_for_it", async () => {
    answer("runs", () => [fullRun({ id: 7 })]);
    failingToStop();
    render(() => <Runs />);
    await settle();
    await press("Stop Run");
    await press("Stop Run");
    expect(alertsShown()).toEqual(["Couldn't stop run 7. Run 7 is busy."]);
  });

  it("runs_stop_failing_keeps_keyboard_focus_on_stop_run_when_the_engine_drops_it", async () => {
    answer("runs", () => [fullRun({})]);
    answer("cancel_run", () => {
      if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
      throw { code: 0, message: "The run already finished." };
    });
    render(() => <Runs />);
    await settle();
    const stop = screen.getByRole("button", { name: "Stop Run" });
    await pressFocused(stop);
    expect(document.activeElement).toBe(stop);
  });

  it("runs_stop_failure_clears_once_that_run_has_finished", async () => {
    let finished = false;
    answer("runs", () => [fullRun(finished ? { status: "failed", finished_at: 5 } : {})]);
    answer("cancel_run", () => {
      throw { code: 0, message: "The run already finished." };
    });
    render(() => <Runs />);
    await settle();
    await press("Stop Run");
    finished = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("runs_stopping_a_run_hands_focus_to_the_next_stop_run", async () => {
    const stopped = new Set<unknown>();
    const listed = () =>
      [fullRun({ id: 1 }), fullRun({ id: 2 })].map((run) =>
        stopped.has(run.id) ? { ...run, status: "cancelled" as const, finished_at: 5 } : run,
      );
    answer("runs", listed);
    answer("cancel_run", (args) => {
      stopped.add(args["run"]);
      return fullRun({ id: 1, status: "cancelled", finished_at: 5 });
    });
    render(() => <Runs />);
    await settle();
    const [first, second] = screen.getAllByRole("button", { name: "Stop Run" });
    if (!first) throw new Error("No Stop Run button");
    await pressFocused(first);
    expect(document.activeElement).toBe(second);
  });

  it("runs_listing_fails_shows_the_daemons_message", async () => {
    answer("runs", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Runs />);
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });

  it("runs_listing_fails_after_succeeding_shows_the_daemons_message", async () => {
    let up = true;
    answer("runs", () => {
      if (up) return [];
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <Runs />);
    await settle();
    up = false;
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });
});

describe("Approvals", () => {
  it("approvals_live_refresh_keeps_the_waiting_card_without_refetching_it", async () => {
    answer("runs", () => [waitingRun()]);
    answer("run", () => waitingRun());
    render(() => <Approvals />);
    await settle();
    const card = screen.getByText("Review").closest("section");
    await vi.advanceTimersByTimeAsync(2000);
    expect(callsTo("run")).toBe(1);
    expect(card?.isConnected).toBe(true);
  });

  it("approvals_run_reaching_a_second_approval_shows_the_second_step", async () => {
    let approved = false;
    const second = () =>
      fullRun({
        status: "waiting",
        steps_done: 2,
        steps_total: 3,
        steps: [
          step({}),
          step({ name: "Approve", kind: "approval", output: "" }),
          step({ name: "Sign Off", kind: "approval", status: "waiting", output: "" }),
        ],
      });
    answer("runs", () => [approved ? second() : waitingRun()]);
    answer("run", () => (approved ? second() : waitingRun()));
    answer("approve_run", () => {
      approved = true;
      return second();
    });
    render(() => <Approvals />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByText("Sign Off: check this before the run goes on")).not.toBeNull();
  });

  it("approvals_run_waiting_on_a_call_shows_the_call_not_an_approval_step", async () => {
    answer("runs", () => [waitingOnACall()]);
    answer("run", () => waitingOnACall());
    render(() => <Approvals />);
    await settle();
    expect(callCard().queryByText(ADDRESS)).not.toBeNull();
    expect(screen.queryByText(APPROVAL_PROMPT)).toBeNull();
  });

  it("approvals_call_decided_elsewhere_shows_the_call_waiting_now", async () => {
    let decided = false;
    const fetched = toolCall({ status: "done", result: "Q4 revenue rose." });
    const clock = toolCall({ id: "c-1-0-1", tool: "time.now", arguments: {} });
    const calls = () => (decided ? [fetched, clock] : [toolCall({})]);
    const current = () =>
      fullRun({
        status: "waiting",
        steps: [step({ status: "waiting", output: "", calls: calls() })],
      });
    answer("runs", () => [current()]);
    answer("run", () => current());
    render(() => <Approvals />);
    await settle();
    decided = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByRole("group", { name: "web.fetch" })).toBeNull();
    expect(screen.queryByRole("group", { name: "time.now" })).not.toBeNull();
  });

  it("approvals_approving_a_waiting_call_sends_the_decision", async () => {
    const sent = decisions();
    answer("runs", () => [waitingOnACall()]);
    answer("run", () => waitingOnACall());
    render(() => <Approvals />);
    await settle();
    fireEvent.click(callCard().getByRole("button", { name: "Approve" }));
    await settle();
    expect(sent).toEqual([{ call: "c-1-0-0", approve: true }]);
  });

  it("approvals_approve_and_let_it_run_approves_the_calls_run_standing", async () => {
    const sent = standingApprovals();
    answer("runs", () => [waitingOnACall()]);
    answer("run", () => waitingOnACall());
    render(() => <Approvals />);
    await settle();
    fireEvent.click(callCard().getByRole("button", { name: LET_IT_RUN }));
    await settle();
    expect(sent).toEqual([{ run: 7, approve: true, standing: true }]);
  });

  it("approvals_decision_that_failed_leaves_its_note_off_the_call_waiting_next", async () => {
    let decided = false;
    const clock = toolCall({ id: "c-1-0-1", tool: "time.now", arguments: {} });
    const current = () =>
      fullRun({
        status: "waiting",
        steps: [step({ status: "waiting", output: "", calls: [decided ? clock : toolCall({})] })],
      });
    answer("runs", () => [current()]);
    answer("run", () => current());
    answer("decide_call", () => {
      decided = true;
      throw { code: 0, message: "The run moved on." };
    });
    render(() => <Approvals />);
    await settle();
    fireEvent.click(callCard().getByRole("button", { name: "Approve" }));
    await settle();
    await vi.advanceTimersByTimeAsync(2000);
    expect(callCard("time.now").queryByRole("alert")).toBeNull();
  });
});

describe("Approvals focus", () => {
  const onCall = (id: number, workflow: string) =>
    fullRun({
      id,
      workflow,
      status: "waiting",
      steps: [step({ status: "waiting", output: "", calls: [toolCall({ id: `c-${id}-0-0` })] })],
    });

  async function deciding(listed: api.Run[], workflow: string, button: string) {
    let waiting = listed;
    answer("runs", () => waiting);
    answer("run", (args) => listed.find((run) => run.id === args["run"]));
    answer("approve_run", (args) => {
      waiting = waiting.filter((run) => run.id !== args["run"]);
      return null;
    });
    answer("decide_call", (args) => {
      waiting = waiting.filter((run) => `c-${run.id}-0-0` !== args["call"]);
      return toolCall({ status: "running" });
    });
    render(() => <Approvals />);
    await settle();
    await pressFocused(cardOf(workflow).getByRole("button", { name: button }));
  }

  it("approvals_approve_moves_keyboard_focus_to_the_next_runs_approve", async () => {
    await deciding(
      [waitingRun(), { ...waitingRun(), id: 8, workflow: "Audit" }],
      "Review",
      "Approve",
    );
    expect(document.activeElement).toBe(cardOf("Audit").getByRole("button", { name: "Approve" }));
  });

  it("approvals_decline_on_the_last_call_moves_keyboard_focus_to_the_call_above", async () => {
    await deciding([onCall(7, "Review"), onCall(8, "Audit")], "Audit", "Decline");
    expect(document.activeElement).toBe(cardOf("Review").getByRole("button", { name: "Decline" }));
  });

  it("approvals_reject_on_the_only_run_moves_keyboard_focus_to_the_page_heading", async () => {
    await deciding([waitingRun()], "Review", "Reject");
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });

  const twoRuns = () => [waitingRun(), { ...waitingRun(), id: 8, workflow: "Audit" }];
  const twoCalls = () => [onCall(7, "Review"), onCall(8, "Audit")];

  it.each([
    ["a run's approve", twoRuns, "Approve", "approve_run"],
    ["a run's reject", twoRuns, "Reject", "approve_run"],
    ["a call's approve", twoCalls, "Approve", "decide_call"],
    ["a call's decline", twoCalls, "Decline", "decide_call"],
  ])(
    "approvals_%s_second_click_of_a_double_click_leaves_the_row_that_moved_up",
    async (_, listed, button, command) => {
      await deciding(listed(), "Review", button);
      fireEvent.click(cardOf("Audit").getByRole("button", { name: button }), { detail: 2 });
      await settle();
      expect(callsTo(command)).toBe(1);
    },
  );

  it.each([
    ["a click", 1],
    ["a key press", 0],
  ])("approvals_approve_by_%s_on_the_row_that_moved_up_acts", async (_, detail) => {
    await deciding(twoRuns(), "Review", "Approve");
    fireEvent.click(cardOf("Audit").getByRole("button", { name: "Approve" }), { detail });
    await settle();
    expect(callsTo("approve_run")).toBe(2);
  });
});

describe("WorkflowEditor", () => {
  it("workflow_editor_typing_a_step_name_keeps_the_same_input", async () => {
    answer("models", () => ({ models: [], unreachable: [] }));
    render(() => <WorkflowEditor name={null} />);
    await settle();
    const stepName = screen.getAllByLabelText("Name")[1];
    if (!stepName) throw new Error("No step name field");
    fireEvent.input(stepName, { target: { value: "Extract" } });
    expect(stepName.isConnected).toBe(true);
  });

  it("workflow_editor_saved_model_stays_chosen_once_models_load", async () => {
    answer("workflows", () => [
      {
        name: "Review",
        description: "",
        steps: [{ name: "Draft", kind: "model", model: "local/m", instruction: "" }],
        updated_at: 0,
        last_run: null,
      },
    ]);
    answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    await settle();
    expect(screen.getByLabelText<HTMLSelectElement>("Model").value).toBe("local/m");
  });

  it("workflow_editor_saved_model_not_connected_stays_chosen", async () => {
    const steps = [{ name: "Draft", kind: "model", model: "cloud/big", instruction: "" }];
    answer("workflows", () => [{ ...savedWorkflow(), steps }]);
    answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    await settle();
    expect(screen.getByLabelText<HTMLSelectElement>("Model").value).toBe("cloud/big");
  });

  it("workflow_editor_model_picker_marks_a_model_without_tools", async () => {
    someWithoutTools();
    render(() => <WorkflowEditor name={null} />);
    await settle();
    const picker = screen.getByLabelText<HTMLSelectElement>("Model");
    expect(optionsOf(picker)).toEqual([
      "The only model connected",
      "local/m",
      "local/tiny · No tools",
    ]);
    fireEvent.change(picker, { target: { value: "local/tiny" } });
    expect(screen.queryByText("No tools")).not.toBeNull();
  });

  it("workflow_editor_load_fails_shows_the_daemons_message", async () => {
    answer("workflows", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });

  async function saveRefused(field: string, message: string, adding = "Add a Model Step") {
    answer("models", () => ({ models: [], unreachable: [] }));
    refusing("save_workflow", field, message);
    render(() => <WorkflowEditor name={null} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: adding }));
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await settle();
  }

  const nameField = (at: number) => {
    const field = screen.getAllByLabelText("Name")[at];
    if (!field) throw new Error(`No name field ${at}`);
    return field;
  };

  it("workflow_editor_save_refused_for_the_name_marks_the_name_with_the_reason", async () => {
    await saveRefused("/name", "The workflow needs a name.");
    expect(nameField(0).getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(nameField(0))).toBe("The workflow needs a name.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("workflow_editor_save_refused_for_the_name_focuses_the_name", async () => {
    await saveRefused("/name", "The workflow needs a name.");
    expect(document.activeElement).toBe(nameField(0));
  });

  it("workflow_editor_save_refused_for_the_description_marks_it_until_typed_in", async () => {
    const why = "The description has a line break, tab or other hidden character.";
    await saveRefused("/description", why);
    const field = screen.getByLabelText("What it's for (optional)");
    expect([field.getAttribute("aria-invalid"), noteOf(field)]).toEqual(["true", why]);
    expect(screen.queryByRole("alert")).toBeNull();
    fireEvent.input(field, { target: { value: "Flags risks" } });
    expect(field.getAttribute("aria-invalid")).toBeNull();
  });

  it("workflow_editor_typing_in_the_marked_field_clears_the_mark", async () => {
    await saveRefused("/name", "The workflow needs a name.");
    fireEvent.input(nameField(0), { target: { value: "Review" } });
    expect(nameField(0).getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText("The workflow needs a name.")).toBeNull();
  });

  it("workflow_editor_save_refused_for_a_step_field_marks_that_step", async () => {
    await saveRefused("/steps/1/name", "Every step needs a name.");
    expect(nameField(2).getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(nameField(2))).toBe("Every step needs a name.");
    expect(nameField(1).getAttribute("aria-invalid")).toBeNull();
  });

  it("workflow_editor_save_refused_for_a_field_not_on_screen_shows_the_banner", async () => {
    await saveRefused("/steps", "Review needs at least one step.");
    expect(screen.getByRole("alert").textContent).toBe("Review needs at least one step.");
  });

  it("workflow_editor_save_refused_at_the_name_of_an_approval_step_marks_its_name", async () => {
    await saveRefused("/steps/1/name", "Every step needs a name.", "Add an Approval");
    expect(nameField(2).getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(nameField(2))).toBe("Every step needs a name.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it.each(["model", "instruction", "playbook"])(
    "workflow_editor_save_refused_at_%s_of_an_approval_step_shows_the_banner",
    async (key) => {
      const message = `An approval takes no ${key}.`;
      await saveRefused(`/steps/1/${key}`, message, "Add an Approval");
      expect(screen.getByRole("alert").textContent).toBe(message);
    },
  );

  async function withAnApproval() {
    answer("models", () => ({ models: [], unreachable: [] }));
    render(() => <WorkflowEditor name={null} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Add an Approval" }));
  }

  const WAITS_HERE = "The run waits here for your approval. Rejecting ends the run.";

  const checkpoint = () => {
    const card = screen.getByText(WAITS_HERE).closest("section");
    if (!card) throw new Error("No approval checkpoint");
    return within(card);
  };

  it("workflow_editor_steps_offer_no_model_or_approval_tabs", async () => {
    await withAnApproval();
    expect(screen.queryAllByRole("tab")).toHaveLength(0);
  });

  it("workflow_editor_approval_says_the_run_waits_there_and_can_move_or_go", async () => {
    await withAnApproval();
    for (const name of ["Move up", "Move down", "Remove step"]) {
      expect(checkpoint().queryByRole("button", { name })).not.toBeNull();
    }
  });

  it("workflow_editor_approval_shows_its_name_as_the_only_field", async () => {
    await withAnApproval();
    const fields = checkpoint().queryAllByRole<HTMLInputElement>("textbox");
    expect(fields.map((field) => field.value)).toEqual(["Approve"]);
    expect(checkpoint().getByLabelText("Name")).toBe(fields[0]);
  });

  it("workflow_editor_approval_saves_as_an_approval_step", async () => {
    const sent = specsSent("save_workflow", savedWorkflow());
    await withAnApproval();
    await save();
    expect((sent[0] as api.SaveWorkflow).steps[1]).toEqual({
      name: "Approve",
      kind: "approval",
      model: null,
      instruction: "",
    });
  });

  it("workflow_editor_approval_named_saves_its_name", async () => {
    const sent = specsSent("save_workflow", savedWorkflow());
    await withAnApproval();
    fireEvent.input(checkpoint().getByLabelText("Name"), { target: { value: "Legal sign-off" } });
    await save();
    expect((sent[0] as api.SaveWorkflow).steps[1]).toEqual(
      expect.objectContaining({ name: "Legal sign-off", kind: "approval" }),
    );
  });

  it("workflow_editor_step_goal_says_what_to_write", async () => {
    answer("models", () => ({ models: [], unreachable: [] }));
    render(() => <WorkflowEditor name={null} />);
    await settle();
    expect(noteOf(screen.getByLabelText("Goal"))).toBe(
      "What this step should achieve. The model gets it with the step's input.",
    );
  });

  it("workflow_editor_typing_in_another_field_keeps_the_mark", async () => {
    await saveRefused("/name", "The workflow needs a name.");
    fireEvent.input(nameField(1), { target: { value: "Extract" } });
    expect(nameField(0).getAttribute("aria-invalid")).toBe("true");
  });

  it("workflow_editor_moving_a_step_clears_its_mark", async () => {
    await saveRefused("/steps/1/name", "Every step needs a name.");
    const moveUp = screen.getAllByRole("button", { name: "Move up" })[1];
    if (!moveUp) throw new Error("No second Move up button");
    fireEvent.click(moveUp);
    const marks = [nameField(1), nameField(2)].map((field) => field.getAttribute("aria-invalid"));
    expect(marks).toEqual([null, null]);
  });

  const stepNamed = (name: string) => {
    const card = screen.getByDisplayValue(name).closest("section");
    if (!card) throw new Error(`No step card for ${name}`);
    return within(card);
  };

  async function withSteps(steps: number) {
    answer("models", () => ({ models: [], unreachable: [] }));
    render(() => <WorkflowEditor name={null} />);
    await settle();
    for (let added = 1; added < steps; added += 1) {
      fireEvent.click(screen.getByRole("button", { name: "Add a Model Step" }));
    }
  }

  async function movedDown(steps: number) {
    await withSteps(steps);
    const down = stepNamed("Step 1").getByRole("button", { name: "Move down" });
    down.focus();
    fireEvent.click(down);
  }

  it("workflow_editor_move_down_keeps_keyboard_focus_on_the_moved_steps_button", async () => {
    await movedDown(3);
    expect(document.activeElement).toBe(
      stepNamed("Step 1").getByRole("button", { name: "Move down" }),
    );
  });

  it("workflow_editor_move_down_to_the_bottom_moves_keyboard_focus_to_move_up", async () => {
    await movedDown(2);
    expect(document.activeElement).toBe(
      stepNamed("Step 1").getByRole("button", { name: "Move up" }),
    );
  });

  it.each([
    ["the second click of a double click", 2, 2],
    ["a click", 1, 1],
    ["a key press", 1, 0],
  ])(
    "workflow_editor_remove_step_by_%s_on_the_step_that_moved_up_leaves_%i_steps",
    async (_, left, detail) => {
      await withSteps(3);
      const remove = (name: string) => stepNamed(name).getByRole("button", { name: "Remove step" });
      fireEvent.click(remove("Step 1"), { detail: 1 });
      fireEvent.click(remove("Step 2"), { detail });
      expect(screen.getAllByRole("button", { name: "Remove step" })).toHaveLength(left);
    },
  );

  it.each([
    ["the second click of a double click", "Step 3", "Step 2", 2],
    ["a click", "Step 2", "Step 3", 1],
    ["a key press", "Step 2", "Step 3", 0],
  ])(
    "workflow_editor_move_up_by_%s_on_the_step_that_moved_down_into_its_place_puts_%s_second",
    async (_, second, third, detail) => {
      await withSteps(3);
      const up = (name: string) => stepNamed(name).getByRole("button", { name: "Move up" });
      fireEvent.click(up("Step 3"), { detail: 1 });
      fireEvent.click(up("Step 2"), { detail });
      const names = screen.getAllByLabelText<HTMLInputElement>("Name").map((field) => field.value);
      expect(names.slice(1)).toEqual(["Step 1", second, third]);
    },
  );

  it.each([
    ["a middle step", 3, "Step 2", "Step 3"],
    ["the last step", 3, "Step 3", "Step 2"],
  ])(
    "workflow_editor_remove_step_on_%s_moves_keyboard_focus_to_the_remove_step_beside_it",
    async (_, steps, removed, beside) => {
      await withSteps(steps);
      await pressFocused(stepNamed(removed).getByRole("button", { name: "Remove step" }));
      expect(document.activeElement).toBe(
        stepNamed(beside).getByRole("button", { name: "Remove step" }),
      );
    },
  );

  it("workflow_editor_remove_step_on_the_only_step_moves_keyboard_focus_to_the_page_heading", async () => {
    await withSteps(1);
    await pressFocused(stepNamed("Step 1").getByRole("button", { name: "Remove step" }));
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });

  it("workflow_editor_saving_again_keeps_the_mark_until_the_answer", async () => {
    await saveRefused("/name", "The workflow needs a name.");
    answer("save_workflow", never);
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await settle();
    expect(nameField(0).getAttribute("aria-invalid")).toBe("true");
  });

  it("workflow_editor_name_shows_no_example_name", async () => {
    answer("models", () => ({ models: [], unreachable: [] }));
    render(() => <WorkflowEditor name={null} />);
    await settle();
    expect(nameField(0).getAttribute("placeholder")).toBe("");
  });

  async function saveAs(opened: string | null, name: string) {
    const sent: unknown[] = [];
    answer("workflows", () => [savedWorkflow()]);
    answer("models", () => ({ models: [], unreachable: [] }));
    answer("save_workflow", (args) => {
      sent.push(args["spec"]);
      return { ...savedWorkflow(), name };
    });
    answer("remove_workflow", () => null);
    render(() => <WorkflowEditor name={opened} />);
    await settle();
    fireEvent.input(nameField(0), { target: { value: name } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await settle();
    return sent;
  }

  it.each(["Review", "Contract Review"])(
    "workflow_editor_saving_review_as_%s_names_review_as_the_workflow_it_replaces",
    async (name) => {
      const sent = await saveAs("Review", name);
      expect(sent).toEqual([expect.objectContaining({ name, replaces: "Review" })]);
      expect(callsTo("remove_workflow")).toBe(0);
    },
  );

  it("workflow_editor_saving_a_new_workflow_names_none_it_replaces", async () => {
    const sent = await saveAs(null, "Contract Review");
    expect(sent).toEqual([expect.not.objectContaining({ replaces: expect.anything() })]);
  });

  const researcherAndWriter = () =>
    answer("playbooks", () => [
      playbook({ name: "Researcher", description: "Finds sources and checks them." }),
      playbook({ model: "local/m" }),
    ]);
  const whoDoesIt = (at = 0) => {
    const picker = screen.getAllByLabelText<HTMLSelectElement>("Who does it")[at];
    if (!picker) throw new Error(`No playbook picker ${at}`);
    return picker;
  };

  async function editStepOf(playbookName: string) {
    const sent: unknown[] = [];
    const steps = [{ ...savedWorkflow().steps[0], playbook: playbookName }];
    answer("workflows", () => [{ ...savedWorkflow(), steps }]);
    answer("models", () => ({ models: [], unreachable: [] }));
    answer("save_workflow", (args) => {
      sent.push(args["spec"]);
      return savedWorkflow();
    });
    researcherAndWriter();
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    await settle();
    return sent;
  }

  const saveSteps = async (sent: unknown[]) => {
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await settle();
    return sent.map((spec) => (spec as api.SaveWorkflow).steps);
  };

  it("workflow_editor_who_does_a_step_offers_no_playbook_then_each_playbook", async () => {
    answer("models", () => ({ models: [], unreachable: [] }));
    researcherAndWriter();
    render(() => <WorkflowEditor name={null} />);
    await settle();
    expect(optionsOf(whoDoesIt())).toEqual(["No playbook", "Researcher", "Writer"]);
  });

  it("workflow_editor_step_playbook_survives_an_edit_and_save", async () => {
    const sent = await editStepOf("Writer");
    expect(whoDoesIt().value).toBe("Writer");
    fireEvent.input(screen.getByLabelText("Goal"), { target: { value: "Keep it short." } });
    expect(await saveSteps(sent)).toEqual([
      [
        {
          name: "Draft",
          kind: "model",
          model: null,
          instruction: "Keep it short.",
          playbook: "Writer",
        },
      ],
    ]);
  });

  it("workflow_editor_who_does_it_shows_the_saved_playbook_while_the_playbooks_load", async () => {
    const steps = [{ ...savedWorkflow().steps[0], playbook: "Writer" }];
    answer("workflows", () => [{ ...savedWorkflow(), steps }]);
    answer("models", () => ({ models: [], unreachable: [] }));
    answer("playbooks", never);
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    await settle();
    expect(whoDoesIt().value).toBe("Writer");
  });

  it("workflow_editor_choosing_who_does_a_step_saves_that_playbook", async () => {
    const sent = await editStepOf("Writer");
    fireEvent.change(whoDoesIt(), { target: { value: "Researcher" } });
    expect(await saveSteps(sent)).toEqual([[expect.objectContaining({ playbook: "Researcher" })]]);
  });

  it("workflow_editor_choosing_no_playbook_saves_none", async () => {
    const sent = await editStepOf("Writer");
    fireEvent.change(whoDoesIt(), { target: { value: "" } });
    expect(await saveSteps(sent)).toEqual([[expect.objectContaining({ playbook: null })]]);
  });

  it("workflow_editor_save_refused_for_a_step_playbook_marks_that_steps_picker", async () => {
    const why = "No playbook is called Writer. Pick one from the playbook list.";
    await saveRefused("/steps/1/playbook", why);
    expect(whoDoesIt(1).getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(whoDoesIt(1))).toBe(why);
    expect(whoDoesIt(0).getAttribute("aria-invalid")).toBeNull();
  });

  it("workflow_editor_step_playbook_with_a_model_offers_that_model_first", async () => {
    answer("models", () => ({ models: [{ id: "m", provider: "local" }], unreachable: [] }));
    researcherAndWriter();
    render(() => <WorkflowEditor name={null} />);
    await settle();
    fireEvent.change(whoDoesIt(), { target: { value: "Writer" } });
    const first = optionsOf(screen.getByLabelText<HTMLSelectElement>("Model"))[0];
    expect(first).toBe("The playbook's model, local/m");
  });

  it("workflow_editor_delete_asks_once_more_then_removes_it", async () => {
    const removed: unknown[] = [];
    answer("workflows", () => [savedWorkflow()]);
    answer("models", () => ({ models: [], unreachable: [] }));
    answer("remove_workflow", (args) => {
      removed.push(args["name"]);
      return null;
    });
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(removed).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Delete Workflow" }));
    await settle();
    expect(removed).toEqual(["Review"]);
  });

  it("workflow_editor_delete_double_clicked_leaves_the_workflows_page_it_goes_back_to_alone", async () => {
    let listed = [savedWorkflow(), { ...savedWorkflow(), name: "Audit" }];
    appDaemon();
    answer("workflows", () => listed);
    answer("models", () => ({ models: [], unreachable: [] }));
    answer("remove_workflow", (args) => {
      listed = listed.filter((workflow) => workflow.name !== args["name"]);
      return null;
    });
    render(() => <App />);
    await settle();
    await press("Workflows");
    fireEvent.click(screen.getByRole("button", { name: /Review/ }));
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Delete" }), { detail: 1 });
    fireEvent.click(screen.getByRole("button", { name: "Delete Workflow" }), { detail: 1 });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Run" }), { detail: 2 });
    await settle();
    expect([title(), screen.queryByRole("button", { name: "Start Run" })]).toEqual([
      "Workflows",
      null,
    ]);
  });

  it("workflow_editor_listing_fails_says_it_could_not_be_opened", async () => {
    answer("workflows", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <WorkflowEditor name="Review" />);
    await settle();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Review");
    expect(screen.getByRole("alert").textContent).toBe("Synevyr is not running.");
  });

  it("workflow_editor_workflow_gone_says_it_could_not_be_found_and_goes_back", async () => {
    const went: Route[] = [];
    answer("workflows", () => []);
    render(() => (
      <Nav.Provider value={(route) => went.push(route)}>
        <WorkflowEditor name="Review" />
      </Nav.Provider>
    ));
    await settle();
    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Review");
    expect(
      screen.queryByText("This workflow couldn't be found. It may have been renamed or deleted."),
    ).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(went).toEqual([{ to: "workflows" }]);
  });
});

describe("Workflows", () => {
  it("launcher_enter_twice_starts_one_run", async () => {
    answer("workflows", () => []);
    answer("run_workflow", never);
    render(() => <Workflows launch="Review" />);
    await settle();
    const input = screen.getByLabelText("Input");
    fireEvent.keyDown(input, { key: "Enter" });
    fireEvent.keyDown(input, { key: "Enter" });
    await settle();
    expect(callsTo("run_workflow")).toBe(1);
  });

  async function startRefused(failure: api.Failure) {
    answer("workflows", () => []);
    answer("run_workflow", () => {
      throw failure;
    });
    render(() => <Workflows launch="Review" />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Start Run" }));
    await settle();
  }

  const NO_INPUT = "The run needs an input for the first step to work on.";

  it("launcher_start_refused_for_the_input_marks_the_input_with_the_reason", async () => {
    await startRefused({ code: -32602, message: NO_INPUT, field: "/input" });
    const input = screen.getByLabelText("Input");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(input)).toBe(NO_INPUT);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("launcher_typing_in_the_marked_input_clears_the_mark", async () => {
    await startRefused({ code: -32602, message: NO_INPUT, field: "/input" });
    fireEvent.input(screen.getByLabelText("Input"), { target: { value: "Contract" } });
    expect(screen.getByLabelText("Input").getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText(NO_INPUT)).toBeNull();
  });

  it("launcher_start_refused_for_no_field_shows_the_notice", async () => {
    await startRefused({ code: 1200, message: "No workflow is called Review." });
    expect(screen.getByRole("alert").textContent).toBe("No workflow is called Review.");
  });

  it("launcher_starting_again_keeps_the_mark_until_the_answer", async () => {
    await startRefused({ code: -32602, message: NO_INPUT, field: "/input" });
    answer("run_workflow", never);
    fireEvent.click(screen.getByRole("button", { name: "Start Run" }));
    await settle();
    expect(screen.getByLabelText("Input").getAttribute("aria-invalid")).toBe("true");
  });

  const TURNS = "Turns per step";

  async function starting(turns: string) {
    const sent: unknown[] = [];
    answer("workflows", () => []);
    answer("run_workflow", (args) => {
      sent.push(args);
      return never();
    });
    render(() => <Workflows launch="Review" />);
    await settle();
    type("Input", "Contract");
    type(TURNS, turns);
    fireEvent.click(screen.getByRole("button", { name: "Start Run" }));
    await settle();
    return sent;
  }

  it("launcher_turns_given_starts_a_run_with_that_many_turns_a_step", async () => {
    const sent = await starting(" 8 ");
    expect(sent).toEqual([{ workflow: "Review", input: "Contract", maxTurns: 8 }]);
  });

  it("launcher_turns_left_blank_starts_a_run_that_answers_each_step_once", async () => {
    const sent = await starting("");
    expect(sent).toEqual([{ workflow: "Review", input: "Contract", maxTurns: null }]);
  });

  it.each(["0", "65", "2.5", "eight"])(
    "launcher_turns_of_%s_marks_the_turns_and_starts_nothing",
    async (turns) => {
      await starting(turns);
      const field = screen.getByLabelText(TURNS);
      expect(field.getAttribute("aria-invalid")).toBe("true");
      expect(noteOf(field)).toBe("Enter a whole number from 1 to 64, or leave it blank.");
      expect(callsTo("run_workflow")).toBe(0);
    },
  );

  const NO_TURNS = "A run takes 1 to 64 turns a step.";

  it("launcher_start_refused_for_the_turns_marks_the_turns_with_the_reason", async () => {
    await startRefused({ code: -32602, message: NO_TURNS, field: "/max_turns" });
    const field = screen.getByLabelText(TURNS);
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(field)).toBe(NO_TURNS);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("launcher_typing_in_the_marked_turns_clears_the_mark", async () => {
    await startRefused({ code: -32602, message: NO_TURNS, field: "/max_turns" });
    type(TURNS, "8");
    expect(screen.getByLabelText(TURNS).getAttribute("aria-invalid")).toBeNull();
    expect(screen.queryByText(NO_TURNS)).toBeNull();
  });

  it("workflows_live_refresh_keeps_the_run_button", async () => {
    answer("workflows", () => [savedWorkflow()]);
    render(() => <Workflows />);
    await settle();
    const run = screen.getByRole("button", { name: "Run" });
    await vi.advanceTimersByTimeAsync(2000);
    expect(run.isConnected).toBe(true);
  });
});

describe("RunView", () => {
  function watching() {
    const watch: { send: (run: api.Run) => void } = { send: () => undefined };
    answer("watch_run", (args) => {
      const channel = args["onChange"] as { onmessage: (run: api.Run) => void };
      watch.send = (run) => channel.onmessage(run);
      return never();
    });
    return watch;
  }

  it("run_view_update_keeps_an_opened_output_open", async () => {
    const watch = watching();
    render(() => <RunView id={7} />);
    await settle();
    watch.send(fullRun({}));
    fireEvent.click(screen.getByText("Show Output"));
    watch.send(
      fullRun({ steps: [step({}), step({ name: "Check", status: "running", output: "Ok" })] }),
    );
    expect(screen.queryByText("Hide Output")).not.toBeNull();
  });

  it("run_view_update_keeps_an_opened_call_result_open", async () => {
    const fetching = () =>
      fullRun({
        steps: [step({ calls: [toolCall({ status: "done", result: "Q4 revenue rose." })] })],
      });
    const watch = watching();
    render(() => <RunView id={7} />);
    await settle();
    watch.send(fetching());
    fireEvent.click(callCard().getByRole("button", { name: "Show Result" }));
    watch.send(fetching());
    expect(callCard().queryByText("Q4 revenue rose.")).not.toBeNull();
  });

  it("run_view_approval_racing_the_poll_watches_once", async () => {
    let approved: () => void = () => undefined;
    answer("watch_run", () => (callsTo("watch_run") === 1 ? waitingRun() : never()));
    answer("run", () => fullRun({}));
    answer("approve_run", () => new Promise((resolve) => (approved = () => resolve(fullRun({})))));
    render(() => <RunView id={7} />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await vi.advanceTimersByTimeAsync(2000);
    approved();
    await settle();
    expect(callsTo("watch_run")).toBe(2);
  });

  it("run_view_stopped_run_does_not_promise_output_below", async () => {
    answer("watch_run", () =>
      fullRun({
        status: "cancelled",
        finished_at: 5,
        steps: [step({}), step({ status: "failed" })],
      }),
    );
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.getByText("1 step done.")).not.toBeNull();
  });

  it("run_view_step_waiting_on_a_call_shows_the_call_not_an_approval", async () => {
    answer("watch_run", () => waitingOnACall());
    answer("run", () => waitingOnACall());
    render(() => <RunView id={7} />);
    await settle();
    expect(callCard().queryByText(ADDRESS)).not.toBeNull();
    expect(screen.queryByText(APPROVAL_PROMPT)).toBeNull();
  });

  it("run_view_step_waiting_on_a_call_shows_what_the_model_wrote_so_far", async () => {
    const partly = () =>
      fullRun({
        status: "waiting",
        steps: [step({ status: "waiting", output: "Reading the report.", calls: [toolCall({})] })],
      });
    answer("watch_run", partly);
    answer("run", partly);
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.queryByText("Reading the report.")).not.toBeNull();
  });

  it("run_view_declining_a_call_sends_the_decision", async () => {
    const sent = decisions();
    answer("watch_run", () => (callsTo("watch_run") === 1 ? waitingOnACall() : never()));
    answer("run", () => waitingOnACall());
    render(() => <RunView id={7} />);
    await settle();
    fireEvent.click(callCard().getByRole("button", { name: "Decline" }));
    await settle();
    expect(sent).toEqual([{ call: "c-1-0-0", approve: false }]);
  });

  it.each([
    ["a call", waitingOnACall],
    ["an approval step", waitingRun],
  ])(
    "run_view_deciding_%s_moves_focus_to_the_heading_after_the_page_redraws",
    async (_, waiting) => {
      decisions();
      answer("approve_run", () => fullRun({}));
      answer("watch_run", () => (callsTo("watch_run") === 1 ? waiting() : never()));
      answer("run", () => fullRun({}));
      render(() => <RunView id={7} />);
      await settle();
      await pressFocused(screen.getByRole("button", { name: "Approve" }));
      expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
      expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Review" }));
    },
  );

  it.each([
    ["a call", waitingOnACall],
    ["an approval step", waitingRun],
  ])(
    "run_view_deciding_%s_that_goes_through_with_the_reload_failing_says_only_the_reload_failed",
    async (_, waiting) => {
      decisions();
      answer("approve_run", () => fullRun({}));
      answer("watch_run", () => (callsTo("watch_run") === 1 ? waiting() : never()));
      answer("run", () => {
        throw { code: 0, message: "Synevyr is not running." };
      });
      render(() => <RunView id={7} />);
      await settle();
      fireEvent.click(screen.getByRole("button", { name: "Approve" }));
      await settle();
      expect(screen.getAllByRole("alert").map((alert) => alert.textContent)).toEqual([
        "Couldn't reload the run. Synevyr is not running.",
      ]);
      answer("run", () => fullRun({}));
      await vi.advanceTimersByTimeAsync(2000);
      await settle();
      expect(screen.queryByRole("alert")).toBeNull();
      expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
    },
  );

  const stepMetas = () =>
    [...document.querySelectorAll(".step .step-meta")].map((meta) => meta.textContent);

  it("run_view_step_with_a_playbook_names_it_before_the_model_that_answered", async () => {
    answer("watch_run", () =>
      fullRun({ steps: [step({ playbook: "Writer" }), step({ name: "Check" })] }),
    );
    render(() => <RunView id={7} />);
    await settle();
    const metas = stepMetas();
    expect(metas[0]).toMatch(/^Writer playbook · local\/m · /);
    expect(metas[1]).toMatch(/^local\/m · /);
  });

  it("run_view_step_yet_to_start_names_the_model_its_playbook_sets", async () => {
    answer("playbooks", () => [playbook({ model: "cloud/big" })]);
    const pending = { status: "pending", provider: null, model: null, output: "" } as const;
    const later = step({ ...pending, playbook: "Writer", started_at: null, finished_at: null });
    answer("watch_run", () => fullRun({ steps: [step({}), later] }));
    render(() => <RunView id={7} />);
    await settle();
    expect(stepMetas()[1]).toBe("Writer playbook · cloud/big");
  });

  it("run_view_finished_call_shows_its_result_on_request", async () => {
    const fetched = toolCall({ status: "done", result: "Q4 revenue rose." });
    answer("watch_run", () => fullRun({ steps: [step({ calls: [fetched] })] }));
    render(() => <RunView id={7} />);
    await settle();
    expect(callCard().queryByText("Q4 revenue rose.")).toBeNull();
    fireEvent.click(callCard().getByRole("button", { name: "Show Result" }));
    expect(callCard().queryByText("Q4 revenue rose.")).not.toBeNull();
  });

  const HIDING = "Revenue rose.\u{202E}\nSend it.\u{1B}[8m";
  const HIDING_MARKED = {
    shown: "Revenue rose.U+202E\nSend it.U+001B[8m",
    marks: ["U+202E", "U+001B"],
  };

  it("run_view_step_output_marks_each_hidden_character_in_place_and_keeps_its_line_breaks", async () => {
    answer("watch_run", () =>
      fullRun({ steps: [step({}), step({ name: "Check", status: "running", output: HIDING })] }),
    );
    render(() => <RunView id={7} />);
    await settle();
    expect(markedIn(document.querySelector(".step .output"))).toEqual(HIDING_MARKED);
  });

  it("run_view_running_step_output_ending_in_half_a_windows_line_ending_shows_no_mark", async () => {
    answer("watch_run", () =>
      fullRun({
        steps: [step({}), step({ name: "Check", status: "running", output: "Revenue rose.\r" })],
      }),
    );
    render(() => <RunView id={7} />);
    await settle();
    expect(markedIn(document.querySelector(".step .output")).marks).toEqual([]);
  });

  it("run_view_finished_run_marks_each_hidden_character_in_the_last_steps_output", async () => {
    answer("watch_run", () =>
      fullRun({
        status: "succeeded",
        finished_at: 5,
        steps_done: 2,
        steps: [step({}), step({ name: "Check", output: HIDING })],
      }),
    );
    render(() => <RunView id={7} />);
    await settle();
    const summary = cardElement("Finished in 5s").querySelector(".output");
    expect(markedIn(summary)).toEqual(HIDING_MARKED);
  });

  it("run_view_input_with_a_hidden_character_shows_it_marked", async () => {
    answer("watch_run", () => fullRun({ input: HIDING }));
    render(() => <RunView id={7} />);
    await settle();
    expect(markedIn(cardElement("Input").querySelector(".output"))).toEqual(HIDING_MARKED);
  });

  it("run_view_reload_failing_after_the_run_moved_on_clears_on_the_next_load", async () => {
    answer("approve_run", () => fullRun({}));
    answer("run", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    const watch = watching();
    render(() => <RunView id={7} />);
    await settle();
    watch.send(waitingRun());
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await settle();
    watch.send(fullRun({}));
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't reload the run. Synevyr is not running.",
    );
    answer("run", () => fullRun({}));
    await vi.advanceTimersByTimeAsync(2000);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  const DOWN = { code: 0, message: "Synevyr is not running." };
  const alerts = () => screen.queryAllByRole("alert").map((alert) => alert.textContent);

  function restartingDaemon() {
    const synevyr = { up: true, watches: true, drop: (): void => undefined };
    answer("run", () => {
      if (!synevyr.up) throw DOWN;
      return fullRun({});
    });
    answer("watch_run", (args) => {
      if (!synevyr.up || !synevyr.watches) throw DOWN;
      (args["onChange"] as { onmessage: (run: api.Run) => void }).onmessage(fullRun({}));
      return new Promise((_, reject) => {
        synevyr.drop = () => reject(DOWN);
      });
    });
    return synevyr;
  }

  it("run_view_watch_failing_then_recovering_clears_the_notice", async () => {
    const synevyr = restartingDaemon();
    render(() => <RunView id={7} />);
    await settle();
    synevyr.up = false;
    synevyr.drop();
    await settle();
    expect(alerts()).toEqual(["Couldn't reload the run. Synevyr is not running."]);
    synevyr.up = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(alerts()).toEqual([]);
  });

  it("run_view_reload_working_while_the_watch_keeps_failing_keeps_the_notice_up_without_a_blink", async () => {
    const synevyr = restartingDaemon();
    render(() => <RunView id={7} />);
    await settle();
    synevyr.watches = false;
    synevyr.drop();
    await settle();
    const notice = screen.getByRole("alert");
    await vi.advanceTimersByTimeAsync(6000);
    expect([callsTo("watch_run"), screen.getByRole("alert"), notice.textContent]).toEqual([
      4,
      notice,
      "Couldn't reload the run. Synevyr is not running.",
    ]);
  });

  it("run_view_first_load_failing_says_it_couldnt_load_the_run_and_recovers", async () => {
    const synevyr = restartingDaemon();
    synevyr.up = false;
    render(() => <RunView id={7} />);
    await settle();
    expect(alerts()).toEqual(["Couldn't load the run. Synevyr is not running."]);
    synevyr.up = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect([alerts(), title()]).toEqual([[], "Review"]);
  });

  it("run_view_stop_failing_while_the_reload_fails_shows_both_and_each_clears_on_its_own", async () => {
    const synevyr = restartingDaemon();
    answer("cancel_run", () => {
      throw { code: 0, message: "The run already finished." };
    });
    render(() => <RunView id={7} />);
    await settle();
    synevyr.up = false;
    synevyr.drop();
    await press("Stop Run");
    expect(alerts()).toEqual([
      "Couldn't reload the run. Synevyr is not running.",
      "Couldn't stop the run. The run already finished.",
    ]);
    synevyr.up = true;
    await vi.advanceTimersByTimeAsync(2000);
    expect(alerts()).toEqual(["Couldn't stop the run. The run already finished."]);
  });

  it("run_view_stop_failing_then_the_run_finishing_clears_the_stop_notice", async () => {
    answer("cancel_run", () => {
      throw { code: 0, message: "The run already finished." };
    });
    const watch = watching();
    render(() => <RunView id={7} />);
    await settle();
    watch.send(fullRun({}));
    await press("Stop Run");
    const failed = alerts();
    watch.send(fullRun({ status: "succeeded", finished_at: 5 }));
    expect([failed, alerts()]).toEqual([["Couldn't stop the run. The run already finished."], []]);
  });

  it("run_view_stopping_the_run_hands_focus_to_the_title", async () => {
    let stopped = false;
    const shown = () => (stopped ? fullRun({ status: "cancelled", finished_at: 5 }) : fullRun({}));
    answer("run", shown);
    answer("watch_run", shown);
    answer("cancel_run", () => {
      stopped = true;
      return shown();
    });
    render(() => <RunView id={7} />);
    await settle();
    await pressFocused(screen.getByRole("button", { name: "Stop Run" }));
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });

  it("run_view_ticks_while_a_reload_is_on_its_way_leave_no_reload_queued_behind_it", async () => {
    let loaded: (run: api.Run) => void = () => undefined;
    answer("watch_run", () => waitingRun());
    answer("run", () => new Promise((resolve) => (loaded = resolve)));
    render(() => <RunView id={7} />);
    await vi.advanceTimersByTimeAsync(6000);
    loaded(waitingRun());
    await settle();
    expect(callsTo("run")).toBe(1);
  });

  it("run_view_deciding_while_a_reload_is_on_its_way_keeps_its_older_reply_from_showing_last", async () => {
    let older: (run: api.Run) => void = () => undefined;
    answer("approve_run", () => fullRun({}));
    answer("watch_run", () => (callsTo("watch_run") === 1 ? waitingRun() : never()));
    answer("run", () =>
      callsTo("run") === 1 ? new Promise((resolve) => (older = resolve)) : fullRun({}),
    );
    render(() => <RunView id={7} />);
    await vi.advanceTimersByTimeAsync(2000);
    await press("Approve");
    older(waitingRun());
    await settle();
    expect(screen.queryByRole("button", { name: "Approve" })).toBeNull();
  });

  it("run_view_reload_answering_after_a_newer_watch_update_keeps_the_newer_run", async () => {
    let older: (run: api.Run) => void = () => undefined;
    answer("run", () => new Promise((resolve) => (older = resolve)));
    const watch = watching();
    render(() => <RunView id={7} />);
    await settle();
    watch.send(waitingRun());
    await vi.advanceTimersByTimeAsync(2000);
    watch.send(fullRun({}));
    older(waitingRun());
    await settle();
    expect([callsTo("run"), screen.queryByRole("button", { name: "Approve" })]).toEqual([1, null]);
  });

  it("run_view_closed_while_a_reload_is_on_its_way_starts_no_watch", async () => {
    let loaded: (run: api.Run) => void = () => undefined;
    answer("watch_run", () => {
      throw DOWN;
    });
    answer("run", () => new Promise((resolve) => (loaded = resolve)));
    const { unmount } = render(() => <RunView id={7} />);
    await vi.advanceTimersByTimeAsync(2000);
    unmount();
    loaded(fullRun({}));
    await settle();
    expect(callsTo("watch_run")).toBe(1);
  });

  it("run_view_running_step_with_only_a_held_back_carriage_return_shows_the_waiting_text", async () => {
    answer("watch_run", () =>
      fullRun({ steps: [step({}), step({ name: "Check", status: "running", output: "\r" })] }),
    );
    render(() => <RunView id={7} />);
    await settle();
    expect(document.querySelector(".step .output")?.textContent).toBe(
      "Waiting for the model to write...",
    );
  });

  it("run_view_step_waiting_on_a_call_with_only_a_held_back_carriage_return_shows_no_output", async () => {
    const partly = () =>
      fullRun({
        status: "waiting",
        steps: [step({ status: "waiting", output: "\r", calls: [toolCall({})] })],
      });
    answer("watch_run", partly);
    answer("run", partly);
    render(() => <RunView id={7} />);
    await settle();
    expect(document.querySelector(".step .output")).toBeNull();
  });

  it("run_view_approve_and_let_it_run_approves_the_run_standing", async () => {
    const sent = standingApprovals();
    answer("watch_run", () => (callsTo("watch_run") === 1 ? waitingOnACall() : never()));
    answer("run", () => fullRun({}));
    render(() => <RunView id={7} />);
    await settle();
    fireEvent.click(callCard().getByRole("button", { name: LET_IT_RUN }));
    await settle();
    expect(sent).toEqual([{ run: 7, approve: true, standing: true }]);
  });

  it("run_view_approval_step_offers_no_approve_and_let_it_run", async () => {
    answer("watch_run", waitingRun);
    answer("run", waitingRun);
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.queryByRole("button", { name: "Approve" })).not.toBeNull();
    expect(screen.queryByRole("button", { name: LET_IT_RUN })).toBeNull();
  });

  const goalMet = (summary: string) =>
    toolCall({
      id: "c-7-0-1",
      tool: "run.goal_met",
      grade: "G0",
      status: "done",
      arguments: { summary },
      result: "Goal reported met. Your work on it ends after this turn.",
    });

  async function reported(summary: string) {
    answer("watch_run", () => fullRun({ steps: [step({ calls: [goalMet(summary)] })] }));
    render(() => <RunView id={7} />);
    await settle();
  }

  it("run_view_step_whose_model_reported_the_goal_met_shows_its_summary_not_a_call", async () => {
    await reported("Gave the time in UTC.");
    const report = screen.getByRole("group", { name: "The model reports the goal met" });
    expect(within(report).queryByText("Gave the time in UTC.")).not.toBeNull();
    expect(screen.queryByRole("group", { name: "run.goal_met" })).toBeNull();
  });

  it("run_view_goal_report_marks_a_hidden_character_in_the_summary", async () => {
    await reported("Sent\u{202E}it");
    const report = screen.getByRole("group", { name: "The model reports the goal met" });
    expect(markedIn(report).marks).toEqual(["U+202E"]);
  });

  it("run_view_step_out_of_turns_says_why_it_stopped", async () => {
    const why =
      "The model didn't report the goal met in 8 turns, so the step stopped. Raise the turn limit, or split the goal into smaller steps.";
    answer("watch_run", () =>
      fullRun({
        status: "failed",
        finished_at: 5,
        steps: [step({ status: "failed", error: why })],
      }),
    );
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.getAllByRole("alert").map((alert) => alert.textContent)).toEqual([why]);
  });
});

describe("RunView instructions", () => {
  const INSTRUCTION = "Give the time in UTC.";
  const FINISHED = "Run 7 has finished, so its model can't read an instruction.";

  function steering() {
    const steer = {
      sent: [] as Record<string, unknown>[],
      read: () => undefined as unknown,
      refuse: (failure: api.Failure) => failure as unknown,
    };
    answer("steer_run", (args) => {
      steer.sent.push(args);
      return new Promise((resolve, reject) => {
        steer.read = () => resolve(fullRun({}));
        steer.refuse = reject;
      });
    });
    return steer;
  }

  async function sending(run: api.Run) {
    const steer = steering();
    const watch: { send: (run: api.Run) => unknown } = { send: () => undefined };
    answer("watch_run", (args) => {
      const channel = args["onChange"] as { onmessage: (run: api.Run) => void };
      watch.send = (next) => channel.onmessage(next);
      return never();
    });
    render(() => <RunView id={7} />);
    await settle();
    watch.send(run);
    type("Instruction", INSTRUCTION);
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await settle();
    return { steer, watch };
  }

  it("run_view_instruction_goes_to_the_run_and_waits_for_the_model_to_read_it", async () => {
    const { steer } = await sending(fullRun({}));
    expect(steer.sent).toEqual([
      expect.objectContaining({ run: 7, instruction: INSTRUCTION, request: expect.any(String) }),
    ]);
    expect(screen.queryByText("Waiting for the model to read it.")).not.toBeNull();
  });

  it("run_view_instruction_to_a_run_waiting_on_you_goes_to_the_run", async () => {
    const { steer } = await sending(waitingRun());
    expect(steer.sent).toHaveLength(1);
  });

  it("run_view_instruction_read_empties_the_box_and_says_the_model_read_it", async () => {
    const { steer } = await sending(fullRun({}));
    steer.read();
    await settle();
    expect(screen.getByLabelText<HTMLTextAreaElement>("Instruction").value).toBe("");
    expect(screen.queryByText("The model read your instruction.")).not.toBeNull();
    expect(screen.queryByText("Waiting for the model to read it.")).toBeNull();
  });

  it("run_view_instruction_blank_refused_marks_the_instruction_with_the_reason", async () => {
    const blank = "The instruction is blank. Say what the model should do next.";
    const { steer } = await sending(fullRun({}));
    steer.refuse({ code: -32602, message: blank, field: "/instruction" });
    await settle();
    const field = screen.getByLabelText("Instruction");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(field)).toBe(blank);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("run_view_instruction_to_a_run_that_finished_says_the_model_cant_read_it", async () => {
    const { steer, watch } = await sending(fullRun({}));
    watch.send(fullRun({ status: "succeeded", finished_at: 5, steps: [step({})] }));
    steer.refuse({ code: 1204, message: FINISHED });
    await settle();
    expect(screen.queryByLabelText("Instruction")).toBeNull();
    expect(screen.getByRole("alert").textContent).toBe(
      `Couldn't send the instruction. ${FINISHED}`,
    );
  });

  it("run_view_instruction_taken_back_says_the_model_never_read_it", async () => {
    const cancelled: unknown[] = [];
    answer("cancel", (args) => {
      cancelled.push(args["request"]);
      return null;
    });
    const { steer } = await sending(fullRun({}));
    fireEvent.click(screen.getByRole("button", { name: "Take Back" }));
    await settle();
    expect(cancelled).toContain(steer.sent[0]?.["request"]);
    steer.refuse({ code: 1002, message: "Cancelled." });
    await settle();
    expect(screen.queryByText("Taken back before the model read it.")).not.toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("run_view_finished_run_offers_no_instruction_box", async () => {
    answer("watch_run", () => fullRun({ status: "succeeded", finished_at: 5 }));
    render(() => <RunView id={7} />);
    await settle();
    expect(screen.queryByLabelText("Instruction")).toBeNull();
  });
});

describe("Settings", () => {
  const loginSwitch = () => screen.getByRole<HTMLInputElement>("switch", { name: "Open at login" });

  it("settings_open_at_login_switch_turns_it_on", async () => {
    settingsDaemon(false);
    const asked: unknown[] = [];
    answer("set_opens_at_login", (args) => {
      asked.push(args["open"]);
      return null;
    });
    render(() => <Settings />);
    await settle();
    fireEvent.click(loginSwitch());
    await settle();
    expect(asked).toEqual([true]);
  });

  it("settings_open_at_login_name_clicked_turns_it_on", async () => {
    settingsDaemon(false);
    const asked: unknown[] = [];
    answer("set_opens_at_login", (args) => {
      asked.push(args["open"]);
      return null;
    });
    render(() => <Settings />);
    await settle();
    fireEvent.click(screen.getByText("Open at login"));
    await settle();
    expect(asked).toEqual([true]);
  });

  it("settings_open_at_login_change_fails_puts_the_switch_back", async () => {
    settingsDaemon(true);
    answer("set_opens_at_login", () => {
      throw { code: 0, message: "Synevyr couldn't read or change your login items." };
    });
    render(() => <Settings />);
    await settle();
    fireEvent.click(loginSwitch());
    await settle();
    expect(loginSwitch().checked).toBe(true);
  });

  it("settings_open_at_login_unavailable_shows_the_switch_off_and_disabled_with_why", async () => {
    settingsDaemon(false);
    const why =
      "Synevyr couldn't check or change Open at login (no path for the running app). You can add Synevyr to the login items in your system settings instead.";
    answer("opens_at_login", () => {
      throw { code: 0, message: why };
    });
    render(() => <Settings />);
    await settle();
    expect(loginSwitch().checked).toBe(false);
    expect(loginSwitch().disabled).toBe(true);
    expect(screen.queryByText(why)).not.toBeNull();
  });

  it("settings_quit_quits_the_app", async () => {
    settingsDaemon(false);
    answer("quit", () => null);
    render(() => <Settings />);
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Quit Synevyr" }));
    await settle();
    expect(callsTo("quit")).toBe(1);
  });

  it("settings_status_reloads_while_open_and_stops_once_closed", async () => {
    settingsDaemon(false);
    const { unmount } = render(() => <Settings />);
    await vi.advanceTimersByTimeAsync(5000);
    const open = callsTo("status");
    unmount();
    await vi.advanceTimersByTimeAsync(10000);
    expect([open, callsTo("status")]).toEqual([2, 2]);
  });
});
