import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { Unreachable } from "./Notice";

afterEach(cleanup);

describe("Unreachable", () => {
  it("unreachable_names_each_provider_and_why", () => {
    render(() => (
      <Unreachable
        providers={[
          { provider: "cloud", reason: "Timed out." },
          { provider: "local", reason: "Nothing answered." },
        ]}
      />
    ));
    expect(screen.getAllByRole("status").map((notice) => notice.textContent)).toEqual([
      "cloud could not be reached. Timed out.",
      "local could not be reached. Nothing answered.",
    ]);
  });
});
