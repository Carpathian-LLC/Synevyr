import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type * as api from "../api";
import { App } from "../App";
import {
  ACCOUNT,
  answer,
  cardOf,
  ladder,
  playbook,
  press,
  resetDaemon,
  settle,
  title,
} from "../test-support";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

const LOCKED = "Locked. It needs the Red Team level from Carpathian.";

const scanner = (granted: boolean) =>
  playbook({
    name: "Scanner",
    category: "Security Testing",
    gate: { level: "red-team", level_name: "Red Team", granted },
  });

const showPlaybooks = async (playbooks: api.Playbook[]) => {
  answer("runs", () => []);
  answer("workflows", () => []);
  answer("providers", () => []);
  answer("memories", () => []);
  answer("skills", () => []);
  answer("tools", () => []);
  answer("models", () => ({ models: [], unreachable: [] }));
  answer("playbooks", () => playbooks);
  answer("account_status", () => ({ signed_in: true, account: ACCOUNT }));
  answer("access", () => ({ signed_in: true, stale: false, levels: ladder() }));
  render(() => <App />);
  await settle();
  await press("Playbooks");
};

const edit = async (name: string) => {
  fireEvent.click(cardOf(name).getByRole("button", { name: "Edit" }));
  await settle();
};

beforeEach(() => {
  vi.useFakeTimers();
  resetDaemon();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("AccessLock", () => {
  it("playbooks_locked_playbook_names_the_level_it_needs", async () => {
    await showPlaybooks([scanner(false), playbook()]);
    expect(cardOf("Scanner").queryByText(LOCKED)).not.toBeNull();
    expect(cardOf("Writer").queryByRole("button", { name: "Request Access" })).toBeNull();
  });

  it("playbooks_request_access_opens_the_level_s_page", async () => {
    await showPlaybooks([scanner(false)]);
    fireEvent.click(cardOf("Scanner").getByRole("button", { name: "Request Access" }));
    await settle();
    expect(title()).toBe("Red Team");
    expect(screen.queryByRole("heading", { name: "Your Application" })).not.toBeNull();
  });

  it("playbooks_granted_playbook_shows_no_lock", async () => {
    await showPlaybooks([scanner(true)]);
    expect(cardOf("Scanner").queryByText(LOCKED)).toBeNull();
    expect(screen.queryByRole("button", { name: "Request Access" })).toBeNull();
  });

  it("playbooks_locked_playbook_keeps_its_lock_in_its_category_s_section", async () => {
    await showPlaybooks([scanner(false), playbook({ category: "Writing" })]);
    fireEvent.click(screen.getByRole("tab", { name: /^Security Testing/ }));
    await settle();
    expect(cardOf("Scanner").queryByText(LOCKED)).not.toBeNull();
    expect(screen.queryByRole("heading", { name: "Writer" })).toBeNull();
  });

  it("playbook_editor_locked_playbook_shows_the_lock_with_request_access", async () => {
    await showPlaybooks([scanner(false)]);
    await edit("Scanner");
    expect(screen.queryByText(LOCKED)).not.toBeNull();
    await press("Request Access");
    expect(title()).toBe("Red Team");
  });

  it("playbook_editor_granted_playbook_shows_no_lock", async () => {
    await showPlaybooks([scanner(true)]);
    await edit("Scanner");
    expect(screen.queryByText(LOCKED)).toBeNull();
  });
});
