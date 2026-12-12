import type { Zoom } from "../board";
import { ZOOM } from "../canvas";
import { Button } from "./Button";

export interface ZoomControlsProps {
  zoom: Zoom;
  onFit: () => void;
}

export function ZoomControls(props: ZoomControlsProps) {
  const zoom = () => props.zoom.zoom();
  return (
    <>
      <Button
        icon="minus"
        label="Zoom Out"
        disabled={zoom() <= ZOOM.least}
        onClick={() => props.zoom.zoomTo(zoom() / ZOOM.by)}
      />
      <span class="canvas-zoom">{Math.round(zoom() * 100)}%</span>
      <Button
        icon="plus"
        label="Zoom In"
        disabled={zoom() >= ZOOM.most}
        onClick={() => props.zoom.zoomTo(zoom() * ZOOM.by)}
      />
      <Button icon="fit" label="Fit to View" onClick={() => props.onFit()} />
    </>
  );
}
