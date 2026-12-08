import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, describe, expect, it, vi } from "vitest";

import { createFormFailure } from "../failure";
import { noteOf } from "../test-support";
import { type Pair, PairsField, SelectField, SwitchField, TextField } from "./Field";
import { Page } from "./Page";

afterEach(cleanup);

describe("TextField", () => {
  it("text_field_given_the_same_error_after_a_second_save_takes_focus_again", () => {
    const failure = createFormFailure(() => ["/name"]);
    render(() => (
      <>
        <TextField
          label="Name"
          value=""
          onInput={() => undefined}
          error={failure.errorAt("/name")}
        />
        <button type="button">Save</button>
      </>
    ));
    const refusal = { code: -32602, message: "Give it a name.", field: "/name" };
    failure.fail(refusal);
    screen.getByRole("button", { name: "Save" }).focus();
    failure.fail(refusal);
    expect(document.activeElement).toBe(screen.getByLabelText("Name"));
  });

  it("text_field_with_a_hint_is_described_by_the_hint", () => {
    render(() => (
      <TextField label="Instruction" value="" onInput={() => undefined} hint="Sent to the model." />
    ));
    expect(noteOf(screen.getByLabelText("Instruction"))).toBe("Sent to the model.");
  });

  it("text_field_with_an_error_is_described_by_the_error_in_place_of_the_hint", () => {
    render(() => (
      <TextField
        label="Instruction"
        value=""
        onInput={() => undefined}
        hint="Sent to the model."
        error="Add an instruction."
      />
    ));
    expect(noteOf(screen.getByLabelText("Instruction"))).toBe("Add an instruction.");
  });

  it("text_field_with_neither_hint_nor_error_is_described_by_nothing", () => {
    render(() => <TextField label="Name" value="" onInput={() => undefined} />);
    expect(screen.getByLabelText("Name").getAttribute("aria-describedby")).toBeNull();
  });

  const submitting = () => {
    const submit = vi.fn();
    render(() => (
      <TextField label="Message" multiline value="" onInput={() => undefined} onSubmit={submit} />
    ));
    return submit;
  };

  it("text_field_enter_while_an_input_method_is_composing_does_not_submit", () => {
    const submit = submitting();
    fireEvent.keyDown(screen.getByLabelText("Message"), { key: "Enter", isComposing: true });
    expect(submit).not.toHaveBeenCalled();
  });

  it("text_field_enter_that_ends_a_composition_in_webkit_does_not_submit", () => {
    const submit = submitting();
    fireEvent.keyDown(screen.getByLabelText("Message"), { key: "Enter", keyCode: 229 });
    expect(submit).not.toHaveBeenCalled();
  });
});

describe("SelectField", () => {
  it("select_field_with_a_hint_is_described_by_the_hint", () => {
    render(() => (
      <SelectField
        label="Model"
        value=""
        choices={[{ value: "", label: "Any" }]}
        onChange={() => undefined}
        hint="Pick one."
      />
    ));
    expect(noteOf(screen.getByLabelText("Model"))).toBe("Pick one.");
  });
});

describe("SwitchField", () => {
  it("switch_field_with_a_hint_is_described_by_the_hint", () => {
    render(() => (
      <SwitchField
        label="Open at login"
        checked={false}
        onChange={() => undefined}
        hint="Starts with your computer."
      />
    ));
    expect(noteOf(screen.getByRole("switch", { name: "Open at login" }))).toBe(
      "Starts with your computer.",
    );
  });

  it("switch_field_with_its_state_unknown_cant_be_changed", () => {
    render(() => (
      <SwitchField label="Open at login" checked={undefined} onChange={() => undefined} />
    ));
    expect(screen.getByRole<HTMLInputElement>("switch", { hidden: true }).disabled).toBe(true);
  });

  it("switch_field_with_an_error_is_marked_and_described_by_the_error", () => {
    render(() => (
      <SwitchField
        label="web.fetch"
        checked
        onChange={() => undefined}
        hint="Reads a web page."
        error="No tool is called web.fetch."
      />
    ));
    const control = screen.getByRole("switch", { name: "web.fetch" });
    expect(control.getAttribute("aria-invalid")).toBe("true");
    expect(noteOf(control)).toBe("No tool is called web.fetch.");
  });
});

describe("PairsField", () => {
  const TWO: Pair[] = [
    { name: "TRACKER_TOKEN", value: "" },
    { name: "TRACKER_SITE", value: "acme" },
  ];

  const pairs = (shown: Pair[], error?: string) => {
    const changed = vi.fn<(pairs: Pair[]) => void>();
    render(() => (
      <PairsField
        label="Variables"
        one="Variable"
        pairs={shown}
        secret
        hint="Values the program reads."
        error={error}
        onChange={changed}
      />
    ));
    return changed;
  };

  it("pairs_field_typing_a_value_changes_only_that_pair", () => {
    const changed = pairs(TWO);
    fireEvent.input(screen.getByLabelText("Variable 1 value"), { target: { value: "t-1" } });
    expect(changed).toHaveBeenCalledWith([{ name: "TRACKER_TOKEN", value: "t-1" }, TWO[1]]);
  });

  it("pairs_field_typing_a_name_changes_only_that_pair", () => {
    const changed = pairs(TWO);
    fireEvent.input(screen.getByLabelText("Variable 2 name"), { target: { value: "SITE" } });
    expect(changed).toHaveBeenCalledWith([TWO[0], { name: "SITE", value: "acme" }]);
  });

  it("pairs_field_add_gives_a_blank_pair_at_the_end", () => {
    const changed = pairs(TWO);
    fireEvent.click(screen.getByRole("button", { name: "Add Variable" }));
    expect(changed).toHaveBeenCalledWith([...TWO, { name: "", value: "" }]);
  });

  it("pairs_field_remove_drops_only_that_pair", () => {
    const changed = pairs(TWO);
    fireEvent.click(screen.getByRole("button", { name: "Remove variable 1" }));
    expect(changed).toHaveBeenCalledWith([TWO[1]]);
  });

  const editing = (shown: Pair[]) => {
    const [current, setCurrent] = createSignal(shown);
    render(() => (
      <Page title="Tracker" lead="">
        <PairsField label="Variables" one="Variable" pairs={current()} onChange={setCurrent} />
      </Page>
    ));
    return current;
  };

  it.each([
    ["the second click of a double click", 1, 2],
    ["a click", 0, 1],
    ["a key press", 0, 0],
  ])("pairs_field_remove_by_%s_on_the_pair_that_moved_up_leaves_%i_pairs", (_, left, detail) => {
    const current = editing(TWO);
    const remove = () => screen.getByRole("button", { name: "Remove variable 1" });
    fireEvent.click(remove(), { detail: 1 });
    fireEvent.click(remove(), { detail });
    expect(current()).toHaveLength(left);
  });

  it("pairs_field_typing_keeps_keyboard_focus_in_the_field_typed_in", () => {
    const current = editing(TWO);
    const typed = screen.getByLabelText("Variable 2 value");
    typed.focus();
    fireEvent.input(typed, { target: { value: "acme-2" } });
    expect(current()[1]?.value).toBe("acme-2");
    expect(document.activeElement).toBe(typed);
  });

  const removing = (shown: Pair[], button: string) => {
    editing(shown);
    const remove = screen.getByRole("button", { name: button });
    remove.focus();
    fireEvent.click(remove);
  };

  it("pairs_field_remove_on_a_pair_with_one_below_moves_keyboard_focus_to_the_remove_that_moved_up", () => {
    removing(TWO, "Remove variable 1");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Remove variable 1" }));
  });

  it("pairs_field_remove_on_the_last_pair_moves_keyboard_focus_to_the_remove_above", () => {
    removing(TWO, "Remove variable 2");
    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Remove variable 1" }));
  });

  it("pairs_field_remove_on_the_only_pair_moves_keyboard_focus_to_the_page_heading", () => {
    removing(TWO.slice(0, 1), "Remove variable 1");
    expect(document.activeElement).toBe(screen.getByRole("heading", { level: 1 }));
  });

  it("pairs_field_secret_values_are_hidden_and_names_are_not", () => {
    pairs(TWO);
    expect(screen.getByLabelText<HTMLInputElement>("Variable 2 value").type).toBe("password");
    expect(screen.getByLabelText<HTMLInputElement>("Variable 2 name").type).toBe("text");
  });

  it("pairs_field_group_is_named_by_its_label_and_described_by_its_hint", () => {
    pairs(TWO);
    expect(noteOf(screen.getByRole("group", { name: "Variables" }))).toBe(
      "Values the program reads.",
    );
  });

  it("pairs_field_with_an_error_marks_every_name_and_is_described_by_the_error", () => {
    pairs(TWO, "TRACKER_TOKEN isn't set in your shell.");
    const group = screen.getByRole("group", { name: "Variables" });
    expect(noteOf(group)).toBe("TRACKER_TOKEN isn't set in your shell.");
    const names = ["Variable 1 name", "Variable 2 name"].map((label) =>
      screen.getByLabelText(label).getAttribute("aria-invalid"),
    );
    expect(names).toEqual(["true", "true"]);
    expect(document.activeElement).toBe(screen.getByLabelText("Variable 1 name"));
  });
});
