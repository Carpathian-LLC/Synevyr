import type { ParentProps } from "solid-js";
import { Show, createSignal, createUniqueId, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";

import { Button } from "./Button";
import type { IconName } from "./Icon";

const STOPS =
  "button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex='-1'])";

export interface DialogProps extends ParentProps {
  title: string;
  onClose: () => void;
}

export function Dialog(props: DialogProps) {
  const titleId = createUniqueId();
  let panel: HTMLDivElement | undefined;

  const wrap = (event: KeyboardEvent) => {
    const stops = [...(panel?.querySelectorAll<HTMLElement>(STOPS) ?? [])];
    const first = stops[0];
    const last = stops.at(-1);
    const at = document.activeElement;
    if (!panel || !first || !last) return;
    if (!panel.contains(at)) {
      event.preventDefault();
      first.focus();
    } else if (event.shiftKey && (at === first || at === panel)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && at === last) {
      event.preventDefault();
      first.focus();
    }
  };

  const keyed = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      props.onClose();
    } else if (event.key === "Tab") {
      wrap(event);
    }
  };

  onMount(() => {
    document.addEventListener("keydown", keyed);
    panel?.focus();
  });
  onCleanup(() => document.removeEventListener("keydown", keyed));

  return (
    <Portal>
      <div class="dialog-backdrop">
        <div
          ref={panel}
          class="dialog"
          role="dialog"
          aria-modal="true"
          aria-labelledby={titleId}
          tabindex="-1"
        >
          <div class="dialog-header">
            <h2 id={titleId} class="dialog-title">
              {props.title}
            </h2>
            <Button kind="quiet" icon="cross" label="Close" onClick={() => props.onClose()} />
          </div>
          <div class="dialog-body">{props.children}</div>
        </div>
      </div>
    </Portal>
  );
}

export interface DialogButtonProps extends ParentProps {
  label: string;
  icon: IconName;
  title: string;
}

export function DialogButton(props: DialogButtonProps) {
  const [open, setOpen] = createSignal(false);
  let opener: HTMLButtonElement | undefined;
  const close = () => {
    setOpen(false);
    opener?.focus();
  };
  return (
    <>
      <Button
        ref={(element) => (opener = element)}
        kind="quiet"
        icon={props.icon}
        label={props.label}
        onClick={() => setOpen(true)}
      />
      <Show when={open()}>
        <Dialog title={props.title} onClose={close}>
          {props.children}
        </Dialog>
      </Show>
    </>
  );
}
