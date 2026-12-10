import { Show, createSignal, untrack } from "solid-js";

import { swapFocus } from "../focus";
import { Button, type ButtonKind, buttonLook } from "./Button";

export interface ConfirmProps {
  label: string;
  confirm: string;
  kind?: ButtonKind | undefined;
  disabled?: boolean;
  describedBy?: string | undefined;
  asking?: boolean;
  onCancel?: () => void;
  onConfirm: () => void;
}

export function Confirm(props: ConfirmProps) {
  const [asking, setAsking] = createSignal(untrack(() => props.asking === true));
  const cancel = () => {
    if (props.onCancel) {
      props.onCancel();
      return;
    }
    swapFocus(props.label, () => setAsking(false));
  };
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
          <Button onClick={cancel}>Cancel</Button>
        </div>
      </div>
    </Show>
  );
}
