import { describe, expect, it, vi } from "vitest";

import * as api from "./api";
import registered from "./commands.json";
import { daemon, resetDaemon } from "./test-daemon";

vi.mock("@tauri-apps/api/core", () => import("./test-daemon"));

type Call = (...args: unknown[]) => unknown;

async function invoked(): Promise<string[]> {
  resetDaemon();
  for (const call of Object.values(api)) {
    if (typeof call !== "function") continue;
    const args = Array.from({ length: call.length }, () => ({}));
    await Promise.resolve()
      .then(() => (call as Call)(...args))
      .catch(() => undefined);
  }
  return [...new Set(daemon.calls)].sort();
}

describe("App commands", () => {
  it("api_calls_each_command_the_app_registers_and_no_other", async () => {
    expect(await invoked()).toEqual([...registered].sort());
  });
});
