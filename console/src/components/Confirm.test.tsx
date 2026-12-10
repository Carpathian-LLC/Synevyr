import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import "../styles/tokens.css";
import "../styles/base.css";
import { Card } from "./Card";
import { Confirm } from "./Confirm";

afterEach(cleanup);

const cancel = () => screen.getByRole("button", { name: "Cancel" });

describe("Confirm", () => {
  beforeEach(() => {
    render(() => (
      <Card
        title="ollama"
        detail="Ollama, https://models.example.com/v1/a/long/address/that/fills/the/line"
        actions={
          <Confirm
            label="Disconnect"
            confirm="Disconnect and delete key"
            onConfirm={() => undefined}
          />
        }
      />
    ));
    fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
  });

  it("confirm_pair_never_shrinks_or_wraps_so_cancel_stays_on_the_pressed_buttons_line", () => {
    const pair = screen.getByRole("button", { name: "Disconnect and delete key" }).parentElement;
    if (!pair) throw new Error("No confirm pair");
    const style = getComputedStyle(pair);
    expect([style.flexShrink, style.flexWrap]).toEqual(["0", "nowrap"]);
  });

  it("confirm_cancel_shares_its_place_with_a_hidden_copy_of_the_pressed_button", () => {
    const place = cancel().parentElement;
    if (!place) throw new Error("No place for Cancel");
    const copy = [...place.children].find((each) => each !== cancel());
    expect([
      getComputedStyle(place).display,
      copy?.textContent,
      copy && getComputedStyle(copy).visibility,
    ]).toEqual(["grid", "Disconnect", "hidden"]);
  });
});

describe("Confirm kinds", () => {
  it.each(["primary", "secondary", "danger", "quiet"] as const)(
    "confirm_hidden_copy_of_a_%s_button_carries_the_same_look",
    (kind) => {
      render(() => (
        <Confirm label="Remove" confirm="Remove for good" kind={kind} onConfirm={() => undefined} />
      ));
      const pressed = screen.getByRole("button", { name: "Remove" });
      const look = [...pressed.classList].sort();
      fireEvent.click(pressed);
      const copy = cancel().parentElement?.querySelector("[aria-hidden='true']");
      expect(copy && [...copy.classList].sort()).toEqual(look);
    },
  );
});

describe("Confirm opened asking", () => {
  const asked = () => {
    const canceled: string[] = [];
    render(() => (
      <Confirm
        label="Auto"
        confirm="Set to Auto"
        asking
        onCancel={() => canceled.push("canceled")}
        onConfirm={() => undefined}
      />
    ));
    return canceled;
  };

  it("confirm_opened_asking_shows_its_confirm_and_cancel_at_once", () => {
    asked();
    expect([
      screen.queryByRole("button", { name: "Set to Auto" }) !== null,
      screen.queryByRole("button", { name: "Auto" }),
    ]).toEqual([true, null]);
  });

  it("confirm_cancel_with_on_cancel_hands_what_shows_next_to_the_caller", () => {
    const canceled = asked();
    fireEvent.click(cancel());
    expect([canceled, screen.queryByRole("button", { name: "Set to Auto" }) !== null]).toEqual([
      ["canceled"],
      true,
    ]);
  });
});

describe("Confirm pressed twice", () => {
  it.each([
    ["the second click of a double click", 1, 2],
    ["a click", 0, 1],
    ["a key press", 0, 0],
  ])("confirm_cancel_pressed_by_%s_right_after_opening_leaves_%i_pairs_open", (_, open, detail) => {
    render(() => (
      <Confirm label="Disconnect" confirm="Disconnect and delete key" onConfirm={() => undefined} />
    ));
    fireEvent.click(screen.getByRole("button", { name: "Disconnect" }), { detail: 1 });
    fireEvent.click(cancel(), { detail });
    expect(screen.queryAllByRole("button", { name: "Disconnect and delete key" })).toHaveLength(
      open,
    );
  });
});
