import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { fullRun, step } from "../test-support";
import { Decision } from "./Decision";

afterEach(cleanup);

describe("Decision", () => {
  it("decision_output_with_a_hidden_character_shows_it_marked", () => {
    const run = fullRun({
      status: "waiting",
      steps: [
        step({ output: "Pay \u{202E}0001 to the supplier." }),
        step({ name: "Approve", kind: "approval", status: "waiting", output: "" }),
      ],
    });
    render(() => <Decision run={run} onDecided={() => undefined} />);
    expect(screen.getByText("U+202E").className).toBe("hidden-char");
  });
});
