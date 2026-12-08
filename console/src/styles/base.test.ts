import { describe, expect, it } from "vitest";

import base from "./base.css?raw";

const LENGTH =
  /(?:\d*\.)?\d+(?:px|cm|mm|q|in|pc|pt|r?em|r?ex|r?cap|r?ch|r?ic|r?lh|[sld]?v(?:w|h|i|b|min|max)|cq(?:w|h|i|b|min|max))\b/gi;

const lengthsIn = (css: string) => css.match(LENGTH) ?? [];

describe("base.css", () => {
  it("base_css_is_read_as_written", () => {
    expect(base).toContain("var(--space-");
  });

  it("base_css_takes_every_length_from_a_token", () => {
    expect(lengthsIn(base)).toEqual([]);
  });

  it.each(["4px", "1.5rem", ".5em", "10dvh", "2vmin", "3cqi", "1lh", "2Q", "1in", "3ex"])(
    "lengths_in_a_rule_with_%s_finds_it",
    (length) => {
      expect(lengthsIn(`margin: ${length};`)).toEqual([length]);
    },
  );

  it("lengths_in_tokens_fractions_and_percentages_finds_none", () => {
    const rule = "gap: var(--space-2); grid-template-columns: 1fr 2fr; width: 100%;";
    expect(lengthsIn(rule)).toEqual([]);
  });
});
