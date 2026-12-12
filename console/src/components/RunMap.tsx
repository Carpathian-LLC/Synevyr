import { For, type JSX, Show, createMemo, createUniqueId, onMount } from "solid-js";

import { type Pan, createZoom, panFrom, panned } from "../board";
import { extent, pathOf, wireOf } from "../canvas";
import { MAP_BOX, type MapNode, type RunMapModel } from "../runmap";
import { StepStatusBadge } from "./Status";
import { ZoomControls } from "./ZoomControls";

export interface RunMapProps {
  label: string;
  map: RunMapModel;
  chosen?: number | undefined;
  onChoose?: (key: number) => void;
  meta?: (node: MapNode) => string;
  control?: (node: MapNode) => JSX.Element;
}

export function RunMap(props: RunMapProps) {
  let frame!: HTMLDivElement;
  const head = createUniqueId();
  const passedHead = createUniqueId();
  const zoom = createZoom(() => frame);
  const spots = () => props.map.nodes.map((node) => node.spot);
  const far = createMemo(() => extent(spots(), MAP_BOX));
  let pan: Pan | undefined;

  onMount(() => zoom.fit(far()));

  const grab = (event: PointerEvent) => {
    if (event.button !== 0 || (event.target as Element).closest(".run-map-node")) return;
    frame.setPointerCapture(event.pointerId);
    pan = panFrom(frame, event);
  };
  const drag = (event: PointerEvent) => {
    if (pan) panned(frame, pan, event);
  };
  const drop = () => {
    pan = undefined;
  };

  return (
    <div class="run-map">
      <div class="canvas-toolbar">
        <span class="canvas-toolbar-end">
          <ZoomControls zoom={zoom} onFit={() => zoom.fit(far())} />
        </span>
      </div>
      <div
        ref={frame}
        class="canvas run-map-frame"
        role="group"
        aria-label={props.label}
        onWheel={zoom.wheel}
        onPointerDown={grab}
        onPointerMove={drag}
        onPointerUp={drop}
        onPointerCancel={drop}
      >
        <div
          class="run-map-board"
          style={{
            "--far-x": far().x,
            "--far-y": far().y,
            "--zoom": zoom.zoom(),
            "--box-width": MAP_BOX.width,
            "--box-height": MAP_BOX.height,
          }}
        >
          <div class="run-map-layer">
            <svg class="run-map-lines" width={far().x} height={far().y} aria-hidden="true">
              <defs>
                <Head id={head} kind="canvas-head" />
                <Head id={passedHead} kind="run-map-head-passed" />
              </defs>
              <For each={props.map.lines}>
                {(line) => (
                  <path
                    class="canvas-arrow"
                    classList={{ "run-map-passed": line.passed }}
                    d={pathOf(wireOf(line.from, line.to, MAP_BOX))}
                    marker-end={`url(#${line.passed ? passedHead : head})`}
                  />
                )}
              </For>
            </svg>
            <For each={props.map.nodes}>{(node) => <MapBox node={node} map={props} />}</For>
          </div>
        </div>
      </div>
    </div>
  );
}

function Head(props: { id: string; kind: string }) {
  return (
    <marker
      id={props.id}
      viewBox="0 0 10 10"
      refX="10"
      refY="5"
      markerWidth="6"
      markerHeight="6"
      orient="auto"
    >
      <path class={props.kind} d="M0 0L10 5L0 10z" />
    </marker>
  );
}

function MapBox(props: { node: MapNode; map: RunMapProps }) {
  const chosen = () => props.map.chosen === props.node.key;
  const body = () => (
    <>
      <Show when={props.node.status}>{(status) => <StepStatusBadge status={status()} />}</Show>
      <span class="run-map-name">{props.node.name}</span>
      <span class="run-map-what">{props.map.meta?.(props.node) ?? props.node.what}</span>
    </>
  );
  return (
    <div
      class="run-map-node"
      classList={{
        "run-map-chosen": chosen(),
        "run-map-choosable": props.map.onChoose !== undefined,
        "run-map-live": props.node.status === "running" || props.node.status === "waiting",
      }}
      style={{ "--at-x": props.node.spot.x, "--at-y": props.node.spot.y }}
    >
      <Show
        when={props.map.onChoose}
        fallback={
          <>
            {body()}
            {props.map.control?.(props.node)}
          </>
        }
      >
        {(choose) => (
          <button
            type="button"
            class="run-map-pick"
            aria-pressed={chosen()}
            onClick={() => choose()(props.node.key)}
          >
            {body()}
          </button>
        )}
      </Show>
    </div>
  );
}
