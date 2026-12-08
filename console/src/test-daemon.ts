import { vi } from "vitest";

export type Handler = (args: Record<string, unknown>) => unknown;

export const daemon = {
  handlers: new Map<string, Handler>(),
  calls: [] as string[],
};

export const invoke = (command: string, args?: Record<string, unknown>) =>
  Promise.resolve()
    .then(() => {
      daemon.calls.push(command);
      const handler = daemon.handlers.get(command);
      if (!handler) throw new Error(`No handler for ${command}`);
      return handler(args ?? {});
    })
    .then((reply) => structuredClone(reply));

export class Channel {
  onmessage: (message: unknown) => void = () => undefined;
}

export const settle = () => vi.advanceTimersByTimeAsync(0);

export const answer = (command: string, handler: Handler) => daemon.handlers.set(command, handler);

export const callsTo = (command: string) => daemon.calls.filter((call) => call === command).length;

export function resetDaemon() {
  daemon.handlers.clear();
  daemon.calls.length = 0;
}
