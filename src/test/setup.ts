import "@testing-library/jest-dom/vitest";
import { configure } from "@testing-library/react";

// The default second of patience is too short for a busy machine; these are deadlines,
// so a passing test is no slower for them.
const PATIENCE = 8000;
configure({ asyncUtilTimeout: PATIENCE });
const waitFor = vi.waitFor;
vi.waitFor = ((check, options) =>
  waitFor(check, typeof options === "number" ? options : { timeout: PATIENCE, ...options })) as typeof vi.waitFor;

// jsdom has no layout or media APIs.
window.matchMedia = (query: string) =>
  ({ matches: query.includes("dark"), media: query, addEventListener() {}, removeEventListener() {} }) as unknown as MediaQueryList;
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};
Element.prototype.scrollIntoView ??= () => {};
Element.prototype.hasPointerCapture ??= () => false;
window.HTMLMediaElement.prototype.load = () => {};
window.HTMLMediaElement.prototype.pause = () => {};
window.HTMLMediaElement.prototype.play = async () => {};
