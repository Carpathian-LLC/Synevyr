import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { LIVE_MS } from "../nav";
import { Settings } from "../screens/Settings";
import { nowSeconds } from "../text";
import {
  ACCOUNT,
  answer,
  callsTo,
  cardOf,
  ladder,
  press,
  resetDaemon,
  settingsDaemon,
  settle,
} from "../test-support";
import { CarpathianAccount } from "./CarpathianAccount";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const WAITING = "Finish signing in in your browser. Synevyr waits here until you do.";
const DECLINED = "Carpathian declined the sign-in (access_denied).";

interface Pending {
  request: unknown;
  finish: (account: api.Account) => void;
  fail: (error: unknown) => void;
}

function signInWaits() {
  const started: Pending[] = [];
  answer(
    "sign_in",
    (args) =>
      new Promise((finish, fail) => {
        started.push({ request: args["request"], finish, fail });
      }),
  );
  return started;
}

function cancelling(started: Pending[]) {
  const cancelled: unknown[] = [];
  answer("cancel", (args) => {
    cancelled.push(args["request"]);
    started.forEach((pending) => pending.fail({ code: 1002, message: "Cancelled." }));
    return null;
  });
  return cancelled;
}

const account = () => cardOf("Carpathian Account");

const checkedAgo = (seconds: number): api.ContentStatus => ({
  state: "up_to_date",
  playbooks: 1,
  skills: 2,
  checked_at: nowSeconds() - seconds,
});

const showAccount = async (
  status: api.AccountStatus,
  levels = ladder(),
  content: () => api.ContentStatus = () => checkedAgo(0),
) => {
  answer("account_status", () => status);
  answer("access", () => ({ signed_in: status.signed_in, stale: false, levels }));
  answer("content_status", content);
  render(() => <CarpathianAccount />);
  await settle();
};

const levelShown = () => account().getByText("Level").closest(".list-row")?.textContent;

const contentShown = () =>
  account().getByText("Content").closest(".list-row")?.querySelector(".row-detail")?.textContent;

const UNREACHABLE =
  "Synevyr couldn't reach Carpathian's servers. Check your connection and try again.";

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("CarpathianAccount", () => {
  it("carpathian_account_signed_out_offers_sign_in_and_names_no_one", async () => {
    await showAccount({ signed_in: false });
    expect(account().queryByRole("button", { name: "Sign In" })).not.toBeNull();
    expect(account().queryByText("Name")).toBeNull();
    expect(account().queryByRole("button", { name: "Sign Out" })).toBeNull();
  });

  it("carpathian_account_signed_out_create_account_opens_the_sign_up_page", async () => {
    answer("open_carpathian_sign_up", () => null);
    await showAccount({ signed_in: false });
    const link = account().getByRole("link", { name: "Create Account" });
    expect(link.getAttribute("href")).toBe("https://carpathian.ai/signup?service=synevyr");
    fireEvent.click(link);
    await settle();
    expect(callsTo("open_carpathian_sign_up")).toBe(1);
  });

  it("carpathian_account_signed_in_offers_no_create_account_link", async () => {
    await showAccount({ signed_in: true, account: ACCOUNT });
    expect(account().queryByRole("link", { name: "Create Account" })).toBeNull();
  });

  it("carpathian_account_loading_shows_no_button_before_the_answer", () => {
    answer("account_status", () => new Promise(() => undefined));
    render(() => <CarpathianAccount />);
    expect(account().queryAllByRole("button")).toEqual([]);
  });

  it("carpathian_account_sign_in_waits_with_cancel_then_shows_the_account", async () => {
    const started = signInWaits();
    await showAccount({ signed_in: false });
    await press("Sign In");
    expect(account().queryByText(WAITING)).not.toBeNull();
    expect(account().queryByRole("button", { name: "Cancel" })).not.toBeNull();
    expect(account().queryByRole("button", { name: "Sign In" })).toBeNull();
    expect(typeof started[0]?.request).toBe("string");
    started[0]?.finish(ACCOUNT);
    await settle();
    expect(account().queryByText("Ada Lovelace")).not.toBeNull();
    expect(account().queryByText("ada@example.com")).not.toBeNull();
    expect(account().queryByRole("button", { name: "Sign Out" })).not.toBeNull();
  });

  it("carpathian_account_cancel_stops_the_sign_in_it_started_and_says_nothing", async () => {
    const started = signInWaits();
    const cancelled = cancelling(started);
    await showAccount({ signed_in: false });
    await press("Sign In");
    await press("Cancel");
    expect(cancelled).toEqual([started[0]?.request]);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(account().queryByRole("button", { name: "Sign In" })).not.toBeNull();
  });

  it("carpathian_account_leaving_while_it_waits_stops_the_sign_in", async () => {
    const started = signInWaits();
    const cancelled = cancelling(started);
    await showAccount({ signed_in: false });
    await press("Sign In");
    cleanup();
    await settle();
    expect(cancelled).toEqual([started[0]?.request]);
  });

  it("carpathian_account_failed_sign_in_says_why_and_offers_sign_in_again", async () => {
    answer("sign_in", () => {
      throw { code: 1901, message: DECLINED };
    });
    await showAccount({ signed_in: false });
    await press("Sign In");
    expect(account().getByRole("alert").textContent).toBe(DECLINED);
    expect(account().queryByRole("button", { name: "Sign In" })).not.toBeNull();
  });

  it("carpathian_account_sign_out_forgets_the_account_and_offers_sign_in", async () => {
    answer("sign_out", () => null);
    await showAccount({ signed_in: true, account: ACCOUNT });
    expect(account().queryByText("Ada Lovelace")).not.toBeNull();
    await press("Sign Out");
    expect(callsTo("sign_out")).toBe(1);
    expect(account().queryByText("Ada Lovelace")).toBeNull();
    expect(account().queryByRole("button", { name: "Sign In" })).not.toBeNull();
  });

  it("carpathian_account_signed_in_shows_the_highest_level_carpathian_approved", async () => {
    await showAccount({ signed_in: true, account: ACCOUNT }, ladder({ status: "approved" }));
    expect(levelShown()).toBe("LevelRed Team");
  });

  it("carpathian_account_signed_in_shows_an_approved_level_above_a_denied_one", async () => {
    const levels = ladder({ status: "denied", reason: "No scope." }, { status: "approved" });
    await showAccount({ signed_in: true, account: ACCOUNT }, levels);
    expect(levelShown()).toBe("LevelDefense Team");
  });

  it("carpathian_account_signed_in_with_nothing_approved_shows_the_open_level", async () => {
    await showAccount({ signed_in: true, account: ACCOUNT }, ladder({ status: "pending" }));
    expect(levelShown()).toBe("LevelBasic");
  });

  it("carpathian_account_signed_out_asks_for_no_levels", async () => {
    await showAccount({ signed_in: false });
    expect(callsTo("access")).toBe(0);
    expect(account().queryByText("Level")).toBeNull();
  });

  it("carpathian_account_sign_in_then_shows_the_level_it_holds", async () => {
    answer("sign_in", () => ACCOUNT);
    await showAccount({ signed_in: false }, ladder({ status: "approved" }));
    await press("Sign In");
    expect(levelShown()).toBe("LevelRed Team");
  });

  it("carpathian_account_unreachable_shows_only_the_plain_sentence", async () => {
    answer("account_status", () => ({ signed_in: true, account: ACCOUNT }));
    answer("access", () => {
      throw { code: 1902, message: UNREACHABLE };
    });
    answer("content_status", () => checkedAgo(0));
    render(() => <CarpathianAccount />);
    await settle();
    expect(account().getByRole("alert").textContent).toBe(UNREACHABLE);
    expect(account().queryByText("Ada Lovelace")).not.toBeNull();
  });

  it("carpathian_account_signed_in_shows_the_content_up_to_date_with_counts_and_time", async () => {
    await showAccount({ signed_in: true, account: ACCOUNT }, ladder(), () => checkedAgo(300));
    expect(contentShown()).toBe("Up to date with 1 playbook and 2 skills. Checked 5 minutes ago.");
  });

  it("carpathian_account_content_downloading_says_so_then_shows_the_next_check", async () => {
    let downloading = true;
    const content = (): api.ContentStatus =>
      downloading ? { state: "downloading" } : checkedAgo(0);
    await showAccount({ signed_in: true, account: ACCOUNT }, ladder(), content);
    expect(contentShown()).toBe("Downloading content.");
    downloading = false;
    await vi.advanceTimersByTimeAsync(LIVE_MS);
    expect(contentShown()).toBe("Up to date with 1 playbook and 2 skills. Checked just now.");
  });

  it("carpathian_account_content_that_failed_says_what_could_not_be_done", async () => {
    const failed = (): api.ContentStatus => ({ state: "failed", problem: UNREACHABLE });
    await showAccount({ signed_in: true, account: ACCOUNT }, ladder(), failed);
    expect(contentShown()).toBe(`Couldn't download content. ${UNREACHABLE}`);
  });

  it("carpathian_account_content_check_failing_keeps_the_last_status", async () => {
    let up = true;
    const content = () => {
      if (up) return checkedAgo(0);
      throw { code: 0, message: "Synevyr is not running." };
    };
    await showAccount({ signed_in: true, account: ACCOUNT }, ladder(), content);
    up = false;
    await vi.advanceTimersByTimeAsync(LIVE_MS);
    expect(contentShown()).toBe("Up to date with 1 playbook and 2 skills. Checked just now.");
  });

  it("carpathian_account_check_now_starts_a_download_and_shows_it_at_once", async () => {
    answer("check_content", () => ({ state: "downloading" }));
    await showAccount({ signed_in: true, account: ACCOUNT });
    await press("Check Now");
    expect(callsTo("check_content")).toBe(1);
    expect(contentShown()).toBe("Downloading content.");
  });

  it("carpathian_account_check_now_refused_says_why", async () => {
    const refusal = "Sign in to Carpathian under Settings to download its playbooks and skills.";
    answer("check_content", () => {
      throw { code: 1900, message: refusal };
    });
    await showAccount({ signed_in: true, account: ACCOUNT });
    await press("Check Now");
    expect(account().getByRole("alert").textContent).toBe(refusal);
  });

  it("carpathian_account_signed_out_asks_for_no_content_and_offers_no_check_now", async () => {
    await showAccount({ signed_in: false });
    await vi.advanceTimersByTimeAsync(LIVE_MS);
    expect(callsTo("content_status")).toBe(0);
    expect(account().queryByRole("button", { name: "Check Now" })).toBeNull();
  });

  it("carpathian_account_status_that_fails_says_so_in_the_card", async () => {
    answer("account_status", () => {
      throw { code: 0, message: "Synevyr couldn't reach its service." };
    });
    render(() => <CarpathianAccount />);
    await settle();
    expect(account().getByRole("alert").textContent).toBe(
      "Couldn't check your Carpathian account. Synevyr couldn't reach its service.",
    );
  });

  it("settings_shows_the_carpathian_account_card", async () => {
    settingsDaemon(false);
    render(() => <Settings />);
    await settle();
    expect(account().queryByRole("button", { name: "Sign In" })).not.toBeNull();
  });
});
