export function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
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
