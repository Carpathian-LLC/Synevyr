import type { JSX, ParentProps } from "solid-js";
import { Show, onCleanup, onMount } from "solid-js";

import { writtenSoFar } from "../text";
import { Button } from "./Button";
import { TextField } from "./Field";
import { Revealed } from "./Revealed";
import { Swap } from "./Swap";

export function Conversation(props: ParentProps) {
  let log: HTMLDivElement | undefined;
  let following = true;

  const follow = () => {
    if (log && following) log.scrollTop = log.scrollHeight;
  };

  onMount(() => {
    const watch = new MutationObserver((changes) => {
      if (changes.some((change) => change.target === log && change.addedNodes.length > 0)) {
        following = true;
      }
      follow();
    });
    if (log) watch.observe(log, { childList: true, subtree: true, characterData: true });
    follow();
    onCleanup(() => watch.disconnect());
  });

  return (
    <div
      ref={log}
      class="conversation"
      role="log"
      aria-label="Conversation"
      tabindex="0"
      onScroll={(event) => {
        const box = event.currentTarget;
        following = box.scrollTop + box.clientHeight >= box.scrollHeight - 1;
      }}
    >
      {props.children}
    </div>
  );
}

export interface MessageProps extends ParentProps {
  from: "you" | "model";
  author: string;
  note?: string | undefined;
  mark?: JSX.Element;
  text: string;
  writing?: boolean;
  working?: boolean;
}

export function Message(props: MessageProps) {
  const written = () => writtenSoFar(props.text, props.writing);
  return (
    <div
      class="message"
      classList={{ "message-you": props.from === "you", "message-model": props.from === "model" }}
    >
      <div class="message-author">
        <span>{props.author}</span>
        <Show when={props.note}>
          <span class="message-note">{props.note}</span>
        </Show>
        {props.mark}
      </div>
      {props.children}
      <Show
        when={written() !== ""}
        fallback={
          <Show when={props.working}>
            <div class="message-working">
              <Working />
            </div>
          </Show>
        }
      >
        <div class="message-text">
          <Show when={props.from === "model"} fallback={props.text}>
            <Revealed text={props.text} writing={props.writing} />
          </Show>
        </div>
      </Show>
    </div>
  );
}

export function Working() {
  return (
    <span class="working" role="status" aria-label="Working">
      <span />
      <span />
      <span />
    </span>
  );
}

export interface ComposerProps {
  value: string;
  busy: boolean;
  onInput: (value: string) => void;
  onSend: () => void;
  onStop: () => void;
}

export function Composer(props: ComposerProps) {
  return (
    <div class="composer">
      <TextField
        label="Message"
        multiline
        value={props.value}
        hint="Enter sends. Shift and Enter adds a new line."
        onInput={(value) => props.onInput(value)}
        onSubmit={() => props.onSend()}
      />
      <Swap
        when={props.busy}
        fallback={
          <Button kind="primary" onClick={() => props.onSend()}>
            Send
          </Button>
        }
      >
        <Button kind="secondary" icon="stop" onClick={() => props.onStop()}>
          Stop
        </Button>
      </Swap>
    </div>
  );
}
