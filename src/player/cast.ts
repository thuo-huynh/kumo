/** Casting: the sound goes to a speaker or TV, and the Player stays the one in charge. */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { toApiError } from "../lib/api";
import i18n from "../lib/i18n";
import { currentTrack } from "../lib/queue";
import { useSettings } from "../stores/settings";
import { toast } from "../stores/ui";
import { speedOf } from "../lib/speed";
import { useJam } from "./jamState";
import { RemoteEngine, type AudioReport, type DeskAudio, type OutputEngine } from "./outputs";
import { useRemoteOutput } from "./remote";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

export interface CastDevice {
  id: string;
  name: string;
  kind: "chromecast" | "dlna" | "sonos";
}

export interface CastTrack {
  title: string;
  artists: string[];
  cover?: string;
  durationSec: number;
}

export type CastEvent = ({ type: "audio"; session: number } & AudioReport) | { type: "lost"; session: number };

export interface CastBridge {
  listen(handler: (event: CastEvent) => void): void;
  discover(): Promise<CastDevice[]>;
  connect(id: string): Promise<{ session: number; name: string; volume: number | null }>;
  disconnect(session: number): Promise<void>;
  audio(session: number, message: DeskAudio, track?: CastTrack): Promise<void>;
}

export const tauriCast: CastBridge = {
  listen: (handler) => void listen<CastEvent>("cast://event", ({ payload }) => handler(payload)),
  discover: () => invoke("cast_discover"),
  connect: (id) => invoke("cast_connect", { id }),
  disconnect: (session) => invoke("cast_disconnect", { session }),
  audio: (session, message, track) => invoke("cast_audio", { session, message, track }),
};

export const useCast = create(() => ({
  /** The device playing now. */
  name: null as string | null,
  connecting: null as string | null,
  /** The device that was lost, until the user has seen it. */
  lost: null as string | null,
}));

/** Whether the sound is on a phone or a cast device, and not on this computer. */
export const elsewhere = () => useRemoteOutput.getState().name !== null || useCast.getState().name !== null;

/** A device's volume is its own: taking over must not set it to the computer's. */
class CastEngine extends RemoteEngine {
  live = false;
  setVolume(volume: number) {
    if (this.live) super.setVolume(volume);
  }
  setMuted(muted: boolean) {
    if (this.live) super.setMuted(muted);
  }
  /** Not every speaker or TV can change speed, so none is asked to. */
  setSpeed() {}
}

/** The speed the sound is really heard at. */
export const speedPlayed = () =>
  useCast.getState().name !== null ? 1 : (useJam.getState().speed ?? speedOf(useSettings.getState().playbackSpeed));

interface Control {
  discover(): Promise<CastDevice[]>;
  start(device: CastDevice): Promise<void>;
  stop(): void;
}

let control: Control | null = null;

export const cast: Control = {
  discover: () => control?.discover() ?? Promise.resolve([]),
  start: (device) => control?.start(device) ?? Promise.resolve(),
  stop: () => control?.stop(),
};

const fail = (error: unknown) => {
  const { code, message } = toApiError(error);
  toast(`${i18n.t(`error.${code}`)} ${message}`, "error");
};

export function connectCast(
  { usePlayer }: Player,
  output: OutputEngine,
  bridge: CastBridge | null = isTauri() ? tauriCast : null,
) {
  if (!bridge) return;
  let active: { session: number; name: string; engine: CastEngine; volume: number | null } | null = null;
  const player = () => usePlayer.getState();
  /** A phone took the sound while a device was still being reached. */
  let overtaken = false;

  const trackNow = (): CastTrack | undefined => {
    const track = currentTrack(player().queue);
    if (!track) return;
    return { title: track.title, artists: track.artists, cover: track.thumbnailUrl, durationSec: track.durationSec };
  };

  /** Ends the session here; the computer's own volume comes back. */
  const end = () => {
    const old = active;
    if (!old) return;
    active = null;
    useCast.setState({ name: null });
    output.leave(old.engine);
    if (old.volume !== null) player().setVolume(old.volume);
    return old;
  };

  control = {
    discover: bridge.discover,
    async start(device) {
      if (useCast.getState().connecting) return;
      this.stop();
      useCast.setState({ connecting: device.id, lost: null });
      overtaken = false;
      try {
        const connected = await bridge.connect(device.id);
        const { session } = connected;
        if (overtaken) return void bridge.disconnect(session).catch(() => {});
        const engine = new CastEngine(
          (message) => bridge.audio(session, message, message.type === "load" ? trackNow() : undefined),
          "The device could not play this audio",
        );
        const own = connected.volume === null ? null : player().volume;
        active = { session, name: connected.name, engine, volume: own };
        output.use(engine);
        engine.live = true;
        if (connected.volume !== null) player().setVolume(connected.volume);
        useCast.setState({ name: connected.name });
      } catch (error) {
        fail(error);
      } finally {
        useCast.setState({ connecting: null });
      }
    },
    stop() {
      const old = end();
      if (old) void bridge.disconnect(old.session).catch(() => {});
    },
  };

  bridge.listen((event) => {
    if (!active || event.session !== active.session) return;
    if (event.type === "audio") return active.engine.report(event);
    // Lost: stop where it was, so nothing starts playing out loud by itself.
    const { status } = player();
    if (status === "playing" || status === "loading") player().toggle();
    const old = end();
    if (old) useCast.setState({ lost: old.name });
  });

  // A phone that takes the sound takes it from the device too.
  useRemoteOutput.subscribe((remote, before) => {
    if (remote.name === null || before.name !== null) return;
    overtaken = true;
    // After the phone has the output, so restoring the volume does not reach the device.
    queueMicrotask(() => control?.stop());
  });
}
