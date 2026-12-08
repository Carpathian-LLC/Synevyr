import { cleanup, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { playbook, settle } from "../test-support";
import { Opened } from "./Opened";

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function openedAt(first: string | null) {
  const [name, setName] = createSignal(first);
  render(() => (
    <Opened
      name={name()}
      kind="Playbook"
      back={{ to: "playbooks" }}
      list={() => Promise.resolve([playbook({})])}
    >
      {(original) => <p>Editing {original?.name ?? "a new playbook"}</p>}
    </Opened>
  ));
  return setName;
}

describe("Opened", () => {
  it("opened_name_going_to_null_opens_a_new_item_in_place_of_the_old_one", async () => {
    const setName = openedAt("Writer");
    await settle();
    setName(null);
    expect(screen.queryByText("Editing Writer")).toBeNull();
    expect(screen.getByText("Editing a new playbook")).toBeTruthy();
  });

  it("opened_name_going_to_null_after_a_missing_name_drops_the_not_found_page", async () => {
    const setName = openedAt("Gone");
    await settle();
    setName(null);
    expect(screen.queryByText(/couldn't be found/)).toBeNull();
  });
});
