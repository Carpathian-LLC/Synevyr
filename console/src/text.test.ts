import { describe, expect, it } from "vitest";

import { ago, duration, elapsed, plural } from "./text";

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
