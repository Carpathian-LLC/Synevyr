import type { ParentProps } from "solid-js";
import { For } from "solid-js";

import type * as api from "../api";

export interface NoticeProps extends ParentProps {
  kind: "error" | "attention";
}

export function Notice(props: NoticeProps) {
  return (
    <div
      class="notice"
      classList={{
        "notice-error": props.kind === "error",
        "notice-attention": props.kind === "attention",
      }}
      role={props.kind === "error" ? "alert" : "status"}
    >
      {props.children}
    </div>
  );
}

export interface UnreachableProps {
  providers: api.Models["unreachable"];
}

export function Unreachable(props: UnreachableProps) {
  return (
    <For each={props.providers}>
      {(failure) => (
        <Notice kind="attention">
          {failure.provider} could not be reached. {failure.reason}
        </Notice>
      )}
    </For>
  );
}
