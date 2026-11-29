import type { ParentProps } from "solid-js";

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
