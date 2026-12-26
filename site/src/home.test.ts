import { readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PRESETS } from "../../src/lib/themes";
import { wearTheme, wornTheme } from "./look";
import { startLyrics } from "./lyricsDemo";

const page = readFileSync(join(import.meta.dirname, "../index.html"), "utf8");
const html = () => new DOMParser().parseFromString(page, "text/html");

describe("the landing page", () => {
  beforeEach(() => localStorage.clear());

  it("offers every Theme of the app, in its own colours", () => {
    const swatches = [...html().querySelectorAll<HTMLInputElement>('input[name="theme"]')];
    expect(swatches.map((x) => x.value)).toEqual(Object.keys(PRESETS));
    for (const swatch of swatches) {
      const fills = [...swatch.parentElement!.querySelectorAll("[fill]")].map((x) => x.getAttribute("fill"));
      const { background, accent } = PRESETS[swatch.value].keys;
      expect(fills).toEqual([background, accent]);
    }
  });

  it("remembers the Theme for the next page", () => {
    expect(wornTheme()).toBe("volt");
    wearTheme("paper");
    expect(wornTheme()).toBe("paper");
    document.documentElement.removeAttribute("style");
    delete document.documentElement.dataset.theme;
    new Function(readFileSync(join(import.meta.dirname, "../public/worn.js"), "utf8"))();
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(document.documentElement.style.getPropertyValue("--k-bg-base")).toBe(PRESETS.paper.keys.background);
  });

  it("falls back to the default Theme when what was kept is unusable", () => {
    localStorage.setItem("kumo-look", "{");
    expect(wornTheme()).toBe("volt");
  });

  it("runs the lyrics only on screen, and stops them on request", () => {
    let show = (_: boolean) => {};
    vi.stubGlobal("IntersectionObserver", class {
      constructor(call: (entries: { isIntersecting: boolean }[]) => void) {
        show = (isIntersecting) => call([{ isIntersecting }]);
      }
      observe() {}
    });
    const section = document.importNode(html().querySelector<HTMLElement>("#lyrics")!, true);
    startLyrics(section);
    expect(section.dataset.playing).toBe("false");
    expect(section.querySelectorAll(".sung").length).toBeGreaterThan(0);
    show(true);
    expect(section.dataset.playing).toBe("true");
    section.querySelector<HTMLButtonElement>("#play")!.click();
    expect(section.dataset.playing).toBe("false");
    vi.unstubAllGlobals();
  });
});
