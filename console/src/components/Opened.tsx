import type { JSX } from "solid-js";
import { Show, createMemo, createResource } from "solid-js";

import * as api from "../api";
import { type Route, useNav } from "../nav";
import { Button } from "./Button";
import { Notice } from "./Notice";
import { Page } from "./Page";

export interface OpenedProps<T extends { name: string }> {
  name: string | null;
  kind: string;
  back: Route;
  list: () => Promise<T[]>;
  keyOf?: (item: T) => string;
  children: (original: T | undefined) => JSX.Element;
}

const NEW = Symbol("new");

export function Opened<T extends { name: string }>(props: OpenedProps<T>) {
  const go = useNav();
  const keyOf = (item: T) => (props.keyOf ? props.keyOf(item) : item.name);
  const [existing] = createResource(
    () => props.name,
    async (name) => (await props.list()).find((saved) => keyOf(saved) === name),
  );
  const kind = () => props.kind.toLowerCase();
  const named = () => props.name !== null;
  const ready = () => named() && existing.state === "ready";
  const opened = createMemo<T | typeof NEW | undefined>(() => {
    if (!named()) return NEW;
    const original = ready() ? existing() : undefined;
    return original && keyOf(original) === props.name ? original : undefined;
  });
  const back = () => (
    <Button icon="back" onClick={() => go(props.back)}>
      Back
    </Button>
  );
  return (
    <>
      <Show when={opened()} keyed>
        {(original) => props.children(typeof original === "symbol" ? undefined : original)}
      </Show>
      <Show when={ready() && existing() === undefined}>
        <Page
          title={props.name ?? props.kind}
          lead={`This ${kind()} couldn't be found. It may have been renamed or deleted.`}
          actions={back()}
        />
      </Show>
      <Show when={named() && existing.error}>
        {(error) => (
          <Page
            title={props.name ?? props.kind}
            lead={`This ${kind()} couldn't be opened.`}
            actions={back()}
          >
            <Notice kind="error">{api.failureOf(error()).message}</Notice>
          </Page>
        )}
      </Show>
    </>
  );
}
