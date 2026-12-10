import type { JSX } from "solid-js";
import { Index, Show } from "solid-js";

import { Icon, type IconName } from "./Icon";

export interface StatProps {
  icon: IconName;
  label: string;
  value: number | string | undefined;
  detail?: JSX.Element;
  tone?: "waiting" | "error" | "running" | "success" | undefined;
  onOpen?: (() => void) | undefined;
}

export function Stat(props: StatProps) {
  const content = (
    <>
      <div class="stat-label">
        <Icon name={props.icon} />
        {props.label}
      </div>
      <div
        class="stat-value"
        classList={{ [`tone-${props.tone ?? ""}`]: props.tone !== undefined }}
      >
        {props.value ?? " "}
      </div>
      <Show when={props.detail}>
        <div class="stat-detail">{props.detail}</div>
      </Show>
    </>
  );
  return (
    <Show when={props.onOpen} fallback={<div class="stat">{content}</div>}>
      {(open) => (
        <button type="button" class="stat stat-open" onClick={() => open()()}>
          {content}
        </button>
      )}
    </Show>
  );
}

export function StatRow(props: { children: JSX.Element }) {
  return <div class="stat-row">{props.children}</div>;
}

export interface ProgressProps {
  done: number;
  total: number;
}

export function Progress(props: ProgressProps) {
  const share = () => (props.total === 0 ? 0 : Math.min(1, props.done / props.total));
  return (
    <div class="progress">
      <div
        class="progress-track"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={props.total}
        aria-valuenow={props.done}
      >
        <div class="progress-fill" style={{ "--share": share() }} />
      </div>
      <span class="progress-label">
        Step {Math.min(props.done + 1, props.total)} of {props.total}
      </span>
    </div>
  );
}

export interface TabsProps<K extends string> {
  tabs: { key: K; label: string; count?: number | undefined }[];
  current: K;
  kind?: "segmented" | "chips";
  onSelect: (key: K) => void;
}

export function Tabs<K extends string>(props: TabsProps<K>) {
  return (
    <div class={props.kind === "chips" ? "chips" : "tabs"} role="tablist">
      <Index each={props.tabs}>
        {(tab) => (
          <button
            type="button"
            role="tab"
            class="tab"
            aria-selected={props.current === tab().key}
            onClick={() => props.onSelect(tab().key)}
          >
            {tab().label}
            <Show when={tab().count !== undefined}>
              <span class="tab-count">{tab().count}</span>
            </Show>
          </button>
        )}
      </Index>
    </div>
  );
}
