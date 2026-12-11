import { For, Show } from "solid-js";

import type { TreeRow } from "../files";
import { Icon } from "./Icon";

export interface FileTreeProps {
  rows: TreeRow[];
  chosen: string | undefined;
  open: ReadonlySet<string>;
  onChoose: (row: TreeRow) => void;
}

export function FileTree(props: FileTreeProps) {
  return (
    <div class="file-tree" role="tree" aria-label="Files">
      <For each={props.rows}>
        {(row) => (
          <button
            type="button"
            class="file-tree-item"
            role="treeitem"
            aria-level={row.depth + 1}
            aria-selected={props.chosen === row.path}
            aria-expanded={row.folder ? props.open.has(row.path) : undefined}
            style={{ "--depth": row.depth }}
            onClick={() => props.onChoose(row)}
          >
            <span class="file-tree-turn" classList={{ open: props.open.has(row.path) }}>
              <Show when={row.folder}>
                <Icon name="next" />
              </Show>
            </span>
            <Icon name={row.folder ? "folder" : "file"} />
            <span class="file-tree-name">{row.name}</span>
          </button>
        )}
      </For>
    </div>
  );
}
