import type { JSX, ParentProps, Signal } from "solid-js";
import {
  For,
  Show,
  createContext,
  createMemo,
  createSignal,
  createUniqueId,
  useContext,
} from "solid-js";

import { Button } from "./Button";
import { CardList } from "./Card";
import { TextField } from "./Field";
import { Tabs } from "./Stat";

export const NO_CATEGORY = "No Category";

const ALL = "all";
const NONE = "none";

interface Filed {
  category: string;
}

const keyOf = (category: string) => category.toLowerCase();

const tabOf = (category: string) => `in:${keyOf(category)}`;

export type CategoryChoices = Map<string, Signal<string>>;

export const CategoryChoices = createContext<CategoryChoices>();

export const createCategoryChoices = (): CategoryChoices => new Map();

function choiceIn(held: CategoryChoices | undefined, list: string): Signal<string> {
  const found = held?.get(list);
  if (found) return found;
  const [chosen, choose] = createSignal(ALL);
  const made: Signal<string> = [chosen, choose];
  held?.set(list, made);
  return made;
}

function filterTabs(named: string[], items: readonly Filed[]) {
  const count = (category: string) =>
    items.filter((item) => keyOf(item.category) === keyOf(category)).length;
  const loose = count("");
  return [
    { key: ALL, label: "All", count: items.length },
    ...named.map((category) => ({ key: tabOf(category), label: category, count: count(category) })),
    ...(loose > 0 ? [{ key: NONE, label: NO_CATEGORY, count: loose }] : []),
  ];
}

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
  filter: string;
  children: (item: T) => JSX.Element;
}

export function CategorySections<T extends Filed>(props: CategorySectionsProps<T>) {
  const held = useContext(CategoryChoices);
  const choice = createMemo(() => choiceIn(held, props.filter));
  const chosen = () => choice()[0]();
  const choose = (key: string) => choice()[1](key);
  const named = () => categoriesIn(props.items);
  const inside = (category: string) =>
    props.items.filter((item) => keyOf(item.category) === keyOf(category));
  const tabs = () => filterTabs(named(), props.items);
  const current = () => (tabs().some((tab) => tab.key === chosen()) ? chosen() : ALL);
  const shows = (key: string) => current() === ALL || current() === key;
  return (
    <Show
      when={named().length > 0}
      fallback={
        <CardList>
          <For each={props.items}>{props.children}</For>
        </CardList>
      }
    >
      <Tabs kind="chips" tabs={tabs()} current={current()} onSelect={choose} />
      <For each={named()}>
        {(category) => (
          <Show when={shows(tabOf(category))}>
            <Section title={category}>
              <For each={inside(category)}>{props.children}</For>
            </Section>
          </Show>
        )}
      </For>
      <Show when={inside("").length > 0 && shows(NONE)}>
        <Section title={NO_CATEGORY}>
          <For each={inside("")}>{props.children}</For>
        </Section>
      </Show>
    </Show>
  );
}

export function Section(props: ParentProps<{ title: string }>) {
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
