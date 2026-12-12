import { createSignal, onCleanup } from "solid-js";

import { Button } from "./Button";

type Copying = "ready" | "copied" | "failed";

const SHOWN_FOR = 1500;

export interface CopyButtonProps {
  text: string;
  label: string;
}

export function CopyButton(props: CopyButtonProps) {
  const [state, setState] = createSignal<Copying>("ready");
  let timer: ReturnType<typeof setTimeout> | undefined;
  const show = (next: Copying) => {
    setState(next);
    clearTimeout(timer);
    timer = setTimeout(() => setState("ready"), SHOWN_FOR);
  };
  onCleanup(() => clearTimeout(timer));
  const label = () => {
    if (state() === "copied") return "Copied";
    if (state() === "failed") return "Couldn't copy";
    return props.label;
  };
  return (
    <Button
      kind="quiet"
      icon={state() === "copied" ? "check" : "copy"}
      label={label()}
      onClick={() => {
        void navigator.clipboard.writeText(props.text).then(
          () => show("copied"),
          () => show("failed"),
        );
      }}
    />
  );
}
