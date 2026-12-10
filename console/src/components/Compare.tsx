import { Show } from "solid-js";

import { Revealed } from "./Revealed";

export interface CompareProps {
  label: string;
  now: string;
  suggested: string;
}

export function Compare(props: CompareProps) {
  return (
    <div class="compare" role="group" aria-label={props.label}>
      <div class="step-name">{props.label}</div>
      <div class="compare-sides">
        <Side heading="Now" text={props.now} />
        <Side heading="Suggested" text={props.suggested} />
      </div>
    </div>
  );
}

function Side(props: { heading: string; text: string }) {
  return (
    <div class="compare-side" role="group" aria-label={props.heading}>
      <div class="step-meta">{props.heading}</div>
      <pre class="output">
        <Show when={props.text} fallback="Empty">
          {(text) => <Revealed text={text()} />}
        </Show>
      </pre>
    </div>
  );
}
