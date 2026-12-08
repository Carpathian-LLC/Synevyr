import { describe, expect, it } from "vitest";

import { ago, duration, elapsed, plural, revealed, revealedText } from "./text";

describe("ago", () => {
  it("says just now under a minute", () => {
    expect(ago(100, 130)).toBe("Just now");
  });

  it("says how long ago past a minute", () => {
    expect(ago(0, 180)).toBe("3 minutes ago");
  });

  it("treats a time in the future as just now", () => {
    expect(ago(200, 100)).toBe("Just now");
  });
});

describe("elapsed", () => {
  it("counts seconds under a minute", () => {
    expect(elapsed(10, 52)).toBe("42s");
  });

  it("counts minutes past a minute", () => {
    expect(elapsed(0, 125)).toBe("2 minutes");
  });
});

describe("plural", () => {
  it("keeps the word singular for one", () => {
    expect(plural(1, "model")).toBe("1 model");
  });

  it("adds an s for zero and for more than one", () => {
    expect(plural(0, "model")).toBe("0 models");
    expect(plural(12, "model")).toBe("12 models");
  });
});

describe("duration", () => {
  it("says less than a minute under sixty seconds", () => {
    expect(duration(59)).toBe("Less than a minute");
  });

  it("counts whole minutes under an hour", () => {
    expect(duration(60)).toBe("1 minute");
    expect(duration(3599)).toBe("59 minutes");
  });

  it("counts hours and leftover minutes under a day", () => {
    expect(duration(3600)).toBe("1 hour");
    expect(duration(3600 * 2 + 60 * 5)).toBe("2 hours, 5 minutes");
  });

  it("counts whole days from a day up", () => {
    expect(duration(86400 * 3 + 7200)).toBe("3 days");
  });
});

describe("revealed", () => {
  it("revealed_control_bidi_tag_and_zero_width_break_characters_become_their_code_points", () => {
    const text = "a\u{1B}[2Jb\u{202E}c\u{2066}\u{2069}d\u{E0041}e\u{200B}f\u{2060}g\r\u{7F}\u{9B}";
    expect(revealed(text)).toEqual([
      { text: "a", hidden: false },
      { text: "U+001B", hidden: true },
      { text: "[2Jb", hidden: false },
      { text: "U+202E", hidden: true },
      { text: "c", hidden: false },
      { text: "U+2066", hidden: true },
      { text: "U+2069", hidden: true },
      { text: "d", hidden: false },
      { text: "U+E0041", hidden: true },
      { text: "e", hidden: false },
      { text: "U+200B", hidden: true },
      { text: "f", hidden: false },
      { text: "U+2060", hidden: true },
      { text: "g", hidden: false },
      { text: "U+000D", hidden: true },
      { text: "U+007F", hidden: true },
      { text: "U+009B", hidden: true },
    ]);
  });

  it("revealed_carriage_return_before_a_line_feed_is_one_line_break_and_a_lone_one_stays_marked", () => {
    expect(revealed("Line one\r\nLine two\r\r\nLine three\r")).toEqual([
      { text: "Line one\nLine two", hidden: false },
      { text: "U+000D", hidden: true },
      { text: "\nLine three", hidden: false },
      { text: "U+000D", hidden: true },
    ]);
  });

  it("revealed_text_still_being_written_holds_back_only_a_carriage_return_at_its_end", () => {
    expect(revealed("Paid\rin full.\r", true)).toEqual([
      { text: "Paid", hidden: false },
      { text: "U+000D", hidden: true },
      { text: "in full.", hidden: false },
    ]);
  });

  it("revealed_line_breaks_tabs_joiners_direction_marks_and_any_script_stay_one_plain_part", () => {
    const text = "Line one\n\tשלום\u{200F} \u{1F469}\u{200D}\u{1F4BB} ภาษา\u{200C}ไทย";
    expect(revealed(text)).toEqual([{ text, hidden: false }]);
  });

  it("revealed_empty_text_has_no_parts", () => {
    expect(revealed("")).toEqual([]);
  });
});

describe("revealedText", () => {
  it("revealed_text_spells_each_hidden_character_as_its_code_point_in_place", () => {
    expect(revealedText("files.\u{202E}etirw\u{200B}")).toBe("files.U+202EetirwU+200B");
  });
});
