import { cleanup, fireEvent, render, screen, within } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  answer,
  callsTo,
  cardElement,
  cardOf,
  markedIn,
  noteOf,
  press,
  pressFocused,
  refusing,
  resetDaemon,
  settle,
  title,
  type,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const CANCELLED = { code: 1002, message: "The request was cancelled." };

function tool(name: string): api.Tool {
  return {
    name,
    description: "Reads a file from a shared folder. Give it the file's path.",
    grade: "G3",
    floor: "G0",
    input_schema: {},
    integration: name.split(".")[0] ?? "",
  };
}

function integration(change: Partial<api.Integration>): api.Integration {
  return {
    name: "files",
    kind: "stdio",
    display: "files-server",
    tools: [tool("files.read"), tool("files.write")],
    last_error: null,
    ...change,
  };
}

function held<T>() {
  let release: (value: T) => void = () => undefined;
  let refuse: (reason: unknown) => void = () => undefined;
  const promise = new Promise<T>((resolve, reject) => {
    release = resolve;
    refuse = reject;
  });
  return { promise, release, refuse };
}

const stageOf = (args: Record<string, unknown>) =>
  args["onStage"] as { onmessage: (stage: api.IntegrationStage) => void };

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("runs", () => []);
  answer("providers", () => []);
  answer("playbooks", () => []);
  answer("tools", () => []);
  answer("cancel", () => null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const openIntegrations = async (added: api.Integration[]) => {
  answer("integrations", () => added);
  render(() => <App />);
  await settle();
  await press("Integrations");
};

const marksOf = (label: string) =>
  within(screen.getByRole("group", { name: label }))
    .getAllByRole("img")
    .map((mark) => mark.getAttribute("aria-label"));

describe("Integrations", () => {
  it("integrations_card_shows_where_its_server_runs_and_how_many_tools_it_offers", async () => {
    await openIntegrations([integration({})]);
    const card = cardOf("files");
    expect(card.queryByText("A program on this machine")).not.toBeNull();
    expect(card.queryByText("files-server")).not.toBeNull();
    expect(card.queryByText("2 tools")).not.toBeNull();
  });

  it("integrations_card_of_a_remote_server_names_its_host", async () => {
    await openIntegrations([integration({ name: "web", kind: "http", display: "mcp.acme.com" })]);
    expect(cardOf("web").queryByText("A server at an address")).not.toBeNull();
    expect(cardOf("web").queryByText("mcp.acme.com")).not.toBeNull();
  });

  it("integrations_card_of_a_server_that_last_failed_says_why", async () => {
    await openIntegrations([integration({ last_error: "files-server exited with status 1." })]);
    expect(cardOf("files").getByRole("alert").textContent).toBe(
      "Its last connection failed. files-server exited with status 1.",
    );
  });

  it("integrations_none_added_says_no_integrations_yet", async () => {
    await openIntegrations([]);
    expect(screen.queryByRole("heading", { name: "No integrations yet" })).not.toBeNull();
  });

  it("integrations_listing_fails_says_what_could_not_be_loaded", async () => {
    answer("integrations", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    render(() => <App />);
    await settle();
    await press("Integrations");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't load the integrations. Synevyr is not running.",
    );
  });

  it("integrations_apps_tab_shows_remote_connect_and_hides_add_integration", async () => {
    const off = { on: false, online: false, models: false, peers: [], pairings: [] };
    answer("remote_connect", () => off);
    await openIntegrations([]);
    fireEvent.click(screen.getByRole("tab", { name: "Apps" }));
    await settle();
    expect(screen.queryByRole("heading", { name: "Remote Connect" })).not.toBeNull();
    expect(
      screen.queryByRole("heading", { name: "More App Integrations Coming Soon!" }),
    ).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Add Integration" })).toBeNull();
  });

  it("integrations_open_shows_the_integrations_page", async () => {
    await openIntegrations([integration({})]);
    fireEvent.click(cardOf("files").getByRole("button", { name: "Open" }));
    await settle();
    expect(title()).toBe("files");
  });
});

describe("New Integration", () => {
  const openForm = async () => {
    await openIntegrations([]);
    await press("Add Integration");
  };

  function adding() {
    const sent: Record<string, unknown>[] = [];
    answer("add_integration", (args) => {
      sent.push(args);
      return integration({});
    });
    return sent;
  }

  const addVariable = (at: number, name: string, value: string) => {
    fireEvent.click(screen.getByRole("button", { name: "Add Variable" }));
    type(`Variable ${at} name`, name);
    type(`Variable ${at} value`, value);
  };

  it("new_integration_of_a_local_program_sends_its_program_arguments_and_variables", async () => {
    const sent = adding();
    await openForm();
    type("Name", "tracker");
    type("Program", "npx");
    type("Arguments (optional)", "-y\n@acme/tracker-mcp\n");
    addVariable(1, "TRACKER_TOKEN", "");
    addVariable(2, "TRACKER_SITE", "acme");
    addVariable(3, "", "");
    await press("Add");
    expect(sent.map((args) => args["integration"])).toEqual([
      {
        name: "tracker",
        server: {
          kind: "stdio",
          command: "npx",
          args: ["-y", "@acme/tracker-mcp"],
          env: [
            { name: "TRACKER_TOKEN", value: null },
            { name: "TRACKER_SITE", value: "acme" },
          ],
        },
      },
    ]);
    expect(typeof sent[0]?.["request"]).toBe("string");
  });

  it("new_integration_sends_a_variable_name_holding_an_equals_sign_whole", async () => {
    const sent = adding();
    await openForm();
    type("Name", "tracker");
    type("Program", "npx");
    addVariable(1, "A=B", "c");
    await press("Add");
    const server = sent[0]?.["integration"] as { server: { env: unknown } } | undefined;
    expect(server?.server.env).toEqual([{ name: "A=B", value: "c" }]);
  });

  it("new_integration_of_a_remote_server_sends_its_address_and_key", async () => {
    const sent = adding();
    await openForm();
    type("Name", "web");
    fireEvent.change(screen.getByLabelText("Server"), { target: { value: "http" } });
    type("Address", "https://mcp.acme.com/mcp");
    type("Key (optional)", "k-1");
    await press("Add");
    expect(sent.map((args) => args["integration"])).toEqual([
      { name: "web", server: { kind: "http", url: "https://mcp.acme.com/mcp", key: "k-1" } },
    ]);
  });

  it("new_integration_of_a_remote_server_without_a_key_sends_none", async () => {
    const sent = adding();
    await openForm();
    type("Name", "web");
    fireEvent.change(screen.getByLabelText("Server"), { target: { value: "http" } });
    type("Address", "https://mcp.acme.com/mcp");
    await press("Add");
    expect(sent.map((args) => args["integration"])).toEqual([
      { name: "web", server: { kind: "http", url: "https://mcp.acme.com/mcp", key: null } },
    ]);
  });

  it("new_integration_key_is_hidden_as_it_is_typed", async () => {
    await openForm();
    fireEvent.change(screen.getByLabelText("Server"), { target: { value: "http" } });
    expect(screen.getByLabelText<HTMLInputElement>("Key (optional)").type).toBe("password");
  });

  it("new_integration_added_goes_back_to_the_integrations", async () => {
    adding();
    await openForm();
    type("Name", "files");
    type("Program", "files-server");
    await press("Add");
    expect(title()).toBe("Integrations");
  });

  it("new_integration_shows_each_stage_as_the_daemon_reaches_it", async () => {
    const answered = held<api.Integration>();
    let stages = stageOf({});
    answer("add_integration", (args) => {
      stages = stageOf(args);
      return answered.promise;
    });
    await openForm();
    type("Name", "files");
    type("Program", "files-server");
    await press("Add");
    expect(marksOf("Adding files")).toEqual(["Working", "Not started"]);
    stages.onmessage("listing");
    await settle();
    expect(marksOf("Adding files")).toEqual(["Done", "Working"]);
    expect(screen.queryByText("Listing its tools")).not.toBeNull();
    answered.release(integration({}));
    await settle();
    expect(title()).toBe("Integrations");
  });

  it("new_integration_add_turns_into_cancel_and_keeps_focus_on_the_button", async () => {
    answer("add_integration", () => held<api.Integration>().promise);
    await openForm();
    type("Name", "files");
    type("Program", "files-server");
    const button = screen.getByRole("button", { name: "Add" });
    button.focus();
    fireEvent.click(button);
    await settle();
    expect(document.activeElement).toBe(button);
    expect(button.textContent).toBe("Cancel");
  });

  it("new_integration_cancel_stops_the_add_quietly_and_keeps_the_form", async () => {
    const answered = held<api.Integration>();
    const sent: unknown[] = [];
    const cancelled: unknown[] = [];
    answer("add_integration", (args) => {
      sent.push(args["request"]);
      return answered.promise;
    });
    answer("cancel", (args) => {
      cancelled.push(args["request"]);
      answered.refuse(CANCELLED);
      return null;
    });
    await openForm();
    type("Name", "files");
    type("Program", "files-server");
    await press("Add");
    await press("Cancel");
    expect(cancelled).toEqual(sent);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("group", { name: "Adding files" })).toBeNull();
    expect(screen.getByLabelText<HTMLInputElement>("Program").value).toBe("files-server");
    expect(title()).toBe("New Integration");
  });

  async function addRefused(field: string | undefined, message: string) {
    refusing("add_integration", field, message);
    await openForm();
    type("Name", "files");
    type("Program", "files-server");
    addVariable(1, "TRACKER_TOKEN", "");
    await press("Add");
  }

  it.each([
    ["/name", "Name"],
    ["/server/command", "Program"],
  ])("new_integration_refused_at_%s_marks_%s_with_the_reason", async (field, label) => {
    await addRefused(field, "That can't be added.");
    const marked = screen.getByLabelText(label);
    expect(marked.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(marked)).toBe("That can't be added.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it.each([
    ["/name", "Name"],
    ["/server/env/TRACKER_TOKEN", "Variable 1 name"],
  ])("new_integration_refused_at_%s_again_moves_focus_to_%s_again", async (field, label) => {
    await addRefused(field, "That can't be added.");
    await pressFocused(screen.getByRole("button", { name: "Add" }));
    expect(document.activeElement).toBe(screen.getByLabelText(label));
  });

  const variablesGroup = () => screen.getByRole("group", { name: "Variables (optional)" });

  it("new_integration_refused_at_the_variables_as_a_whole_marks_every_name", async () => {
    await addRefused("/server/env", "The variables can't be used.");
    expect(noteOf(variablesGroup())).toBe("The variables can't be used.");
    expect(screen.getByLabelText("Variable 1 name").getAttribute("aria-invalid")).toBe("true");
  });

  async function addRefusedAtVariable(variable: string, field: string) {
    refusing("add_integration", field, `${variable} isn't set in your shell.`);
    await openForm();
    type("Name", "files");
    type("Program", "files-server");
    addVariable(1, "MODE", "dev");
    addVariable(2, ` ${variable} `, "");
    await press("Add");
  }

  it.each([
    ["TRACKER_TOKEN", "/server/env/TRACKER_TOKEN"],
    ["a/b~c", "/server/env/a~1b~0c"],
  ])("new_integration_refused_at_variable_%s_marks_only_its_name", async (variable, field) => {
    await addRefusedAtVariable(variable, field);
    const marked = screen.getByLabelText("Variable 2 name");
    expect(marked.getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(marked);
    expect(screen.getByLabelText("Variable 1 name").getAttribute("aria-invalid")).toBeNull();
    expect(noteOf(variablesGroup())).toBe(`${variable} isn't set in your shell.`);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("new_integration_editing_the_variables_clears_a_variable_s_mark", async () => {
    await addRefusedAtVariable("TRACKER_TOKEN", "/server/env/TRACKER_TOKEN");
    type("Variable 2 value", "token-abcdefgh");
    expect(screen.getByLabelText("Variable 2 name").getAttribute("aria-invalid")).toBeNull();
    expect(noteOf(variablesGroup())).not.toBe("TRACKER_TOKEN isn't set in your shell.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("new_integration_refused_at_a_variable_no_row_names_says_so_above_the_form", async () => {
    await addRefusedAtVariable("TRACKER_TOKEN", "/server/env/OTHER_TOKEN");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't add the integration. TRACKER_TOKEN isn't set in your shell.",
    );
    expect(screen.getByLabelText("Variable 2 name").getAttribute("aria-invalid")).toBeNull();
  });

  it.each([
    ["/server/url", "Address"],
    ["/server/key", "Key (optional)"],
  ])("new_integration_of_a_remote_server_refused_at_%s_marks_%s", async (field, label) => {
    answer("add_integration", () => {
      throw { code: 1502, message: "The server turned the key away.", field };
    });
    await openForm();
    type("Name", "web");
    fireEvent.change(screen.getByLabelText("Server"), { target: { value: "http" } });
    type("Address", "https://mcp.acme.com/mcp");
    await press("Add");
    expect(noteOf(screen.getByLabelText(label))).toBe("The server turned the key away.");
  });

  it("new_integration_refused_for_no_field_on_screen_says_what_could_not_be_done", async () => {
    await addRefused(undefined, "Two of its tools would share the name files.read.");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't add the integration. Two of its tools would share the name files.read.",
    );
  });

  it("new_integration_typing_in_the_marked_field_clears_the_mark", async () => {
    await addRefused("/server/command", "No program called files-server is on your PATH.");
    type("Program", "/opt/files/bin/files-server");
    expect(screen.getByLabelText("Program").getAttribute("aria-invalid")).toBeNull();
  });

  it("new_integration_choose_file_puts_the_chosen_program_in_the_program_field", async () => {
    answer("pick_program", () => "/opt/homebrew/bin/npx");
    await openForm();
    await press("Choose File");
    expect(screen.getByLabelText<HTMLInputElement>("Program").value).toBe("/opt/homebrew/bin/npx");
  });

  it("new_integration_choose_file_closed_leaves_the_program_as_it_was", async () => {
    answer("pick_program", () => null);
    await openForm();
    type("Program", "npx");
    await press("Choose File");
    expect(screen.getByLabelText<HTMLInputElement>("Program").value).toBe("npx");
  });

  it("new_integration_picker_that_fails_says_so_on_the_program_field", async () => {
    const why =
      "Synevyr couldn't open the file picker (no display). Type the program's full path instead.";
    answer("pick_program", () => {
      throw { code: -1, message: why, field: "/server/command" };
    });
    await openForm();
    await press("Choose File");
    expect(noteOf(screen.getByLabelText("Program"))).toBe(why);
  });
});

describe("Integration page", () => {
  const openPage = async (shown: api.Integration) => {
    await openIntegrations([shown]);
    fireEvent.click(cardOf(shown.name).getByRole("button", { name: "Open" }));
    await settle();
  };

  const toolsTab = () => screen.getByRole("tab", { name: /^Tools/ });

  const openServerTab = async (shown: api.Integration) => {
    await openPage(shown);
    fireEvent.click(screen.getByRole("tab", { name: "Server" }));
    await settle();
  };

  it("integration_page_lists_each_tool_with_a_plain_line_and_its_grade", async () => {
    await openPage(integration({}));
    const tools = cardOf("Tools");
    expect(tools.queryByText("files.read")).not.toBeNull();
    expect(tools.queryByText("files.write")).not.toBeNull();
    expect(tools.getAllByText("Reads a file from a shared folder.")).toHaveLength(2);
    expect(tools.getAllByText("G3")).toHaveLength(2);
  });

  it("integration_page_opens_on_the_tools_tab_with_their_count", async () => {
    await openPage(integration({}));
    expect(toolsTab().getAttribute("aria-selected")).toBe("true");
    expect(within(toolsTab()).queryByText("2")).not.toBeNull();
  });

  it("integration_page_without_tools_says_no_tools_yet", async () => {
    await openPage(integration({ tools: [] }));
    expect(screen.queryByRole("heading", { name: "No tools yet" })).not.toBeNull();
  });

  it("integration_page_whose_server_last_failed_says_why", async () => {
    await openPage(integration({ last_error: "files-server exited with status 1." }));
    expect(screen.getByRole("alert").textContent).toBe(
      "Its last connection failed. files-server exited with status 1.",
    );
  });

  it("integration_page_server_tab_shows_where_it_runs", async () => {
    await openServerTab(integration({}));
    const server = cardOf("Server");
    expect(server.queryByText("A program on this machine")).not.toBeNull();
    expect(server.queryByText("files-server")).not.toBeNull();
  });

  it("integration_refresh_shows_each_stage_and_then_the_tools_offered_now", async () => {
    const answered = held<api.Integration>();
    const sent: Record<string, unknown>[] = [];
    let stages = stageOf({});
    answer("refresh_integration", (args) => {
      sent.push(args);
      stages = stageOf(args);
      return answered.promise;
    });
    await openServerTab(integration({ last_error: "files-server exited with status 1." }));
    await press("Refresh");
    expect(sent.map((args) => args["name"])).toEqual(["files"]);
    stages.onmessage("connecting");
    await settle();
    expect(marksOf("Refreshing files")).toEqual(["Working", "Not started"]);
    answered.release(integration({ tools: [tool("files.read")] }));
    await settle();
    expect(screen.queryByRole("group", { name: "Refreshing files" })).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(within(toolsTab()).queryByText("1")).not.toBeNull();
  });

  it("integration_refresh_turns_into_cancel_and_back_keeping_focus_on_the_control", async () => {
    const answered = held<api.Integration>();
    answer("refresh_integration", () => answered.promise);
    await openServerTab(integration({}));
    await pressFocused(screen.getByRole("button", { name: "Refresh" }));
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Cancel" }));
    answered.release(integration({}));
    await settle();
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Refresh" }));
  });

  it("integration_second_click_of_a_double_click_on_refresh_does_not_cancel_it", async () => {
    answer("refresh_integration", () => held<api.Integration>().promise);
    await openServerTab(integration({}));
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }), { detail: 1 });
    await settle();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }), { detail: 2 });
    await settle();
    expect(callsTo("cancel")).toBe(0);
  });

  it("integration_refresh_running_hides_the_last_failure", async () => {
    answer("refresh_integration", () => held<api.Integration>().promise);
    await openServerTab(integration({ last_error: "files-server exited with status 1." }));
    await press("Refresh");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("integration_refresh_cancelled_shows_the_last_failure_again", async () => {
    const answered = held<api.Integration>();
    answer("refresh_integration", () => answered.promise);
    answer("cancel", () => {
      answered.refuse(CANCELLED);
      return null;
    });
    await openServerTab(integration({ last_error: "files-server exited with status 1." }));
    await press("Refresh");
    await press("Cancel");
    expect(screen.getByRole("alert").textContent).toBe(
      "Its last connection failed. files-server exited with status 1.",
    );
  });

  it("integration_refresh_cancel_stops_it_quietly", async () => {
    const answered = held<api.Integration>();
    answer("refresh_integration", () => answered.promise);
    answer("cancel", () => {
      answered.refuse(CANCELLED);
      return null;
    });
    await openServerTab(integration({}));
    await press("Refresh");
    await press("Cancel");
    expect(callsTo("cancel")).toBe(1);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByRole("button", { name: "Refresh" })).not.toBeNull();
  });

  it("integration_refresh_that_fails_says_what_could_not_be_done", async () => {
    answer("refresh_integration", () => {
      throw { code: 1502, message: "files-server exited with status 1." };
    });
    await openServerTab(integration({}));
    await press("Refresh");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't refresh files. files-server exited with status 1.",
    );
  });

  it("integration_refresh_that_fails_shows_that_failure_in_place_of_the_last_one", async () => {
    answer("refresh_integration", () => {
      throw { code: 1502, message: "files-server exited with status 2." };
    });
    await openServerTab(integration({ last_error: "files-server exited with status 1." }));
    await press("Refresh");
    expect(screen.getAllByRole("alert").map((alert) => alert.textContent)).toEqual([
      "Couldn't refresh files. files-server exited with status 2.",
    ]);
  });

  const HELD = "Delete waits until the refresh ends.";
  const deleteButton = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });

  it("integration_refresh_running_holds_delete_and_says_why", async () => {
    const answered = held<api.Integration>();
    answer("refresh_integration", () => answered.promise);
    await openServerTab(integration({}));
    await press("Refresh");
    expect(deleteButton("Delete").disabled).toBe(true);
    expect(noteOf(deleteButton("Delete"))).toBe(HELD);
    answered.release(integration({}));
    await settle();
    expect(deleteButton("Delete").disabled).toBe(false);
    expect(screen.queryByText(HELD)).toBeNull();
  });

  it("integration_refresh_started_while_delete_asks_again_holds_the_delete", async () => {
    answer("refresh_integration", () => held<api.Integration>().promise);
    await openServerTab(integration({}));
    await press("Delete");
    await press("Refresh");
    expect(deleteButton("Delete Integration").disabled).toBe(true);
    expect(noteOf(deleteButton("Delete Integration"))).toBe(HELD);
  });

  const removeIt = async () => {
    await press("Delete");
    await press("Delete Integration");
  };

  it("integration_remove_confirmed_removes_it_and_goes_back_to_the_integrations", async () => {
    const removed: unknown[] = [];
    answer("remove_integration", (args) => {
      removed.push(args["name"]);
      return null;
    });
    await openServerTab(integration({}));
    await removeIt();
    expect(removed).toEqual(["files"]);
    expect(title()).toBe("Integrations");
  });

  it("integration_remove_refused_as_in_use_names_the_playbooks", async () => {
    const why = "files offers tools to Writer. Take them out of those playbooks, then remove it.";
    answer("remove_integration", () => {
      throw { code: 1504, message: why, field: "/name" };
    });
    await openServerTab(integration({}));
    await removeIt();
    expect(screen.getByRole("alert").textContent).toBe(`Couldn't remove files. ${why}`);
    expect(title()).toBe("files");
  });

  it("integration_gone_says_it_could_not_be_found", async () => {
    await openIntegrations([integration({})]);
    answer("integrations", () => []);
    fireEvent.click(cardOf("files").getByRole("button", { name: "Open" }));
    await settle();
    const lead = "This integration couldn't be found. It may have been renamed or deleted.";
    expect(screen.queryByText(lead)).not.toBeNull();
  });
});

describe("Integrations hidden characters", () => {
  const NAME = "fi\u{202E}les";
  const SHOWN = "fiU+202Eles";

  const openPage = async (shown: api.Integration, name: string) => {
    await openIntegrations([shown]);
    fireEvent.click(cardOf(name).getByRole("button", { name: "Open" }));
    await settle();
  };

  const refreshing = async () => {
    await openPage(integration({ name: NAME }), SHOWN);
    fireEvent.click(screen.getByRole("tab", { name: "Server" }));
    await settle();
    await press("Refresh");
  };

  it("integrations_card_name_with_a_hidden_character_shows_it_marked", async () => {
    await openIntegrations([integration({ name: NAME })]);
    expect(markedIn(screen.getByRole("heading", { name: SHOWN })).marks).toEqual(["U+202E"]);
  });

  it("integrations_card_server_text_with_a_hidden_character_shows_it_marked", async () => {
    const shown = integration({ display: "files-\u{202E}server", last_error: "Gone \u{202E}now." });
    await openIntegrations([shown]);
    expect(markedIn(cardElement("files")).marks).toEqual(["U+202E", "U+202E"]);
  });

  it("integration_page_name_with_a_hidden_character_shows_it_marked_in_the_heading", async () => {
    await openPage(integration({ name: NAME }), SHOWN);
    expect(markedIn(screen.getByRole("heading", { level: 1 })).marks).toEqual(["U+202E"]);
  });

  it("integration_page_tool_name_and_line_with_a_hidden_character_show_it_marked", async () => {
    const disguised = { ...tool("files.\u{202E}etirw"), description: "Writes \u{202E}a file." };
    await openPage(integration({ tools: [disguised] }), "files");
    expect(markedIn(cardElement("Tools")).marks).toEqual(["U+202E", "U+202E"]);
  });

  it("integration_page_refreshing_a_name_with_a_hidden_character_spells_it_in_the_stages_label", async () => {
    answer("refresh_integration", () => held<api.Integration>().promise);
    await refreshing();
    expect(screen.queryByRole("group", { name: `Refreshing ${SHOWN}` })).not.toBeNull();
  });

  it("integration_page_refresh_failing_names_it_with_its_hidden_character_marked", async () => {
    answer("refresh_integration", () => {
      throw { code: 0, message: "Synevyr is not running." };
    });
    await refreshing();
    expect(markedIn(screen.getByRole("alert")).marks).toEqual(["U+202E"]);
  });
});
