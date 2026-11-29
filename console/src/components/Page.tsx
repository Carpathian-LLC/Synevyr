import type { JSX, ParentProps } from "solid-js";
import { Show } from "solid-js";

export interface PageProps extends ParentProps {
  title: string;
  lead: string;
  actions?: JSX.Element;
}

export function Page(props: PageProps) {
  return (
    <main class="page">
      <div class="page-inner">
        <header class="page-header">
          <div>
            <h1 class="page-title">{props.title}</h1>
            <p class="page-lead">{props.lead}</p>
          </div>
          <Show when={props.actions}>
            <div class="page-actions">{props.actions}</div>
          </Show>
        </header>
        {props.children}
      </div>
    </main>
  );
}
