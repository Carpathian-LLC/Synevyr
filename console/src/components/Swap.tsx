import type { JSX, ParentProps } from "solid-js";
import { Show, children, onCleanup, onMount } from "solid-js";

export interface SwapProps {
  when: boolean;
  fallback: JSX.Element;
  children: JSX.Element;
}

export function Swap(props: SwapProps) {
  let handOff = false;
  const Held = (held: ParentProps) => {
    const resolved = children(() => held.children);
    const elements = () =>
      resolved.toArray().filter((node): node is HTMLElement => node instanceof HTMLElement);
    onMount(() => {
      if (!handOff) return;
      handOff = false;
      elements()[0]?.focus();
    });
    onCleanup(() => {
      handOff = elements().some((element) => element.contains(document.activeElement));
    });
    return <>{resolved()}</>;
  };
  return (
    <Show when={props.when} fallback={<Held>{props.fallback}</Held>}>
      <Held>{props.children}</Held>
    </Show>
  );
}
