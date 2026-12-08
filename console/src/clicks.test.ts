import { fireEvent } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

afterEach(() => document.body.replaceChildren());

describe("double click guard", () => {
  it("double_click_guard_second_click_on_a_link_that_moved_under_the_pointer_opens_nothing", () => {
    const pressed = document.createElement("button");
    const link = document.createElement("a");
    link.href = "#top";
    document.body.replaceChildren(pressed, link);
    fireEvent.click(pressed, { detail: 1 });
    expect(fireEvent.click(link, { detail: 2 })).toBe(false);
  });

  const labeledSwitch = (name: string) => {
    const label = document.createElement("label");
    const control = document.createElement("input");
    const text = document.createElement("span");
    control.type = "checkbox";
    control.setAttribute("role", "switch");
    text.textContent = name;
    label.append(control, text);
    return { label, control, text };
  };

  it("double_click_guard_second_click_on_the_label_of_a_switch_that_moved_under_the_pointer_turns_nothing", () => {
    const first = labeledSwitch("Plain language");
    const moved = labeledSwitch("Source checking");
    document.body.replaceChildren(first.label, moved.label);
    fireEvent.click(first.text, { detail: 1 });
    fireEvent.click(moved.text, { detail: 2 });
    expect([first.control.checked, moved.control.checked]).toEqual([true, false]);
  });

  it("double_click_guard_double_click_on_one_switch_label_turns_it_twice", () => {
    const pressed = labeledSwitch("Plain language");
    document.body.replaceChildren(pressed.label);
    const turned: boolean[] = [];
    pressed.control.addEventListener("change", () => turned.push(pressed.control.checked));
    fireEvent.click(pressed.text, { detail: 1 });
    fireEvent.click(pressed.text, { detail: 2 });
    expect(turned).toEqual([true, false]);
  });

  it("double_click_guard_triple_click_on_text_reaches_the_text_each_time", () => {
    const text = document.createElement("p");
    text.textContent = "Revenue rose.";
    document.body.replaceChildren(text);
    const reached = [1, 2, 3].map((detail) => fireEvent.click(text, { detail }));
    expect(reached).toEqual([true, true, true]);
  });
});
