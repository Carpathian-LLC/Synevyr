import { For } from "solid-js";

import { revealed } from "../text";

export interface RevealedProps {
  text: string;
  writing?: boolean | undefined;
}

export function Revealed(props: RevealedProps) {
  return (
    <For each={revealed(props.text, props.writing)}>
      {(part) =>
        part.hidden ? (
          <span class="hidden-char" title="A character that hides text on screen">
            {part.text}
          </span>
        ) : (
          part.text
        )
      }
    </For>
  );
}
