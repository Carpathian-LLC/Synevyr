import { For, Show } from "solid-js";

import logo from "../assets/logo.png";
import { Icon, type IconName } from "./Icon";

export interface SidebarItem<K extends string> {
  key: K;
  label: string;
  icon: IconName;
  count?: number;
}

export interface SidebarGroup<K extends string> {
  label: string;
  items: SidebarItem<K>[];
}

export interface SidebarProps<K extends string> {
  groups: SidebarGroup<K>[];
  current: K;
  onSelect: (key: K) => void;
  footer: string;
}

export function Sidebar<K extends string>(props: SidebarProps<K>) {
  return (
    <nav class="sidebar" aria-label="Sections">
      <div class="sidebar-brand">
        <img class="sidebar-logo" src={logo} alt="Synevyr" />
      </div>
      <For each={props.groups}>
        {(group) => (
          <div class="sidebar-group">
            <div class="sidebar-group-label">{group.label}</div>
            <For each={group.items}>
              {(item) => (
                <button
                  type="button"
                  class="sidebar-item"
                  aria-current={props.current === item.key ? "page" : undefined}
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
      <div class="sidebar-footer">{props.footer}</div>
    </nav>
  );
}
