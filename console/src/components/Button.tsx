import type { ParentProps } from "solid-js";
import { Show } from "solid-js";

import { Icon, type IconName } from "./Icon";

export type ButtonKind = "primary" | "secondary" | "danger" | "quiet";

export interface ButtonProps extends ParentProps {
  kind?: ButtonKind;
  type?: "button" | "submit";
  icon?: IconName;
  large?: boolean;
  disabled?: boolean;
  label?: string;
  onClick?: () => void;
}

export function Button(props: ButtonProps) {
  return (
    <button
      type={props.type ?? "button"}
      class="button"
      classList={{
        "button-primary": props.kind === "primary",
        "button-danger": props.kind === "danger",
        "button-quiet": props.kind === "quiet",
        "button-large": props.large === true,
      }}
      disabled={props.disabled}
      aria-label={props.label}
      title={props.label}
      onClick={(event) => {
        event.stopPropagation();
        props.onClick?.();
      }}
    >
      <Show when={props.icon}>{(name) => <Icon name={name()} />}</Show>
      {props.children}
    </button>
  );
}
