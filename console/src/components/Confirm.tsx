import { Show, createSignal } from "solid-js";

import { swapFocus } from "../focus";
import { Button, type ButtonKind, buttonLook } from "./Button";

export interface ConfirmProps {
  label: string;
  confirm: string;
  kind?: ButtonKind | undefined;
  disabled?: boolean;
  describedBy?: string | undefined;
  onConfirm: () => void;
}

export function Confirm(props: ConfirmProps) {
  const [asking, setAsking] = createSignal(false);
  return (
    <Show
      when={asking()}
      fallback={
        <Button
          kind={props.kind}
          disabled={props.disabled === true}
          describedBy={props.describedBy}
          onClick={() => swapFocus("Cancel", () => setAsking(true))}
        >
          {props.label}
        </Button>
      }
    >
      <div class="row confirm-pair">
        <Button
          kind="danger"
          disabled={props.disabled === true}
          describedBy={props.describedBy}
          onClick={() => props.onConfirm()}
        >
          {props.confirm}
        </Button>
        <div class="confirm-cancel">
          <span class="button" classList={buttonLook(props.kind)} aria-hidden="true">
            {props.label}
          </span>
          <Button onClick={() => swapFocus(props.label, () => setAsking(false))}>Cancel</Button>
        </div>
      </div>
    </Show>
  );
}
