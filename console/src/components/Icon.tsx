import { For } from "solid-js";

const SHAPES = {
  home: ["M3 11 12 4l9 7", "M5 10v10h14V10", "M10 20v-6h4v6"],
  chat: [
    "M6 4h12a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-8l-4 3.5V17a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2",
    "M8 9h8",
    "M8 12.5h5",
  ],
  approvals: ["M4 13h4l2 3h4l2-3h4", "M4 13 6.5 5h11L20 13v6H4z"],
  runs: ["M3 12h4l3-7 4 14 3-7h4"],
  agents: [
    "M7 8h10a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3v-6a3 3 0 0 1 3-3",
    "M12 8V4",
    "M9 14h.01",
    "M15 14h.01",
  ],
  connections: ["M9 3v5", "M15 3v5", "M6 8h12v3a6 6 0 0 1-12 0z", "M12 17v4"],
  integrations: [
    "M5 4h14a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1",
    "M5 14h14a1 1 0 0 1 1 1v4a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1v-4a1 1 0 0 1 1-1",
    "M8 7h.01",
    "M8 17h.01",
    "M12 10v4",
  ],
  settings: [
    "M4 6h9",
    "M19 6h1",
    "M16 4a2 2 0 1 1 0 4 2 2 0 0 1 0-4",
    "M4 12h3",
    "M13 12h7",
    "M10 10a2 2 0 1 1 0 4 2 2 0 0 1 0-4",
    "M4 18h11",
    "M18 16a2 2 0 1 1 0 4 2 2 0 0 1 0-4",
  ],
  play: ["M7 4.5v15l12-7.5z"],
  stop: ["M7 6h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1"],
  plus: ["M12 5v14", "M5 12h14"],
  minus: ["M5 12h14"],
  fit: ["M4 9V4h5", "M15 4h5v5", "M20 15v5h-5", "M9 20H4v-5"],
  check: ["M5 12.5 10 17l9-10"],
  cross: ["M6 6l12 12", "M18 6 6 18"],
  clock: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18", "M12 7v5l3 2"],
  alert: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18", "M12 7.5v5.5", "M12 16.5h.01"],
  skip: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18", "M8 12h8"],
  pending: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18"],
  up: ["M12 19V5", "M6 11l6-6 6 6"],
  down: ["M12 5v14", "M6 13l6 6 6-6"],
  chevron: ["M6 9l6 6 6-6"],
  trash: ["M4 7h16", "M9 7V4h6v3", "M6 7l1 13h10l1-13"],
  copy: [
    "M9 9h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1",
    "M5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1",
  ],
  next: ["M9 6l6 6-6 6"],
  back: ["M15 6l-6 6 6 6"],
  model: ["M12 3 20 7.5v9L12 21l-8-4.5v-9z", "M4 7.5 12 12l8-4.5", "M12 12v9"],
  toolkit: ["M4 9h16v10H4z", "M9 9V6h6v3", "M4 13h16", "M11 13v2h2v-2"],
  playbooks: ["M4 19V5a2 2 0 0 1 2-2h13v14H6a2 2 0 0 0-2 2 2 2 0 0 0 2 2h13v-4", "M8 7h7"],
  library: ["M4 4h4v16H4z", "M10 4h4v16h-4z", "M15.5 5.5l3.4-1 3.4 14.5-3.4 1z"],
  workflows: ["M3 4h6v5H3z", "M15 4h6v5h-6z", "M9 15h6v5H9z", "M9 6.5h6", "M6 9v3.5h6V15"],
  skills: [
    "M12 3a6 6 0 0 0-3.6 10.8c.7.5 1.1 1.3 1.1 2.2h5c0-.9.4-1.7 1.1-2.2A6 6 0 0 0 12 3",
    "M9.5 19h5",
    "M10.5 21.5h3",
  ],
  memories: ["M7 3h10a1 1 0 0 1 1 1v17l-6-4-6 4V4a1 1 0 0 1 1-1"],
  logs: ["M6 3h8l4 4v14H6z", "M14 3v4h4", "M9 12h6", "M9 16h6"],
  file: ["M6 3h8l4 4v14H6z", "M14 3v4h4"],
  folder: ["M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v11H3z"],
  workspaces: [
    "M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v11H3z",
    "M10 13l-2 2 2 2",
    "M14 13l2 2-2 2",
  ],
  lock: [
    "M6 11h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1",
    "M8 11V8a4 4 0 0 1 8 0v3",
    "M12 15v2",
  ],
  account: ["M12 4a4 4 0 1 1 0 8 4 4 0 0 1 0-8", "M4.5 21a7.5 7.5 0 0 1 15 0"],
  help: [
    "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18",
    "M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.4",
    "M12 16.5h.01",
  ],
} as const;

export type IconName = keyof typeof SHAPES;

export interface IconProps {
  name: IconName;
  label?: string;
}

export function Icon(props: IconProps) {
  return (
    <svg
      class="icon"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-linecap="round"
      stroke-linejoin="round"
      role={props.label ? "img" : undefined}
      aria-label={props.label}
      aria-hidden={props.label ? undefined : "true"}
    >
      <For each={SHAPES[props.name]}>{(d) => <path d={d} />}</For>
    </svg>
  );
}
