import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { DialogButton } from "./Dialog";

afterEach(cleanup);

const helpButton = () => screen.getByRole("button", { name: "How levels work" });
const dialog = () => screen.getByRole("dialog", { name: "Tool levels" });

const openHelp = () => {
  render(() => (
    <p>
      Tools let a model do things.{" "}
      <DialogButton label="How levels work" icon="help" title="Tool levels">
        <p>Every tool has a level.</p>
        <button type="button">Read More</button>
      </DialogButton>
    </p>
  ));
  fireEvent.click(helpButton());
};

describe("Dialog", () => {
  it("dialog_opens_named_by_its_title_as_a_modal_with_focus_inside", () => {
    openHelp();
    expect([
      dialog().getAttribute("aria-modal"),
      dialog().contains(document.activeElement),
    ]).toEqual(["true", true]);
  });

  it("dialog_escape_closes_it_and_focus_returns_to_its_button", () => {
    openHelp();
    fireEvent.keyDown(dialog(), { key: "Escape" });
    expect([screen.queryByRole("dialog"), document.activeElement]).toEqual([null, helpButton()]);
  });

  it("dialog_close_button_closes_it_and_focus_returns_to_its_button", () => {
    openHelp();
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect([screen.queryByRole("dialog"), document.activeElement]).toEqual([null, helpButton()]);
  });

  it("dialog_tab_from_its_last_button_wraps_to_its_first", () => {
    openHelp();
    screen.getByRole("button", { name: "Read More" }).focus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Tab" });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Close" }));
  });

  it("dialog_shift_tab_from_its_first_button_wraps_to_its_last", () => {
    openHelp();
    screen.getByRole("button", { name: "Close" }).focus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Read More" }));
  });

  it("dialog_tab_with_focus_outside_it_brings_focus_back_in", () => {
    openHelp();
    helpButton().focus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Tab" });
    expect(dialog().contains(document.activeElement)).toBe(true);
  });
});
