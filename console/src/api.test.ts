import { describe, expect, it, vi } from "vitest";

import { CANCELLED, cancel, failureOf } from "./api";
import { answer, resetDaemon } from "./test-daemon";

vi.mock("@tauri-apps/api/core", () => import("./test-daemon"));

describe("cancel", () => {
  it("cancel_the_app_cannot_take_settles_without_a_rejection", async () => {
    resetDaemon();
    answer("cancel", () => {
      throw { code: 0, message: "The window is closing." };
    });
    await expect(cancel("r1")).resolves.toBeNull();
  });
});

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

  it("keeps the field the daemon pointed at", () => {
    const refused = { code: -32602, message: "Every step needs a name.", field: "/steps/1/name" };
    expect(failureOf(refused)).toEqual(refused);
  });

  it("leaves out a field that isn't a pointer", () => {
    expect(failureOf({ code: -32602, message: "Bad.", field: 3 })).not.toHaveProperty("field");
  });
});
