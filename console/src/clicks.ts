const ACTIONS = "button, a[href], [role=button], input, select, textarea";

const actionAt = (target: EventTarget | null) => {
  if (!(target instanceof Element)) return null;
  return target.closest("label")?.control ?? target.closest(ACTIONS);
};

export function guardDoubleClicks(page: Document): void {
  let first: Element | null = null;
  page.addEventListener(
    "click",
    (event) => {
      const action = actionAt(event.target);
      if (event.detail === 1) first = action;
      else if (event.detail > 1 && action !== first) {
        event.preventDefault();
        event.stopPropagation();
      }
    },
    { capture: true },
  );
}
