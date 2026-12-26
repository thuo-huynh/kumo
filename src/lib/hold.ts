/** Previews of what the pointer is held on, or of what is pointed at when the key is pressed. */
import type { MouseEvent, PointerEvent } from "react";
import type { Track } from "./api";
import i18n from "./i18n";
import { canPreview, preview, usePreview } from "../player/preview";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";

const HOLD_MS = 350;
/** Moved further than this, the pointer is dragging. */
const STILL_PX = 6;

type Find = () => Track | undefined | Promise<Track | undefined>;

let holding: ReturnType<typeof setTimeout> | undefined;
let pressed: { x: number; y: number } | null = null;
/** The press under way was a preview, so letting go of it is no click. */
let previewed = false;
let asked = 0;
let hovered: Find | null = null;
let focused: Find | null = null;

async function begin(find: Find) {
  const mine = ++asked;
  try {
    const track = await find();
    if (mine !== asked) return;
    if (track) await preview.start(track);
    else toast(i18n.t("preview.nothing"));
  } catch {
    if (mine === asked) toast(i18n.t("preview.nothing"), "error");
  }
}

function end() {
  clearTimeout(holding);
  pressed = null;
  if (!previewed) return;
  // The click, if one comes, comes before this.
  setTimeout(() => (previewed = false));
  asked++;
  preview.stop();
}

/** Props for a row or a card. Clicks, double clicks and drags stay what they were. */
export function holdToPreview(find: Find) {
  return {
    onPointerDown: (e: PointerEvent) => {
      previewed = false;
      const control = (e.target as Element).closest("button, a");
      // The buttons inside a row or card are for themselves; a card's own body is not.
      if (e.button !== 0 || (control && !control.hasAttribute("data-holds"))) return;
      if (!canPreview() || useSettings.getState().songPreview !== "hold") return;
      pressed = { x: e.clientX, y: e.clientY };
      clearTimeout(holding);
      holding = setTimeout(() => {
        previewed = true;
        void begin(find);
      }, HOLD_MS);
    },
    onPointerMove: (e: PointerEvent) => {
      if (pressed && !previewed && Math.hypot(e.clientX - pressed.x, e.clientY - pressed.y) > STILL_PX) end();
    },
    onPointerUp: end,
    onPointerCancel: end,
    onPointerEnter: () => void (hovered = find),
    onPointerLeave: () => {
      hovered = null;
      end();
    },
    onFocus: () => void (focused = find),
    onBlur: () => void (focused = null),
    onClickCapture: (e: MouseEvent) => {
      if (!previewed) return;
      previewed = false;
      e.preventDefault();
      e.stopPropagation();
    },
  };
}

/** The key: starts a preview of what is pointed at or focused, or stops the one playing. */
export function togglePreview() {
  if (usePreview.getState().track) return preview.stop();
  const find = hovered ?? focused;
  if (find && canPreview()) void begin(find);
}
