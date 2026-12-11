import { Show, createSignal, untrack } from "solid-js";

import { createFormFailure } from "../failure";
import { Button } from "./Button";
import { Dialog } from "./Dialog";
import { TextField } from "./Field";
import { Notice } from "./Notice";

export interface NameDialogProps {
  title: string;
  label: string;
  button: string;
  field: string;
  start: string;
  failed: string;
  onSubmit: (name: string) => Promise<void>;
  onClose: () => void;
}

export function NameDialog(props: NameDialogProps) {
  const [value, setValue] = createSignal(untrack(() => props.start));
  const [busy, setBusy] = createSignal(false);
  const refusal = createFormFailure(() => [props.field]);

  const send = async () => {
    if (busy()) return;
    setBusy(true);
    try {
      await props.onSubmit(value());
      props.onClose();
    } catch (error) {
      refusal.fail(error);
      setBusy(false);
    }
  };

  return (
    <Dialog title={props.title} onClose={() => props.onClose()}>
      <div class="form">
        <TextField
          label={props.label}
          value={value()}
          onInput={setValue}
          error={refusal.errorAt(props.field)}
        />
        <Show when={refusal.banner()}>
          {(message) => (
            <Notice kind="error">
              {props.failed} {message()}
            </Notice>
          )}
        </Show>
        <div class="row">
          <Button kind="primary" disabled={busy()} onClick={() => void send()}>
            {props.button}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
