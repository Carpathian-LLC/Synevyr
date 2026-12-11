import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { answer, callsTo, cardOf, press, resetDaemon, settle } from "../test-support";
import { RemoteConnect } from "./RemoteConnect";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const NOT_ALLOWED =
  "You need permission to create AI keys in Carpathian. Ask an organization admin.";

const OFF: api.RemoteConnect = { on: false, online: false, models: false, peers: [], pairings: [] };

const ON: api.RemoteConnect = {
  on: true,
  organization: "Analytical Engines",
  online: true,
  models: false,
  peers: [],
  pairings: [],
};

function connectAs(status: api.RemoteConnect) {
  answer("remote_connect", () => status);
}

async function open(status: api.RemoteConnect) {
  connectAs(status);
  render(() => <RemoteConnect />);
  await settle();
}

const switchOf = () => screen.getByRole("switch", { name: "Carpathian models" });

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
  answer("cancel", () => null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Remote Connect", () => {
  it("remote_connect_off_offers_turn_on_and_no_browsers", async () => {
    await open(OFF);
    expect(cardOf("Remote Connect").queryByRole("button", { name: "Turn On" })).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "Paired Browsers" })).toBeNull();
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("remote_connect_card_shows_the_carpathian_logo", async () => {
    await open(OFF);
    expect(cardOf("Remote Connect").getByRole("img", { name: "Carpathian" })).not.toBeNull();
  });

  it("remote_connect_turn_on_sends_a_request_and_shows_the_organization", async () => {
    let request: unknown;
    answer("turn_on_remote_connect", (args) => {
      request = args["request"];
      return ON;
    });
    await open(OFF);
    await press("Turn On");
    expect(typeof request).toBe("string");
    const card = cardOf("Remote Connect");
    expect(card.queryByText("Analytical Engines")).not.toBeNull();
    expect(card.queryByText("Online")).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "No paired browsers yet" })).not.toBeNull();
  });

  it("remote_connect_turn_on_waiting_offers_cancel_which_names_the_request", async () => {
    answer("turn_on_remote_connect", () => new Promise(() => undefined));
    let cancelled: unknown;
    answer("cancel", (args) => {
      cancelled = args["request"];
      return null;
    });
    await open(OFF);
    await press("Turn On");
    expect(screen.queryByText(/Finish signing in in your browser/)).not.toBeNull();
    await press("Cancel");
    expect(typeof cancelled).toBe("string");
  });

  it("remote_connect_pairing_shows_its_code_and_pair_accepts_it", async () => {
    const pairing = { pairing_id: "pairing-1", name: "Laptop", code: "042133" };
    let decided: unknown;
    answer("decide_pairing", (args) => {
      decided = args;
      return { ...ON, peers: [{ id: "browser-1", name: "Laptop", paired_at: 1 }] };
    });
    await open({ ...ON, pairings: [pairing] });
    expect(cardOf("Pair a Browser").queryByText("Code 042133")).not.toBeNull();
    await press("Pair");
    expect(decided).toEqual({ pairing: "pairing-1", accept: true });
    expect(cardOf("Paired Browsers").queryByText("Laptop")).not.toBeNull();
  });

  it("remote_connect_pairing_without_a_code_yet_offers_only_decline", async () => {
    await open({ ...ON, pairings: [{ pairing_id: "pairing-1", name: "Laptop" }] });
    const card = cardOf("Pair a Browser");
    expect(card.queryByText("Waiting for the code.")).not.toBeNull();
    expect(card.queryByRole("button", { name: "Pair" })).toBeNull();
    expect(card.queryByRole("button", { name: "Decline" })).not.toBeNull();
  });

  it("remote_connect_remove_unpairs_that_browser", async () => {
    let removed: unknown;
    answer("unpair_browser", (args) => {
      removed = args["peer"];
      return ON;
    });
    await open({ ...ON, peers: [{ id: "browser-1", name: "Laptop", paired_at: 1 }] });
    await press("Remove");
    expect(removed).toBe("browser-1");
    expect(screen.queryByRole("heading", { name: "No paired browsers yet" })).not.toBeNull();
  });

  it("remote_connect_models_switch_turns_on_carpathian_s_models", async () => {
    let asked: unknown;
    answer("carpathian_models", (args) => {
      asked = args["on"];
      return { ...ON, models: true };
    });
    await open(ON);
    fireEvent.click(switchOf());
    await settle();
    expect(asked).toBe(true);
    expect((switchOf() as HTMLInputElement).checked).toBe(true);
  });

  it("remote_connect_models_switch_without_permission_stays_off_and_says_why", async () => {
    answer("carpathian_models", () => {
      throw { code: 1911, message: NOT_ALLOWED };
    });
    await open(ON);
    fireEvent.click(switchOf());
    await settle();
    expect((switchOf() as HTMLInputElement).checked).toBe(false);
    expect(cardOf("Remote Connect").getByRole("alert").textContent).toBe(NOT_ALLOWED);
  });

  it("remote_connect_turn_off_asks_once_more_then_turns_off", async () => {
    answer("turn_off_remote_connect", () => OFF);
    await open({ ...ON, peers: [{ id: "browser-1", name: "Laptop", paired_at: 1 }] });
    await press("Turn Off");
    expect(callsTo("turn_off_remote_connect")).toBe(0);
    await press("Turn Off and Unpair All");
    expect(callsTo("turn_off_remote_connect")).toBe(1);
    expect(screen.queryByRole("button", { name: "Turn On" })).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "Paired Browsers" })).toBeNull();
  });

  it("remote_connect_removed_in_carpathian_says_so", async () => {
    await open({ ...OFF, removed: true });
    expect(
      screen.queryByText("This computer was removed in Carpathian, so remote connect is off."),
    ).not.toBeNull();
  });

  it("remote_connect_checks_again_while_open_so_a_new_pairing_shows", async () => {
    await open(ON);
    connectAs({ ...ON, pairings: [{ pairing_id: "pairing-1", name: "Laptop", code: "042133" }] });
    await vi.advanceTimersByTimeAsync(2000);
    expect(callsTo("remote_connect")).toBeGreaterThan(1);
    expect(cardOf("Pair a Browser").queryByText("Code 042133")).not.toBeNull();
  });
});
