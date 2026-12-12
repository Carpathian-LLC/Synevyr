import type { JSX, ParentProps } from "solid-js";
import { Show, onCleanup, onMount } from "solid-js";

import { writtenSoFar } from "../text";
import { Button } from "./Button";
import { CopyButton } from "./CopyButton";
import { TextField } from "./Field";
import { Markdown } from "./Markdown";
import { Swap } from "./Swap";

export function Conversation(props: ParentProps<{ short?: boolean }>) {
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
      classList={{ "conversation-short": props.short === true }}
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
  author?: string;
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
        <Show when={props.from === "model"} fallback={<div class="message-text">{props.text}</div>}>
          <div class="message-text message-markdown">
            <Markdown text={written()} />
          </div>
        </Show>
      </Show>
      <Show when={props.from === "model"}>
        <div class="message-foot">
          <span class="message-author">{props.author}</span>
          <Show when={props.note}>
            <span class="message-note">{props.note}</span>
          </Show>
          {props.mark}
          <Show when={written() !== "" && props.writing !== true}>
            <CopyButton text={props.text} label="Copy Reply" />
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
        fallback={<Button kind="primary" icon="up" label="Send" onClick={() => props.onSend()} />}
      >
        <Button kind="secondary" icon="stop" label="Stop" onClick={() => props.onStop()} />
      </Swap>
    </div>
  );
}
