import type { ParentProps } from "solid-js";

export interface PillProps extends ParentProps {
  kind?: "neutral" | "success" | "error";
}

export function Pill(props: PillProps) {
  return (
    <span
      class="pill"
      classList={{ "pill-success": props.kind === "success", "pill-error": props.kind === "error" }}
    >
      {props.children}
    </span>
  );
}
