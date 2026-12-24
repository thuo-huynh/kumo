/** What decides whether something may move. */
import { useSyncExternalStore } from "react";

const calm = () => window.matchMedia("(prefers-reduced-motion: reduce)");

export function useReducedMotion() {
  return useSyncExternalStore(
    (changed) => {
      const query = calm();
      query.addEventListener("change", changed);
      return () => query.removeEventListener("change", changed);
    },
    () => calm().matches,
  );
}

export function useHidden() {
  return useSyncExternalStore(
    (changed) => {
      document.addEventListener("visibilitychange", changed);
      return () => document.removeEventListener("visibilitychange", changed);
    },
    () => document.hidden,
  );
}
