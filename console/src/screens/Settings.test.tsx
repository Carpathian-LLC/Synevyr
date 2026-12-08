import { cleanup, render } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  answer,
  callsTo,
  cardElement,
  cardOf,
  press,
  resetDaemon,
  settingsDaemon,
  settle,
} from "../test-support";
import { Settings } from "./Settings";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const CANT_OPEN =
  "Synevyr couldn't open /Users/sam/Library/Application Support/ai.Carpathian.Synevyr in your file manager (no file manager is set). Open that folder yourself.";

const refuseToOpen = () =>
  answer("open_logs_folder", () => {
    throw { code: 0, message: CANT_OPEN };
  });

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  settingsDaemon(false);
  answer("open_logs_folder", () => null);
  render(() => <Settings />);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Logs", () => {
  const aboveLogs = () => {
    const logs = cardElement("Logs");
    return [...document.body.querySelectorAll("*")]
      .filter(
        (element) => element.compareDocumentPosition(logs) === Node.DOCUMENT_POSITION_FOLLOWING,
      )
      .map((element) => element.tagName);
  };

  it("settings_logs_card_has_the_same_rows_above_it_before_and_after_the_login_setting_loads", async () => {
    cleanup();
    render(() => <Settings />);
    const before = aboveLogs();
    await settle();
    expect(aboveLogs()).toEqual(before);
  });

  it("settings_logs_card_says_what_each_log_holds_and_its_file", () => {
    const logs = cardOf("Logs");
    expect(logs.queryByText("Model log")).not.toBeNull();
    expect(
      logs.queryByText("What each model was sent and what it replied, in model-calls.jsonl."),
    ).not.toBeNull();
    expect(logs.queryByText("Daemon log")).not.toBeNull();
    expect(logs.queryByText("What went wrong inside Synevyr, in daemon.log.")).not.toBeNull();
  });

  it("settings_logs_open_folder_asks_the_app_to_open_the_logs_folder", async () => {
    await press("Open Folder");
    expect(callsTo("open_logs_folder")).toBe(1);
  });

  it("settings_logs_folder_that_cant_open_shows_why_in_the_card", async () => {
    refuseToOpen();
    await press("Open Folder");
    expect(cardOf("Logs").queryByText(CANT_OPEN)).not.toBeNull();
  });

  it("settings_logs_folder_that_opens_on_a_second_try_clears_the_failure", async () => {
    refuseToOpen();
    await press("Open Folder");
    answer("open_logs_folder", () => null);
    await press("Open Folder");
    expect(cardOf("Logs").queryByText(CANT_OPEN)).toBeNull();
  });
});
