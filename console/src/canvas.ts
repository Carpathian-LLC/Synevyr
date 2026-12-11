export interface Spot {
  x: number;
  y: number;
}

export type Line = [Spot, Spot];

export const BOX = { width: 200, height: 56 };
export const TEXT = { x: 12, name: 23, what: 42, most: 26 };
export const NUDGE = 16;
export const HANDLE = 6;
export const REACH = 10;
const GAP = 56;
const MARGIN = 24;
const PER_ROW = 4;
const STEP = BOX.width + GAP;

export function nextSpot(before: Spot | undefined): Spot {
  if (!before) return { x: MARGIN, y: MARGIN };
  const x = before.x + STEP;
  return x > MARGIN + (PER_ROW - 1) * STEP
    ? { x: MARGIN, y: before.y + BOX.height + GAP }
    : { x, y: before.y };
}

export const center = (spot: Spot): Spot => ({
  x: spot.x + BOX.width / 2,
  y: spot.y + BOX.height / 2,
});

export function ends(from: Spot, to: Spot, lane = 0): Line | undefined {
  const a = center(from);
  const b = center(to);
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const edge = Math.min(BOX.width / 2 / Math.abs(dx), BOX.height / 2 / Math.abs(dy));
  if (edge >= 0.5) return undefined;
  const length = Math.hypot(dx, dy);
  const side = { x: (-dy / length) * lane, y: (dx / length) * lane };
  return [
    { x: a.x + dx * edge + side.x, y: a.y + dy * edge + side.y },
    { x: b.x - dx * edge + side.x, y: b.y - dy * edge + side.y },
  ];
}

export const pathOf = ([a, b]: Line) => `M${a.x} ${a.y}L${b.x} ${b.y}`;

export const middle = ([a, b]: Line): Spot => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

export function nearLine(point: Spot, [a, b]: Line): boolean {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const along = Math.max(
    0,
    Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / (dx * dx + dy * dy)),
  );
  return Math.hypot(point.x - (a.x + dx * along), point.y - (a.y + dy * along)) <= REACH;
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

export const nudged = (spot: Spot, by: Spot): Spot =>
  clamped({ x: spot.x + by.x, y: spot.y + by.y });

export function extent(spots: Iterable<Spot>): Spot {
  const far = { x: 0, y: 0 };
  for (const spot of spots) {
    far.x = Math.max(far.x, spot.x);
    far.y = Math.max(far.y, spot.y);
  }
  return { x: far.x + BOX.width + MARGIN, y: far.y + BOX.height + MARGIN };
}

export const shortened = (text: string, most = TEXT.most) =>
  text.length > most ? `${text.slice(0, most - 1)}…` : text;
