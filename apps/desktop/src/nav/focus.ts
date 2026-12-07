/** Elements the arrows can land on. */
const FOCUSABLE =
  'button, a[href], input, select, textarea, summary, [tabindex]:not([tabindex="-1"])';

/** Last focused item of each screen, so Back can put the focus there again. */
const memory = new Map<string, string>();

/** Remembers the focused item of a screen; items are tagged with `data-nav-id`. */
export function rememberFocus(screen: string, element: Element | null) {
  const id = element instanceof HTMLElement ? element.dataset.navId : undefined;
  if (id) memory.set(screen, id);
}

export function recallFocus(screen: string): string | undefined {
  return memory.get(screen);
}

export function forgetFocus() {
  memory.clear();
}

function isUsable(element: HTMLElement): boolean {
  if (element.hasAttribute("disabled") || element.closest("[hidden], [inert], [data-nav-skip]")) {
    return false;
  }
  // Not implemented by jsdom: elements are then taken as visible.
  return element.checkVisibility?.() ?? true;
}

/** The focusable elements inside `scope`, in document order. */
export function focusables(scope: ParentNode): HTMLElement[] {
  return Array.from(scope.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(isUsable);
}

/** Focuses an element and keeps it in view. */
export function focusElement(element: HTMLElement) {
  element.focus();
  if (typeof element.scrollIntoView === "function") {
    element.scrollIntoView({ block: "nearest", inline: "nearest" });
  }
}

/** The open modal dialog, if any: it owns the arrows and Back while open. */
export function openDialog(): HTMLDialogElement | null {
  const dialogs = document.querySelectorAll<HTMLDialogElement>("dialog[open]");
  return dialogs.length > 0 ? dialogs[dialogs.length - 1] : null;
}
