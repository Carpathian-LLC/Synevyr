export interface Spot {
  x: number;
  y: number;
}

export type Curve = [Spot, Spot, Spot, Spot];

export interface Size {
  width: number;
  height: number;
}

export const BOX: Size = { width: 200, height: 56 };
export const TEXT = { x: 12, name: 23, what: 42, most: 26 };
export const NUDGE = 16;
export const HANDLE = 6;
export const REACH = 10;
export const GRID = 8;
export const DOTS = 24;
export const ZOOM = { least: 0.25, most: 2, by: 1.2, wheel: 0.002 };
const BEND = 48;
const PIECES = 24;
const GAP = 56;
export const MARGIN = 24;
const PER_ROW = 4;

export function nextSpot(before: Spot | undefined, size = BOX): Spot {
  if (!before) return { x: MARGIN, y: MARGIN };
  const step = size.width + GAP;
  const x = before.x + step;
  return x > MARGIN + (PER_ROW - 1) * step
    ? { x: MARGIN, y: before.y + size.height + GAP }
    : { x, y: before.y };
}

export const outPort = (box: Spot, size = BOX): Spot => ({
  x: box.x + size.width,
  y: box.y + size.height / 2,
});

export const inPort = (box: Spot, size = BOX): Spot => ({ x: box.x, y: box.y + size.height / 2 });

export function curve(a: Spot, b: Spot): Curve {
  const bend = Math.max(BEND, Math.abs(b.x - a.x) / 2);
  return [a, { x: a.x + bend, y: a.y }, { x: b.x - bend, y: b.y }, b];
}

export const wireOf = (from: Spot, to: Spot, size = BOX): Curve =>
  curve(outPort(from, size), inPort(to, size));

export const pathOf = ([a, c, d, b]: Curve) =>
  `M${a.x} ${a.y}C${c.x} ${c.y} ${d.x} ${d.y} ${b.x} ${b.y}`;

function pointAt([a, c, d, b]: Curve, t: number): Spot {
  const u = 1 - t;
  const [wa, wc, wd, wb] = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
  return {
    x: wa * a.x + wc * c.x + wd * d.x + wb * b.x,
    y: wa * a.y + wc * c.y + wd * d.y + wb * b.y,
  };
}

export const middle = (line: Curve): Spot => pointAt(line, 0.5);

function nearSegment(point: Spot, a: Spot, b: Spot): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const length = dx * dx + dy * dy;
  const along =
    length === 0
      ? 0
      : Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / length));
  return Math.hypot(point.x - (a.x + dx * along), point.y - (a.y + dy * along)) <= REACH;
}

export function nearLine(point: Spot, line: Curve): boolean {
  let before = line[0];
  for (let piece = 1; piece <= PIECES; piece += 1) {
    const next = pointAt(line, piece / PIECES);
    if (nearSegment(point, before, next)) return true;
    before = next;
  }
  return false;
}

export const holds = (spot: Spot, point: Spot) =>
  point.x >= spot.x &&
  point.x <= spot.x + BOX.width &&
  point.y >= spot.y &&
  point.y <= spot.y + BOX.height;

export const clamped = (spot: Spot): Spot => ({
  x: Math.max(0, Math.round(spot.x)),
  y: Math.max(0, Math.round(spot.y)),
});

export const centeredOn = (point: Spot): Spot =>
  clamped({ x: point.x - BOX.width / 2, y: point.y - BOX.height / 2 });

export const snapped = (spot: Spot): Spot =>
  clamped({ x: Math.round(spot.x / GRID) * GRID, y: Math.round(spot.y / GRID) * GRID });

export const zoomed = (zoom: number) => Math.min(ZOOM.most, Math.max(ZOOM.least, zoom));

export const nudged = (spot: Spot, by: Spot): Spot =>
  clamped({ x: spot.x + by.x, y: spot.y + by.y });

export function extent(spots: Iterable<Spot>, size = BOX): Spot {
  const far = { x: 0, y: 0 };
  for (const spot of spots) {
    far.x = Math.max(far.x, spot.x);
    far.y = Math.max(far.y, spot.y);
  }
  return { x: far.x + size.width + MARGIN, y: far.y + size.height + MARGIN };
}

export const shortened = (text: string, most = TEXT.most) =>
  text.length > most ? `${text.slice(0, most - 1)}…` : text;

const COLUMN = BOX.width + 2 * GAP;
const ROW = BOX.height + GAP / 2;

export function tidied<T extends Spot & { id: number }>(
  boxes: readonly T[],
  arrows: readonly { from: number; to: number }[],
): T[] {
  const into = new Set(arrows.map((arrow) => arrow.to));
  const depth = new Map<number, number>();
  let level = boxes.filter((box) => !into.has(box.id)).map((box) => box.id);
  if (level.length === 0 && boxes[0]) level = [boxes[0].id];
  for (let at = 0; level.length > 0; at += 1) {
    for (const id of level) depth.set(id, at);
    const fresh = new Set(arrows.filter((arrow) => level.includes(arrow.from)).map((a) => a.to));
    level = [...fresh].filter((id) => !depth.has(id));
  }
  const columns = new Map<number, T[]>();
  for (const box of [...boxes].sort((a, b) => a.y - b.y || a.x - b.x)) {
    const at = depth.get(box.id) ?? 0;
    columns.set(at, [...(columns.get(at) ?? []), box]);
  }
  const placed = new Map<number, Spot>();
  for (const [at, column] of columns) {
    column.forEach((box, row) =>
      placed.set(box.id, { x: MARGIN + at * COLUMN, y: MARGIN + row * ROW }),
    );
  }
  return boxes.map((box) => {
    const spot = placed.get(box.id);
    return spot ? { ...box, x: spot.x, y: spot.y } : box;
  });
}
