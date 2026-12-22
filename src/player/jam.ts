/**
 * The desktop end of a Jam. A host tells the room what its Player is doing and carries out
 * the additions Rust has already allowed; a guest's Player follows the host's. Both only
 * call Player actions.
 */
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";
import { api, type JamPermission, type Track } from "../lib/api";
import i18n from "../lib/i18n";
import { currentTrack } from "../lib/queue";
import { toast } from "../stores/ui";
import type { createPlayer } from "./store";

type Player = ReturnType<typeof createPlayer>;

export interface Playback {
  track: Track | null;
  upNext: Track[];
  playing: boolean;
  positionSec: number;
}

export interface Room {
  host: string;
  permission: JamPermission;
  guests: string[];
  playback: Playback;
}

export type JamEvent =
  | { type: "link"; connected: boolean }
  | { type: "request"; from: string; track: Track; next: boolean }
  | { type: "guests"; guests: string[] }
  | { type: "room"; room: Room }
  | { type: "denied" }
  | { type: "ended" };

export interface JamBridge {
  listen(handler: (event: JamEvent) => void): void;
  publish(playback: Playback): Promise<void>;
  add(track: Track, next: boolean): Promise<void>;
}

const tauri: JamBridge = {
  listen: (handler) => void listen<JamEvent>("jam://event", ({ payload }) => handler(payload)),
  publish: (playback) => invoke("jam_publish", { playback }),
  add: (track, next) => invoke("jam_add", { track, next }),
};

const OUT = {
  role: null as "host" | "guest" | null,
  invite: null as { code: string; link: string } | null,
  connected: false,
  guests: [] as string[],
  permission: "add" as JamPermission,
  /** The host's name, once a guest has heard from it. */
  host: null as string | null,
};

export const useJam = create(() => ({ ...OUT }));

// The role is set before asking Rust: the room can answer before the call returns.
async function enter(role: "host" | "guest", permission: JamPermission, call: () => Promise<void>) {
  useJam.setState({ ...OUT, role, permission });
  try {
    await call();
  } catch (error) {
    useJam.setState({ ...OUT });
    throw error;
  }
}

export const hostJam = (name: string, permission: JamPermission) =>
  enter("host", permission, async () => {
    const invite = await api.jamHost(name, permission);
    useJam.setState({ invite });
  });

export const joinJam = (code: string, name: string) => enter("guest", "add", () => api.jamJoin(code, name));

export async function leaveJam() {
  useJam.setState({ ...OUT });
  await api.jamLeave();
}

export async function setJamPermission(permission: JamPermission) {
  await api.jamPermission(permission);
  useJam.setState({ permission });
}

const UP_NEXT = 50;
/** A jump this far from where playback would be is a seek. */
const DRIFT_SEC = 3;
/** How often a playing host repeats itself, so guests do not drift. */
const HEARTBEAT_MS = 10_000;

export function connectJam(
  { usePlayer, useProgress }: Player,
  position: () => number,
  bridge: JamBridge | null = isTauri() ? tauri : null,
) {
  if (!bridge) return;
  const player = () => usePlayer.getState();
  const playing = () => player().status === "playing" || player().status === "loading";

  // Host
  let sent = { key: "", position: 0, at: 0, playing: false };
  const publish = (force = false) => {
    if (useJam.getState().role !== "host") return;
    const { queue } = player();
    const track = currentTrack(queue);
    const upNext = queue.order.slice(queue.position + 1, queue.position + 1 + UP_NEXT).map((i) => queue.items[i]);
    const now = Date.now();
    const positionSec = position();
    const key = [track?.videoId, playing(), ...upNext.map((t) => t.videoId)].join();
    const expected = sent.position + (sent.playing ? (now - sent.at) / 1000 : 0);
    const stale = sent.playing && now - sent.at >= HEARTBEAT_MS;
    if (!force && key === sent.key && Math.abs(positionSec - expected) <= DRIFT_SEC && !stale) return;
    sent = { key, position: positionSec, at: now, playing: player().status === "playing" };
    void bridge.publish({ track, upNext, playing: playing(), positionSec }).catch(() => {});
  };

  // Guest
  let target: { playback: Playback; at: number } | null = null;
  let seekPending = false;
  const wanted = () =>
    target ? target.playback.positionSec + (target.playback.playing ? (Date.now() - target.at) / 1000 : 0) : 0;

  const align = () => {
    if (!target?.playback.track) return;
    const { status } = player();
    if (target.playback.playing) {
      if (status === "paused") player().toggle();
    } else if (playing()) player().toggle();
    if (!seekPending && Math.abs(position() - wanted()) <= DRIFT_SEC) return;
    const to = wanted();
    player().seek(to);
    // A seek does nothing until the Track has loaded; try again when it has.
    seekPending = useProgress.getState().positionSec !== to;
  };

  const follow = (playback: Playback) => {
    target = { playback, at: Date.now() };
    const { track, upNext } = playback;
    if (!track) {
      if (playing()) player().toggle();
      return;
    }
    const current = currentTrack(player().queue);
    if (current?.videoId !== track.videoId) {
      // Already moved on to the next Track a moment before the host did.
      const ahead = current?.videoId === upNext[0]?.videoId && track.durationSec - playback.positionSec < 5;
      if (ahead) return;
      seekPending = playback.positionSec > DRIFT_SEC;
      player().playQueue([track, ...upNext], 0, { shuffle: false });
    }
    align();
  };

  let own: Pick<ReturnType<typeof player>, "addToQueue" | "playNext"> | null = null;
  const ask = (track: Track, next: boolean) =>
    void bridge.add(track, next).catch(() => toast(i18n.t("jam.failed"), "error"));

  useJam.subscribe((jam, before) => {
    // The room exists once there is an invite to it.
    if (jam.role === "host" && jam.invite !== before.invite) publish(true);
    if (jam.role === before.role) return;
    if (jam.role === "guest" && !own) {
      own = { addToQueue: player().addToQueue, playNext: player().playNext };
      usePlayer.setState({ addToQueue: (t) => ask(t, false), playNext: (t) => ask(t, true) });
    }
    if (jam.role !== "guest" && own) {
      usePlayer.setState(own);
      own = null;
      target = null;
      seekPending = false;
    }
  });

  bridge.listen((event) => {
    const { role } = useJam.getState();
    if (!role) return;
    if (event.type === "link") useJam.setState({ connected: event.connected });
    if (event.type === "guests") useJam.setState({ guests: event.guests });
    if (event.type === "request" && role === "host") {
      if (event.next) player().playNext(event.track);
      else player().addToQueue(event.track);
      toast(i18n.t("jam.added", { name: event.from, title: event.track.title }));
    }
    if (event.type === "room" && role === "guest") {
      const { host, guests, permission, playback } = event.room;
      useJam.setState({ host, guests, permission });
      follow(playback);
    }
    if (event.type === "denied") toast(i18n.t("jam.denied"), "error");
    if (event.type === "ended") {
      toast(i18n.t("jam.ended"));
      void leaveJam().catch(() => {});
    }
  });

  usePlayer.subscribe((state) => {
    publish();
    if (seekPending && (state.status === "playing" || state.status === "paused")) {
      // Cleared first: seeking changes state, which would come straight back here.
      seekPending = false;
      const to = wanted();
      player().seek(to);
      seekPending = useProgress.getState().positionSec !== to;
    }
  });
  useProgress.subscribe(() => publish());
}
