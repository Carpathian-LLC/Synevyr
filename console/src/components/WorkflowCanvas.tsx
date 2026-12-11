import { For, Show, createMemo, createSignal, createUniqueId, onCleanup, onMount } from "solid-js";
import type { SetStoreFunction } from "solid-js/store";

import type * as api from "../api";
import {
  BOX,
  HANDLE,
  type Line,
  NUDGE,
  type Spot,
  TEXT,
  center,
  centeredOn,
  clamped,
  ends,
  extent,
  holds,
  middle,
  nearLine,
  nudged,
  pathOf,
  shortened,
} from "../canvas";
import { plural } from "../text";
import {
  type Chosen,
  RULES,
  type WorkflowDraft,
  arrowLine,
  blankRule,
  boxName,
  joined,
  withBox,
  withoutArrow,
  withoutBox,
} from "../workflow";
import { Button } from "./Button";
import { Card } from "./Card";

const ARROW_KEYS: Record<string, Spot> = {
  ArrowLeft: { x: -NUDGE, y: 0 },
  ArrowRight: { x: NUDGE, y: 0 },
  ArrowUp: { x: 0, y: -NUDGE },
  ArrowDown: { x: 0, y: NUDGE },
};

const REMOVES = new Set(["Delete", "Backspace"]);
const PRESSES = new Set(["Enter", " "]);
const LANE = 6;
const LABEL_LIFT = 6;

type Held =
  | { what: "box"; id: number; from: Spot; start: Spot }
  | { what: "wire"; from: number }
  | { what: "playbook"; name: string }
  | { what: "rule"; kind: api.RuleKind };

interface Wire {
  at: number;
  arrow: api.WorkflowArrow;
  line: Line;
}

export interface WorkflowCanvasProps {
  draft: WorkflowDraft;
  setDraft: SetStoreFunction<WorkflowDraft>;
  playbooks: readonly api.Playbook[];
  chosen: Chosen | undefined;
  onChoose: (chosen: Chosen | undefined) => void;
}

export function WorkflowCanvas(props: WorkflowCanvasProps) {
  let frame!: HTMLDivElement;
  let board!: SVGSVGElement;
  const hint = createUniqueId();
  const head = createUniqueId();
  const [ghost, setGhost] = createSignal<Spot>();
  const [loose, setLoose] = createSignal<Line>();
  const [linking, setLinking] = createSignal<number>();
  const [over, setOver] = createSignal<number>();
  let held: Held | undefined;
  let moved = false;

  const byId = createMemo(() => new Map(props.draft.boxes.map((box) => [box.id, box])));
  const wires = createMemo(() =>
    props.draft.arrows.flatMap((arrow, at): Wire[] => {
      const from = byId().get(arrow.from);
      const to = byId().get(arrow.to);
      const back = props.draft.arrows.some(
        (other) => other.from === arrow.to && other.to === arrow.from,
      );
      const line = from && to ? ends(from, to, back ? LANE : 0) : undefined;
      return line ? [{ at, arrow, line }] : [];
    }),
  );
  const size = () => extent(props.draft.boxes);
  const plays = (name: string) => props.playbooks.find((playbook) => playbook.name === name);
  const what = (box: api.WorkflowBox) => {
    if (box.kind === "wait") return "Waits for your OK";
    const found = plays(box.playbook);
    return found ? plural(found.plays.length, "Play") : "Playbook";
  };
  const chosenBox = () => (props.chosen && "box" in props.chosen ? props.chosen.box : undefined);
  const chosenArrow = () =>
    props.chosen && "arrow" in props.chosen ? props.chosen.arrow : undefined;

  const pointOf = (event: PointerEvent): Spot => {
    const edge = board.getBoundingClientRect();
    return { x: event.clientX - edge.left, y: event.clientY - edge.top };
  };
  const onCanvas = (event: PointerEvent) => {
    const edge = frame.getBoundingClientRect();
    const { clientX: x, clientY: y } = event;
    return x >= edge.left && x <= edge.right && y >= edge.top && y <= edge.bottom;
  };
  const boxAt = (point: Spot) => props.draft.boxes.find((box) => holds(box, point))?.id;
  const wireAt = (point: Spot) => wires().find((wire) => nearLine(point, wire.line))?.at;

  const join = (from: number, to: number) => {
    const before = props.draft.arrows.length;
    props.setDraft((draft) => joined(draft, from, to));
    setLinking(undefined);
    if (props.draft.arrows.length > before) props.onChoose({ arrow: before });
  };
  const addRule = (at: number, kind: api.RuleKind) => {
    props.setDraft("arrows", at, "rules", (rules) => [...rules, blankRule(kind)]);
    props.onChoose({ arrow: at });
  };
  const addBox = (work: api.BoxWork, spot?: Spot) => {
    props.setDraft((draft) => withBox(draft, work, spot));
    const added = props.draft.boxes.at(-1);
    if (added) props.onChoose({ box: added.id });
  };
  const place = (id: number, spot: Spot) =>
    props.setDraft("boxes", (box) => box.id === id, { x: spot.x, y: spot.y });

  const hold = (event: PointerEvent, next: Held) => {
    if (event.button !== 0) return;
    held = next;
    moved = false;
  };

  const moving = (event: PointerEvent) => {
    if (!held) return;
    moved = true;
    const point = pointOf(event);
    if (held.what === "playbook") setGhost(onCanvas(event) ? centeredOn(point) : undefined);
    if (held.what === "rule") setOver(wireAt(point));
    if (held.what === "wire") {
      const from = byId().get(held.from);
      if (from) setLoose([center(from), point]);
    }
    if (held.what === "box") {
      const { id, from, start } = held;
      place(id, clamped({ x: from.x + point.x - start.x, y: from.y + point.y - start.y }));
    }
  };

  const release = () => {
    held = undefined;
    setGhost(undefined);
    setLoose(undefined);
    setOver(undefined);
  };

  const ended = (event: PointerEvent) => {
    const was = held;
    release();
    if (!was) return;
    const point = pointOf(event);
    if (was.what === "wire") {
      const target = moved ? boxAt(point) : undefined;
      if (target !== undefined) join(was.from, target);
      else if (!moved) setLinking(was.from);
      return;
    }
    if (!moved) return;
    if (was.what === "playbook" && onCanvas(event)) {
      addBox({ kind: "playbook", playbook: was.name }, centeredOn(point));
    }
    if (was.what === "rule") {
      const at = wireAt(point);
      if (at !== undefined) addRule(at, was.kind);
    }
  };

  onMount(() => {
    window.addEventListener("pointermove", moving);
    window.addEventListener("pointerup", ended);
    window.addEventListener("pointercancel", release);
  });
  onCleanup(() => {
    window.removeEventListener("pointermove", moving);
    window.removeEventListener("pointerup", ended);
    window.removeEventListener("pointercancel", release);
  });

  const heading = () => frame.closest("main")?.querySelector("h1");
  const removeBox = (id: number) => {
    props.setDraft((draft) => withoutBox(draft, id));
    props.onChoose(undefined);
  };
  const removeArrow = (at: number) => {
    props.setDraft((draft) => withoutArrow(draft, at));
    props.onChoose(undefined);
  };
  const removeChosen = () => {
    const box = chosenBox();
    const arrow = chosenArrow();
    if (box !== undefined) removeBox(box);
    if (arrow !== undefined) removeArrow(arrow);
    heading()?.focus();
  };

  const pressBox = (event: PointerEvent, box: api.WorkflowBox) => {
    const from = linking();
    if (from !== undefined) {
      join(from, box.id);
      return;
    }
    props.onChoose({ box: box.id });
    hold(event, { what: "box", id: box.id, from: { x: box.x, y: box.y }, start: pointOf(event) });
  };

  const keyBox = (event: KeyboardEvent, box: api.WorkflowBox) => {
    const by = ARROW_KEYS[event.key];
    const from = linking();
    if (by) place(box.id, nudged(box, by));
    else if (REMOVES.has(event.key)) removeBox(box.id);
    else if (PRESSES.has(event.key) && from !== undefined) join(from, box.id);
    else if (event.key === "Escape") setLinking(undefined);
    else return;
    event.preventDefault();
    if (REMOVES.has(event.key)) heading()?.focus();
  };

  const keyWire = (event: KeyboardEvent, at: number) => {
    if (REMOVES.has(event.key)) {
      removeArrow(at);
      heading()?.focus();
    } else if (PRESSES.has(event.key)) props.onChoose({ arrow: at });
    else return;
    event.preventDefault();
  };

  const keyHandle = (event: KeyboardEvent, id: number) => {
    if (!PRESSES.has(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    setLinking(id);
  };

  const hintText = () => {
    const from = linking();
    const box = from === undefined ? undefined : byId().get(from);
    return box
      ? `Pick the box ${boxName(box)} leads to. Esc stops.`
      : "Drag from a box's dot to another box to connect them.";
  };

  return (
    <div class="canvas-layout">
      <div class="canvas-side">
        <Card
          title="Playbooks"
          detail={props.playbooks.length === 0 ? "No playbooks yet." : "Drag one onto the canvas."}
        >
          <div class="canvas-sources">
            <For each={props.playbooks}>
              {(playbook) => (
                <span
                  class="canvas-source"
                  title={playbook.name}
                  onPointerDown={(event) => hold(event, { what: "playbook", name: playbook.name })}
                >
                  <Button
                    icon="playbooks"
                    onClick={() => addBox({ kind: "playbook", playbook: playbook.name })}
                  >
                    <span class="canvas-source-name">{playbook.name}</span>
                  </Button>
                </span>
              )}
            </For>
          </div>
        </Card>
        <Card title="Rules" detail="Drag one onto an arrow.">
          <div class="canvas-sources">
            <For each={RULES}>
              {(rule) => (
                <span
                  class="canvas-source"
                  onPointerDown={(event) => hold(event, { what: "rule", kind: rule.kind })}
                >
                  <Button
                    onClick={() => {
                      const at = chosenArrow();
                      if (at !== undefined) addRule(at, rule.kind);
                    }}
                  >
                    <span class="canvas-source-name">{rule.label}</span>
                  </Button>
                </span>
              )}
            </For>
          </div>
        </Card>
      </div>
      <div class="canvas-main">
        <div class="canvas-toolbar">
          <Button icon="plus" onClick={() => addBox({ kind: "wait" })}>
            Add a Wait for My OK
          </Button>
          <Button
            icon="trash"
            label="Remove"
            disabled={props.chosen === undefined}
            onClick={removeChosen}
          />
        </div>
        <p class="field-hint" id={hint} aria-live="polite">
          {hintText()}
        </p>
        <div class="canvas" ref={frame}>
          <svg
            ref={board}
            class="canvas-board"
            width={size().x}
            height={size().y}
            role="group"
            aria-label="Canvas"
          >
            <defs>
              <marker
                id={head}
                viewBox="0 0 10 10"
                refX="10"
                refY="5"
                markerWidth="6"
                markerHeight="6"
                orient="auto"
              >
                <path class="canvas-head" d="M0 0L10 5L0 10z" />
              </marker>
            </defs>
            <For each={wires()}>
              {(wire) => {
                const name = (id: number) => {
                  const box = byId().get(id);
                  return box ? boxName(box) : "";
                };
                const label = () => middle(wire.line);
                return (
                  <g
                    class="canvas-wire"
                    classList={{
                      "canvas-chosen": chosenArrow() === wire.at,
                      "canvas-over": over() === wire.at,
                    }}
                    tabindex="0"
                    role="button"
                    aria-label={`Arrow from ${name(wire.arrow.from)} to ${name(wire.arrow.to)}: ${arrowLine(wire.arrow)}`}
                    onPointerDown={() => props.onChoose({ arrow: wire.at })}
                    onKeyDown={(event) => keyWire(event, wire.at)}
                  >
                    <path class="canvas-wire-hit" d={pathOf(wire.line)} />
                    <path class="canvas-arrow" d={pathOf(wire.line)} marker-end={`url(#${head})`} />
                    <text
                      class="canvas-rule"
                      x={label().x}
                      y={label().y - LABEL_LIFT}
                      text-anchor="middle"
                    >
                      {shortened(arrowLine(wire.arrow))}
                    </text>
                  </g>
                );
              }}
            </For>
            <Show when={loose()}>{(line) => <path class="canvas-link" d={pathOf(line())} />}</Show>
            <For each={props.draft.boxes}>
              {(box) => (
                <g
                  class="canvas-node"
                  classList={{
                    "canvas-playbook": box.kind === "playbook",
                    "canvas-wait": box.kind === "wait",
                    "canvas-chosen": chosenBox() === box.id,
                  }}
                  transform={`translate(${box.x} ${box.y})`}
                  tabindex="0"
                  role="button"
                  aria-label={`${boxName(box)} box`}
                  aria-describedby={hint}
                  onFocus={() => props.onChoose({ box: box.id })}
                  onPointerDown={(event) => pressBox(event, box)}
                  onKeyDown={(event) => keyBox(event, box)}
                >
                  <rect class="canvas-box" width={BOX.width} height={BOX.height} />
                  <text class="canvas-name" x={TEXT.x} y={TEXT.name}>
                    {shortened(boxName(box))}
                  </text>
                  <text class="canvas-what" x={TEXT.x} y={TEXT.what}>
                    {what(box)}
                  </text>
                  <circle
                    class="canvas-handle"
                    classList={{ "canvas-linking": linking() === box.id }}
                    cx={BOX.width}
                    cy={BOX.height / 2}
                    r={HANDLE}
                    tabindex="0"
                    role="button"
                    aria-label={`Connect ${boxName(box)}`}
                    onPointerDown={(event) => {
                      event.stopPropagation();
                      hold(event, { what: "wire", from: box.id });
                    }}
                    onKeyDown={(event) => keyHandle(event, box.id)}
                  />
                </g>
              )}
            </For>
            <Show when={ghost()}>
              {(spot) => (
                <rect
                  class="canvas-ghost"
                  x={spot().x}
                  y={spot().y}
                  width={BOX.width}
                  height={BOX.height}
                />
              )}
            </Show>
          </svg>
        </div>
      </div>
    </div>
  );
}
