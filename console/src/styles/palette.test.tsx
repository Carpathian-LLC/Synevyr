import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { Button } from "../components/Button";
import { CallCard, GoalReport } from "../components/CallCard";
import { Card } from "../components/Card";
import { Composer, Conversation, Message } from "../components/Conversation";
import { Decision } from "../components/Decision";
import { SwitchField, TextField } from "../components/Field";
import { Tabs } from "../components/Stat";
import { makerLink, renderSidebar, sidebarFooter, toolCall, waitingRun } from "../test-support";
import "./tokens.css";
import "./base.css";

const BODY_TEXT_AA = 4.5;

const channel = (value: string) => {
  const share = Number(value) / 255;
  return share <= 0.03928 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
};

const luminance = (color: string) => {
  const [red = 0, green = 0, blue = 0] = (color.match(/[\d.]+/g) ?? []).map(channel);
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
};

const ratio = (first: string, second: string) => {
  const [lighter, darker] = [luminance(first), luminance(second)].sort((a, b) => b - a);
  return ((lighter ?? 0) + 0.05) / ((darker ?? 0) + 0.05);
};

const over = (top: string, bottom: string) => {
  const [red = 0, green = 0, blue = 0, alpha = 1] = (top.match(/[\d.]+/g) ?? []).map(Number);
  const under = (bottom.match(/[\d.]+/g) ?? []).map(Number);
  const mix = (value: number, index: number) => value * alpha + (under[index] ?? 0) * (1 - alpha);
  return `rgb(${[red, green, blue].map(mix).join(", ")})`;
};

const backdrop = (element: Element) => {
  const layers: string[] = [];
  for (let at: Element | null = element; at; at = at.parentElement) {
    layers.push(getComputedStyle(at).backgroundColor);
  }
  return layers.reduceRight((under, top) => over(top, under));
};

const contrast = (text: Element) => ratio(getComputedStyle(text).color, backdrop(text));

const token = (name: string) => {
  const { getByText } = render(() => <span style={{ color: `var(${name})` }}>{name}</span>);
  return getComputedStyle(getByText(name)).color;
};

const modelReply = (text: string) =>
  render(() => <Message from="model" author="local/m" text={text} />);

const renderChips = () =>
  render(() => (
    <main class="page">
      <Tabs
        kind="chips"
        tabs={[
          { key: "all", label: "All", count: 6 },
          { key: "testing", label: "Security Testing", count: 4 },
        ]}
        current="all"
        onSelect={() => undefined}
      />
    </main>
  ));

afterEach(cleanup);

describe("palette", () => {
  it("sidebar_maker_link_at_rest_is_underlined", () => {
    renderSidebar();
    expect(getComputedStyle(makerLink()).textDecorationLine).toBe("underline");
  });

  it("sidebar_maker_link_is_the_grey_of_the_by_before_it", () => {
    renderSidebar();
    expect(getComputedStyle(makerLink()).color).toBe(getComputedStyle(sidebarFooter()).color);
  });

  it("sidebar_footer_text_on_the_sidebar_meets_body_text_aa", () => {
    renderSidebar();
    expect(contrast(sidebarFooter())).toBeGreaterThanOrEqual(BODY_TEXT_AA);
    expect(contrast(makerLink())).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("sidebar_count_on_the_attention_pink_meets_body_text_aa", () => {
    renderSidebar();
    expect(contrast(screen.getByText("3"))).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("root_declares_the_dark_color_scheme", () => {
    expect(getComputedStyle(document.documentElement).colorScheme).toBe("dark");
  });

  it("selected_text_takes_the_primary_button_colors_not_the_system_highlight", () => {
    render(() => <Button kind="primary">Save</Button>);
    const primary = getComputedStyle(screen.getByRole("button", { name: "Save" }));
    const selected = getComputedStyle(document.body, "::selection");
    expect([selected.backgroundColor, selected.color]).toEqual([
      primary.backgroundColor,
      primary.color,
    ]);
  });

  it("focus_ring_on_a_button_or_a_sidebar_item_is_the_light_primary", () => {
    renderSidebar();
    render(() => <Button kind="primary">Save</Button>);
    render(() => <span style={{ color: "var(--primary-light)" }}>Ring</span>);
    const ring = getComputedStyle(screen.getByText("Ring")).color;
    for (const name of ["Save", "Home, 3 waiting"]) {
      const control = screen.getByRole("button", { name });
      control.focus();
      const { outlineStyle, outlineColor } = getComputedStyle(control);
      expect([name, outlineStyle, outlineColor]).toEqual([name, "solid", ring]);
    }
  });

  it("text_cursor_in_a_field_is_the_light_primary", () => {
    render(() => <TextField label="Name" value="" onInput={() => undefined} />);
    render(() => <span style={{ color: "var(--primary-light)" }}>Cursor</span>);
    const cursor = getComputedStyle(screen.getByText("Cursor")).color;
    expect(getComputedStyle(screen.getByLabelText("Name")).caretColor).toBe(cursor);
  });

  it("native_control_takes_the_primary_not_the_system_accent", () => {
    render(() => <SwitchField label="Open at login" checked={false} onChange={() => undefined} />);
    render(() => <span style={{ color: "var(--primary)" }}>Accent</span>);
    const accent = getComputedStyle(screen.getByText("Accent")).color;
    expect(getComputedStyle(screen.getByRole("switch")).accentColor).toBe(accent);
  });

  it("switch_with_its_state_unknown_is_hidden_in_the_place_it_takes", () => {
    render(() => (
      <SwitchField label="Open at login" checked={undefined} onChange={() => undefined} />
    ));
    const style = getComputedStyle(screen.getByRole("switch", { hidden: true }));
    expect(style.visibility).toBe("hidden");
    expect(style.display).not.toBe("none");
  });

  it("switch_marked_invalid_is_outlined_in_the_error_red", () => {
    render(() => (
      <SwitchField
        label="web.fetch"
        checked={false}
        onChange={() => undefined}
        error="Not saved."
      />
    ));
    render(() => <span style={{ color: "var(--error)" }}>Error</span>);
    const red = getComputedStyle(screen.getByText("Error")).color;
    expect(getComputedStyle(screen.getByRole("switch")).boxShadow).toContain(red);
  });

  it("button_primary_text_on_the_primary_meets_body_text_aa", () => {
    render(() => <Button kind="primary">Save</Button>);
    const button = screen.getByRole("button", { name: "Save" });
    expect(contrast(button)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("button_primary_text_is_white", () => {
    render(() => <Button kind="primary">Save</Button>);
    const text = getComputedStyle(screen.getByRole("button", { name: "Save" })).color;
    expect(luminance(text)).toBeCloseTo(1);
  });

  it("button_primary_hover_is_darker_than_the_primary_so_its_white_text_gains_contrast", () => {
    expect(luminance(token("--primary-hover"))).toBeLessThan(luminance(token("--primary")));
  });

  it("button_secondary_looks_like_neither_the_default_nor_the_primary", () => {
    render(() => (
      <>
        <Button>Back</Button>
        <Button kind="secondary">Stop</Button>
        <Button kind="primary">Save</Button>
      </>
    ));
    const look = (name: string) => {
      const { backgroundColor, borderColor, color } = getComputedStyle(
        screen.getByRole("button", { name }),
      );
      return [backgroundColor, borderColor, color];
    };
    expect(look("Stop")).not.toEqual(look("Back"));
    expect(look("Stop")).not.toEqual(look("Save"));
  });

  it("button_secondary_text_inside_a_card_meets_body_text_aa", () => {
    render(() => (
      <Card>
        <Button kind="secondary">Stop</Button>
      </Card>
    ));
    const button = screen.getByRole("button", { name: "Stop" });
    expect(contrast(button)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("faint_text_on_a_hovered_card_meets_body_text_aa", () => {
    render(() => (
      <div style={{ "background-color": "var(--surface-hover)" }}>
        <span style={{ color: "var(--text-faint)" }}>Hint</span>
      </div>
    ));
    expect(contrast(screen.getByText("Hint"))).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("decision_hint_inside_a_card_meets_body_text_aa", () => {
    render(() => (
      <Card>
        <Decision run={waitingRun()} onDecided={() => undefined} />
      </Card>
    ));
    const hint = screen.getByText("Approve finishes the run. Reject ends it as failed.");
    expect(contrast(hint)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("tool_call_waiting_hint_inside_a_card_meets_body_text_aa", () => {
    render(() => (
      <Card>
        <CallCard call={toolCall({ grade: "G3" })} />
      </Card>
    ));
    const hint = screen.getByText(
      "Approve runs it with the details above. Decline tells the model it didn't run.",
    );
    expect(contrast(hint)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("tool_call_waiting_in_a_run_wraps_its_three_buttons_on_a_narrow_window", () => {
    render(() => (
      <Card>
        <CallCard call={toolCall({})} run={7} />
      </Card>
    ));
    const buttons = screen.getByRole("button", { name: "Approve and Let It Run" }).parentElement;
    expect(buttons && getComputedStyle(buttons).flexWrap).toBe("wrap");
  });

  it("goal_report_summary_keeps_the_models_line_breaks", () => {
    const summary = "Found three dates.\nAll are in 2026.";
    render(() => (
      <GoalReport
        call={toolCall({ tool: "run.goal_met", status: "done", arguments: { summary } })}
      />
    ));
    const shown = screen.getByText((_, element) => element?.textContent === summary);
    expect(getComputedStyle(shown).whiteSpace).toBe("pre-wrap");
  });

  it("hidden_character_mark_on_a_waiting_tool_call_inside_a_card_meets_body_text_aa", () => {
    render(() => (
      <Card>
        <CallCard call={toolCall({ arguments: { url: "https://files.example/\u{202E}" } })} />
      </Card>
    ));
    expect(contrast(screen.getByText("U+202E"))).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("your_message_bubble_is_the_primary_blue_and_meets_body_text_aa", () => {
    render(() => <Message from="you" author="You" text="Hi" />);
    expect(backdrop(screen.getByText("Hi"))).toBe(token("--primary"));
    expect(contrast(screen.getByText("Hi"))).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("model_reply_bubble_is_a_quiet_surface_not_the_primary_blue", () => {
    modelReply("Hello");
    expect(backdrop(screen.getByText("Hello"))).not.toBe(token("--primary"));
  });

  it("conversation_draws_no_box_around_the_messages", () => {
    render(() => <Conversation>{null}</Conversation>);
    const log = getComputedStyle(screen.getByRole("log"));
    expect([log.borderTopWidth, log.backgroundColor]).toEqual(["0px", "rgba(0, 0, 0, 0)"]);
  });

  it("composer_send_and_stop_are_round_buttons", () => {
    const busy = (value: boolean) =>
      render(() => (
        <Composer
          value=""
          busy={value}
          onInput={() => undefined}
          onSend={() => undefined}
          onStop={() => undefined}
        />
      ));
    busy(false);
    busy(true);
    for (const name of ["Send", "Stop"]) {
      expect(getComputedStyle(screen.getByRole("button", { name })).borderTopLeftRadius).toBe(
        "999px",
      );
    }
  });

  it("model_reply_text_on_its_bubble_meets_body_text_aa", () => {
    modelReply("Hello");
    expect(contrast(screen.getByText("Hello"))).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("hidden_character_mark_in_a_model_reply_meets_body_text_aa", () => {
    modelReply("Pay \u{202E}now");
    expect(contrast(screen.getByText("U+202E"))).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("selected_text_in_a_model_reply_stands_apart_from_its_bubble", () => {
    modelReply("Hello");
    const text = screen.getByText("Hello");
    const selected = getComputedStyle(text, "::selection");
    expect(selected.backgroundColor).not.toBe(backdrop(text));
    expect(ratio(selected.color, selected.backgroundColor)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
  });

  it("working_dots_move_only_when_the_system_allows_motion", () => {
    const rules = Array.from(document.styleSheets).flatMap((sheet) => Array.from(sheet.cssRules));
    const animated = (list: readonly CSSRule[]) =>
      list.flatMap((rule) =>
        rule instanceof CSSStyleRule && rule.style.getPropertyValue("animation").includes("working")
          ? [rule.selectorText]
          : [],
      );
    const motionAllowed = rules.flatMap((rule) =>
      rule instanceof CSSMediaRule &&
      rule.media.mediaText.includes("prefers-reduced-motion: no-preference")
        ? Array.from(rule.cssRules)
        : [],
    );
    expect(animated(rules)).toEqual([]);
    expect(animated(motionAllowed)).toContain(".working span");
  });

  it("category_chips_stay_on_one_row_and_scroll_instead_of_wrapping", () => {
    renderChips();
    const row = screen.getByRole("tablist");
    expect(getComputedStyle(row).display).toBe("flex");
    expect(getComputedStyle(row).flexWrap).toBe("nowrap");
    expect(getComputedStyle(row).overflowX).toBe("auto");
    for (const chip of screen.getAllByRole("tab")) {
      expect(getComputedStyle(chip).whiteSpace).toBe("nowrap");
      expect(getComputedStyle(chip).borderTopLeftRadius).toBe("999px");
    }
  });

  it("category_chips_label_and_count_meet_body_text_aa_chosen_or_not", () => {
    renderChips();
    for (const name of ["All", "Security Testing"]) {
      const chip = screen.getByRole("tab", { name: new RegExp(`^${name}`) });
      expect(contrast(chip)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
      expect(contrast(chip.lastElementChild ?? chip)).toBeGreaterThanOrEqual(BODY_TEXT_AA);
    }
  });

  it("category_chip_chosen_is_the_primary_blue", () => {
    renderChips();
    const chosen = screen.getByRole("tab", { selected: true });
    expect(getComputedStyle(chosen).backgroundColor).toBe(token("--primary"));
  });
});
