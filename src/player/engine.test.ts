import { expect, test, vi } from "vitest";
import { HtmlAudioEngine } from "./engine";

// The wrappers read an argument as the next stream's URL, so a DOM event must not get through.
test("a handler on the WebView engine is given no argument", () => {
  const engine = new HtmlAudioEngine();
  const handler = vi.fn();
  engine.on("playing", handler);
  (engine as unknown as { audio: HTMLAudioElement }).audio.dispatchEvent(new Event("playing"));
  expect(handler.mock.calls).toEqual([[]]);
});
