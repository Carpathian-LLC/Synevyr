export function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}

const KILOBYTE = 1024;
const SIZE_UNITS = ["KB", "MB", "GB"];

export function size(bytes: number): string {
  if (bytes < KILOBYTE) return plural(bytes, "byte");
  let value = bytes / KILOBYTE;
  let unit = 0;
  while (value >= KILOBYTE && unit < SIZE_UNITS.length - 1) {
    value /= KILOBYTE;
    unit += 1;
  }
  return `${value.toFixed(1)} ${SIZE_UNITS[unit] ?? ""}`;
}

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export function duration(seconds: number): string {
  if (seconds < MINUTE) return "Less than a minute";
  if (seconds < HOUR) return plural(Math.floor(seconds / MINUTE), "minute");
  if (seconds < DAY) {
    const hours = plural(Math.floor(seconds / HOUR), "hour");
    const minutes = Math.floor((seconds % HOUR) / MINUTE);
    return minutes === 0 ? hours : `${hours}, ${plural(minutes, "minute")}`;
  }
  return plural(Math.floor(seconds / DAY), "day");
}

export function nowSeconds(): number {
  return Math.floor(Date.now() / 1000);
}

export function ago(at: number, now: number): string {
  const seconds = Math.max(0, now - at);
  return seconds < MINUTE ? "Just now" : `${duration(seconds)} ago`;
}

export function elapsed(start: number, end: number): string {
  const seconds = Math.max(0, end - start);
  return seconds < MINUTE ? `${seconds}s` : duration(seconds);
}

export interface TextPart {
  text: string;
  hidden: boolean;
}

const HIDDEN: [number, number][] = [
  [0x0, 0x8],
  [0xb, 0x1f],
  [0x7f, 0x9f],
  [0x200b, 0x200b],
  [0x202a, 0x202e],
  [0x2060, 0x2060],
  [0x2066, 0x2069],
  [0xe0000, 0xe007f],
];

const isHidden = (point: number) => HIDDEN.some(([first, last]) => point >= first && point <= last);

const codeOf = (point: number) => `U+${point.toString(16).toUpperCase().padStart(4, "0")}`;

export const writtenSoFar = (written: string, writing = false) =>
  writing && written.endsWith("\r") ? written.slice(0, -1) : written;

export function revealed(written: string, writing = false): TextPart[] {
  const text = writtenSoFar(written.replaceAll("\r\n", "\n"), writing);
  const parts: TextPart[] = [];
  let from = 0;
  let at = 0;
  for (const char of text) {
    const point = char.codePointAt(0) ?? 0;
    if (isHidden(point)) {
      if (at > from) parts.push({ text: text.slice(from, at), hidden: false });
      parts.push({ text: codeOf(point), hidden: true });
      from = at + char.length;
    }
    at += char.length;
  }
  if (from < text.length) parts.push({ text: text.slice(from), hidden: false });
  return parts;
}

export const revealedText = (text: string) =>
  revealed(text)
    .map((part) => part.text)
    .join("");
