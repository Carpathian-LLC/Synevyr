export function keepFocus(): () => void {
  const held = document.activeElement;
  return () => {
    if (!(held instanceof HTMLElement)) return;
    const next = held.matches(":disabled")
      ? held.parentElement?.querySelector<HTMLElement>("button:not(:disabled)")
      : held;
    if (next && next !== document.activeElement) next.focus();
  };
}

export function moved<T>(all: readonly T[], from: number, by: number): T[] {
  const next = [...all];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(from + by, 0, item);
  return next;
}

const nameOf = (button: Element) => button.getAttribute("aria-label") ?? button.textContent ?? "";

export function swapFocus(to: string, swap: () => void): void {
  const held = document.activeElement;
  const card = held instanceof HTMLElement ? held.closest("section") : null;
  swap();
  if (!card || held?.isConnected) return;
  [...card.querySelectorAll<HTMLElement>("button:not(:disabled)")]
    .find((button) => nameOf(button) === to)
    ?.focus();
}

export function passFocus(name?: string): () => void {
  const held = document.activeElement;
  const page = held?.closest("main");
  if (!(held instanceof HTMLElement) || !page) return () => undefined;
  const same = name ?? nameOf(held);
  const peers = [...page.querySelectorAll<HTMLElement>("button:not(:disabled)")].filter(
    (button) => button !== held && nameOf(button) === same,
  );
  const above = (peer: HTMLElement) =>
    (held.compareDocumentPosition(peer) & Node.DOCUMENT_POSITION_PRECEDING) !== 0;
  const next = peers.find((peer) => !above(peer));
  const previous = peers.filter(above).at(-1);
  const usable = (peer: HTMLElement | undefined) =>
    peer?.isConnected === true && !peer.matches(":disabled");
  return () => {
    if ((document.activeElement ?? document.body) !== document.body) return;
    if (held.isConnected) {
      if (!held.matches(":disabled")) held.focus();
      return;
    }
    const landing = [next, previous].find(usable) ?? page.querySelector<HTMLElement>("h1");
    landing?.focus();
  };
}
