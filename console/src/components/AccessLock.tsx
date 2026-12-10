import { Show } from "solid-js";

import type * as api from "../api";
import { useNav } from "../nav";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { Revealed } from "./Revealed";

export interface AccessLockProps {
  gate: api.PlaybookGate | undefined;
}

export function AccessLock(props: AccessLockProps) {
  const go = useNav();
  const locked = () => (props.gate?.granted === false ? props.gate : undefined);
  return (
    <Show when={locked()}>
      {(gate) => (
        <div class="row spread access-lock">
          <span class="row">
            <Icon name="lock" />
            <span>
              Locked. It needs the <Revealed text={gate().level_name} /> level from Carpathian.
            </span>
          </span>
          <Button onClick={() => go({ to: "level", id: gate().level })}>Request Access</Button>
        </div>
      )}
    </Show>
  );
}
