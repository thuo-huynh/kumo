import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { DEFAULT_SETTINGS, type Settings } from "./api";
import { blend, contrast } from "./color";
import { findTheme, fitAccent, lineAccent, menuAccent, menuBackgrounds, migrateSettings, primaryText, secondaryText, textBackgrounds, themeVariables, validTheme, washShare, type Glow } from "./theme";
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

  it.each(cases)("%s with glow %s reads in the list of a dropdown", (id, glow) => {
    const theme = PRESETS[id];
    const shown = themeVariables(theme, glow);
    expect(shown["--k-overlay-hover"]).toContain(" 8%");
    const [list, pointed] = menuBackgrounds(theme, glow);
    expect(list).toBe(theme.keys.surface);
    expect(pointed).toBe(blend(shown["--k-fg-primary"], 0.08, theme.keys.surface));
    for (const background of [list, pointed]) {
      expect(contrast(shown["--k-fg-primary"], background)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(shown["--k-fg-secondary"], background)).toBeGreaterThanOrEqual(4.5);
      for (const accent of [shown["--k-accent-menu"], menuAccent("#ffd84d", theme, glow), menuAccent("#101010", theme, glow)])
        expect(contrast(accent, background)).toBeGreaterThanOrEqual(4.5);
    }
  });

  /** Share of a glow at its strongest, with the 8% that overlapping blobs can add. */
  const FULL = {
    dark: { off: 0, soft: 0.1728, medium: 0.3564, strong: 0.54 },
    light: { off: 0, soft: 0.3024, medium: 0.54, strong: 0.864 },
  };
  /** The page right behind a blob of either glow, or of any mixture of the two. */
  const underBlobs = ({ base, keys }: (typeof PRESETS)[string], glow: Glow) =>
    [0, 0.2, 0.4, 0.5, 0.6, 0.8, 1].map((second) => blend(blend(keys.glow2, second, keys.glow1), FULL[base][glow], keys.background));

  it.each(cases)("%s with glow %s reads with a blob right behind the text", (id, glow) => {
    const theme = PRESETS[id];
    const shown = themeVariables(theme, glow);
    for (const under of underBlobs(theme, glow)) {
      expect(contrast(shown["--k-fg-primary"], under)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(shown["--k-fg-secondary"], under)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(shown["--k-accent-base"], under)).toBeGreaterThanOrEqual(4.5);
      for (const accent of ["#ffd84d", "#6cc8ff", "#7a00ff", "#101010", "#f0f0f0"]) {
        const fitted = fitAccent(accent, theme, glow);
        expect(contrast(fitted, under)).toBeGreaterThanOrEqual(4.5);
        expect(contrast(lineAccent(fitted, theme, glow), under)).toBeGreaterThanOrEqual(3);
      }
    }
  });

  it("changes text, never the glows, of an own Theme that would not read", () => {
    const theme = { ...PRESETS.volt, keys: { ...PRESETS.volt.keys, text: "#b0b0b0", muted: "#909090" } };
    const shown = themeVariables(theme, "strong");
    for (const under of underBlobs(theme, "strong")) expect(contrast(primaryText(theme, "strong"), under)).toBeGreaterThanOrEqual(4.5);
    expect(shown["--k-fg-primary"]).toBe(primaryText(theme, "strong"));
    expect(shown["--k-glow-1"]).toBe("color-mix(in srgb, #A9CC1E 50%, transparent)");
    expect(primaryText(theme, "off")).toBe("#b0b0b0");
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
