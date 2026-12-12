import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  ACCOUNT,
  answer,
  callsTo,
  cardElement,
  cardOf,
  ladder,
  noteOf,
  press,
  redTeam,
  refusing,
  resetDaemon,
  settingsDaemon,
  settle,
  title,
  type,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const AUTHORIZED = "I'll use it only on systems I own or have permission to test";
const ACCEPTS = "I accept Carpathian's Acceptable Use Policy";
const PREVIEW = "Shared With Carpathian";
const UNREACHABLE =
  "Synevyr couldn't reach Carpathian's servers. Check your connection and try again.";
const STALE =
  "Synevyr couldn't get an answer from Carpathian, so this is the last list it got. Try again later.";
const REFUSED_BROWSER =
  "Synevyr couldn't open https://carpathian.ai/legal/aup in your browser (no browser is set).";
const SIGNED_OUT = "You're signed out. Sign in under Settings to apply for a level.";

function accessDaemon(levels: api.Level[], signedIn = true, stale = false) {
  answer("runs", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("account_status", () =>
    signedIn ? { signed_in: true, account: ACCOUNT } : { signed_in: false },
  );
  answer("access", () => ({ signed_in: signedIn, stale, levels }));
}

const showAccess = async (levels = ladder(), signedIn = true, stale = false) => {
  accessDaemon(levels, signedIn, stale);
  render(() => <App />);
  await settle();
  await press("Access");
};

const applyFor = async (name: string) => {
  fireEvent.click(cardOf(name).getByRole("button", { name: "Apply" }));
  await settle();
};

const toggle = (name: string) => fireEvent.click(screen.getByRole("switch", { name }));

const fillApplication = () => {
  type("Organization", "  Analytical Engines Ltd ");
  type("Role", "Security engineer");
  type("Intended use", "Assess our own staging network.\nBefore each release.");
  type("Scope", "10.0.0.0/24, which we own.");
  toggle(AUTHORIZED);
  toggle(ACCEPTS);
};

const previewed = () =>
  [...cardElement(PREVIEW).querySelectorAll("dt")].map((term) => [
    term.textContent,
    term.nextElementSibling?.textContent,
  ]);

function applications(reply: (application: api.Application) => api.Level) {
  const sent: api.Application[] = [];
  answer("apply_for_level", (args) => {
    const application = args["application"] as api.Application;
    sent.push(application);
    return reply(application);
  });
  return sent;
}

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Access", () => {
  it("access_page_offers_apply_only_on_levels_not_held", async () => {
    await showAccess(ladder({}, { status: "approved" }));
    expect(cardOf("Basic").queryByText("Open to Everyone")).not.toBeNull();
    expect(cardOf("Defense Team").queryByText("Approved")).not.toBeNull();
    expect(cardOf("Red Team").queryByText("Not Requested")).not.toBeNull();
    expect(cardOf("Basic").queryByRole("button", { name: "Apply" })).toBeNull();
    expect(cardOf("Defense Team").queryByRole("button", { name: "Apply" })).toBeNull();
    expect(cardOf("Red Team").queryByRole("button", { name: "Apply" })).not.toBeNull();
  });

  it("access_page_shows_the_categories_each_level_opens", async () => {
    await showAccess();
    const opens = (name: string) => cardOf(name).getByText("Opens").nextElementSibling?.textContent;
    expect(opens("Basic")).toBe("Research, Writing, Data");
    expect(opens("Red Team")).toBe("Security Testing");
  });

  it("access_page_pending_level_says_so_and_offers_no_apply", async () => {
    await showAccess(ladder({ status: "pending" }));
    expect(cardOf("Red Team").queryByText("Pending")).not.toBeNull();
    expect(cardOf("Red Team").queryByRole("button", { name: "Apply" })).toBeNull();
  });

  it("access_page_denied_level_shows_why_and_offers_apply_again", async () => {
    await showAccess(ladder({ status: "denied", reason: "Name a scope you own." }));
    expect(cardOf("Red Team").queryByText("Denied")).not.toBeNull();
    expect(cardOf("Red Team").queryByText("Name a scope you own.")).not.toBeNull();
    expect(cardOf("Red Team").queryByRole("button", { name: "Apply" })).not.toBeNull();
  });

  it("access_page_ended_level_shows_the_day_it_ended_and_offers_apply_again", async () => {
    await showAccess(ladder({ status: "ended", reason: "2026-01-01" }));
    expect(cardOf("Red Team").queryByText("Ended")).not.toBeNull();
    expect(cardOf("Red Team").queryByText("2026-01-01")).not.toBeNull();
    expect(cardOf("Red Team").queryByRole("button", { name: "Apply" })).not.toBeNull();
  });

  it("access_page_stale_list_says_carpathian_gave_no_answer_and_to_try_later", async () => {
    await showAccess(ladder(), true, true);
    expect(screen.queryByText(STALE)).not.toBeNull();
  });

  it("access_page_stale_list_counts_down_until_the_levels_close", async () => {
    accessDaemon(ladder(), true, true);
    const closesAt = Math.floor(Date.now() / 1000) + 3 * 86_400 + 600;
    answer("access", () => ({
      signed_in: true,
      stale: true,
      levels: ladder(),
      closes_at: closesAt,
    }));
    render(() => <App />);
    await settle();
    await press("Access");
    const line =
      "Synevyr can't reach Carpathian right now. Your levels stay open for 3 days while it keeps trying.";
    expect(screen.queryByText(line)).not.toBeNull();
    expect(screen.queryByText(STALE)).toBeNull();
  });

  it("access_page_list_that_can_t_reach_carpathian_shows_only_the_plain_sentence", async () => {
    accessDaemon([]);
    answer("access", () => {
      throw { code: 1902, message: UNREACHABLE };
    });
    render(() => <App />);
    await settle();
    await press("Access");
    expect(screen.getByRole("alert").textContent).toBe(UNREACHABLE);
  });

  it("access_page_list_that_fails_another_way_says_what_failed", async () => {
    accessDaemon([]);
    answer("access", () => {
      throw { code: -32603, message: "The keychain is locked." };
    });
    render(() => <App />);
    await settle();
    await press("Access");
    expect(screen.getByRole("alert").textContent).toBe(
      "Couldn't load the access levels. The keychain is locked.",
    );
  });

  it("access_page_signed_out_sends_you_to_settings_to_sign_in", async () => {
    await showAccess(ladder(), false);
    expect(screen.queryByRole("button", { name: "Sign In" })).toBeNull();
    expect(cardOf("Carpathian Account").queryByText(SIGNED_OUT)).not.toBeNull();
    settingsDaemon(false);
    await press("Open Settings");
    expect(title()).toBe("Settings");
    expect(cardOf("Carpathian Account").queryByRole("button", { name: "Sign In" })).not.toBeNull();
  });

  it("access_page_signed_in_holds_no_copy_of_the_account", async () => {
    await showAccess();
    expect(screen.queryByRole("heading", { name: "Carpathian Account" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Sign Out" })).toBeNull();
  });
});

describe("Level", () => {
  it("level_apply_opens_the_level_s_own_page_with_its_application", async () => {
    await showAccess();
    await applyFor("Red Team");
    expect(title()).toBe("Red Team");
    expect(cardOf("Status").queryByText("Not Requested")).not.toBeNull();
    expect(cardOf("Status").queryByText("You haven't applied yet.")).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "Your Application" })).not.toBeNull();
  });

  it("level_preview_shows_exactly_what_send_application_sends", async () => {
    const sent = applications(() => redTeam({ status: "pending" }));
    await showAccess();
    await applyFor("Red Team");
    fillApplication();
    await settle();
    expect(previewed()).toEqual([
      ["Level", "red-team"],
      ["Organization", "Analytical Engines Ltd"],
      ["Role", "Security engineer"],
      ["Intended use", "Assess our own staging network.\nBefore each release."],
      ["Scope", "10.0.0.0/24, which we own."],
      ["Authorized work only", "Yes"],
      ["Accepts the policy", "Yes"],
    ]);
    await press("Send Application");
    expect(sent).toEqual([
      {
        level: "red-team",
        organization: "Analytical Engines Ltd",
        role: "Security engineer",
        intended_use: "Assess our own staging network.\nBefore each release.",
        scope: "10.0.0.0/24, which we own.",
        authorized_only: true,
        accepts_policy: true,
      },
    ]);
  });

  it("level_sent_application_shows_pending_and_puts_the_form_away", async () => {
    applications(() => redTeam({ status: "pending" }));
    await showAccess();
    await applyFor("Red Team");
    fillApplication();
    await press("Send Application");
    expect(cardOf("Status").queryByText("Pending")).not.toBeNull();
    expect(cardOf("Status").queryByText("Your application is being reviewed.")).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "Your Application" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Send Application" })).toBeNull();
  });

  it("level_refusal_at_a_field_marks_that_field_with_the_reason", async () => {
    refusing("apply_for_level", "/scope", "Enter your scope.");
    await showAccess();
    await applyFor("Red Team");
    await press("Send Application");
    expect(noteOf(screen.getByLabelText("Scope"))).toBe("Enter your scope.");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("level_refusal_at_a_switch_marks_that_switch", async () => {
    const accept = "Accept Carpathian's acceptable-use policy to apply.";
    refusing("apply_for_level", "/accepts_policy", accept);
    await showAccess();
    await applyFor("Red Team");
    await press("Send Application");
    expect(noteOf(screen.getByRole("switch", { name: ACCEPTS }))).toBe(accept);
  });

  it("level_refusal_with_no_field_shows_across_the_page", async () => {
    answer("apply_for_level", () => {
      throw { code: 1905, message: "Carpathian refused the application: one is pending." };
    });
    await showAccess();
    await applyFor("Red Team");
    await press("Send Application");
    expect(screen.getByRole("alert").textContent).toBe(
      "Carpathian refused the application: one is pending.",
    );
  });

  it("level_policy_link_opens_the_policy_in_the_browser", async () => {
    answer("open_acceptable_use_policy", () => null);
    await showAccess();
    await applyFor("Red Team");
    fireEvent.click(screen.getByRole("link", { name: "Acceptable Use Policy" }));
    await settle();
    expect(callsTo("open_acceptable_use_policy")).toBe(1);
  });

  it("level_policy_link_the_browser_refuses_says_why", async () => {
    answer("open_acceptable_use_policy", () => {
      throw { code: 0, message: REFUSED_BROWSER };
    });
    await showAccess();
    await applyFor("Red Team");
    fireEvent.click(screen.getByRole("link", { name: "Acceptable Use Policy" }));
    await settle();
    expect(cardOf("Your Application").getByRole("alert").textContent).toBe(REFUSED_BROWSER);
  });

  it("level_signed_out_sends_you_to_settings_to_sign_in", async () => {
    await showAccess(ladder(), false);
    await applyFor("Red Team");
    expect(screen.queryByRole("button", { name: "Sign In" })).toBeNull();
    expect(cardOf("Carpathian Account").queryByText(SIGNED_OUT)).not.toBeNull();
    settingsDaemon(false);
    await press("Open Settings");
    expect(title()).toBe("Settings");
  });

  it("level_signed_in_holds_no_copy_of_the_account", async () => {
    await showAccess();
    await applyFor("Red Team");
    expect(screen.queryByRole("heading", { name: "Carpathian Account" })).toBeNull();
  });

  it("level_back_returns_to_the_ladder", async () => {
    await showAccess();
    await applyFor("Red Team");
    await press("Back");
    expect(title()).toBe("Access");
  });
});
