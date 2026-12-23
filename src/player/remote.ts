/** The desktop end of the Phone remote: phones only ever call Player actions. */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { currentTrack } from "../lib/queue";
import type { PlayerCommand, Snapshot } from "../remote/protocol";
import { activeTheme, useSettings, useShown } from "../stores/settings";
import { RemoteEngine, type AudioReport, type DeskAudio, type OutputEngine } from "./outputs";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

export type DeskEvent =
  | { type: "command"; command: PlayerCommand }
  | { type: "output"; name: string | null; keepPlaying: boolean }
  | ({ type: "audio" } & AudioReport)
  | { type: "clients"; count: number };

export interface RemoteBridge {
  listen(handler: (event: DeskEvent) => void): void;
  publish(state: Snapshot): Promise<void>;
  audio(message: DeskAudio): Promise<void>;
}

const tauri: RemoteBridge = {
  listen: (handler) => void listen<DeskEvent>("remote://event", ({ payload }) => handler(payload)),
  publish: (state) => invoke("remote_publish", { state }),
  audio: (message) => invoke("remote_audio", { message }),
};

/** The phone the sound is on, if any, and how many phone pages are open. */
export const useRemoteOutput = create(() => ({ name: null as string | null, clients: 0 }));

const UP_NEXT = 30;

export function connectRemote(
  { usePlayer, useProgress }: Player,
  output: OutputEngine,
  bridge: RemoteBridge | null = isTauri() ? tauri : null,
) {
  if (!bridge) return;
  const phone = new RemoteEngine(bridge.audio);
  const player = () => usePlayer.getState();
  const playing = () => player().status === "playing" || player().status === "loading";

  const publish = () => {
    // Nothing is sent while no phone page is open.
    if (useRemoteOutput.getState().clients === 0) return;
    const { queue, status, volume, muted } = player();
    const track = currentTrack(queue);
    const { positionSec, durationSec } = useProgress.getState();
    const { base, keys } = activeTheme();
    const { language, glow, corners } = useSettings.getState();
    void bridge
      .publish({
        track: track && { title: track.title, artists: track.artists, thumbnailUrl: track.thumbnailUrl },
        status,
        // Progress is not synced while the window is hidden; the engine always knows.
        positionSec: output.getPosition() || positionSec,
        durationSec,
        volume,
        muted,
        upNext: queue.order.slice(queue.position + 1, queue.position + 1 + UP_NEXT).map((item, i) => ({
          position: queue.position + 1 + i,
          title: queue.items[item].title,
          artists: queue.items[item].artists,
        })),
        language,
        theme: { base, keys, glow, corners, accent: useShown.getState().accent },
      })
      .catch(() => {});
  };

  const run = (command: PlayerCommand) => {
    const { status } = player();
    switch (command.type) {
      case "play":
        if (status === "paused" || status === "error") player().toggle();
        break;
      case "pause":
        if (playing()) player().toggle();
        break;
      case "toggle":
        player().toggle();
        break;
      case "next":
        player().next();
        break;
      case "previous":
        player().previous();
        break;
      case "seek":
        player().seek(command.position);
        break;
      case "volume":
        player().setVolume(command.volume);
        break;
      case "jump":
        player().jumpTo(command.position);
        break;
    }
  };

  bridge.listen((event) => {
    if (event.type === "command") run(event.command);
    if (event.type === "audio") phone.report(event);
    if (event.type === "clients") {
      useRemoteOutput.setState({ clients: event.count });
      publish();
    }
    if (event.type === "output") {
      useRemoteOutput.setState({ name: event.name });
      if (event.name !== null) output.use(phone);
      else {
        // A lost phone must not start the computer's speakers.
        if (!event.keepPlaying && playing()) player().toggle();
        output.leave(phone);
      }
    }
  });

  usePlayer.subscribe(publish);
  useProgress.subscribe(publish);
  // After the paint, which works out the Accent: a new Theme shows on the phone at once.
  useShown.subscribe(publish);
  useSettings.subscribe(() => queueMicrotask(publish));
}
