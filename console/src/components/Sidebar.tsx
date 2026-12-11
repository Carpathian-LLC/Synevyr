import { For, type JSX, Show, createSignal } from "solid-js";

import * as api from "../api";
import logo from "../assets/logo.png";
import { Icon, type IconName } from "./Icon";
import { Notice } from "./Notice";

export interface SidebarItem<K extends string> {
  key: K;
  label: string;
  icon: IconName;
  count?: number;
}

export interface SidebarGroup<K extends string> {
  label: string;
  items: SidebarItem<K>[];
  off?: boolean;
}

export interface SidebarProps<K extends string> {
  top?: JSX.Element;
  activity?: string | undefined;
  groups: SidebarGroup<K>[];
  current: K;
  onSelect: (key: K) => void;
}

export function Sidebar<K extends string>(props: SidebarProps<K>) {
  const [failure, setFailure] = createSignal<string>();

  const openSynevyrPage = async () => {
    try {
      await api.openSynevyrPage();
      setFailure(undefined);
    } catch (error) {
      setFailure(api.failureOf(error).message);
    }
  };

  return (
    <nav class="sidebar" aria-label="Sections">
      <div class="sidebar-brand">
        <img class="sidebar-logo" src={logo} alt="Synevyr" />
      </div>
      {props.top}
      <For each={props.groups}>
        {(group) => (
          <div class="sidebar-group" classList={{ "sidebar-group-off": group.off === true }}>
            <div class="sidebar-group-label">{group.label}</div>
            <For each={group.items}>
              {(item) => (
                <button
                  type="button"
                  class="sidebar-item"
                  disabled={group.off === true}
                  aria-current={props.current === item.key ? "page" : undefined}
                  aria-label={item.count ? `${item.label}, ${item.count} waiting` : undefined}
                  onClick={() => props.onSelect(item.key)}
                >
                  <Icon name={item.icon} />
                  <span class="sidebar-item-label">{item.label}</span>
                  <Show when={item.count}>
                    {(count) => <span class="sidebar-count">{count()}</span>}
                  </Show>
                </button>
              )}
            </For>
          </div>
        )}
      </For>
      <p class="sidebar-activity" aria-live="polite">
        {props.activity}
      </p>
      <div class="sidebar-footer">
        by{" "}
        <a
          class="sidebar-maker"
          href={api.SYNEVYR_PAGE}
          onClick={(event) => {
            event.preventDefault();
            void openSynevyrPage();
          }}
        >
          Carpathian AI
        </a>
      </div>
      <Show when={failure()}>{(message) => <Notice kind="error">{message()}</Notice>}</Show>
    </nav>
  );
}
