export interface TreeRow {
  path: string;
  name: string;
  folder: boolean;
  depth: number;
}

export const parentOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf("/"), 0));

export const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);

export const inside = (path: string, at: string) => path === at || path.startsWith(`${at}/`);

const ancestorsOf = (path: string) => {
  const found: string[] = [];
  for (let at = parentOf(path); at !== ""; at = parentOf(at)) found.push(at);
  return found;
};

export function treeRows(files: string[], folders: string[], open: ReadonlySet<string>): TreeRow[] {
  const allFolders = new Set(folders);
  for (const path of files) for (const folder of ancestorsOf(path)) allFolders.add(folder);
  const entries = [
    ...[...allFolders].map((path) => ({ path, folder: true })),
    ...files.map((path) => ({ path, folder: false })),
  ];
  const children = new Map<string, { path: string; folder: boolean }[]>();
  for (const entry of entries) {
    const parent = parentOf(entry.path);
    children.set(parent, [...(children.get(parent) ?? []), entry]);
  }
  const rows: TreeRow[] = [];
  const visit = (parent: string, depth: number) => {
    const level = [...(children.get(parent) ?? [])].sort(
      (a, b) => Number(b.folder) - Number(a.folder) || a.path.localeCompare(b.path),
    );
    for (const entry of level) {
      rows.push({ ...entry, name: entry.path.slice(parent ? parent.length + 1 : 0), depth });
      if (entry.folder && open.has(entry.path)) visit(entry.path, depth + 1);
    }
  };
  visit("", 0);
  return rows;
}

export const placeIn = (folder: string | undefined, name: string) =>
  folder ? `${folder}/${name}` : name;
