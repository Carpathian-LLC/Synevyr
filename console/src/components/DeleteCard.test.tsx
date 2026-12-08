import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { pressFocused, settle } from "../test-support";
import { DeleteCard } from "./DeleteCard";

vi.mock("@tauri-apps/api/core", () => import("../test-daemon"));

let deletes = 0;
let cameBack: () => void = () => undefined;

beforeEach(() => {
  vi.useFakeTimers();
  deletes = 0;
  render(() => (
    <DeleteCard
      thing="Workflow"
      detail="Its runs stay."
      onDelete={() => {
        deletes += 1;
        return new Promise<void>((resolve) => (cameBack = resolve));
      }}
    />
  ));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const button = (name: string) => screen.getByRole("button", { name });

describe("DeleteCard", () => {
  it("delete_card_delete_moves_keyboard_focus_to_the_cancel_that_takes_its_place", async () => {
    await pressFocused(button("Delete"));
    expect(document.activeElement).toBe(button("Cancel"));
  });

  it("delete_card_delete_gives_its_place_at_the_end_to_cancel", async () => {
    await pressFocused(button("Delete"));
    const shown = screen.getAllByRole("button");
    expect(shown.map((each) => each.textContent)).toEqual(["Delete Workflow", "Cancel"]);
    expect(document.activeElement).toBe(shown.at(-1));
  });

  it("delete_card_cancel_puts_keyboard_focus_back_on_delete", async () => {
    await pressFocused(button("Delete"));
    await pressFocused(button("Cancel"));
    expect(document.activeElement).toBe(button("Delete"));
  });

  it.each([
    ["the second click of a double click", 2],
    ["a click", 1],
    ["a key press", 0],
  ])(
    "delete_card_confirm_pressed_again_by_%s_while_the_delete_goes_through_deletes_once",
    (_, detail) => {
      fireEvent.click(button("Delete"));
      fireEvent.click(button("Delete Workflow"), { detail: 1 });
      fireEvent.click(button("Delete Workflow"), { detail });
      expect(deletes).toBe(1);
    },
  );

  it("delete_card_confirm_pressed_again_after_the_delete_came_back_deletes_again", async () => {
    fireEvent.click(button("Delete"));
    fireEvent.click(button("Delete Workflow"));
    cameBack();
    await settle();
    fireEvent.click(button("Delete Workflow"));
    expect(deletes).toBe(2);
  });
});
