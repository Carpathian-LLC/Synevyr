import { cleanup, fireEvent, screen } from "@solidjs/testing-library";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, describe, expect, it, vi } from "vitest";

import { SYNEVYR_PAGE } from "../api";
import { makerLink, renderSidebar } from "../test-support";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

afterEach(() => {
  cleanup();
  vi.mocked(invoke).mockReset();
});

const REFUSED = `Synevyr couldn't open ${SYNEVYR_PAGE} in your browser (no browser is set). Set a default browser in your system settings, or open the address yourself.`;

const openPage = () => fireEvent.click(makerLink());

describe("Sidebar", () => {
  it("sidebar_maker_link_browser_refuses_says_what_could_not_be_done", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({ code: 0, message: REFUSED });
    renderSidebar();
    openPage();
    expect((await screen.findByRole("alert")).textContent).toBe(REFUSED);
  });

  it("sidebar_maker_link_opening_again_keeps_the_refusal_until_the_answer", async () => {
    vi.mocked(invoke)
      .mockRejectedValueOnce({ code: 0, message: REFUSED })
      .mockReturnValueOnce(new Promise(() => undefined));
    renderSidebar();
    openPage();
    await screen.findByRole("alert");
    openPage();
    await Promise.resolve();
    expect(screen.getByRole("alert").textContent).toBe(REFUSED);
  });

  it("sidebar_maker_link_opens_after_a_refusal_clears_the_refusal", async () => {
    vi.mocked(invoke)
      .mockRejectedValueOnce({ code: 0, message: REFUSED })
      .mockResolvedValueOnce(null);
    renderSidebar();
    openPage();
    await screen.findByRole("alert");
    openPage();
    await vi.waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  });
});
