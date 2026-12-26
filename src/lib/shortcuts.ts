export const ACTIONS = ["palette", "toggle", "next", "previous", "mute", "volumeUp", "volumeDown", "nowPlaying", "queue", "miniPlayer", "sidebar", "zoomIn", "zoomOut", "zoomReset", "preview"] as const;
export type Action = (typeof ACTIONS)[number];

export const DEFAULT_SHORTCUTS: Record<Action, string> = {
  palette: "Ctrl+K",
  toggle: "Space",
  next: "Ctrl+ArrowRight",
  previous: "Ctrl+ArrowLeft",
  mute: "M",
  volumeUp: "Ctrl+ArrowUp",
  volumeDown: "Ctrl+ArrowDown",
  nowPlaying: "N",
  queue: "Q",
  miniPlayer: "Ctrl+M",
  sidebar: "Ctrl+B",
  zoomIn: "Ctrl+=",
  zoomOut: "Ctrl+-",
  zoomReset: "Ctrl+0",
  // Last, so a key the user gave to something else keeps doing that.
  preview: "P",
};

export const bindings = (changed: Partial<Record<string, string>>): Record<Action, string> => ({
  ...DEFAULT_SHORTCUTS,
  ...changed,
});

/** "Ctrl+Shift+K", or null while only a modifier is held. */
export function combo(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): string | null {
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return null;
  const key = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return [(e.ctrlKey || e.metaKey) && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", key].filter(Boolean).join("+");
}

/** Whether the focused element needs this key for itself. */
export function claimedByTarget(target: EventTarget | null, pressed: string): boolean {
  if (!(target instanceof HTMLElement) || pressed === DEFAULT_SHORTCUTS.palette) return false;
  if (target.closest('input:not([type="checkbox"]):not([type="radio"]), textarea, select, [role="slider"]')) return true;
  // Space and Enter press the focused control; arrows move inside menus and tabs.
  if (pressed === "Space" || pressed === "Enter") return !!target.closest("button, a, input, [role^='menuitem'], [role='tab']");
  return !!target.closest("[role='menu'], [role='tablist']");
}
