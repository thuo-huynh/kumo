/** Keeps the keyboard's place around dialogs, for those who use nothing else. */

/** What had the focus lately, the last one at the end. */
const recent: HTMLElement[] = [];
const KEPT = 8;

if (typeof document !== "undefined") {
  document.addEventListener("focusin", ({ target }) => {
    if (!(target instanceof HTMLElement)) return;
    const at = recent.indexOf(target);
    if (at >= 0) recent.splice(at, 1);
    recent.push(target);
    if (recent.length > KEPT) recent.shift();
  });
}

/**
 * Gives the focus back to where it was before a dialog. Radix only does so for a dialog with a trigger, and Kumo's
 * open from the state. A menu item that opened one is gone by then, so what opened the menu gets it.
 */
export function returnFocus(event: Event) {
  if (focusBack(event.currentTarget as Node | null)) event.preventDefault();
}

/** The same for what is not a Radix dialog. `closing` is what goes away, unless it already has. */
export function focusBack(closing: Node | null = null): boolean {
  const back = recent.findLast((x) => x.isConnected && !closing?.contains(x) && !x.closest("[role=menu]"));
  back?.focus({ preventScroll: true });
  return !!back;
}

/** A dialog that asks for text starts there and not at its close button. */
export function focusFirstInput(event: Event) {
  const input = (event.currentTarget as HTMLElement).querySelector<HTMLElement>("input:not([type=checkbox], [type=radio], [type=file], [type=color]):enabled, textarea:enabled");
  if (!input) return;
  event.preventDefault();
  input.focus();
}
