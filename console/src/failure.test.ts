import { describe, expect, it } from "vitest";

import { createFormFailure } from "./failure";

const failedAt = (field: string) => {
  const failure = createFormFailure(() => []);
  failure.fail({ code: -32602, message: "Every step needs a name.", field });
  return failure;
};

describe("createFormFailure", () => {
  it("form_failure_clear_inside_clears_a_failure_at_a_field_within", () => {
    const failure = failedAt("/steps/1/name");
    failure.clearInside("/steps");
    expect(failure.errorAt("/steps/1/name")).toBeUndefined();
  });

  it("form_failure_clear_inside_keeps_a_failure_at_the_parent_itself", () => {
    const failure = failedAt("/steps");
    failure.clearInside("/steps");
    expect(failure.errorAt("/steps")).toBe("Every step needs a name.");
  });
});
