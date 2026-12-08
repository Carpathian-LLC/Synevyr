import type { JSX, ParentProps } from "solid-js";
import { Show, children } from "solid-js";

export const withSaved = (listed: string[], saved: string[]) => [
  ...listed,
  ...saved.filter((name) => !listed.includes(name)),
];

export interface ChoiceGroupProps extends ParentProps {
  label: string;
  more?: JSX.Element;
}

export function ChoiceGroup(props: ChoiceGroupProps) {
  const more = children(() => props.more);
  return (
    <div class="choice-group" role="group" aria-label={props.label}>
      {props.children}
      <Show when={more()}>
        <div class="choice-more">{more()}</div>
      </Show>
    </div>
  );
}
