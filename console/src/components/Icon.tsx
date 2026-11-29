import { For } from "solid-js";

const SHAPES = {
  home: ["M3 11 12 4l9 7", "M5 10v10h14V10", "M10 20v-6h4v6"],
  approvals: ["M4 13h4l2 3h4l2-3h4", "M4 13 6.5 5h11L20 13v6H4z"],
  workflows: [
    "M5 3.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5",
    "M5 15.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5",
    "M19 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5",
    "M7.3 7 16.7 11",
    "M7.3 17l9.4-4",
  ],
  runs: ["M3 12h4l3-7 4 14 3-7h4"],
  agents: [
    "M7 8h10a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3v-6a3 3 0 0 1 3-3",
    "M12 8V4",
    "M9 14h.01",
    "M15 14h.01",
  ],
  connections: ["M9 3v5", "M15 3v5", "M6 8h12v3a6 6 0 0 1-12 0z", "M12 17v4"],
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
  check: ["M5 12.5 10 17l9-10"],
  cross: ["M6 6l12 12", "M18 6 6 18"],
  clock: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18", "M12 7v5l3 2"],
  alert: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18", "M12 7.5v5.5", "M12 16.5h.01"],
  skip: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18", "M8 12h8"],
  pending: ["M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18"],
  up: ["M12 19V5", "M6 11l6-6 6 6"],
  down: ["M12 5v14", "M6 13l6 6 6-6"],
  trash: ["M4 7h16", "M9 7V4h6v3", "M6 7l1 13h10l1-13"],
  next: ["M9 6l6 6-6 6"],
  back: ["M15 6l-6 6 6 6"],
  model: ["M12 3 20 7.5v9L12 21l-8-4.5v-9z", "M4 7.5 12 12l8-4.5", "M12 12v9"],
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
