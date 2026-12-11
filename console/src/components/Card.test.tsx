import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { Card } from "./Card";

afterEach(cleanup);

describe("Card", () => {
  it("card_actions_sit_together_in_one_group", () => {
    render(() => (
      <Card
        title="Red Team"
        actions={
          <>
            <span>Not Requested</span>
            <button type="button">Apply</button>
          </>
        }
      />
    ));
    const pill = screen.getByText("Not Requested");
    const apply = screen.getByRole("button", { name: "Apply" });
    expect(pill.parentElement?.classList.contains("card-actions")).toBe(true);
    expect(apply.parentElement).toBe(pill.parentElement);
  });

  it("card_with_an_icon_lines_its_body_up_with_the_title", () => {
    render(() => (
      <Card title="Basic" icon="lock">
        <p>Opens</p>
      </Card>
    ));
    const card = screen.getByText("Opens").closest(".card");
    expect(card?.classList.contains("card-marked")).toBe(true);
  });

  it("card_without_an_icon_keeps_its_body_at_the_edge", () => {
    render(() => (
      <Card title="Plain">
        <p>Body</p>
      </Card>
    ));
    const card = screen.getByText("Body").closest(".card");
    expect(card?.classList.contains("card-marked")).toBe(false);
  });
});
