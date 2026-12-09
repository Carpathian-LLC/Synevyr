import type { JSX, ParentProps } from "solid-js";
import { For, Show, createUniqueId } from "solid-js";

import { Button } from "./Button";
import { CardList } from "./Card";
import { TextField } from "./Field";

export const NO_CATEGORY = "No Category";

interface Filed {
  category: string;
}

const keyOf = (category: string) => category.toLowerCase();

const byKey = ([a]: [string, string], [b]: [string, string]) => (a < b ? -1 : a > b ? 1 : 0);

export function categoriesIn(items: readonly Filed[]): string[] {
  const named = new Map<string, string>();
  for (const { category } of items) {
    if (category !== "" && !named.has(keyOf(category))) named.set(keyOf(category), category);
  }
  return [...named.entries()].sort(byKey).map(([, shown]) => shown);
}

export interface CategorySectionsProps<T extends Filed> {
  items: readonly T[];
  children: (item: T) => JSX.Element;
}

export function CategorySections<T extends Filed>(props: CategorySectionsProps<T>) {
  const named = () => categoriesIn(props.items);
  const inside = (category: string) =>
    props.items.filter((item) => keyOf(item.category) === keyOf(category));
  return (
    <Show
      when={named().length > 0}
      fallback={
        <CardList>
          <For each={props.items}>{props.children}</For>
        </CardList>
      }
    >
      <For each={named()}>
        {(category) => (
          <Section title={category}>
            <For each={inside(category)}>{props.children}</For>
          </Section>
        )}
      </For>
      <Show when={inside("").length > 0}>
        <Section title={NO_CATEGORY}>
          <For each={inside("")}>{props.children}</For>
        </Section>
      </Show>
    </Show>
  );
}

function Section(props: ParentProps<{ title: string }>) {
  const id = createUniqueId();
  return (
    <section class="category" aria-labelledby={id}>
      <h2 id={id} class="category-title">
        {props.title}
      </h2>
      <CardList>{props.children}</CardList>
    </section>
  );
}

export interface CategoryFieldProps {
  value: string;
  inUse: readonly string[];
  hint: string;
  error: string | undefined;
  onChange: (category: string) => void;
}

export function CategoryField(props: CategoryFieldProps) {
  return (
    <div class="category-field">
      <TextField
        label="Category (optional)"
        value={props.value}
        onInput={(category) => props.onChange(category)}
        placeholder="Research"
        hint={props.hint}
        error={props.error}
      />
      <Show when={props.inUse.length > 0}>
        <div class="row" role="group" aria-label="Categories in use">
          <For each={props.inUse}>
            {(category) => <Button onClick={() => props.onChange(category)}>{category}</Button>}
          </For>
        </div>
      </Show>
    </div>
  );
}
