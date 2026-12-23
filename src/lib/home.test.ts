import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_SETTINGS, type HomeShelf } from "./api";
import { useSettings } from "../stores/settings";
import { arrange, EMPTY_HOME, isHidden, moveShelf, promote, SECTIONS, toggleHidden, UPCOMING } from "./home";

vi.mock("@tauri-apps/api/core", () => ({ invoke: async () => null, isTauri: () => false }));

const [daylist, , quick, albums, going] = SECTIONS;
const home = () => useSettings.getState().home ?? EMPTY_HOME;
const shelf = (title: string, type: "track" | "album"): HomeShelf => ({
  title,
  items: [
    type === "track"
      ? { type, videoId: "a", title: "a", artists: [], durationSec: 1 }
      : { type, browseId: "a", title: "a", artists: [], kind: "album" },
  ],
});

beforeEach(() => useSettings.setState({ ...DEFAULT_SETTINGS }));

describe("the order of Home", () => {
  it("keeps an order saved before Kumo's own sections, and puts those where they start", () => {
    expect(arrange([daylist, quick, "Charts", "Mixes"], ["Mixes", "Charts"])).toEqual([daylist, quick, "Mixes", "Charts"]);
    expect(arrange([daylist, quick, going, "Charts"], ["Charts", quick, daylist])).toEqual(["Charts", quick, going, daylist]);
  });

  it("remembers the place of a section that is not there now", async () => {
    await moveShelf(["A", "B", "C"], 2, 0);
    expect(home().order).toEqual(["C", "A", "B"]);
    // Without a network B is gone; C moves behind A.
    await moveShelf(["C", "A"], 0, 1);
    expect(arrange(["A", "B", "C"], home().order)).toEqual(["A", "B", "C"]);
  });

  it("leads with the first shelf of Tracks or Albums, unless the user has placed or hidden it", () => {
    const shelves = [shelf("Songs", "track"), shelf("More songs", "track"), shelf("New", "album")];
    expect(promote(shelves, "track", EMPTY_HOME)?.title).toBe("Songs");
    expect(promote(shelves, "album", EMPTY_HOME)?.title).toBe("New");
    expect(promote(shelves, "track", { ...EMPTY_HOME, order: ["Songs"] })?.title).toBe("More songs");
    expect(promote(shelves, "album", { ...EMPTY_HOME, hidden: ["New"] })).toBeUndefined();
  });

  it("keeps the releases to come off until they are asked for", async () => {
    expect(isHidden(UPCOMING, home())).toBe(true);
    expect(isHidden(albums, home())).toBe(false);
    await toggleHidden(UPCOMING);
    expect(isHidden(UPCOMING, home())).toBe(false);
    await toggleHidden(UPCOMING);
    expect(isHidden(UPCOMING, home())).toBe(true);
  });
});
