import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";

import { Message } from "./Conversation";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Message", () => {
  it("your_message_shows_no_name", () => {
    render(() => <Message from="you" text="Hi there" />);
    expect(screen.queryByText("You")).toBeNull();
    expect(document.querySelector(".message-foot")).toBeNull();
  });

  it("model_reply_names_the_model_under_the_bubble", () => {
    render(() => <Message from="model" author="local/m" text="Hello" />);
    const name = screen.getByText("local/m");
    const bubble = screen.getByText("Hello").closest(".message-text");
    expect(name.closest(".message-foot")).not.toBeNull();
    expect(bubble?.compareDocumentPosition(name)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it("copy_reply_shows_only_once_the_reply_is_written", () => {
    render(() => <Message from="model" author="local/m" text="Hel" writing />);
    expect(screen.queryByRole("button", { name: "Copy Reply" })).toBeNull();
    cleanup();
    render(() => <Message from="model" author="local/m" text="Hello" />);
    expect(screen.getByRole("button", { name: "Copy Reply" })).toBeTruthy();
  });

  it("copy_reply_puts_the_reply_on_the_clipboard", async () => {
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal("navigator", { ...navigator, clipboard: { writeText } });
    render(() => <Message from="model" author="local/m" text="**Hello**" />);
    fireEvent.click(screen.getByRole("button", { name: "Copy Reply" }));
    expect(writeText).toHaveBeenCalledWith("**Hello**");
    expect(await screen.findByRole("button", { name: "Copied" })).toBeTruthy();
  });

  it("copy_reply_says_when_the_clipboard_refuses", async () => {
    vi.stubGlobal("navigator", {
      ...navigator,
      clipboard: { writeText: () => Promise.reject(new Error("denied")) },
    });
    render(() => <Message from="model" author="local/m" text="Hello" />);
    fireEvent.click(screen.getByRole("button", { name: "Copy Reply" }));
    expect(await screen.findByRole("button", { name: "Couldn't copy" })).toBeTruthy();
  });
});
