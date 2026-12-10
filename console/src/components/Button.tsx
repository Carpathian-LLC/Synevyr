import type { ParentProps, Ref } from "solid-js";
import { Show } from "solid-js";

import { Icon, type IconName } from "./Icon";

export type ButtonKind = "primary" | "secondary" | "danger" | "quiet";

export interface ButtonProps extends ParentProps {
  kind?: ButtonKind | undefined;
  type?: "button" | "submit";
  icon?: IconName | undefined;
  large?: boolean;
  disabled?: boolean;
  label?: string;
  describedBy?: string | undefined;
  ref?: Ref<HTMLButtonElement>;
  onClick?: () => void;
}

export const buttonLook = (kind: ButtonKind | undefined, large = false) => ({
  "button-primary": kind === "primary",
  "button-secondary": kind === "secondary",
  "button-danger": kind === "danger",
  "button-quiet": kind === "quiet",
  "button-large": large,
});

export function Button(props: ButtonProps) {
  return (
    <button
      ref={props.ref}
      type={props.type ?? "button"}
      class="button"
      classList={buttonLook(props.kind, props.large === true)}
      disabled={props.disabled}
      aria-label={props.label}
      aria-describedby={props.describedBy}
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
