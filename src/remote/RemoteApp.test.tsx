import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import i18n from "../lib/i18n";
import { PRESETS } from "../lib/themes";
import type { Snapshot, ToPhone } from "./protocol";
import { RemoteApp, type Socket } from "./RemoteApp";

const state: Snapshot = {
  track: { title: "Song a", artists: ["Artist"] },
  status: "paused",
  positionSec: 10,
  durationSec: 100,
  volume: 1,
  muted: false,
  upNext: [{ position: 1, title: "Song b", artists: [] }],
  language: "en",
};

let sent: unknown[];
let socket: Socket;
const connect = () => {
  socket = {
    send: (data) => void sent.push(JSON.parse(data)),
    close: () => {},
    onopen: null,
    onclose: null,
    onmessage: null,
  };
  return socket;
};
const hear = (message: ToPhone) => act(() => socket.onmessage!({ data: JSON.stringify(message) }));

beforeEach(async () => {
  sent = [];
  await i18n.changeLanguage("en");
  render(<RemoteApp connect={connect} />);
  act(() => socket.onopen!());
});
afterEach(cleanup);

describe("the phone page", () => {
  it("shows the Player and sends commands", () => {
    hear({ type: "state", state });
    expect(screen.getByRole("heading", { name: "Song a" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.click(screen.getByRole("button", { name: "Song b" }));
    fireEvent.change(screen.getByRole("slider", { name: "Progress" }), { target: { value: "30" } });
    expect(sent).toEqual(
      [{ type: "play" }, { type: "next" }, { type: "jump", position: 1 }, { type: "seek", position: 30 }].map(
        (command) => ({ type: "command", command }),
      ),
    );
  });

  it("asks for a large cover, and for a smaller one when there is none", () => {
    const small = "https://i.ytimg.com/vi/FNbT75NoaAI/sddefault.jpg?sqp=x";
    hear({ type: "state", state: { ...state, track: { title: "Song a", artists: [], thumbnailUrl: small } } });
    const cover = () => document.querySelector("img")!;
    expect(cover().src).toBe("https://i.ytimg.com/vi/FNbT75NoaAI/maxresdefault.jpg");
    fireEvent.error(cover());
    expect(cover().src).toBe("https://i.ytimg.com/vi/FNbT75NoaAI/hq720.jpg");
    vi.spyOn(cover(), "naturalWidth", "get").mockReturnValue(120);
    fireEvent.load(cover());
    expect(cover().src).toBe(small);
    fireEvent.error(cover());
    expect(cover().src).toBe(small);
    const song = "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj";
    hear({ type: "state", state: { ...state, track: { title: "Song b", artists: [], thumbnailUrl: song } } });
    expect(cover().src).toBe("https://lh3.googleusercontent.com/abc=w1080-h1080-l90-rj");
  });

  it("wears the Theme Kumo wears", () => {
    const { base, keys } = PRESETS.paper;
    hear({ type: "state", state: { ...state, theme: { base, keys, glow: "off", corners: "round", accent: "#112233" } } });
    const root = document.documentElement;
    expect(root.dataset.theme).toBe("light");
    expect(root.style.getPropertyValue("--k-bg-base")).toBe(keys.background);
    expect(root.style.getPropertyValue("--k-accent-base")).toBe("#112233");
  });

  it("takes the sound, plays what Kumo loads and hands it back", () => {
    const element = document.querySelector("audio")!;
    fireEvent.click(screen.getByRole("button", { name: "Play in this browser" }));
    hear({ type: "output", here: true, elsewhere: false });
    hear({ type: "load", loadId: 7, url: "/stream/7" });
    expect(element.getAttribute("src")).toBe("/stream/7");
    hear({ type: "seek", position: 40 });
    // Applied once the phone knows the audio.
    fireEvent.loadedMetadata(element);
    expect(element.currentTime).toBe(40);
    fireEvent.ended(element);
    expect(sent.at(-1)).toMatchObject({ type: "audio", loadId: 7, event: "ended" });
    fireEvent.click(screen.getByRole("button", { name: "Play on the computer" }));
    expect(sent.at(-1)).toEqual({ type: "playThere" });
    hear({ type: "output", here: false, elsewhere: false });
    expect(element.getAttribute("src")).toBeNull();
  });
});
