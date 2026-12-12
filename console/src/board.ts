import { createSignal } from "solid-js";

import { type Spot, ZOOM, zoomed } from "./canvas";

export interface Pan {
  start: Spot;
  scroll: Spot;
}

export const panFrom = (frame: HTMLElement, event: PointerEvent): Pan => ({
  start: { x: event.clientX, y: event.clientY },
  scroll: { x: frame.scrollLeft, y: frame.scrollTop },
});

export function panned(frame: HTMLElement, pan: Pan, event: PointerEvent) {
  frame.scrollLeft = pan.scroll.x - (event.clientX - pan.start.x);
  frame.scrollTop = pan.scroll.y - (event.clientY - pan.start.y);
}

export function createZoom(frame: () => HTMLElement) {
  const [zoom, setZoom] = createSignal(1);

  const zoomTo = (next: number, around?: Spot) => {
    const view = frame();
    const was = zoom();
    const now = zoomed(next);
    if (now === was) return;
    const at = around ?? { x: view.clientWidth / 2, y: view.clientHeight / 2 };
    const spot = { x: (view.scrollLeft + at.x) / was, y: (view.scrollTop + at.y) / was };
    setZoom(now);
    view.scrollLeft = spot.x * now - at.x;
    view.scrollTop = spot.y * now - at.y;
  };

  const wheel = (event: WheelEvent) => {
    if (!event.ctrlKey && !event.metaKey) return;
    event.preventDefault();
    const edge = frame().getBoundingClientRect();
    const around = { x: event.clientX - edge.left, y: event.clientY - edge.top };
    zoomTo(zoom() * Math.exp(-event.deltaY * ZOOM.wheel), around);
  };

  const fit = (far: Spot) => {
    const view = frame();
    if (!view.clientWidth || !view.clientHeight) return;
    setZoom(zoomed(Math.min(1, view.clientWidth / far.x, view.clientHeight / far.y)));
    view.scrollLeft = 0;
    view.scrollTop = 0;
  };

  return { zoom, zoomTo, wheel, fit };
}

export type Zoom = ReturnType<typeof createZoom>;
