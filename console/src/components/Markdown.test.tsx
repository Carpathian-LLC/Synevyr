import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { Markdown } from "./Markdown";

const show = (text: string) => render(() => <Markdown text={text} />).container;

describe("Markdown", () => {
  afterEach(cleanup);

  it("markdown_bold_lists_and_code_render_as_elements", () => {
    const box = show("**Hi** there\n\n- one\n- two\n\n1. first\n\n```\nlet x = 1;\n```");
    expect(box.querySelector("strong")?.textContent).toBe("Hi");
    expect(box.querySelectorAll("ul > li")).toHaveLength(2);
    expect(box.querySelector("ol > li")?.textContent).toBe("first");
    expect(box.querySelector("pre code")?.textContent).toBe("let x = 1;");
    expect(box.textContent).not.toContain("**");
  });

  it("markdown_heading_shows_below_the_page_headings", () => {
    show("# Plan\n\nSteps follow.");
    expect(screen.queryByRole("heading", { level: 3, name: "Plan" })).not.toBeNull();
  });

  it("markdown_inline_code_emphasis_and_strikethrough_drop_their_marks", () => {
    const box = show("Run `ls`, *now*, ~~later~~.");
    expect(box.querySelector("code")?.textContent).toBe("ls");
    expect(box.querySelector("em")?.textContent).toBe("now");
    expect(box.querySelector("s")?.textContent).toBe("later");
    expect(box.textContent).toBe("Run ls, now, later.");
  });

  it("markdown_link_shows_its_text_and_address_and_never_navigates", () => {
    const box = show("Read [the docs](https://example.com/docs).");
    expect(box.querySelector("a")).toBeNull();
    expect(box.textContent).toContain("the docs");
    expect(box.querySelector(".markdown-address")?.textContent).toBe("https://example.com/docs");
  });

  it("markdown_image_shows_only_its_description", () => {
    const box = show("![a cat](https://example.com/cat.png)");
    expect(box.querySelector("img")).toBeNull();
    expect(box.textContent).toContain("a cat");
  });

  it("markdown_raw_html_shows_as_text", () => {
    const box = show("<b>hi</b> and <script>x</script>");
    expect(box.querySelector("b")).toBeNull();
    expect(box.querySelector("script")).toBeNull();
    expect(box.textContent).toContain("<b>hi</b>");
  });

  it("markdown_hidden_character_still_shows_as_a_code", () => {
    const box = show("**a‮b**");
    expect(box.querySelector("strong .hidden-char")?.textContent).toBe("U+202E");
  });

  it("markdown_table_shows_its_header_and_rows", () => {
    const box = show("| Port | State |\n| --- | --- |\n| 22 | open |");
    expect([...box.querySelectorAll("th")].map((cell) => cell.textContent)).toEqual([
      "Port",
      "State",
    ]);
    expect([...box.querySelectorAll("td")].map((cell) => cell.textContent)).toEqual(["22", "open"]);
  });

  it("markdown_quote_keeps_its_text_without_the_marks", () => {
    const box = show("> first line\n> second line");
    expect(box.querySelector("blockquote")?.textContent?.replace(/\s+/g, " ").trim()).toBe(
      "first line second line",
    );
  });
});
