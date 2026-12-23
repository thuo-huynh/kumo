import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, type Settings } from "./api";
import { blend, contrast } from "./color";
import { findTheme, fitAccent, migrateSettings, secondaryText, textBackgrounds, themeVariables, validTheme, washShare, type Glow } from "./theme";
import { DEFAULT_THEME, PRESETS } from "./themes";

const old = (more: object): Settings => ({ ...DEFAULT_SETTINGS, ...more }) as Settings;
const file = {
  name: "Mine",
  base: "light",
  keys: { background: "#ffffff", surface: "#eeeeee", text: "#111111", outline: "#111111", accent: "#aa0000" },
  radius: 12,
  font: "Georgia",
};

describe("contrast of the Themes", () => {
  const cases = Object.keys(PRESETS).flatMap((id) => (["off", "soft", "medium", "strong"] as Glow[]).map((glow) => [id, glow] as const));

  it.each(cases)("%s with glow %s reads wherever text can lie", (id, glow) => {
    const theme = PRESETS[id];
    const shown = themeVariables(theme, glow);
    for (const background of textBackgrounds(theme, glow)) {
      expect(contrast(theme.keys.text, background)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(secondaryText(theme, glow), background)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(shown["--k-accent-base"], background)).toBeGreaterThanOrEqual(4.5);
    }
    expect(contrast(shown["--k-accent-on-accent"], shown["--k-accent-base"])).toBeGreaterThanOrEqual(4.5);
  });

  it("darkens a pale Accent of the user's until it reads on a light Theme", () => {
    const accent = fitAccent("#ffd84d", PRESETS.paper, "medium");
    for (const background of textBackgrounds(PRESETS.paper, "medium"))
      expect(contrast(accent, background)).toBeGreaterThanOrEqual(4.5);
    expect(fitAccent("#ffd84d", PRESETS.volt, "medium")).toBe("#ffd84d");
  });

  it.each(cases)("%s with glow %s reads under the colour of any cover", (id, glow) => {
    const theme = PRESETS[id];
    for (const cover of ["#ffffff", "#000000", "#ffe600", "#00d0ff", "#7a00ff", "#e00020", "#808080"]) {
      const washed = blend(cover, washShare(cover, theme, glow), theme.keys.background);
      // On the wash itself, and all the way down to where it has faded into the page.
      for (const background of textBackgrounds(theme, glow))
        for (const left of [1, 0.75, 0.5, 0.25])
          for (const text of [theme.keys.text, secondaryText(theme, glow)])
            expect(contrast(text, blend(washed, left, background))).toBeGreaterThanOrEqual(4.5);
    }
  });
});

describe("Settings from before M5", () => {
  it("without a preset keep their mode, in Volt and Paper", () => {
    for (const theme of ["dark", "light", "system"] as const) {
      const now = migrateSettings(old({ theme, accentMode: "album" }));
      expect(now).toMatchObject({ theme, accentMode: "album" });
      expect(findTheme(now, now.darkTheme, "dark").id).toBe("volt");
      expect(findTheme(now, now.lightTheme, "light").id).toBe("paper");
    }
  });

  it("keep the preset that was showing, over any mode", () => {
    expect(migrateSettings(old({ theme: "light", themePreset: "graphite" }))).toMatchObject({
      theme: "dark",
      darkTheme: "graphite",
      themePreset: "",
    });
    expect(migrateSettings(old({ themePreset: "snow" }))).toMatchObject({ theme: "light", lightTheme: "snow" });
  });

  it("keep the user's own Theme chosen, with its corners and font", () => {
    const now = migrateSettings(old({ customTheme: file, themePreset: "nord" }));
    expect(now).toMatchObject({ theme: "light", corners: "medium", font: "Georgia", customTheme: null, themePreset: "" });
    expect(findTheme(now, now.lightTheme, "light")).toMatchObject({ name: "Mine", keys: { accent: "#aa0000" } });
    expect(migrateSettings(now)).toBe(now);
  });

  it("with an unreadable Theme fall back to the default", () => {
    const now = migrateSettings(old({ customTheme: { name: "x", base: "dark", keys: {} } }));
    expect(now.themes).toEqual([]);
    expect(now.customTheme).toBeNull();
  });
});

describe("Theme files", () => {
  it("from before M5 get glows from their Accent", () => {
    const theme = validTheme(file)!;
    expect(theme.keys.glow1).toBe("#aa0000");
    expect(theme.keys.glow2).toMatch(/^#[0-9a-f]{6}$/);
    expect(theme).not.toHaveProperty("radius");
  });

  it("come back the same after a round trip", () => {
    const theme = validTheme(file)!;
    expect(validTheme(JSON.parse(JSON.stringify(theme)))).toEqual(theme);
  });

  it("are refused when a colour is not one", () => {
    expect(validTheme({ ...file, keys: { ...file.keys, accent: "url(x)" } })).toBeNull();
    expect(validTheme("nope")).toBeNull();
  });
});

it("the stylesheet starts out as the two default Themes", () => {
  const css = readFileSync("src/styles/tokens.css", "utf8");
  const [dark, light] = css.split(':root[data-theme="light"]');
  for (const [base, part] of [["dark", dark], ["light", light]] as const)
    for (const [name, value] of Object.entries(themeVariables(PRESETS[DEFAULT_THEME[base]])))
      expect(part.toLowerCase()).toContain(`${name}: ${value.toLowerCase()};`);
});
