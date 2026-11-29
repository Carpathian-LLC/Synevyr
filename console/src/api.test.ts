import { describe, expect, it } from "vitest";

import { CANCELLED, failureOf } from "./api";

describe("failureOf", () => {
  it("keeps the daemon's code and message", () => {
    expect(failureOf({ code: 1101, message: "No connected provider offers x." })).toEqual({
      code: 1101,
      message: "No connected provider offers x.",
    });
  });

  it("recognizes a cancellation by its code", () => {
    expect(failureOf({ code: CANCELLED, message: "Cancelled" }).code).toBe(1002);
  });

  it("gives a plain string error code 0", () => {
    expect(failureOf("window closed")).toEqual({ code: 0, message: "window closed" });
  });

  it("reads the daemon's failure out of the error a resource wraps it in", () => {
    const wrapped = new Error("Unknown error", { cause: { code: 1101, message: "No model." } });
    expect(failureOf(wrapped)).toEqual({ code: 1101, message: "No model." });
  });

  it("gives an error without a numeric code code 0", () => {
    expect(failureOf({ message: "broken" })).toEqual({ code: 0, message: "broken" });
  });
});
